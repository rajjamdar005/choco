use crate::ffi::*;
use std::f32::consts::TAU;
use std::os::raw::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SoundKind {
    BarkPlayful,
    BarkAngry,
    ChirpHappy,
    ChompTreat,
    DizzyBoing,
    SleepYawn,
}

fn encode_wav_i16(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&1u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // Byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // Block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

fn synth_bark_syllable(
    out: &mut Vec<f32>,
    sr: f32,
    dur: f32,
    f_start: f32,
    f_end: f32,
    grit: f32,
) {
    let n = (sr * dur) as usize;
    let mut phase = 0.0_f32;
    let mut lcg: u32 = 0x1234_5678;
    for i in 0..n {
        let u = i as f32 / n as f32;
        // Fast attack, punchy decay
        let env = if u < 0.12 {
            u / 0.12
        } else {
            (1.0 - (u - 0.12) / 0.88).powf(1.5)
        };
        // Pitch rises briefly at start of bark, then drops
        let pitch_curve = if u < 0.2 {
            f_start * (1.0 + 0.18 * (u / 0.2))
        } else {
            let k = (u - 0.2) / 0.8;
            f_start * 1.18 * (1.0 - k) + f_end * k
        };
        phase += TAU * pitch_curve / sr;

        // Formant-rich cartoon bark (fundamental + 2nd + 3rd harmonics + breathy noise)
        let tone = 0.60 * phase.sin()
            + 0.30 * (2.0 * phase).sin()
            + 0.14 * (3.0 * phase).sin();
        lcg = lcg.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((lcg >> 16) as f32 / 32768.0) - 1.0;
        let sample = (tone * (1.0 - grit) + noise * grit * (1.0 - u * 0.6)) * env * 0.78;
        out.push(sample);
    }
}

pub fn synthesize_sound_wav(kind: SoundKind) -> Vec<u8> {
    let sr = 22050.0_f32;
    let mut buf: Vec<f32> = Vec::new();

    match kind {
        SoundKind::BarkPlayful => {
            synth_bark_syllable(&mut buf, sr, 0.11, 440.0, 220.0, 0.22);
            buf.resize(buf.len() + (sr * 0.05) as usize, 0.0);
            synth_bark_syllable(&mut buf, sr, 0.13, 490.0, 230.0, 0.20);
        }
        SoundKind::BarkAngry => {
            synth_bark_syllable(&mut buf, sr, 0.15, 320.0, 130.0, 0.32);
            buf.resize(buf.len() + (sr * 0.05) as usize, 0.0);
            synth_bark_syllable(&mut buf, sr, 0.17, 350.0, 115.0, 0.35);
        }
        SoundKind::ChirpHappy => {
            let n = (sr * 0.18) as usize;
            let mut ph = 0.0_f32;
            for i in 0..n {
                let u = i as f32 / n as f32;
                let freq = 540.0 + u * 380.0;
                ph += TAU * freq / sr;
                let env = (u * std::f32::consts::PI).sin();
                buf.push(ph.sin() * env * 0.36);
            }
        }
        SoundKind::ChompTreat => {
            for k in 0..2 {
                synth_bark_syllable(
                    &mut buf,
                    sr,
                    0.06,
                    260.0 + k as f32 * 40.0,
                    140.0,
                    0.55,
                );
                buf.resize(buf.len() + (sr * 0.04) as usize, 0.0);
            }
        }
        SoundKind::DizzyBoing => {
            let n = (sr * 0.32) as usize;
            let mut ph = 0.0_f32;
            for i in 0..n {
                let u = i as f32 / n as f32;
                let freq = 260.0 + 180.0 * (1.0 - u) + (u * 35.0).sin() * 55.0;
                ph += TAU * freq / sr;
                let env = (1.0 - u).powf(0.8);
                buf.push(ph.sin() * env * 0.42);
            }
        }
        SoundKind::SleepYawn => {
            let n = (sr * 0.45) as usize;
            let mut ph = 0.0_f32;
            for i in 0..n {
                let u = i as f32 / n as f32;
                let freq = 420.0 * (1.0 - u * 0.48);
                ph += TAU * freq / sr;
                let env = (u * std::f32::consts::PI).sin() * 0.25;
                buf.push((0.7 * ph.sin() + 0.3 * (2.0 * ph).sin()) * env);
            }
        }
    }

    let pcm: Vec<i16> = buf
        .into_iter()
        .map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
        .collect();
    encode_wav_i16(sr as u32, &pcm)
}

static ECHO_BLANK_UNTIL_MS: AtomicU64 = AtomicU64::new(0);

fn now_millis() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let s = START.get_or_init(Instant::now);
    s.elapsed().as_millis() as u64
}

