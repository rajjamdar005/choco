# MacPet — The Sentient Apple Silicon Tamagotchi Dog

A pure, living flat 2D vector dog written in Rust—walking cleanly across your desktop with zero stats clutter, reacting in real time to your MacBook's sensors, knocks, and care.

## Features

- **Beat / Knock Barking & Synthesized Audio** (`AudioQueueNewInput` + in-memory `NSSound` WAV synth):
  - Beat or tap sharply on your MacBook (or slam it) and MacPet opens its snout, emits cartoon sound waves, and **barks** (`"ARF!"` / `"WOOF!"`) with echo-blanking so it never barks at its own speaker.
  - Synthesizes playful barks, angry double-barks, happy chirps, bone-chomp crunches, dizzy boings, and sleepy yawns in pure Rust.
- **Flat 2D Vector Trot & Desktop Walking**:
  - Struts autonomously across your desktop (0.6 s trot cycle with diagonal leg pairs, curled paws, body bounce, head dip, collar tilt, tail swing, and dynamic ground shadow) or walks manually with `←`/`→`.
- **Interactive Tricks & Care**:
  - **Give Bone Treat (`G`)**: Drops a vector bone on the ground—MacPet trots over and chomps it for Health, Happiness & Energy.
  - **Follow Cursor / Fetch (`F`)**: Toggle cursor-chasing mode so the dog follows your pointer across the screen.
  - **Sit / Roam (`Space`)**: Ask MacPet to sit politely or resume patrolling.
  - **Charger Zoomies & Low Battery**: Plugging in MagSafe/USB-C triggers happy zoomies; low battery prompts a snack reminder.
- **Thermal, Ambient Light, Gyroscope/Accelerometer & Touch ID**:
  - **Thermal**: Sweats & pants when your M4 heats up (`>= 72°C`).
  - **Ambient Light & Left-Corner Doghouse**: A flat-vector red-roofed doghouse lives in the bottom-left corner of your desktop. When darkness falls (`< 4 lux`, `D` Dark Sim, `N` Nighttime, or clicking the doghouse), the dog pulls out its tiny flashlight, trots home, locks in place (won't slide while sleeping), and **disappears inside to sleep** (`Zzz`). **Tap the doghouse 3 times** (or knock 3 times on your MacBook) to shake him awake and send him back outside!
  - **Live Desktop Physics**: Dragging and tossing MacPet in mid-air applies gravity, landing bounce, squash-and-stretch, springy ear/tail inertia, and glide momentum.
  - **Gyroscope & Accelerometer**: Run with `sudo ./target/release/macpet` to tilt/turn your MacBook left & right to slide the dog across the screen, or slam for dizzy reaction.
  - **Touch ID & Cursor Petting**: Probes `BiometricKit` capacitive presence, supports `T` Touch ID petting, and responds to stroking your cursor over the dog.

## Running

```bash
# Floating desktop dog (recommended: allow Microphone permission when prompted for beat/knock barking)
cargo run --release

# With live Gyroscope + Accelerometer sliding & slam detection:
sudo ./target/release/macpet

# Terminal 24-bit pixel-art mode
cargo run --release -- --tui

# Check live hardware sensor status
cargo run --release -- --probe
```

## Controls

- **Beat / knock on MacBook**: Triggers bark!
- **Drag dog**: Move MacPet anywhere on your desktop
- **Rub cursor / click dog**: Pet & boost happiness
- **`←` / `→`** (or `A` / `L`): Walk left / right
- **`B`**: Bark!
- **`G`**: Drop a bone treat 🦴
- **`Space`**: Sit / Roam
- **`F`**: Toggle Follow Cursor (Fetch)
- **`M`**: Mute / Unmute sounds
- **`T`** / **`P`**: Touch ID pet / Quick pet
- **`H` / `D` / `S`**: Simulate heat spike / pitch darkness / desk slam
- **`R` / `Q` / `Esc`**: Revive / Quit
