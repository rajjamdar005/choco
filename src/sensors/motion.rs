use crate::ffi::*;
use std::ffi::CString;
use std::os::raw::{c_int, c_void};
use std::sync::{Arc, Mutex};

const K_IOHID_EVENT_TYPE_ACCEL: i64 = 13;
const K_IOHID_EVENT_FIELD_ACCEL_X: u32 = 13 << 16;
const K_IOHID_EVENT_FIELD_ACCEL_Y: u32 = (13 << 16) | 1;
const K_IOHID_EVENT_FIELD_ACCEL_Z: u32 = (13 << 16) | 2;

const K_IOHID_EVENT_TYPE_GYRO: i64 = 20;
const K_IOHID_EVENT_FIELD_GYRO_X: u32 = 20 << 16;
const K_IOHID_EVENT_FIELD_GYRO_Y: u32 = (20 << 16) | 1;
const K_IOHID_EVENT_FIELD_GYRO_Z: u32 = (20 << 16) | 2;

#[derive(Clone, Debug)]
pub struct MotionReading {
    pub accel_g: [f32; 3],
    pub gyro_dps: [f32; 3],
    pub magnitude_g: f32,
    pub jerk_g: f32,
    /// Combined horizontal slide force from tilt (accel X) + turn/twist (gyro Y/Z), -1.5..1.5
    pub slide_force_x: f32,
    pub slam_detected: bool,
    pub is_live: bool,
    pub status_note: &'static str,
}

#[derive(Default)]
struct SharedMotion {
    accel: Option<[f32; 3]>,
    gyro: Option<[f32; 3]>,
    peak_jerk_g: f32,
    accel_count: u64,
    gyro_count: u64,
    attached_count: usize,
    last_open_err: i32,
}

pub struct MotionReader {
    hid_accel: *mut c_void,
    hid_gyro: *mut c_void,
    hid_all: *mut c_void,
    shared: Arc<Mutex<SharedMotion>>,
    prev_hid_vec: Option<[f32; 3]>,
    bias_accel_x: Option<f32>,
    bias_gyro: Option<[f32; 3]>,
}

unsafe impl Send for MotionReader {}

#[repr(C)]
struct CallbackCtx {
    shared: *const Mutex<SharedMotion>,
    is_gyro: bool,
}

unsafe fn parse_spu_q16_vec(report: *const u8, len: CFIndex) -> Option<[f32; 3]> {
    if report.is_null() || len < 18 {
        return None;
    }
    let slice = std::slice::from_raw_parts(report, len as usize);
    // AppleSPUHIDDevice 22-byte report: 6-byte header + 3 x i32 LE Q16 fixed-point
    let x = i32::from_le_bytes([slice[6], slice[7], slice[8], slice[9]]) as f32 / 65536.0;
    let y = i32::from_le_bytes([slice[10], slice[11], slice[12], slice[13]]) as f32 / 65536.0;
    let z = i32::from_le_bytes([slice[14], slice[15], slice[16], slice[17]]) as f32 / 65536.0;
    Some([x, y, z])
}

extern "C" fn hid_imu_report_cb(
    context: *mut c_void,
    _result: c_int,
    _sender: *mut c_void,
    _report_type: c_int,
    _report_id: u32,
    report: *const u8,
    report_length: CFIndex,
) {
    if context.is_null() {
        return;
    }
    unsafe {
        let ctx = &*(context as *const CallbackCtx);
        let Some(vec) = parse_spu_q16_vec(report, report_length) else {
            return;
        };
        let shared = &*ctx.shared;
        if let Ok(mut guard) = shared.lock() {
            if ctx.is_gyro {
                if vec[0].abs() <= 4000.0 && vec[1].abs() <= 4000.0 && vec[2].abs() <= 4000.0 {
                    guard.gyro = Some(vec);
                    guard.gyro_count += 1;
                }
            } else if vec[0].abs() <= 32.0 && vec[1].abs() <= 32.0 && vec[2].abs() <= 32.0 {
                if let Some(prev) = guard.accel {
                    let dx = vec[0] - prev[0];
                    let dy = vec[1] - prev[1];
                    let dz = vec[2] - prev[2];
                    let jerk = (dx * dx + dy * dy + dz * dz).sqrt();
                    if jerk > guard.peak_jerk_g {
                        guard.peak_jerk_g = jerk;
                    }
                }
                guard.accel = Some(vec);
                guard.accel_count += 1;
            }
        }
    }
}