pub struct SoundPlayer {
    pub muted: bool,
    sounds: [(SoundKind, id); 6],
}

unsafe impl Send for SoundPlayer {}

impl SoundPlayer {
    pub fn new() -> Self {
        let kinds = [
            SoundKind::BarkPlayful,
            SoundKind::BarkAngry,
            SoundKind::ChirpHappy,
            SoundKind::ChompTreat,
            SoundKind::DizzyBoing,
            SoundKind::SleepYawn,
        ];
        let mut sounds = [
            (SoundKind::BarkPlayful, std::ptr::null_mut()),
            (SoundKind::BarkAngry, std::ptr::null_mut()),
            (SoundKind::ChirpHappy, std::ptr::null_mut()),
            (SoundKind::ChompTreat, std::ptr::null_mut()),
            (SoundKind::DizzyBoing, std::ptr::null_mut()),
            (SoundKind::SleepYawn, std::ptr::null_mut()),
        ];

        unsafe {
            let pool = msg_id(msg_id(cls("NSAutoreleasePool") as id, sel("alloc")), sel("init"));
            let data_cls = cls("NSData");
            let snd_cls = cls("NSSound");
            if !data_cls.is_null() && !snd_cls.is_null() {
                let f_data: unsafe extern "C" fn(Class, SEL, *const c_void, usize) -> id =
                    std::mem::transmute(objc_msgSend as *const c_void);
                for (idx, &k) in kinds.iter().enumerate() {
                    let wav = synthesize_sound_wav(k);
                    let ns_data = f_data(
                        data_cls,
                        sel("dataWithBytes:length:"),
                        wav.as_ptr() as *const c_void,
                        wav.len(),
                    );
                    if !ns_data.is_null() {
                        let snd = msg_id_id(
                            msg_id(snd_cls as id, sel("alloc")),
                            sel("initWithData:"),
                            ns_data,
                        );
                        if !snd.is_null() {
                            sounds[idx] = (k, snd);
                        }
                    }
                }
            }
            msg_void(pool, sel("drain"));
        }

        Self {
            muted: false,
            sounds,
        }
    }

    pub fn play(&self, kind: SoundKind) {
        if self.muted {
            return;
        }
        // Blank out mic beat detection for 750ms so MacPet doesn't bark at its own speaker
        ECHO_BLANK_UNTIL_MS.store(now_millis() + 750, Ordering::SeqCst);

        for (k, snd) in &self.sounds {
            if *k == kind && !snd.is_null() {
                unsafe {
                    msg_void(*snd, sel("stop"));
                    msg_void_f64(*snd, sel("setCurrentTime:"), 0.0);
                    msg_bool(*snd, sel("play"));
                }
                break;
            }
        }
    }
}

impl Drop for SoundPlayer {
    fn drop(&mut self) {
        unsafe {
            for (_, snd) in &self.sounds {
                if !snd.is_null() {
                    msg_void(*snd, sel("stop"));
                    msg_void(*snd, sel("release"));
                }
            }
        }
    }
}

/// Acoustic knock/beat detector using macOS AudioQueue mic input.
/// Detects sharp chassis taps / desk beats while ignoring steady background speech/music.
struct BeatShared {
    avg_rms: f32,
    pending_beat: f32, // 0.0 if none, >0.0 for beat strength
    last_beat_ms: u64,
    buffer_count: u64,
}

pub struct BeatDetector {
    shared: Arc<Mutex<BeatShared>>,
    is_live: Arc<AtomicBool>,
}

unsafe impl Send for BeatDetector {}

