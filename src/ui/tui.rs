use crate::audio::SoundPlayer;
use crate::pet::sprites::{char_to_pixel, pixel_color, sprite_grid};
use crate::pet::{Mood, ParticleKind, PetState};
use crate::sensors::ambient::AmbientSource;
use crate::sensors::{SensorHub, SensorSnapshot};
use std::io::{self, Write};
use std::time::{Duration, Instant};

struct RawTerminal {
    orig: libc::termios,
}

impl RawTerminal {
    fn enter() -> io::Result<Self> {
        unsafe {
            let mut orig: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(libc::STDIN_FILENO, &mut orig) != 0 {
                return Err(io::Error::last_os_error());
            }
            let mut raw = orig;
            raw.c_lflag &= !(libc::ECHO | libc::ICANON);
            raw.c_cc[libc::VMIN] = 0;
            raw.c_cc[libc::VTIME] = 0;
            if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &raw) != 0 {
                return Err(io::Error::last_os_error());
            }
            print!("\x1b[?1049h\x1b[?25l\x1b[2J");
            let _ = io::stdout().flush();
            Ok(Self { orig })
        }
    }
}

impl Drop for RawTerminal {
    fn drop(&mut self) {
        unsafe {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &self.orig);
        }
        print!("\x1b[?25h\x1b[?1049l");
        let _ = io::stdout().flush();
    }
}

fn bar(val: f32, width: usize, r: u8, g: u8, b: u8) -> String {
    let filled = ((val / 100.0).clamp(0.0, 1.0) * width as f32).round() as usize;
    let empty = width.saturating_sub(filled);
    format!(
        "\x1b[38;2;{};{};{}m{}\x1b[38;2;70;76;92m{}\x1b[0m",
        r,
        g,
        b,
        "█".repeat(filled),
        "░".repeat(empty)
    )
}

fn render_frame(pet: &PetState, snap: &SensorSnapshot, hub: &SensorHub, stage_x: f32) -> String {
    let mut out = String::with_capacity(4096);
    out.push_str("\x1b[H");
    out.push_str("\x1b[1;36m  MacPet — Sentient M4 Tamagotchi (Terminal Mode)\x1b[0m\r\n");
    out.push_str("  ─────────────────────────────────────────────────────────────\r\n");

    // Speech bubble
    if pet.speech_timer > 0.0 {
        out.push_str(&format!(
            "  \x1b[38;2;255;240;180m💬 \"{}\"\x1b[0m\x1b[K\r\n",
            pet.speech
        ));
    } else {
        out.push_str("  \x1b[2m💬 ...\x1b[0m\x1b[K\r\n");
    }
    out.push_str("\x1b[K\r\n");

    // Render 16x16 sprite using 2 rows per terminal line with Unicode half-blocks '▀'
    let pose = pet.current_pose();
    let grid = sprite_grid(pose);
    let rows: Vec<Vec<char>> = grid.iter().map(|r| r.chars().collect()).collect();

    let wobble = if pet.mood == Mood::Dizzy {
        if pet.wobble_phase.sin() > 0.0 { 1 } else { -1 }
    } else {
        0
    };
    let spaces = (stage_x.round() as isize + wobble).clamp(2, 34) as usize;
    let pad = " ".repeat(spaces);

    // Ambient particle strip above/beside sprite
    let particle_str: String = pet
        .particles
        .iter()
        .take(5)
        .map(|p| match p.kind {
            ParticleKind::Sweat => "💧",
            ParticleKind::Heart => "💖",
            ParticleKind::Star => "💫",
            ParticleKind::SleepZ => "💤",
            ParticleKind::Sparkle => "✨",
        })
        .collect();
    out.push_str(&format!("  {}   {}\x1b[K\r\n", pad, particle_str));

    for pair in 0..8 {
        out.push_str(&pad);
        let y_top = pair * 2;
        let y_bot = pair * 2 + 1;
        for x in 0..16 {
            let sx = if pet.facing_right { x } else { 15 - x };
            let ct = pixel_color(char_to_pixel(rows[y_top][sx]), pose);
            let cb = pixel_color(char_to_pixel(rows[y_bot][sx]), pose);
            match (ct, cb) {
                (Some(t), Some(b)) => out.push_str(&format!(
                    "\x1b[38;2;{};{};{}m\x1b[48;2;{};{};{}m▀\x1b[0m",
                    t.r, t.g, t.b, b.r, b.g, b.b
                )),
                (Some(t), None) => {
                    out.push_str(&format!("\x1b[38;2;{};{};{}m▀\x1b[0m", t.r, t.g, t.b))
                }
                (None, Some(b)) => {
                    out.push_str(&format!("\x1b[38;2;{};{};{}m▄\x1b[0m", b.r, b.g, b.b))
                }
                (None, None) => out.push(' '),
            }
        }
        if pet.mood == Mood::Flashlight && (4..=6).contains(&pair) {
            out.push_str("\x1b[38;2;255;235;120m  ░░▒▒▓▓▶\x1b[0m");
        }
        out.push_str("\x1b[K\r\n");
    }

    out.push_str("\x1b[K\r\n");
    out.push_str(&format!(
        "  Mood: \x1b[1m{}\x1b[0m   Pets: {}   Slams: {}\x1b[K\r\n",
        pet.mood.label(),
        pet.total_pets,
        pet.total_slams
    ));
    out.push_str(&format!(
        "  Health    {} {:5.1}%\x1b[K\r\n",
        bar(pet.health, 20, 96, 224, 138),
        pet.health
    ));
    out.push_str(&format!(
        "  Happiness {} {:5.1}%\x1b[K\r\n",
        bar(pet.happiness, 20, 255, 132, 178),
        pet.happiness
    ));
    out.push_str(&format!(
        "  Energy    {} {:5.1}%\x1b[K\r\n",
        bar(pet.energy, 20, 110, 198, 255),
        pet.energy
    ));

    out.push_str("  ─────────────────────────────────────────────────────────────\r\n");
    let temp_str = match snap.thermal.soc_temp_c {
        Some(t) => format!("{:.1}°C ({} sensors)", t, snap.thermal.sensor_count),
        None => format!("~est (CPU {:.0}%)", snap.thermal.cpu_usage_pct),
    };
    let lux_str = match (snap.ambient.lux, snap.ambient.source) {
        (Some(l), AmbientSource::HardwareAls) => format!("{:.1} lux (Hardware ALS)", l),
        (_, AmbientSource::DisplayBrightnessProxy) => {
            format!("{:.0}% (Display Brightness)", snap.ambient.normalized * 100.0)
        }
        _ => "Unavailable".to_string(),
    };
    let batt_str = snap
        .thermal
        .battery_pct
        .map(|b| {
            format!(
                "{:.0}% {}",
                b,
                if snap.thermal.on_ac_power { "⚡AC" } else { "🔋Bat" }
            )
        })
        .unwrap_or_else(|| "AC".to_string());

    out.push_str(&format!(
        "  🌡  Thermal : {} | Pressure: {} | CPU: {:.0}% | {}\x1b[K\r\n",
        temp_str,
        snap.thermal.thermal_pressure.as_str(),
        snap.thermal.cpu_usage_pct,
        batt_str
    ));
    out.push_str(&format!("  💡 Light   : {}\x1b[K\r\n", lux_str));
    out.push_str(&format!(
        "  🧭 Motion  : |a|={:.2}G jerk={:.2}G ({})\x1b[K\r\n",
        snap.motion.magnitude_g, snap.motion.jerk_g, snap.motion.status_note
    ));
    out.push_str(&format!(
        "  👆 TouchID : {}\x1b[K\r\n",
        snap.touch.status_note
    ));
    out.push_str(&format!(
        "  🔊 BeatMic : {}\x1b[K\r\n",
        if snap.beat_mic_live { "Listening for Mac knocks/beats" } else { "Gated (press B to bark / S to beat)" }
    ));
    out.push_str("  ─────────────────────────────────────────────────────────────\r\n");
    out.push_str(&format!(
        "  [←/→] Walk  [B] Bark  [G] Treat  [Space] Sit  [T/P] Pet  [H] Heat({})  [D] Dark({})  [S] Slam  [M] Mute  [Q] Quit\x1b[K\r\n",
        if hub.overrides.force_hot { "ON" } else { "off" },
        if hub.overrides.force_dark { "ON" } else { "off" },
    ));
    out
}