/// Wake AppleSPUHIDDriver services via IORegistryEntrySetCFProperty (taigrr/spank pattern).
unsafe fn wake_spu_drivers() {
    let cls_name = CString::new("AppleSPUHIDDriver").unwrap();
    let matching = IOServiceMatching(cls_name.as_ptr());
    if matching.is_null() {
        return;
    }
    let mut iter: u32 = 0;
    if IOServiceGetMatchingServices(kIOMainPortDefault, matching, &mut iter) != 0 || iter == 0 {
        return;
    }

    let k_rep = cfstring("SensorPropertyReportingState");
    let k_pwr = cfstring("SensorPropertyPowerState");
    let k_int = cfstring("ReportInterval");
    let v_one = cfnumber_i32(1);
    let v_int = cfnumber_i32(10_000); // 100 Hz (10,000 us)

    loop {
        let svc = IOIteratorNext(iter);
        if svc == 0 {
            break;
        }
        IORegistryEntrySetCFProperty(svc, k_rep, v_one);
        IORegistryEntrySetCFProperty(svc, k_pwr, v_one);
        IORegistryEntrySetCFProperty(svc, k_int, v_int);
        IOObjectRelease(svc);
    }

    CFRelease(k_rep);
    CFRelease(k_pwr);
    CFRelease(k_int);
    CFRelease(v_one);
    CFRelease(v_int);
    IOObjectRelease(iter);
}

/// Directly instantiate AppleSPUHIDDevice via IOHIDDeviceCreate (bypasses IOHIDManager TCC gates).
unsafe fn open_spu_hid_devices(
    shared: &Arc<Mutex<SharedMotion>>,
    rl: CFRunLoopRef,
) -> (usize, Vec<Box<[u8; 64]>>, Vec<*mut CallbackCtx>) {
    let mut buffers: Vec<Box<[u8; 64]>> = Vec::new();
    let mut contexts: Vec<*mut CallbackCtx> = Vec::new();
    let mut attached = 0_usize;

    let cls_name = CString::new("AppleSPUHIDDevice").unwrap();
    let matching = IOServiceMatching(cls_name.as_ptr());
    if matching.is_null() {
        return (0, buffers, contexts);
    }
    let mut iter: u32 = 0;
    if IOServiceGetMatchingServices(kIOMainPortDefault, matching, &mut iter) != 0 || iter == 0 {
        return (0, buffers, contexts);
    }

    let k_page = cfstring("PrimaryUsagePage");
    let k_usage = cfstring("PrimaryUsage");

    loop {
        let svc = IOIteratorNext(iter);
        if svc == 0 {
            break;
        }

        let p_page = IORegistryEntryCreateCFProperty(svc, k_page, kCFAllocatorDefault, 0);
        let p_usage = IORegistryEntryCreateCFProperty(svc, k_usage, kCFAllocatorDefault, 0);
        let page = cfnumber_to_f64(p_page).unwrap_or(0.0) as i32;
        let usage = cfnumber_to_f64(p_usage).unwrap_or(0.0) as i32;
        if !p_page.is_null() {
            CFRelease(p_page);
        }
        if !p_usage.is_null() {
            CFRelease(p_usage);
        }

        // Vendor usage page 0xFF00: usage 3 = Accelerometer, usage 9 = Gyroscope
        if page == 0xff00 && (usage == 3 || usage == 9) {
            let dev = IOHIDDeviceCreate(kCFAllocatorDefault, svc);
            if !dev.is_null() {
                let rc = IOHIDDeviceOpen(dev, 0);
                if rc == 0 {
                    let mut buf = Box::new([0u8; 64]);
                    let ctx = Box::into_raw(Box::new(CallbackCtx {
                        shared: Arc::as_ptr(shared),
                        is_gyro: usage == 9,
                    }));
                    IOHIDDeviceRegisterInputReportCallback(
                        dev,
                        buf.as_mut_ptr(),
                        64,
                        hid_imu_report_cb,
                        ctx as *mut c_void,
                    );
                    IOHIDDeviceScheduleWithRunLoop(dev, rl, kCFRunLoopDefaultMode);
                    buffers.push(buf);
                    contexts.push(ctx);
                    attached += 1;
                } else if let Ok(mut g) = shared.lock() {
                    g.last_open_err = rc;
                }
            }
        }
        IOObjectRelease(svc);
    }

    CFRelease(k_page);
    CFRelease(k_usage);
    IOObjectRelease(iter);
    (attached, buffers, contexts)
}