extern "C" fn aq_input_cb(
    in_user_data: *mut c_void,
    in_aq: *mut c_void,
    in_buffer: *mut AudioQueueBuffer,
    _in_start_time: *const c_void,
    _in_num_packets: u32,
    _in_packet_desc: *const c_void,
) {
    if in_user_data.is_null() || in_buffer.is_null() {
        return;
    }
    unsafe {
        let shared = &*(in_user_data as *const Mutex<BeatShared>);
        let byte_size = (*in_buffer).m_audio_data_byte_size as usize;
        let data_ptr = (*in_buffer).m_audio_data as *const i16;

        if !data_ptr.is_null() && byte_size >= 2 {
            let count = byte_size / 2;
            let samples = std::slice::from_raw_parts(data_ptr, count);
            let mut sum_sq = 0.0_f32;
            let mut peak = 0.0_f32;
            for &s in samples {
                let v = (s as f32 / 32768.0).abs();
                if v > peak {
                    peak = v;
                }
                sum_sq += v * v;
            }
            let rms = (sum_sq / count.max(1) as f32).sqrt();

            let now_ms = now_millis();
            let echo_muted = now_ms < ECHO_BLANK_UNTIL_MS.load(Ordering::SeqCst);

            if let Ok(mut g) = shared.lock() {
                g.buffer_count += 1;
                if g.buffer_count == 1 {
                    g.avg_rms = rms;
                } else {
                    g.avg_rms = g.avg_rms * 0.90 + rms * 0.10;
                }

                // Sharp percussive tap/knock on MacBook chassis or desk
                let threshold = (g.avg_rms * 4.5 + 0.07).max(0.14);
                if !echo_muted
                    && peak > threshold
                    && now_ms.saturating_sub(g.last_beat_ms) > 340
                {
                    g.last_beat_ms = now_ms;
                    let strength = ((peak - threshold) * 4.0 + 0.5).clamp(0.4, 2.0);
                    if strength > g.pending_beat {
                        g.pending_beat = strength;
                    }
                }
            }
        }

        AudioQueueEnqueueBuffer(in_aq, in_buffer, 0, std::ptr::null());
    }
}

impl BeatDetector {
    pub fn new() -> Self {
        let shared = Arc::new(Mutex::new(BeatShared {
            avg_rms: 0.01,
            pending_beat: 0.0,
            last_beat_ms: 0,
            buffer_count: 0,
        }));
        let is_live = Arc::new(AtomicBool::new(false));

        let shared_c = Arc::clone(&shared);
        let live_c = Arc::clone(&is_live);

        std::thread::Builder::new()
            .name("macpet-mic-beat".into())
            .spawn(move || unsafe {
                let asbd = AudioStreamBasicDescription {
                    m_sample_rate: 16000.0,
                    m_format_id: 0x6C70636D, // 'lpcm'
                    m_format_flags: 12,      // signed integer | packed
                    m_bytes_per_packet: 2,
                    m_frames_per_packet: 1,
                    m_bytes_per_frame: 2,
                    m_channels_per_frame: 1,
                    m_bits_per_channel: 16,
                    m_reserved: 0,
                };
                let mut aq: *mut c_void = std::ptr::null_mut();
                let ctx_ptr = Arc::as_ptr(&shared_c) as *const Mutex<BeatShared> as *mut c_void;
                let rl = CFRunLoopGetCurrent();

                let rc = AudioQueueNewInput(
                    &asbd,
                    aq_input_cb,
                    ctx_ptr,
                    rl,
                    kCFRunLoopDefaultMode,
                    0,
                    &mut aq,
                );
                if rc != 0 || aq.is_null() {
                    return;
                }

                for _ in 0..3 {
                    let mut buf: *mut AudioQueueBuffer = std::ptr::null_mut();
                    if AudioQueueAllocateBuffer(aq, 1024, &mut buf) == 0 && !buf.is_null() {
                        AudioQueueEnqueueBuffer(aq, buf, 0, std::ptr::null());
                    }
                }

                if AudioQueueStart(aq, std::ptr::null()) != 0 {
                    AudioQueueDispose(aq, 1);
                    return;
                }

                live_c.store(true, Ordering::SeqCst);
                loop {
                    CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.25, 0);
                }
            })
            .ok();

        Self { shared, is_live }
    }

    pub fn take_beat(&self) -> Option<f32> {
        if let Ok(mut g) = self.shared.lock() {
            if g.pending_beat > 0.0 {
                let v = g.pending_beat;
                g.pending_beat = 0.0;
                return Some(v);
            }
        }
        None
    }

    pub fn is_live(&self) -> bool {
        // Live once AudioQueue started and delivered non-zero or active callbacks
        self.is_live.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_bark_wav_has_valid_header_and_samples() {
        let wav = synthesize_sound_wav(SoundKind::BarkAngry);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
        assert!(wav.len() > 4000);
        // Verify non-silent audio
        let non_zero = wav[44..].iter().any(|&b| b != 0);
        assert!(non_zero);
    }

    #[test]
    fn sound_kind_duration_sanity() {
        for k in [
            SoundKind::BarkPlayful,
            SoundKind::BarkAngry,
            SoundKind::ChirpHappy,
            SoundKind::ChompTreat,
            SoundKind::DizzyBoing,
            SoundKind::SleepYawn,
        ] {
            let w = synthesize_sound_wav(k);
            assert!(w.len() > 1000);
        }
    }
}
