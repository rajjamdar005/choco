pub mod sprites;

use crate::audio::SoundKind;
use crate::sensors::thermal::ThermalPressure;
use crate::sensors::SensorSnapshot;
use rand::Rng;
use sprites::SpritePose;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Content,
    Purring,
    Sweating,
    Overheated,
    Flashlight,
    Sleeping,
    Dizzy,
    Fainted,
}

impl Mood {
    pub fn label(&self) -> &'static str {
        match self {
            Mood::Content => "Vibing",
            Mood::Purring => "Purring 💖",
            Mood::Sweating => "Sweating 💦",
            Mood::Overheated => "MELTING 🔥",
            Mood::Flashlight => "Flashlight 🔦",
            Mood::Sleeping => "Snoozing 💤",
            Mood::Dizzy => "Dizzy 💫",
            Mood::Fainted => "Ghost 👻",
        }
    }

    pub fn emoji(&self) -> &'static str {
        match self {
            Mood::Content => "🐕",
            Mood::Purring => "🥰",
            Mood::Sweating => "🥵",
            Mood::Overheated => "🔥",
            Mood::Flashlight => "🔦",
            Mood::Sleeping => "😴",
            Mood::Dizzy => "😵‍💫",
            Mood::Fainted => "👻",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleKind {
    Sweat,
    Heart,
    Star,
    SleepZ,
    Sparkle,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub kind: ParticleKind,
    /// Offset relative to pet center in normalized pixels (-40..40)
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
}

pub struct PetState {
    pub name: String,
    pub health: f32,
    pub happiness: f32,
    pub energy: f32,
    pub mood: Mood,
    pub speech: String,
    pub speech_timer: f32,
    pub age_secs: f32,
    pub anim_time: f32,
    pub dizzy_timer: f32,
    pub purr_timer: f32,
    pub dark_duration: f32,
    pub wobble_phase: f32,
    pub jump_offset_y: f32,
    pub jump_vel_y: f32,
    pub slide_vx: f32,
    pub lean_rad: f32,
    pub walk_vx: f32,
    pub facing_right: bool,
    pub walk_step_phase: f32,
    wander_timer: f32,
    wander_dir: f32,
    manual_walk_timer: f32,
    manual_walk_dir: f32,
    pub particles: Vec<Particle>,
    pub total_pets: u32,
    pub total_slams: u32,
    pub bark_timer: f32,
    pub is_sitting: bool,
    pub follow_cursor: bool,
    pub cursor_target_dx: Option<f32>,
    pub treat_dx: Option<f32>,
    pub home_dx: Option<f32>,
    pub at_home: bool,
    pub force_night: bool,
    pub knock_count: u8,
    pub knock_decay_timer: f32,
    pub awake_override_secs: f32,
    pub house_shake_timer: f32,
    pub squash: f32,
    squash_vel: f32,
    pub ear_lag: f32,
    pub tail_lag: f32,
    pub zoomies_timer: f32,
    pending_sounds: Vec<SoundKind>,
    prev_on_ac: Option<bool>,
    beat_cooldown: f32,
    low_batt_cooldown: f32,
    particle_accum: f32,
    blink_timer: f32,
    speech_cooldown: f32,
    last_mood: Mood,
}

impl PetState {
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        let greeting = format!("Hi! I'm {} and I live inside your MacBook ✨", name);
        Self {
            name,
            health: 100.0,
            happiness: 82.0,
            energy: 90.0,
            mood: Mood::Content,
            speech: greeting,
            speech_timer: 4.5,
            age_secs: 0.0,
            anim_time: 0.0,
            dizzy_timer: 0.0,
            purr_timer: 0.0,
            dark_duration: 0.0,
            wobble_phase: 0.0,
            jump_offset_y: 0.0,
            jump_vel_y: 0.0,
            slide_vx: 0.0,
            lean_rad: 0.0,
            walk_vx: 0.0,
            facing_right: true,
            walk_step_phase: 0.0,
            wander_timer: 1.8,
            wander_dir: 1.0,
            manual_walk_timer: 0.0,
            manual_walk_dir: 0.0,
            particles: Vec::new(),
            total_pets: 0,
            total_slams: 0,
            bark_timer: 0.0,
            is_sitting: false,
            follow_cursor: false,
            cursor_target_dx: None,
            treat_dx: None,
            home_dx: None,
            at_home: false,
            force_night: false,
            knock_count: 0,
            knock_decay_timer: 0.0,
            awake_override_secs: 0.0,
            house_shake_timer: 0.0,
            squash: 0.0,
            squash_vel: 0.0,
            ear_lag: 0.0,
            tail_lag: 0.0,
            zoomies_timer: 0.0,
            pending_sounds: Vec::new(),
            prev_on_ac: None,
            beat_cooldown: 0.0,
            low_batt_cooldown: 0.0,
            particle_accum: 0.0,
            blink_timer: 2.5,
            speech_cooldown: 1.0,
            last_mood: Mood::Content,
        }
    }

    pub fn revive(&mut self) {
        self.health = 75.0;
        self.happiness = 65.0;
        self.energy = 70.0;
        self.dizzy_timer = 0.0;
        self.purr_timer = 1.5;
        self.mood = Mood::Content;
        let msg = format!("{} is back from the silicon beyond! Be gentle!", self.name);
        self.say(msg, 4.0);
    }

    pub fn nudge_walk(&mut self, dir: f32) {
        if self.mood == Mood::Fainted || self.mood == Mood::Sleeping {
            return;
        }
        self.manual_walk_dir = dir.signum();
        self.manual_walk_timer = 0.45;
        if dir != 0.0 {
            self.facing_right = dir > 0.0;
        }
    }

    pub fn move_vx(&self) -> f32 {
        self.walk_vx + self.slide_vx
    }

    pub fn bounce_x(&mut self) {
        self.slide_vx = -self.slide_vx * 0.35;
        self.walk_vx = -self.walk_vx;
        if self.wander_dir != 0.0 {
            self.wander_dir = -self.wander_dir;
        }
        if self.manual_walk_timer > 0.0 {
            self.manual_walk_dir = -self.manual_walk_dir;
        }
        self.facing_right = !self.facing_right;
    }

    pub fn take_sounds(&mut self) -> Vec<SoundKind> {
        std::mem::take(&mut self.pending_sounds)
    }

    pub fn bark(&mut self, angry: bool) {
        if self.mood == Mood::Fainted {
            return;
        }
        self.is_sitting = false;
        self.bark_timer = 0.45;
        self.jump_vel_y = self.jump_vel_y.max(42.0);
        if angry {
            self.pending_sounds.push(SoundKind::BarkAngry);
            self.say("WOOF! WOOF!! Easy there!! 💢", 2.8);
            self.spawn_burst(ParticleKind::Star, 2);
        } else {
            self.pending_sounds.push(SoundKind::BarkPlayful);
            self.say("ARF! ARF! 🐾", 2.2);
            self.spawn_burst(ParticleKind::Sparkle, 3);
        }
    }

    pub fn drop_treat(&mut self) {
        if self.mood == Mood::Fainted {
            return;
        }
        self.is_sitting = false;
        self.treat_dx = Some(if self.facing_right { 72.0 } else { -72.0 });
        self.say("Ooh! A bone!! 🦴", 2.4);
    }

    pub fn toggle_sit(&mut self) {
        if self.mood == Mood::Fainted {
            return;
        }
        self.is_sitting = !self.is_sitting;
        if self.is_sitting {
            self.walk_vx = 0.0;
            self.say("Sitting like a good pup! 🐶", 2.2);
        } else {
            self.say("Time to walk! 🐾", 2.0);
        }
    }

    pub fn toggle_follow_cursor(&mut self) {
        self.follow_cursor = !self.follow_cursor;
        if self.follow_cursor {
            self.is_sitting = false;
            self.bark(false);
            self.say("Following your cursor!! 🏃‍♂️", 2.5);
        } else {
            self.say("Roaming freely again ✨", 2.0);
        }
    }

    pub fn trigger_land_squash(&mut self, impact: f32) {
        let s = (impact / 550.0).clamp(0.08, 0.34);
        self.squash = s;
        self.squash_vel = -s * 8.0;
    }

    pub fn is_hidden_inside_house(&self) -> bool {
        self.at_home && self.mood == Mood::Sleeping
    }

    pub fn tap_house(&mut self) {
        if self.mood == Mood::Fainted {
            return;
        }
        self.house_shake_timer = 0.35;
        if self.is_hidden_inside_house() {
            self.knock_count = self.knock_count.saturating_add(1);
            self.knock_decay_timer = 4.0;
            match self.knock_count {
                1 => {
                    self.pending_sounds.push(SoundKind::SleepYawn);
                    self.say("*grumbles* 5 more mins... (tap 2 more) 💤", 3.0);
                }
                2 => {
                    self.pending_sounds.push(SoundKind::BarkPlayful);
                    self.say("*muffled bark* stop knocking! (tap 1 more) 🏠", 3.0);
                }
                _ => {
                    self.knock_count = 0;
                    self.knock_decay_timer = 0.0;
                    self.force_night = false;
                    self.at_home = false;
                    self.awake_override_secs = 25.0;
                    self.mood = Mood::Content;
                    self.jump_vel_y = 48.0;
                    self.nudge_walk(1.0);
                    self.pending_sounds.push(SoundKind::BarkPlayful);
                    self.spawn_burst(ParticleKind::Sparkle, 4);
                    self.say("Okay okay, I'm awake!! 🐾☀️", 3.2);
                }
            }
        } else {
            self.toggle_night();
        }
    }

    pub fn toggle_night(&mut self) {
        self.force_night = !self.force_night;
        if self.force_night {
            self.awake_override_secs = 0.0;
            self.knock_count = 0;
            self.is_sitting = false;
            self.at_home = false;
            self.say("Nighttime! Heading to my doghouse 🔦🏠", 3.2);
        } else {
            self.at_home = false;
            self.awake_override_secs = 25.0;
            self.say("Good morning! Time to play! ☀️", 2.8);
        }
    }

    pub fn register_cursor_pet(&mut self, intensity: f32) {
        if self.mood == Mood::Fainted {
            return;
        }
        let was_purring = self.purr_timer > 0.2;
        self.purr_timer = 1.4;
        self.happiness = (self.happiness + 2.2 * intensity).min(100.0);
        self.dizzy_timer = (self.dizzy_timer - 0.15).max(0.0);
        if !was_purring {
            self.total_pets += 1;
            self.jump_vel_y = 26.0;
            self.pending_sounds.push(SoundKind::ChirpHappy);
            self.say(" right behind the ears!! 💖", 2.8);
            self.spawn_burst(ParticleKind::Heart, 3);
        }
    }

    pub fn update(&mut self, dt: f32, snap: &SensorSnapshot) {
        let dt = dt.clamp(0.001, 0.25);
        self.anim_time += dt;
        self.age_secs += dt;
        self.speech_timer = (self.speech_timer - dt).max(0.0);
        self.speech_cooldown = (self.speech_cooldown - dt).max(0.0);
        self.bark_timer = (self.bark_timer - dt).max(0.0);
        self.beat_cooldown = (self.beat_cooldown - dt).max(0.0);
        self.zoomies_timer = (self.zoomies_timer - dt).max(0.0);
        self.low_batt_cooldown = (self.low_batt_cooldown - dt).max(0.0);
        self.house_shake_timer = (self.house_shake_timer - dt).max(0.0);
        self.awake_override_secs = (self.awake_override_secs - dt).max(0.0);
        if self.knock_decay_timer > 0.0 {
            self.knock_decay_timer = (self.knock_decay_timer - dt).max(0.0);
            if self.knock_decay_timer <= 0.0 {
                self.knock_count = 0;
            }
        }
        self.blink_timer -= dt;
        if self.blink_timer <= -0.16 {
            self.blink_timer = 2.6 + rand::thread_rng().gen_range(0.0..2.2);
        }

        // Update spring jump physics & squash-stretch + ear/tail spring inertia
        if self.jump_offset_y > 0.0 || self.jump_vel_y != 0.0 {
            let prev_vy = self.jump_vel_y;
            self.jump_offset_y += self.jump_vel_y * dt;
            self.jump_vel_y -= 240.0 * dt;
            if self.jump_offset_y <= 0.0 {
                self.jump_offset_y = 0.0;
                self.jump_vel_y = 0.0;
                if prev_vy < -18.0 {
                    self.trigger_land_squash(-prev_vy * 2.5);
                }
            }
        }
        // Damped spring on squash-and-stretch (180 stiffness, 14 damping)
        let spring_a = -180.0 * self.squash - 14.0 * self.squash_vel;
        self.squash_vel += spring_a * dt;
        self.squash = (self.squash + self.squash_vel * dt).clamp(-0.32, 0.36);

        let target_ear_lag = (-self.move_vx() * 0.015 + self.jump_vel_y * 0.04).clamp(-6.0, 6.0);
        self.ear_lag += (target_ear_lag - self.ear_lag) * (12.0 * dt).min(1.0);
        let target_tail_lag = (-self.move_vx() * 0.02 - self.jump_vel_y * 0.03).clamp(-8.0, 8.0);
        self.tail_lag += (target_tail_lag - self.tail_lag) * (10.0 * dt).min(1.0);

        // Update particles
        self.update_particles(dt);

        if self.health <= 0.0 {
            self.health = 0.0;
            self.mood = Mood::Fainted;
            if self.last_mood != Mood::Fainted {
                self.say("Too much abuse... I am a silicon ghost now 👻", 6.0);
            }
            self.last_mood = self.mood;
            return;
        }

        // 1. Touch ID / Finger-resting petting
        if snap.touch.touch_id_pet_triggered {
            self.total_pets += 1;
            self.purr_timer = 3.2;
            self.happiness = (self.happiness + 18.0).min(100.0);
            self.health = (self.health + 4.0).min(100.0);
            self.dizzy_timer = (self.dizzy_timer - 1.5).max(0.0);
            self.jump_vel_y = 38.0;
            self.pending_sounds.push(SoundKind::ChirpHappy);
            self.spawn_burst(ParticleKind::Heart, 6);
            self.say("Touch ID headpats!! Best human ever! 💖", 3.5);
        } else if snap.touch.finger_resting {
            let was = self.purr_timer > 0.2;
            self.purr_timer = 1.2;
            self.happiness = (self.happiness + 10.0 * dt).min(100.0);
            self.health = (self.health + 2.0 * dt).min(100.0);
            if !was {
                self.total_pets += 1;
                self.pending_sounds.push(SoundKind::ChirpHappy);
                self.say("Mmmm... warm finger on Touch ID 💖", 3.0);
            }
        } else {
            self.purr_timer = (self.purr_timer - dt).max(0.0);
        }

        // 1b. Acoustic Beat / Knock-on-Mac detection -> Knock house if sleeping, else Bark!
        if let Some(strength) = snap.beat_strength {
            if self.beat_cooldown <= 0.0 {
                self.beat_cooldown = 0.45;
                if self.is_hidden_inside_house() {
                    self.tap_house();
                } else {
                    self.bark(strength > 1.2);
                }
            }
        }

        // 2. Accelerometer slam / shake reaction
        if snap.motion.slam_detected {
            self.total_slams += 1;
            self.dizzy_timer = 5.0;
            self.purr_timer = 0.0;
            self.is_sitting = false;
            self.bark_timer = 0.45;
            self.jump_vel_y = 65.0;
            self.happiness = (self.happiness - 11.0).max(0.0);
            self.health = (self.health - 4.5).max(0.0);
            self.pending_sounds.push(SoundKind::BarkAngry);
            self.pending_sounds.push(SoundKind::DizzyBoing);
            self.spawn_burst(ParticleKind::Star, 6);
            self.say(
                if self.total_slams > 2 {
                    "WOOF!! STOP SLAMMING THE MACBOOK!! 😵‍💫"
                } else {
                    "ARF!! Easy on the desk!! Everything is spinning 💫"
                },
                4.2,
            );
        } else {
            self.dizzy_timer = (self.dizzy_timer - dt).max(0.0);
        }
        if self.dizzy_timer > 0.0 {
            self.wobble_phase += dt * 14.0;
        }

        // 2b. Gyroscope & tilt horizontal sliding physics (locked when inside doghouse!)
        if self.is_hidden_inside_house() || self.at_home {
            self.slide_vx = 0.0;
            self.lean_rad = 0.0;
        } else {
            let force_x = snap.motion.slide_force_x;
            self.slide_vx += force_x * 960.0 * dt;
            let friction = (1.0 - 3.6 * dt).max(0.0);
            self.slide_vx *= friction;
            if self.slide_vx.abs() < 2.0 && force_x.abs() < 0.05 {
                self.slide_vx = 0.0;
            }
            self.slide_vx = self.slide_vx.clamp(-540.0, 540.0);
            let target_lean = (self.slide_vx / 520.0).clamp(-0.26, 0.26);
            self.lean_rad += (target_lean - self.lean_rad) * (10.0 * dt).min(1.0);

            if self.slide_vx.abs() > 160.0 && self.speech_cooldown <= 0.0 && self.dizzy_timer <= 0.0 {
                self.say("Wheee!! Tilting across the desktop! 🛹", 2.2);
                self.spawn_burst(ParticleKind::Sparkle, 1);
            } else if self.slide_vx.abs() > 95.0 && self.particle_accum > 0.15 {
                self.spawn_burst(ParticleKind::Sparkle, 1);
            }
        }

        // 2c. Autonomous, manual, night-homing, treat-chasing, cursor-following & zoomies walking physics
        self.manual_walk_timer = (self.manual_walk_timer - dt).max(0.0);
        let is_night = (snap.ambient.is_pitch_dark || self.force_night) && self.awake_override_secs <= 0.0;
        let can_walk = matches!(self.mood, Mood::Content | Mood::Flashlight | Mood::Purring);
        if !is_night {
            self.at_home = false;
        }

        if is_night && self.mood != Mood::Overheated && self.dizzy_timer <= 0.0 {
            if let Some(dx) = self.home_dx {
                if self.at_home || dx.abs() <= 12.0 {
                    self.at_home = true;
                    self.walk_vx = 0.0;
                } else {
                    self.is_sitting = false;
                    self.walk_vx = dx.signum() * 96.0;
                }
            } else if self.mood == Mood::Sleeping {
                self.walk_vx = 0.0;
            } else {
                self.walk_vx = self.wander_dir * 40.0;
            }
        } else if self.is_sitting {
            self.walk_vx = 0.0;
        } else if self.manual_walk_timer > 0.0 && can_walk {
            self.walk_vx = self.manual_walk_dir * 120.0;
        } else if self.zoomies_timer > 0.0 && can_walk {
            let dir = if (self.anim_time * 1.8).sin() >= 0.0 { 1.0 } else { -1.0 };
            self.walk_vx = dir * 185.0;
        } else if let Some(dx) = self.treat_dx {
            if dx.abs() <= 14.0 {
                // Eat the treat!
                self.treat_dx = None;
                self.walk_vx = 0.0;
                self.health = (self.health + 12.0).min(100.0);
                self.happiness = (self.happiness + 16.0).min(100.0);
                self.energy = (self.energy + 18.0).min(100.0);
                self.jump_vel_y = 32.0;
                self.pending_sounds.push(SoundKind::ChompTreat);
                self.spawn_burst(ParticleKind::Heart, 4);
                self.say("YUM!! Crunchy bone! 🦴💖", 2.8);
            } else {
                self.walk_vx = dx.signum() * 110.0;
            }
        } else if self.follow_cursor && can_walk {
            if let Some(dx) = self.cursor_target_dx {
                if dx.abs() > 20.0 {
                    self.walk_vx = dx.signum() * 115.0;
                } else {
                    self.walk_vx *= (1.0 - 10.0 * dt).max(0.0);
                    if self.walk_vx.abs() < 2.0 {
                        self.walk_vx = 0.0;
                    }
                }
            }
        } else if matches!(self.mood, Mood::Content | Mood::Flashlight) && self.slide_vx.abs() < 25.0 {
            self.wander_timer -= dt;
            if self.wander_timer <= 0.0 {
                let mut rng = rand::thread_rng();
                if self.wander_dir == 0.0 {
                    // Start a relaxed trot left or right across the desktop
                    self.wander_dir = if rng.gen_bool(0.5) { 1.0 } else { -1.0 };
                    self.wander_timer = rng.gen_range(3.5..6.5);
                } else {
                    // Brief pause
                    self.wander_dir = 0.0;
                    self.wander_timer = rng.gen_range(1.0..2.2);
                }
            }
            let target_walk = self.wander_dir * 52.0;
            self.walk_vx += (target_walk - self.walk_vx) * (6.0 * dt).min(1.0);
        } else {
            self.walk_vx *= (1.0 - 8.0 * dt).max(0.0);
            if self.walk_vx.abs() < 1.0 {
                self.walk_vx = 0.0;
            }
        }

        let move_step = self.move_vx() * dt;
        if let Some(ref mut dx) = self.treat_dx {
            *dx -= move_step;
        }

        if self.walk_vx.abs() > 6.0 {
            // 0.6 s per walk cycle (2*PI / 0.6)
            let speed_scale = (self.walk_vx.abs() / 52.0).clamp(0.85, 1.5);
            self.walk_step_phase += dt * (std::f32::consts::TAU / 0.6) * speed_scale;
        }
        let net_vx = self.move_vx();
        if net_vx.abs() > 6.0 {
            self.facing_right = net_vx > 0.0;
        }

        // Power plug-in zoomies & low battery reminder
        if let Some(was_ac) = self.prev_on_ac {
            if !was_ac && snap.thermal.on_ac_power {
                self.zoomies_timer = 3.2;
                self.is_sitting = false;
                self.energy = (self.energy + 15.0).min(100.0);
                self.pending_sounds.push(SoundKind::ChirpHappy);
                self.say("⚡ PLUGGED IN!! ZOOMIES!!", 3.0);
            }
        }
        self.prev_on_ac = Some(snap.thermal.on_ac_power);
        if !snap.thermal.on_ac_power {
            if let Some(batt) = snap.thermal.battery_pct {
                if batt < 18.0 && self.low_batt_cooldown <= 0.0 && self.speech_cooldown <= 0.0 {
                    self.low_batt_cooldown = 45.0;
                    self.say(format!("Battery at {:.0}%... hungry for MagSafe! 🪫", batt), 3.8);
                }
            }
        }

        // 3. Thermal / Power pressure evaluation
        let effective_temp = snap.thermal.soc_temp_c.unwrap_or_else(|| {
            // Estimate thermal curve from CPU + NSProcessInfo thermalState if HID temps blocked
            let base = 38.0 + snap.thermal.cpu_usage_pct * 0.42;
            match snap.thermal.thermal_pressure {
                ThermalPressure::Nominal => base,
                ThermalPressure::Fair => base.max(74.0),
                ThermalPressure::Serious => base.max(84.0),
                ThermalPressure::Critical => base.max(94.0),
            }
        });

        let is_overheated = effective_temp >= 86.0
            || matches!(snap.thermal.thermal_pressure, ThermalPressure::Critical);
        let is_sweating = !is_overheated
            && (effective_temp >= 72.0
                || matches!(
                    snap.thermal.thermal_pressure,
                    ThermalPressure::Fair | ThermalPressure::Serious
                )
                || snap.thermal.cpu_usage_pct >= 82.0);

        if is_overheated {
            self.health = (self.health - 2.4 * dt).max(0.0);
            self.happiness = (self.happiness - 2.8 * dt).max(0.0);
            self.energy = (self.energy - 1.5 * dt).max(0.0);
        } else if is_sweating {
            self.health = (self.health - 0.45 * dt).max(0.0);
            self.happiness = (self.happiness - 1.0 * dt).max(0.0);
            self.energy = (self.energy - 0.8 * dt).max(0.0);
        }

        // 4. Ambient Light / Nighttime evaluation
        if is_night {
            self.dark_duration += dt;
        } else {
            self.dark_duration = (self.dark_duration - dt * 2.0).max(0.0);
        }

        // 5. Passive survival dynamics
        if snap.thermal.on_ac_power {
            self.energy = (self.energy + 0.8 * dt).min(100.0);
        } else {
            self.energy = (self.energy - 0.22 * dt).max(0.0);
        }
        // Gentle happiness decay over time if unpetted
        if self.purr_timer <= 0.0 {
            self.happiness = (self.happiness - 0.18 * dt).max(0.0);
        }

        // Determine priority mood
        self.mood = if is_overheated {
            Mood::Overheated
        } else if self.dizzy_timer > 0.0 {
            Mood::Dizzy
        } else if is_sweating {
            Mood::Sweating
        } else if self.purr_timer > 0.0 {
            Mood::Purring
        } else if is_night {
            if self.home_dx.is_some() {
                if self.at_home {
                    Mood::Sleeping
                } else {
                    Mood::Flashlight
                }
            } else if self.dark_duration >= 12.0 || self.energy < 42.0 {
                Mood::Sleeping
            } else {
                Mood::Flashlight
            }
        } else {
            Mood::Content
        };

        // Mood side-effects & healing
        match self.mood {
            Mood::Sleeping => {
                self.energy = (self.energy + 2.6 * dt).min(100.0);
                self.health = (self.health + 0.6 * dt).min(100.0);
            }
            Mood::Content | Mood::Purring => {
                if effective_temp < 65.0 {
                    self.health = (self.health + 0.4 * dt).min(100.0);
                }
            }
            _ => {}
        }

        // Mood change quips
        if self.mood != self.last_mood && self.speech_cooldown <= 0.0 {
            match self.mood {
                Mood::Overheated => self.say(
                    format!(
                        "{:.0}°C on a fanless M4?! CLOSE SOME TABS!! 🔥",
                        effective_temp
                    ),
                    4.5,
                ),
                Mood::Sweating => self.say(
                    format!(
                        "Whew, {:.0}°C... getting toasty in here, need a break! 💦",
                        effective_temp
                    ),
                    4.0,
                ),
                Mood::Flashlight => {
                    self.say("Whoa, pitch dark! *clicks tiny flashlight* 🔦", 4.0)
                }
                Mood::Sleeping => {
                    self.pending_sounds.push(SoundKind::SleepYawn);
                    if self.at_home {
                        self.say("Tucked into my doghouse... Zzz 🏠💤", 4.0)
                    } else {
                        self.say("So dark & cozy... curling up for a nap 💤", 4.0)
                    }
                }
                Mood::Content if self.last_mood == Mood::Sweating || self.last_mood == Mood::Overheated => {
                    self.say("Ahhh... sweet cool aluminum relief ✨", 3.5);
                }
                Mood::Content if self.last_mood == Mood::Sleeping || self.last_mood == Mood::Flashlight => {
                    self.say("Good morning! Lights are back! ☀️", 3.5);
                }
                _ => {}
            }
        }
        self.last_mood = self.mood;

        // Ambient periodic particle emission
        self.particle_accum += dt;
        let emit_interval = match self.mood {
            Mood::Overheated => 0.22,
            Mood::Sweating => 0.48,
            Mood::Purring => 0.35,
            Mood::Dizzy => 0.32,
            Mood::Sleeping => 0.85,
            Mood::Content => 2.2,
            _ => 999.0,
        };
        if self.particle_accum >= emit_interval {
            self.particle_accum = 0.0;
            let kind = match self.mood {
                Mood::Overheated | Mood::Sweating => Some(ParticleKind::Sweat),
                Mood::Purring => Some(ParticleKind::Heart),
                Mood::Dizzy => Some(ParticleKind::Star),
                Mood::Sleeping => Some(ParticleKind::SleepZ),
                Mood::Content if self.happiness > 75.0 => Some(ParticleKind::Sparkle),
                _ => None,
            };
            if let Some(k) = kind {
                self.spawn_burst(k, 1);
            }
        }
    }

    pub fn current_pose(&self) -> SpritePose {
        match self.mood {
            Mood::Fainted => SpritePose::Ghost,
            Mood::Overheated => SpritePose::HotCritical,
            Mood::Sweating => SpritePose::HotSweating,
            Mood::Dizzy => SpritePose::Dizzy,
            Mood::Purring => SpritePose::HappyPurr,
            Mood::Flashlight => SpritePose::DarkFlashlight,
            Mood::Sleeping => SpritePose::Sleeping,
            Mood::Content => {
                if self.walk_vx.abs() > 10.0 && self.slide_vx.abs() < 60.0 {
                    if self.walk_step_phase.sin() >= 0.0 {
                        SpritePose::WalkStepA
                    } else {
                        SpritePose::WalkStepB
                    }
                } else if self.blink_timer < 0.0 {
                    SpritePose::IdleBlink
                } else {
                    SpritePose::IdleOpen
                }
            }
        }
    }

    pub fn say(&mut self, text: impl Into<String>, duration: f32) {
        self.speech = text.into();
        self.speech_timer = duration;
        self.speech_cooldown = 1.2;
    }

    fn spawn_burst(&mut self, kind: ParticleKind, count: usize) {
        let mut rng = rand::thread_rng();
        for _ in 0..count {
            if self.particles.len() >= 28 {
                self.particles.remove(0);
            }
            let (x, y, vx, vy, max_life) = match kind {
                ParticleKind::Sweat => (
                    rng.gen_range(-24.0..24.0),
                    rng.gen_range(8.0..24.0),
                    rng.gen_range(-10.0..10.0),
                    rng.gen_range(-28.0..-12.0),
                    0.9,
                ),
                ParticleKind::Heart => (
                    rng.gen_range(-18.0..18.0),
                    rng.gen_range(10.0..24.0),
                    rng.gen_range(-8.0..8.0),
                    rng.gen_range(16.0..30.0),
                    1.2,
                ),
                ParticleKind::Star => (
                    rng.gen_range(-22.0..22.0),
                    rng.gen_range(14.0..28.0),
                    rng.gen_range(-18.0..18.0),
                    rng.gen_range(6.0..20.0),
                    1.0,
                ),
                ParticleKind::SleepZ => (
                    rng.gen_range(8.0..18.0),
                    rng.gen_range(12.0..20.0),
                    rng.gen_range(4.0..10.0),
                    rng.gen_range(14.0..22.0),
                    1.8,
                ),
                ParticleKind::Sparkle => (
                    rng.gen_range(-24.0..24.0),
                    rng.gen_range(-8.0..26.0),
                    rng.gen_range(-4.0..4.0),
                    rng.gen_range(8.0..16.0),
                    1.0,
                ),
            };
            self.particles.push(Particle {
                kind,
                x,
                y,
                vx,
                vy,
                life: max_life,
                max_life,
            });
        }
    }

    fn update_particles(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensors::ambient::{AmbientReading, AmbientSource};
    use crate::sensors::motion::MotionReading;
    use crate::sensors::thermal::ThermalReading;
    use crate::sensors::touch::TouchReading;

    fn calm_snapshot() -> SensorSnapshot {
        SensorSnapshot {
            thermal: ThermalReading {
                soc_temp_c: Some(42.0),
                peak_temp_c: Some(44.0),
                sensor_count: 4,
                thermal_pressure: ThermalPressure::Nominal,
                cpu_usage_pct: 12.0,
                battery_pct: Some(85.0),
                on_ac_power: true,
                is_live_temp: true,
            },
            ambient: AmbientReading {
                lux: Some(250.0),
                normalized: 0.7,
                is_pitch_dark: false,
                source: AmbientSource::HardwareAls,
            },
            motion: MotionReading {
                accel_g: [0.0, 0.0, 1.0],
                gyro_dps: [0.0, 0.0, 0.0],
                magnitude_g: 1.0,
                jerk_g: 0.01,
                slide_force_x: 0.0,
                slam_detected: false,
                is_live: true,
                status_note: "test",
            },
            touch: TouchReading {
                finger_resting: false,
                touch_id_pet_triggered: false,
                touch_id_available: true,
                presence_sensor_live: false,
                status_note: "test",
            },
            beat_strength: None,
            beat_mic_live: false,
        }
    }

    #[test]
    fn thermal_spike_causes_sweating_and_overheat() {
        let mut pet = PetState::new("Mochi");
        let mut snap = calm_snapshot();
        snap.thermal.soc_temp_c = Some(76.0);
        pet.update(0.1, &snap);
        assert_eq!(pet.mood, Mood::Sweating);

        snap.thermal.soc_temp_c = Some(91.0);
        pet.update(0.1, &snap);
        assert_eq!(pet.mood, Mood::Overheated);
    }

    #[test]
    fn pitch_darkness_pulls_flashlight_then_sleeps() {
        let mut pet = PetState::new("Mochi");
        let mut snap = calm_snapshot();
        snap.ambient.is_pitch_dark = true;
        snap.ambient.lux = Some(0.2);

        pet.update(0.2, &snap);
        assert_eq!(pet.mood, Mood::Flashlight);

        for _ in 0..65 {
            pet.update(0.2, &snap);
        }
        assert_eq!(pet.mood, Mood::Sleeping);
    }

    #[test]
    fn slam_makes_pet_dizzy_and_touch_id_pets_it() {
        let mut pet = PetState::new("Mochi");
        let mut snap = calm_snapshot();
        snap.motion.slam_detected = true;
        snap.motion.jerk_g = 1.5;
        let h_before = pet.happiness;
        pet.update(0.1, &snap);
        assert_eq!(pet.mood, Mood::Dizzy);
        assert!(pet.happiness < h_before);

        snap.motion.slam_detected = false;
        pet.dizzy_timer = 0.0;
        snap.touch.touch_id_pet_triggered = true;
        pet.update(0.1, &snap);
        assert_eq!(pet.mood, Mood::Purring);
        assert_eq!(pet.total_pets, 1);
    }

    #[test]
    fn tilt_and_gyro_slides_pet_horizontally() {
        let mut pet = PetState::new("Mochi");
        let mut snap = calm_snapshot();
        snap.motion.slide_force_x = 0.8;
        for _ in 0..5 {
            pet.update(0.05, &snap);
        }
        assert!(pet.slide_vx > 50.0, "expected positive slide velocity, got {}", pet.slide_vx);
        assert!(pet.lean_rad > 0.02, "expected positive lean angle, got {}", pet.lean_rad);
    }

    #[test]
    fn walking_updates_velocity_facing_and_pose() {
        let mut pet = PetState::new("Mochi");
        let snap = calm_snapshot();
        pet.nudge_walk(-1.0);
        pet.update(0.05, &snap);
        assert!(pet.walk_vx < -50.0, "expected leftward walk velocity, got {}", pet.walk_vx);
        assert!(!pet.facing_right);
        assert!(matches!(
            pet.current_pose(),
            SpritePose::WalkStepA | SpritePose::WalkStepB
        ));
    }

    #[test]
    fn beating_on_mac_triggers_bark_and_sound() {
        let mut pet = PetState::new("Mochi");
        let mut snap = calm_snapshot();
        snap.beat_strength = Some(1.5);
        pet.update(0.05, &snap);
        assert!(pet.bark_timer > 0.2);
        let sounds = pet.take_sounds();
        assert!(sounds.contains(&SoundKind::BarkAngry));
    }

    #[test]
    fn dropping_treat_attracts_and_feeds_dog() {
        let mut pet = PetState::new("Mochi");
        let snap = calm_snapshot();
        pet.health = 80.0;
        pet.drop_treat();
        assert!(pet.treat_dx.is_some());
        for _ in 0..30 {
            pet.update(0.05, &snap);
        }
        assert!(pet.treat_dx.is_none());
        assert!(pet.health > 80.0);
        let sounds = pet.take_sounds();
        assert!(sounds.contains(&SoundKind::ChompTreat));
    }

    #[test]
    fn sit_and_plug_in_zoomies() {
        let mut pet = PetState::new("Mochi");
        let mut snap = calm_snapshot();
        snap.thermal.on_ac_power = false;
        pet.update(0.05, &snap);
        pet.toggle_sit();
        assert!(pet.is_sitting);
        pet.update(0.05, &snap);
        assert_eq!(pet.walk_vx, 0.0);

        snap.thermal.on_ac_power = true;
        pet.update(0.05, &snap);
        assert!(pet.zoomies_timer > 2.0);
        assert!(!pet.is_sitting);
    }

    #[test]
    fn night_walks_dog_home_to_sleep() {
        let mut pet = PetState::new("Mochi");
        let mut snap = calm_snapshot();
        let mut dx = 180.0_f32;
        snap.ambient.is_pitch_dark = true;
        pet.home_dx = Some(dx);
        pet.update(0.05, &snap);
        assert_eq!(pet.mood, Mood::Flashlight);
        assert!(pet.walk_vx > 50.0);

        for _ in 0..60 {
            dx -= pet.move_vx() * 0.05;
            pet.home_dx = Some(dx);
            pet.update(0.05, &snap);
        }
        assert!(pet.at_home);
        assert_eq!(pet.mood, Mood::Sleeping);
        assert!(pet.is_hidden_inside_house());
    }

    #[test]
    fn tapping_house_three_times_wakes_hidden_dog() {
        let mut pet = PetState::new("Mochi");
        let mut snap = calm_snapshot();
        snap.ambient.is_pitch_dark = true;
        pet.home_dx = Some(0.0);
        pet.update(0.05, &snap);
        assert!(pet.is_hidden_inside_house());

        pet.tap_house();
        assert_eq!(pet.knock_count, 1);
        assert!(pet.is_hidden_inside_house());

        pet.tap_house();
        assert_eq!(pet.knock_count, 2);
        assert!(pet.is_hidden_inside_house());

        pet.tap_house();
        assert_eq!(pet.knock_count, 0);
        assert!(!pet.at_home);
        assert!(!pet.is_hidden_inside_house());
        assert!(pet.awake_override_secs > 10.0);
    }

    #[test]
    fn tilting_does_not_slide_dog_when_inside_house() {
        let mut pet = PetState::new("Mochi");
        let mut snap = calm_snapshot();
        snap.ambient.is_pitch_dark = true;
        pet.home_dx = Some(0.0);
        pet.update(0.05, &snap);
        assert!(pet.is_hidden_inside_house());

        snap.motion.slide_force_x = 1.4;
        for _ in 0..10 {
            pet.update(0.05, &snap);
        }
        assert_eq!(pet.slide_vx, 0.0);
        assert_eq!(pet.move_vx(), 0.0);
    }
}
