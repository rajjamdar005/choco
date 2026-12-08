mod audio;
mod ffi;
mod pet;
mod sensors;
mod ui;

use sensors::ambient::AmbientSource;
use sensors::SensorHub;
use std::env;

fn print_help() {
    println!(
        "MacPet — The Sentient Apple Silicon Tamagotchi

USAGE:
  cargo run                 Launch floating desktop creature + menu bar companion
  cargo run -- --tui        Run in 24-bit pixel-art terminal mode
  cargo run -- --probe      Inspect live hardware sensor access & exit
  cargo run -- --help       Show this help

CONTROLS (Desktop & TUI):
  Beat / knock on MacBook   Triggers angry/playful bark + sound wave!
  Rub cursor / click pet    Stroke & purr (Desktop mode)
  Tilt / turn MacBook       MacPet slides across your desktop
  ← / → (or A / L)          Walk MacPet left / right
  B / G / Space / F         Bark / Give Bone Treat / Sit / Follow Cursor
  N                         Toggle Nighttime / Send dog to doghouse 🏠
  M                         Mute / Unmute synthesized dog sounds
  T / P                     Touch ID biometric pet / Quick pet
  H / D / S                 Toggle heat sim / dark sim / slam sim
  R / Q / Esc               Revive / Quit"
    );
}

fn run_probe() {
    let mut hub = SensorHub::new();
    // Give IMU callback thread a short moment if available
    std::thread::sleep(std::time::Duration::from_millis(200));
    let snap = hub.sample();

    println!("=== MacPet Hardware Sensor Probe ===");
    match snap.thermal.soc_temp_c {
        Some(t) if snap.thermal.is_live_temp => println!(
            "Thermal  : LIVE  avg={:.1}°C  peak={:.1}°C  ({} HID sensors)  pressure={}  CPU={:.1}%",
            t,
            snap.thermal.peak_temp_c.unwrap_or(t),
            snap.thermal.sensor_count,
            snap.thermal.thermal_pressure.as_str(),
            snap.thermal.cpu_usage_pct
        ),
        _ => println!(
            "Thermal  : FALLBACK  HID temps restricted in current context; pressure={}  CPU={:.1}%",
            snap.thermal.thermal_pressure.as_str(),
            snap.thermal.cpu_usage_pct
        ),
    }
    if let Some(batt) = snap.thermal.battery_pct {
        println!(
            "Power    : {:.0}%  ({})",
            batt,
            if snap.thermal.on_ac_power { "AC Power" } else { "Battery" }
        );
    }
    match (snap.ambient.lux, snap.ambient.source) {
        (Some(l), AmbientSource::HardwareAls) => {
            println!("Ambient  : LIVE  {:.1} lux (dark={})", l, snap.ambient.is_pitch_dark);
        }
        (_, AmbientSource::DisplayBrightnessProxy) => {
            println!(
                "Ambient  : PROXY  display brightness {:.0}% (dark={})",
                snap.ambient.normalized * 100.0,
                snap.ambient.is_pitch_dark
            );
        }
        _ => println!("Ambient  : UNAVAILABLE"),
    }
    println!(
        "Motion   : {}  accel=({:.2},{:.2},{:.2})G  gyro=({:.1},{:.1},{:.1})dps  slide={:.2}  jerk={:.3}G  ({})",
        if snap.motion.is_live { "LIVE" } else { "GATED" },
        snap.motion.accel_g[0],
        snap.motion.accel_g[1],
        snap.motion.accel_g[2],
        snap.motion.gyro_dps[0],
        snap.motion.gyro_dps[1],
        snap.motion.gyro_dps[2],
        snap.motion.slide_force_x,
        snap.motion.jerk_g,
        snap.motion.status_note
    );
    println!(
        "Touch ID : available={}  capacitive_presence={}  ({})",
        snap.touch.touch_id_available,
        snap.touch.presence_sensor_live,
        snap.touch.status_note
    );
    println!(
        "Beat/Mic : {}",
        if snap.beat_mic_live {
            "LIVE (listening for knocks/beats on Mac)"
        } else {
            "GATED/UNAVAILABLE (grant Mic permission or press B/S)"
        }
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }
    if args.iter().any(|a| a == "--probe") {
        run_probe();
        return;
    }

    let hub = SensorHub::new();
    if args.iter().any(|a| a == "--tui") {
        if let Err(e) = ui::tui::run_tui(hub) {
            eprintln!("TUI error: {}", e);
        }
    } else {
        ui::desktop::run_desktop(hub);
    }
}