impl MotionReader {
    pub fn new() -> Self {
        let shared = Arc::new(Mutex::new(SharedMotion::default()));

        let hid_accel = unsafe {
            let c = IOHIDEventSystemClientCreate(kCFAllocatorDefault);
            if !c.is_null() {
                let m = cf_matching_dict(0xff00, 3);
                IOHIDEventSystemClientSetMatching(c, m);
                CFRelease(m);
            }
            c
        };
        let hid_gyro = unsafe {
            let c = IOHIDEventSystemClientCreate(kCFAllocatorDefault);
            if !c.is_null() {
                let m = cf_matching_dict(0xff00, 9);
                IOHIDEventSystemClientSetMatching(c, m);
                CFRelease(m);
            }
            c
        };
        let hid_all = unsafe { IOHIDEventSystemClientCreate(kCFAllocatorDefault) };

        let shared_clone = Arc::clone(&shared);

        std::thread::Builder::new()
            .name("macpet-spu-imu".into())
            .spawn(move || unsafe {
                wake_spu_drivers();
                let rl = CFRunLoopGetCurrent();
                let (attached, _bufs, ctxs) = open_spu_hid_devices(&shared_clone, rl);

                if let Ok(mut g) = shared_clone.lock() {
                    g.attached_count = attached;
                }

                if attached == 0 {
                    for ctx in ctxs {
                        drop(Box::from_raw(ctx));
                    }
                    return;
                }

                loop {
                    CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.25, 0);
                }
            })
            .ok();

