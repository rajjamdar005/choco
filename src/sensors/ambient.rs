use crate::ffi::*;
use std::ffi::CString;
use std::os::raw::{c_int, c_void};

const K_IOHID_EVENT_TYPE_ALS: i64 = 12;
const K_IOHID_EVENT_FIELD_ALS_LEVEL: u32 = 12 << 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmbientSource {
    HardwareAls,
    DisplayBrightnessProxy,
    Unavailable,
}

#[derive(Clone, Debug)]
pub struct AmbientReading {
    pub lux: Option<f32>,
    /// Normalized ambient brightness 0.0 (pitch dark) .. 1.0 (bright daylight)
    pub normalized: f32,
    pub is_pitch_dark: bool,
    pub source: AmbientSource,
}

pub struct AmbientReader {
    hid_client_vendor: *mut c_void,
    hid_client_std: *mut c_void,
    cb_als_copy: Option<unsafe extern "C" fn() -> *mut c_void>,
    ds_get_brightness: Option<unsafe extern "C" fn(u32, *mut f32) -> c_int>,
    cb_handle: *mut c_void,
    ds_handle: *mut c_void,
}

unsafe impl Send for AmbientReader {}

impl AmbientReader {
    pub fn new() -> Self {
        unsafe {
            let hid_client_vendor = {
                let c = IOHIDEventSystemClientCreate(kCFAllocatorDefault);
                if !c.is_null() {
                    let m = cf_matching_dict(0xff00, 4);
                    IOHIDEventSystemClientSetMatching(c, m);
                    CFRelease(m);
                }
                c
            };
            let hid_client_std = {
                let c = IOHIDEventSystemClientCreate(kCFAllocatorDefault);
                if !c.is_null() {
                    let m = cf_matching_dict(0x20, 0x41);
                    IOHIDEventSystemClientSetMatching(c, m);
                    CFRelease(m);
                }
                c
            };

            let cb_path = CString::new(
                "/System/Library/PrivateFrameworks/CoreBrightness.framework/CoreBrightness",
            )
            .unwrap();
            let cb_handle = libc::dlopen(cb_path.as_ptr(), libc::RTLD_LAZY);
            let cb_als_copy = if !cb_handle.is_null() {
                let sym = CString::new("CBALCALSCopyALSServiceClient").unwrap();
                let ptr = libc::dlsym(cb_handle, sym.as_ptr());
                if ptr.is_null() {
                    None
                } else {
                    Some(std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> *mut c_void>(ptr))
                }
            } else {
                None
            };

            let ds_path = CString::new(
                "/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices",
            )
            .unwrap();
            let ds_handle = libc::dlopen(ds_path.as_ptr(), libc::RTLD_LAZY);
            let ds_get_brightness = if !ds_handle.is_null() {
                let sym = CString::new("DisplayServicesGetBrightness").unwrap();
                let ptr = libc::dlsym(ds_handle, sym.as_ptr());
                if ptr.is_null() {
                    None
                } else {
                    Some(std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "C" fn(u32, *mut f32) -> c_int,
                    >(ptr))
                }
            } else {
                None
            };

            Self {
                hid_client_vendor,
                hid_client_std,
                cb_als_copy,
                ds_get_brightness,
                cb_handle,
                ds_handle,
            }
        }
    }

    pub fn read(&self) -> AmbientReading {
        if let Some(lux) = self.read_als_lux() {
            // Map lux logarithmically: 0..3 lux => dark, ~300 lux => indoor bright, 1000+ => sunny
            let norm = if lux <= 0.1 {
                0.0
            } else {
                ((lux + 1.0).log10() / 3.0).clamp(0.0, 1.0)
            };
            return AmbientReading {
                lux: Some(lux),
                normalized: norm,
                is_pitch_dark: lux < 4.0,
                source: AmbientSource::HardwareAls,
            };
        }

        if let Some(bright) = self.read_display_brightness() {
            return AmbientReading {
                lux: None,
                normalized: bright,
                is_pitch_dark: bright < 0.08,
                source: AmbientSource::DisplayBrightnessProxy,
            };
        }

        AmbientReading {
            lux: None,
            normalized: 0.5,
            is_pitch_dark: false,
            source: AmbientSource::Unavailable,
        }
    }

    fn read_als_lux(&self) -> Option<f32> {
        unsafe {
            // 1. Try CoreBrightness ALS service client first
            if let Some(cb_fn) = self.cb_als_copy {
                let svc = cb_fn();
                if !svc.is_null() {
                    let lux = Self::query_service_lux(svc);
                    CFRelease(svc);
                    if lux.is_some() {
                        return lux;
                    }
                }
            }

            // 2. Try IOHIDEventSystemClient vendor ALS (0xff00:4) and standard HID ALS (0x20:0x41)
            for client in [self.hid_client_vendor, self.hid_client_std] {
                if client.is_null() {
                    continue;
                }
                let services = IOHIDEventSystemClientCopyServices(client);
                if services.is_null() {
                    continue;
                }
                let count = CFArrayGetCount(services);
                for i in 0..count {
                    let svc = CFArrayGetValueAtIndex(services, i);
                    if svc.is_null() {
                        continue;
                    }
                    if let Some(lux) = Self::query_service_lux(svc) {
                        CFRelease(services);
                        return Some(lux);
                    }
                }
                CFRelease(services);
            }
            None
        }
    }

    unsafe fn query_service_lux(svc: *const c_void) -> Option<f32> {
        let key = cfstring("CurrentLux");
        let prop = IOHIDServiceClientCopyProperty(svc, key);
        CFRelease(key);
        if !prop.is_null() {
            let num = cfnumber_to_f64(prop);
            CFRelease(prop);
            if let Some(v) = num {
                if v >= 0.0 && v < 200_000.0 {
                    return Some(v as f32);
                }
            }
        }

        let event = IOHIDServiceClientCopyEvent(svc, K_IOHID_EVENT_TYPE_ALS, 0, 0);
        if !event.is_null() {
            let lux_i = IOHIDEventGetIntegerValue(event, K_IOHID_EVENT_FIELD_ALS_LEVEL);
            let lux_f = IOHIDEventGetFloatValue(event, K_IOHID_EVENT_FIELD_ALS_LEVEL);
            CFRelease(event);
            // Integer lux is standard on Apple ALS events; float may be non-zero if sub-lux
            if lux_f >= 0.0 && lux_f < 200_000.0 && lux_f > 0.0 {
                return Some(lux_f as f32);
            }
            if lux_i >= 0 && lux_i < 200_000 {
                return Some(lux_i as f32);
            }
        }
        None
    }

    fn read_display_brightness(&self) -> Option<f32> {
        let get_b = self.ds_get_brightness?;
        unsafe {
            // Display ID 0 / main display CGMainDisplayID()
            extern "C" {
                fn CGMainDisplayID() -> u32;
            }
            let main_id = CGMainDisplayID();
            let mut val: f32 = 0.0;
            let rc = get_b(main_id, &mut val);
            if rc == 0 && val >= 0.0 && val <= 1.0 {
                Some(val)
            } else {
                None
            }
        }
    }
}

impl Drop for AmbientReader {
    fn drop(&mut self) {
        unsafe {
            if !self.hid_client_vendor.is_null() {
                CFRelease(self.hid_client_vendor);
            }
            if !self.hid_client_std.is_null() {
                CFRelease(self.hid_client_std);
            }
            if !self.cb_handle.is_null() {
                libc::dlclose(self.cb_handle);
            }
            if !self.ds_handle.is_null() {
                libc::dlclose(self.ds_handle);
            }
        }
    }
}