pub fn run_tui(mut hub: SensorHub) -> io::Result<()> {
    let _raw = RawTerminal::enter()?;
    let mut pet = PetState::new("Mochi");
    let mut sound = SoundPlayer::new();
    let mut last = Instant::now();
    let mut last_snap = hub.sample();
    let mut sensor_accum = 0.0_f32;
    let mut stage_x = 14.0_f32;

    loop {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32();
        last = now;

        // Non-blocking key read
        let mut buf = [0u8; 8];
        let n = unsafe {
            libc::read(
                libc::STDIN_FILENO,
                buf.as_mut_ptr() as *mut libc::c_void,
                buf.len(),
            )
        };
        if n > 0 {
            let bytes = &buf[..n as usize];
            if bytes.windows(3).any(|w| w == [0x1b, b'[', b'D']) {
                pet.nudge_walk(-1.0);
            }
            if bytes.windows(3).any(|w| w == [0x1b, b'[', b'C']) {
                pet.nudge_walk(1.0);
            }
            for &ch in bytes {
                match ch {
                    b'q' | b'Q' | 3 => return Ok(()),
                    b'a' | b'A' | b'j' | b'J' => pet.nudge_walk(-1.0),
                    b'l' | b'L' => pet.nudge_walk(1.0),
                    b' ' => pet.toggle_sit(),
                    b'b' | b'B' => pet.bark(false),
                    b'g' | b'G' => pet.drop_treat(),
                    b'm' | b'M' => sound.muted = !sound.muted,
                    b't' | b'T' => {
                        if !hub.trigger_touch_id_pet() {
                            hub.overrides.pet_pulse = true;
                        }
                    }
                    b'p' | b'P' => hub.overrides.pet_pulse = true,
                    b'h' | b'H' => hub.overrides.force_hot = !hub.overrides.force_hot,
                    b'd' | b'D' => hub.overrides.force_dark = !hub.overrides.force_dark,
                    b's' | b'S' => hub.overrides.slam_pulse = true,
                    b'r' | b'R' => pet.revive(),
                    _ => {}
                }
            }
        }

        sensor_accum += dt;
        if sensor_accum >= 0.2 || hub.overrides.slam_pulse || hub.overrides.pet_pulse {
            sensor_accum = 0.0;
            last_snap = hub.sample();
        }
        pet.update(dt, &last_snap);
        for snd in pet.take_sounds() {
            sound.play(snd);
        }
        stage_x += pet.move_vx() * dt * 0.12;
        if stage_x <= 2.0 {
            stage_x = 2.0;
            pet.bounce_x();
        } else if stage_x >= 34.0 {
            stage_x = 34.0;
            pet.bounce_x();
        }

        let frame = render_frame(&pet, &last_snap, &hub, stage_x);
        print!("{}", frame);
        let _ = io::stdout().flush();

        std::thread::sleep(Duration::from_millis(66));
    }
}