        Self {
            hid_accel,
            hid_gyro,
            hid_all,
            shared,
            prev_hid_vec: None,
            bias_accel_x: None,
            bias_gyro: None,
        }
    }

    fn compute_slide_force(&mut self, accel: [f32; 3], gyro: [f32; 3]) -> f32 {
        let bx = match self.bias_accel_x {
            Some(b) => {
                if (accel[0] - b).abs() < 0.08 {
                    let nb = b * 0.96 + accel[0] * 0.04;
                    self.bias_accel_x = Some(nb);
                    nb
                } else {
                    b
                }
            }
            None => {
                self.bias_accel_x = Some(accel[0]);
                accel[0]
            }
        };

        let bg = match self.bias_gyro {
            Some(b) => {
                let mut nb = b;
                for i in 0..3 {
                    if (gyro[i] - b[i]).abs() < 1.5 {
                        nb[i] = b[i] * 0.92 + gyro[i] * 0.08;
                    }
                }
                self.bias_gyro = Some(nb);
                nb
            }
            None => {
                self.bias_gyro = Some(gyro);
                gyro
            }
        };

        let dx = accel[0] - bx;
        let tilt = if dx.abs() > 0.035 {
            (dx - dx.signum() * 0.035) * 3.6
        } else {
            0.0
        };

        let dgy = gyro[1] - bg[1];
        let dgz = gyro[2] - bg[2];
        let gyro_roll = if dgy.abs() > 0.45 { dgy / 22.0 } else { 0.0 };
        let gyro_yaw = if dgz.abs() > 0.45 { -dgz / 22.0 } else { 0.0 };

        (tilt + gyro_roll + gyro_yaw).clamp(-1.5, 1.5)
    }

    pub fn read(&mut self) -> MotionReading {
        let direct = if let Ok(mut g) = self.shared.lock() {
            if g.accel_count > 0 || g.gyro_count > 0 {
                let a = g.accel.unwrap_or([0.0, 0.0, 1.0]);
                let gy = g.gyro.unwrap_or([0.0, 0.0, 0.0]);
                let jerk = g.peak_jerk_g;
                g.peak_jerk_g = 0.0;
                Some((a, gy, jerk, g.accel_count > 0))
            } else {
                None
            }
        } else {
            None
        };

        if let Some((a, gy, jerk, has_accel)) = direct {
            let mag = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
            let slam = has_accel && (jerk > 0.42 || (mag - 1.0).abs() > 0.60);
            let slide_force_x = self.compute_slide_force(a, gy);
            return MotionReading {
                accel_g: a,
                gyro_dps: gy,
                magnitude_g: mag,
                jerk_g: jerk,
                slide_force_x,
                slam_detected: slam,
                is_live: true,
                status_note: "Live AppleSPU Accel + Gyro",
            };
        }

        // Fallback: IOHIDEventSystemClient
        let ev_accel = self
            .read_hid_event_vec(
                self.hid_accel,
                K_IOHID_EVENT_TYPE_ACCEL,
                K_IOHID_EVENT_FIELD_ACCEL_X,
                K_IOHID_EVENT_FIELD_ACCEL_Y,
                K_IOHID_EVENT_FIELD_ACCEL_Z,
            )
            .or_else(|| {
                self.read_hid_event_vec(
                    self.hid_all,
                    K_IOHID_EVENT_TYPE_ACCEL,
                    K_IOHID_EVENT_FIELD_ACCEL_X,
                    K_IOHID_EVENT_FIELD_ACCEL_Y,
                    K_IOHID_EVENT_FIELD_ACCEL_Z,
                )
            });
        let ev_gyro = self
            .read_hid_event_vec(
                self.hid_gyro,
                K_IOHID_EVENT_TYPE_GYRO,
                K_IOHID_EVENT_FIELD_GYRO_X,
                K_IOHID_EVENT_FIELD_GYRO_Y,
                K_IOHID_EVENT_FIELD_GYRO_Z,
            )
            .or_else(|| {
                self.read_hid_event_vec(
                    self.hid_all,
                    K_IOHID_EVENT_TYPE_GYRO,
                    K_IOHID_EVENT_FIELD_GYRO_X,
                    K_IOHID_EVENT_FIELD_GYRO_Y,
                    K_IOHID_EVENT_FIELD_GYRO_Z,
                )
            });

        if ev_accel.is_some() || ev_gyro.is_some() {
            let a = ev_accel.unwrap_or([0.0, 0.0, 1.0]);
            let gy = ev_gyro.unwrap_or([0.0, 0.0, 0.0]);
            let mag = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
            let jerk = if let Some(prev) = self.prev_hid_vec {
                let dx = a[0] - prev[0];
                let dy = a[1] - prev[1];
                let dz = a[2] - prev[2];
                (dx * dx + dy * dy + dz * dz).sqrt()
            } else {
                0.0
            };
            if ev_accel.is_some() {
                self.prev_hid_vec = Some(a);
            }
            let slam = ev_accel.is_some() && (jerk > 0.42 || (mag - 1.0).abs() > 0.60);
            let slide_force_x = self.compute_slide_force(a, gy);
            return MotionReading {
                accel_g: a,
                gyro_dps: gy,
                magnitude_g: mag,
                jerk_g: jerk,
                slide_force_x,
                slam_detected: slam,
                is_live: true,
                status_note: "Live IOHID IMU",
            };
        }

        let (attached, err) = self
            .shared
            .lock()
            .map(|g| (g.attached_count, g.last_open_err))
            .unwrap_or((0, 0));

        MotionReading {
            accel_g: [0.0, 0.0, 1.0],
            gyro_dps: [0.0, 0.0, 0.0],
            magnitude_g: 1.0,
            jerk_g: 0.0,
            slide_force_x: 0.0,
            slam_detected: false,
            is_live: false,
            status_note: if attached > 0 {
                "AppleSPU attached, waiting for first sample"
            } else if err != 0 {
                "AppleSPU open blocked (try sudo ./target/release/macpet)"
            } else {
                "AppleSPU IMU not attached in current context"
            },
        }
    }

    fn read_hid_event_vec(
        &self,
        client: *mut c_void,
        ev_type: i64,
        fx: u32,
        fy: u32,
        fz: u32,
    ) -> Option<[f32; 3]> {
        if client.is_null() {
            return None;
        }
        unsafe {
            let services = IOHIDEventSystemClientCopyServices(client);
            if services.is_null() {
                return None;
            }
            let count = CFArrayGetCount(services);
            let mut out = None;
            for i in 0..count {
                let svc = CFArrayGetValueAtIndex(services, i);
                if svc.is_null() {
                    continue;
                }
                let ev = IOHIDServiceClientCopyEvent(svc, ev_type, 0, 0);
                if ev.is_null() {
                    continue;
                }
                let x = IOHIDEventGetFloatValue(ev, fx) as f32;
                let y = IOHIDEventGetFloatValue(ev, fy) as f32;
                let z = IOHIDEventGetFloatValue(ev, fz) as f32;
                CFRelease(ev);
                if x != 0.0 || y != 0.0 || z != 0.0 {
                    out = Some([x, y, z]);
                    break;
                }
            }
            CFRelease(services);
            out
        }
    }
}

impl Drop for MotionReader {
    fn drop(&mut self) {
        unsafe {
            if !self.hid_accel.is_null() {
                CFRelease(self.hid_accel);
            }
            if !self.hid_gyro.is_null() {
                CFRelease(self.hid_gyro);
            }
            if !self.hid_all.is_null() {
                CFRelease(self.hid_all);
            }
        }
    }
}
