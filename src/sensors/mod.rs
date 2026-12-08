pub mod ambient;
pub mod motion;
pub mod thermal;
pub mod touch;

use crate::audio::BeatDetector;
use ambient::{AmbientReader, AmbientReading, AmbientSource};
use motion::{MotionReader, MotionReading};
use thermal::{ThermalPressure, ThermalReader, ThermalReading};
use touch::{TouchReader, TouchReading};

#[derive(Clone, Debug)]
pub struct SensorSnapshot {
    pub thermal: ThermalReading,
    pub ambient: AmbientReading,
    pub motion: MotionReading,
    pub touch: TouchReading,
    pub beat_strength: Option<f32>,
    pub beat_mic_live: bool,
}

#[derive(Default, Clone, Debug)]
pub struct SimOverrides {
    pub force_hot: bool,
    pub force_dark: bool,
    pub slam_pulse: bool,
    pub beat_pulse: bool,
    pub pet_pulse: bool,
    pub finger_held: bool,
    pub tilt_impulse: f32,
}

pub struct SensorHub {
    thermal: ThermalReader,
    ambient: AmbientReader,
    motion: MotionReader,
    touch: TouchReader,
    beat: BeatDetector,
    pub overrides: SimOverrides,
}

impl SensorHub {
    pub fn new() -> Self {
        Self {
            thermal: ThermalReader::new(),
            ambient: AmbientReader::new(),
            motion: MotionReader::new(),
            touch: TouchReader::new(),
            beat: BeatDetector::new(),
            overrides: SimOverrides::default(),
        }
    }

    pub fn trigger_touch_id_pet(&self) -> bool {
        self.touch.trigger_touch_id_prompt()
    }

    pub fn sample(&mut self) -> SensorSnapshot {
        let mut thermal = self.thermal.read();
        let mut ambient = self.ambient.read();
        let mut motion = self.motion.read();
        let mut touch = self.touch.read();
        let mut beat_strength = self.beat.take_beat();

        if self.overrides.force_hot {
            thermal.soc_temp_c = Some(92.4);
            thermal.peak_temp_c = Some(96.8);
            thermal.thermal_pressure = ThermalPressure::Serious;
            thermal.cpu_usage_pct = thermal.cpu_usage_pct.max(94.0);
        }

        if self.overrides.force_dark {
            ambient.lux = Some(0.2);
            ambient.normalized = 0.02;
            ambient.is_pitch_dark = true;
            ambient.source = AmbientSource::HardwareAls;
        }

        if self.overrides.slam_pulse {
            motion.jerk_g = 1.85;
            motion.magnitude_g = 2.4;
            motion.slam_detected = true;
            self.overrides.slam_pulse = false;
        }

        if self.overrides.beat_pulse {
            beat_strength = Some(1.1);
            self.overrides.beat_pulse = false;
        }

        if self.overrides.tilt_impulse.abs() > 0.01 {
            motion.slide_force_x =
                (motion.slide_force_x + self.overrides.tilt_impulse).clamp(-1.5, 1.5);
            self.overrides.tilt_impulse *= 0.85;
            if self.overrides.tilt_impulse.abs() < 0.02 {
                self.overrides.tilt_impulse = 0.0;
            }
        }

        if self.overrides.pet_pulse {
            touch.touch_id_pet_triggered = true;
            self.overrides.pet_pulse = false;
        }

        if self.overrides.finger_held {
            touch.finger_resting = true;
        }

        SensorSnapshot {
            thermal,
            ambient,
            motion,
            touch,
            beat_strength,
            beat_mic_live: self.beat.is_live(),
        }
    }
}
