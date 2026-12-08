use crate::ffi::*;
use std::os::raw::c_void;

const K_IOHID_EVENT_TYPE_TEMPERATURE: i64 = 15;
const K_IOHID_EVENT_FIELD_TEMP_LEVEL: u32 = 15 << 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThermalPressure {
    Nominal,
    Fair,
    Serious,
    Critical,
}

impl ThermalPressure {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThermalPressure::Nominal => "Nominal",
            ThermalPressure::Fair => "Fair",
            ThermalPressure::Serious => "Serious",
            ThermalPressure::Critical => "Critical",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ThermalReading {
    pub soc_temp_c: Option<f32>,
    pub peak_temp_c: Option<f32>,
    pub sensor_count: usize,
    pub thermal_pressure: ThermalPressure,
    pub cpu_usage_pct: f32,
    pub battery_pct: Option<f32>,
    pub on_ac_power: bool,
    pub is_live_temp: bool,
}

pub struct ThermalReader {
    hid_client: *mut c_void,
    cpu_sampler: CpuLoadSampler,
}

unsafe impl Send for ThermalReader {}

impl ThermalReader {
    pub fn new() -> Self {
        let hid_client = unsafe {
            let client = IOHIDEventSystemClientCreate(kCFAllocatorDefault);
            if !client.is_null() {
                let matching = cf_matching_dict(0xff00, 5);
                IOHIDEventSystemClientSetMatching(client, matching);
                CFRelease(matching);
            }
            client
        };
        let mut cpu_sampler = CpuLoadSampler::new();
        let _ = cpu_sampler.sample_percent(); // Prime baseline
        Self {
            hid_client,
            cpu_sampler,
        }
    }

    pub fn read(&mut self) -> ThermalReading {
        let (soc_temp_c, peak_temp_c, sensor_count) = self.read_hid_temperatures();
        let thermal_pressure = self.read_ns_thermal_state();
        let cpu_usage_pct = self.cpu_sampler.sample_percent();
        let (battery_pct, on_ac_power) = self.read_power_source();

        ThermalReading {
            soc_temp_c,
            peak_temp_c,
            sensor_count,
            thermal_pressure,
            cpu_usage_pct,
            battery_pct,
            on_ac_power,
            is_live_temp: soc_temp_c.is_some(),
        }
    }

    fn read_hid_temperatures(&self) -> (Option<f32>, Option<f32>, usize) {
        if self.hid_client.is_null() {
            return (None, None, 0);
        }
        unsafe {
            let services = IOHIDEventSystemClientCopyServices(self.hid_client);
            if services.is_null() {
                return (None, None, 0);
            }
            let count = CFArrayGetCount(services);
            let mut sum = 0.0_f64;
            let mut valid = 0_usize;
            let mut peak = 0.0_f64;

            for i in 0..count {
                let svc = CFArrayGetValueAtIndex(services, i);
                if svc.is_null() {
                    continue;
                }
                let event = IOHIDServiceClientCopyEvent(svc, K_IOHID_EVENT_TYPE_TEMPERATURE, 0, 0);
                if event.is_null() {
                    continue;
                }
                let val = IOHIDEventGetFloatValue(event, K_IOHID_EVENT_FIELD_TEMP_LEVEL);
                CFRelease(event);

                // Filter out bogus/uncalibrated negative or extreme sensor channels
                if val > 5.0 && val < 130.0 {
                    sum += val;
                    valid += 1;
                    if val > peak {
                        peak = val;
                    }
                }
            }
            CFRelease(services);

            if valid > 0 {
                (Some((sum / valid as f64) as f32), Some(peak as f32), valid)
            } else {
                (None, None, 0)
            }
        }
    }

    fn read_ns_thermal_state(&self) -> ThermalPressure {
        unsafe {
            let pool = msg_id(msg_id(cls("NSAutoreleasePool") as id, sel("alloc")), sel("init"));
            let proc_info = msg_id(cls("NSProcessInfo") as id, sel("processInfo"));
            let state = msg_isize(proc_info, sel("thermalState"));
            msg_void(pool, sel("drain"));
            match state {
                0 => ThermalPressure::Nominal,
                1 => ThermalPressure::Fair,
                2 => ThermalPressure::Serious,
                _ => ThermalPressure::Critical,
            }
        }
    }

    fn read_power_source(&self) -> (Option<f32>, bool) {
        unsafe {
            let blob = IOPSCopyPowerSourcesInfo();
            if blob.is_null() {
                return (None, true);
            }
            let list = IOPSCopyPowerSourcesList(blob);
            if list.is_null() {
                CFRelease(blob);
                return (None, true);
            }
            let count = CFArrayGetCount(list);
            let mut battery_pct = None;
            let mut on_ac = true;

            if count > 0 {
                let ps = CFArrayGetValueAtIndex(list, 0);
                let desc = IOPSGetPowerSourceDescription(blob, ps);
                if !desc.is_null() {
                    let k_cur = cfstring("Current Capacity");
                    let k_max = cfstring("Max Capacity");
                    let k_state = cfstring("Power Source State");

                    let cur = cfnumber_to_f64(CFDictionaryGetValue(desc, k_cur));
                    let max = cfnumber_to_f64(CFDictionaryGetValue(desc, k_max));
                    if let (Some(c), Some(m)) = (cur, max) {
                        if m > 0.0 {
                            battery_pct = Some(((c / m) * 100.0).clamp(0.0, 100.0) as f32);
                        }
                    }

                    let state_val = CFDictionaryGetValue(desc, k_state);
                    if let Some(s) = cfstring_to_string(state_val) {
                        on_ac = s.contains("AC");
                    }

                    CFRelease(k_cur);
                    CFRelease(k_max);
                    CFRelease(k_state);
                }
            }

            CFRelease(list);
            CFRelease(blob);
            (battery_pct, on_ac)
        }
    }
}

impl Drop for ThermalReader {
    fn drop(&mut self) {
        unsafe {
            if !self.hid_client.is_null() {
                CFRelease(self.hid_client);
            }
        }
    }
}
