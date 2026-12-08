use crate::audio::SoundPlayer;
use crate::ffi::*;
use crate::pet::{Mood, ParticleKind, PetState};
use crate::sensors::{SensorHub, SensorSnapshot};
use std::ffi::CString;
use std::os::raw::c_void;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

const WIN_W: f64 = 260.0;
const WIN_H: f64 = 186.0;
const HOUSE_W: f64 = 148.0;
const HOUSE_H: f64 = 142.0;

struct AppState {
    hub: SensorHub,
    pet: PetState,
    snap: SensorSnapshot,
    sound: SoundPlayer,
    last_tick: Instant,
    sensor_accum: f32,
    menu_accum: f32,
    imu_hint_shown: bool,
    window: id,
    view: id,
    #[allow(dead_code)]
    house_window: id,
    house_view: id,
    house_center_x: f64,
    status_item: id,
    screen_min_x: f64,
    screen_max_x: f64,
    win_x: f64,
    win_y: f64,
    ground_y: f64,
    win_vy: f64,
    // Drag & cursor-petting tracking
    dragging: bool,
    drag_moved: bool,
    drag_start_screen: CGPoint,
    win_start_origin: CGPoint,
    last_drag_x: f64,
    drag_vx: f64,
    last_pet_cursor: Option<CGPoint>,
    pet_rub_accum: f64,
}

unsafe impl Send for AppState {}

static APP_STATE: OnceLock<Mutex<AppState>> = OnceLock::new();

unsafe fn draw_rounded_rect(ctx: *mut c_void, rect: CGRect, radius: f64) {
    let x0 = rect.origin.x;
    let y0 = rect.origin.y;
    let x1 = x0 + rect.size.width;
    let y1 = y0 + rect.size.height;
    let r = radius.min(rect.size.width * 0.5).min(rect.size.height * 0.5);

    CGContextBeginPath(ctx);
    CGContextMoveToPoint(ctx, x0 + r, y0);
    CGContextAddLineToPoint(ctx, x1 - r, y0);
    CGContextAddArc(ctx, x1 - r, y0 + r, r, -std::f64::consts::FRAC_PI_2, 0.0, 0);
    CGContextAddLineToPoint(ctx, x1, y1 - r);
    CGContextAddArc(ctx, x1 - r, y1 - r, r, 0.0, std::f64::consts::FRAC_PI_2, 0);
    CGContextAddLineToPoint(ctx, x0 + r, y1);
    CGContextAddArc(ctx, x0 + r, y1 - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI, 0);
    CGContextAddLineToPoint(ctx, x0, y0 + r);
    CGContextAddArc(
        ctx,
        x0 + r,
        y0 + r,
        r,
        std::f64::consts::PI,
        3.0 * std::f64::consts::FRAC_PI_2,
        0,
    );
    CGContextClosePath(ctx);
}

unsafe fn ns_color(r: f64, g: f64, b: f64, a: f64) -> id {
    let f: unsafe extern "C" fn(Class, SEL, f64, f64, f64, f64) -> id =
        std::mem::transmute(objc_msgSend as *const c_void);
    f(
        cls("NSColor"),
        sel("colorWithCalibratedRed:green:blue:alpha:"),
        r,
        g,
        b,
        a,
    )
}

unsafe fn ns_font(size: f64, bold: bool) -> id {
    let s = if bold {
        sel("boldSystemFontOfSize:")
    } else {
        sel("systemFontOfSize:")
    };
    let f: unsafe extern "C" fn(Class, SEL, f64) -> id =
        std::mem::transmute(objc_msgSend as *const c_void);
    f(cls("NSFont"), s, size)
}

unsafe fn draw_text(
    text: &str,
    rect: CGRect,
    size: f64,
    bold: bool,
    r: f64,
    g: f64,
    b: f64,
    a: f64,
    center: bool,
) {
    let ns_s = nsstring(text);
    let dict = msg_id(cls("NSMutableDictionary") as id, sel("dictionary"));
    let font = ns_font(size, bold);
    let color = ns_color(r, g, b, a);

    let k_font = nsstring("NSFont");
    let k_color = nsstring("NSColor");
    let f_set: unsafe extern "C" fn(id, SEL, id, id) =
        std::mem::transmute(objc_msgSend as *const c_void);
    f_set(dict, sel("setObject:forKey:"), font, k_font);
    f_set(dict, sel("setObject:forKey:"), color, k_color);

    if center {
        let pstyle = msg_id(msg_id(cls("NSMutableParagraphStyle") as id, sel("alloc")), sel("init"));
        msg_void_isize(pstyle, sel("setAlignment:"), 1);
        let k_para = nsstring("NSParagraphStyle");
        f_set(dict, sel("setObject:forKey:"), pstyle, k_para);
        msg_void(pstyle, sel("release"));
    }

    let f_draw: unsafe extern "C" fn(id, SEL, CGRect, id) =
        std::mem::transmute(objc_msgSend as *const c_void);
    f_draw(ns_s, sel("drawInRect:withAttributes:"), rect, dict);
}

extern "C" fn view_is_flipped(_self: id, _cmd: SEL) -> ObjCBool {
    YES
}

extern "C" fn view_accepts_first_responder(_self: id, _cmd: SEL) -> ObjCBool {
    YES
}

unsafe fn draw_dog_leg(
    ctx: *mut c_void,
    hip_x: f64,
    hip_y: f64,
    swing_x: f64,
    lift_y: f64,
    r: f64,
    g: f64,
    b: f64,
    a: f64,
) {
    let foot_x = hip_x + swing_x;
    let foot_y = -2.5 - lift_y;
    // Bend knee & curl paw backward when lifted
    let cpx = hip_x + swing_x * 0.35 - lift_y * 0.45;
    let cpy = hip_y * 0.48 - lift_y * 0.35;

    CGContextSetRGBStrokeColor(ctx, r, g, b, a);
    CGContextSetLineWidth(ctx, 8.2);
    CGContextSetLineCap(ctx, 1); // kCGLineCapRound
    CGContextSetLineJoin(ctx, 1);
    CGContextBeginPath(ctx);
    CGContextMoveToPoint(ctx, hip_x, hip_y);
    CGContextAddQuadCurveToPoint(ctx, cpx, cpy, foot_x, foot_y);
    CGContextStrokePath(ctx);

    // Subtle curled paw tip when lifted
    if lift_y > 1.5 {
        let paw_x = foot_x - lift_y * 0.45;
        let paw_y = foot_y + 1.5;
        CGContextBeginPath(ctx);
        CGContextMoveToPoint(ctx, foot_x, foot_y);
        CGContextAddLineToPoint(ctx, paw_x, paw_y);
        CGContextStrokePath(ctx);
    }
}

unsafe fn draw_vector_dog(ctx: *mut c_void, pet: &PetState) {
    let is_walking = pet.walk_vx.abs() > 6.0;
    let is_sleeping = pet.mood == Mood::Sleeping;
    let is_ghost = pet.mood == Mood::Fainted;
    let is_hot = matches!(pet.mood, Mood::Sweating | Mood::Overheated);

    // 0.6s walk cycle phase: bounce twice per cycle
    let t = if is_walking {
        pet.walk_step_phase as f64
    } else if !is_sleeping && !is_ghost {
        // Gentle idle breathing rhythm
        (pet.anim_time as f64) * 3.0
    } else {
        0.0
    };

    let bounce_01 = if is_walking {
        0.5 - 0.5 * (2.0 * t).cos()
    } else if !is_sleeping && !is_ghost {
        0.5 + 0.2 * t.sin()
    } else {
        0.0
    };
    let lowness = (1.0 - bounce_01).clamp(0.0, 1.0);

    let wobble_x = if pet.dizzy_timer > 0.0 {
        pet.wobble_phase.sin() as f64 * 6.5
    } else {
        0.0
    };
    let jump_y = pet.jump_offset_y as f64 * 0.65;
    let sleep_sink = if is_sleeping { 6.5 } else { 0.0 };
    let ghost_hover = if is_ghost {
        8.0 + (pet.anim_time as f64 * 2.5).sin() * 4.0
    } else {
        0.0
    };

    // Palette matching #F7A440 flat 2D vector dog
    let (near_r, near_g, near_b, far_r, far_g, far_b, alpha) = match pet.mood {
        Mood::Overheated => (0.98, 0.44, 0.34, 0.84, 0.32, 0.24, 1.0),
        Mood::Sweating => (0.98, 0.56, 0.29, 0.85, 0.43, 0.19, 1.0),
        Mood::Fainted => (0.78, 0.88, 0.98, 0.62, 0.74, 0.88, 0.78),
        _ => (0.969, 0.643, 0.251, 0.851, 0.510, 0.169, 1.0),
    };

    let ground_x = WIN_W * 0.5 + wobble_x;
    let tucked_in_house = pet.mood == Mood::Sleeping && pet.at_home;
    let ground_y = if tucked_in_house { 164.0 } else { 158.0 };

    // 1. Thin rounded grey-brown ground shadow (wider when body is low, shorter when high)
    if !tucked_in_house {
        let shadow_w = (60.0 * (1.0 + lowness * 0.16 - bounce_01 * 0.12) - jump_y * 0.25).max(30.0);
        let shadow_alpha = (0.44 * (1.0 - jump_y / 140.0)).clamp(0.16, 0.48);
        CGContextSetRGBFillColor(ctx, 0.58, 0.50, 0.46, shadow_alpha);
        draw_rounded_rect(
            ctx,
            CGRect::new(ground_x - shadow_w * 0.5, ground_y - 1.5, shadow_w, 5.0),
            2.5,
        );
        CGContextFillPath(ctx);
    }

    // Local dog transform: centered at ground line, flipped horizontally if facing left, leaned on tilt slides
    CGContextSaveGState(ctx);
    CGContextTranslateCTM(ctx, ground_x, ground_y - jump_y - ghost_hover);
    if tucked_in_house {
        CGContextScaleCTM(ctx, 0.58, 0.58);
    }
    if !pet.facing_right {
        CGContextScaleCTM(ctx, -1.0, 1.0);
    }
    let sq = pet.squash as f64;
    CGContextScaleCTM(ctx, 1.0 + sq, 1.0 - sq);
    CGContextRotateCTM(ctx, if pet.facing_right { pet.lean_rad as f64 } else { -(pet.lean_rad as f64) });

    let body_y = -17.5 - bounce_01 * 5.2 + sleep_sink + if pet.is_sitting { 3.5 } else { 0.0 };

    // Diagonal gait phases (0.6s cycle)
    let (swing_a, lift_a, swing_b, lift_b) = if is_walking && !pet.is_sitting {
        (
            t.sin() * 11.0,
            (-t.cos()).max(0.0) * 8.5,
            (t + std::f64::consts::PI).sin() * 11.0,
            (-(t + std::f64::consts::PI).cos()).max(0.0) * 8.5,
        )
    } else if is_sleeping {
        (4.0, 0.0, -4.0, 0.0)
    } else {
        (0.0, 0.0, 0.0, 0.0)
    };

    // 1b. Flat cream bone treat on the ground when dropped
    if let Some(tdx) = pet.treat_dx {
        let local_tx = if pet.facing_right { tdx as f64 } else { -(tdx as f64) };
        let tx = local_tx.clamp(-92.0, 92.0);
        let ty = -4.5;
        CGContextSetRGBFillColor(ctx, 0.99, 0.96, 0.89, 0.98);
        draw_rounded_rect(ctx, CGRect::new(tx - 8.0, ty - 2.5, 16.0, 5.0), 2.0);
        CGContextFillPath(ctx);
        CGContextFillEllipseInRect(ctx, CGRect::new(tx - 10.5, ty - 4.5, 5.0, 4.5));
        CGContextFillEllipseInRect(ctx, CGRect::new(tx - 10.5, ty, 5.0, 4.5));
        CGContextFillEllipseInRect(ctx, CGRect::new(tx + 5.5, ty - 4.5, 5.0, 4.5));
        CGContextFillEllipseInRect(ctx, CGRect::new(tx + 5.5, ty, 5.0, 4.5));
    }

    // 2. Flashlight beam (projected forward from chest/collar in pitch darkness)
    if pet.mood == Mood::Flashlight {
        let bx = 22.0;
        let by = body_y - 18.0;
        CGContextSetRGBFillColor(ctx, 1.0, 0.90, 0.42, 0.22);
        CGContextBeginPath(ctx);
        CGContextMoveToPoint(ctx, bx, by - 5.0);
        CGContextAddLineToPoint(ctx, 118.0, by - 36.0);
        CGContextAddLineToPoint(ctx, 118.0, by + 36.0);
        CGContextAddLineToPoint(ctx, bx, by + 5.0);
        CGContextClosePath(ctx);
        CGContextFillPath(ctx);

        CGContextSetRGBFillColor(ctx, 1.0, 0.95, 0.65, 0.30);
        CGContextBeginPath(ctx);
        CGContextMoveToPoint(ctx, bx, by - 3.0);
        CGContextAddLineToPoint(ctx, 72.0, by - 16.0);
        CGContextAddLineToPoint(ctx, 72.0, by + 16.0);
        CGContextAddLineToPoint(ctx, bx, by + 3.0);
        CGContextClosePath(ctx);
        CGContextFillPath(ctx);
    }

    // 3. Far legs (darker orange, behind torso): Far-back (Phase A) & Far-front (Phase B)
    draw_dog_leg(ctx, -18.5, body_y - 2.0, swing_a, lift_a, far_r, far_g, far_b, alpha);
    draw_dog_leg(ctx, 11.5, body_y - 2.0, swing_b, lift_b, far_r, far_g, far_b, alpha);

    // 4. Short curved tail (stands upright at high point, swings back at low point, wags on purr)
    let wag = if pet.mood == Mood::Purring {
        (pet.anim_time as f64 * 18.0).sin() * 6.5
    } else {
        0.0
    };
    let tail_lag = if pet.facing_right { pet.tail_lag as f64 } else { -(pet.tail_lag as f64) };
    let tail_back = if is_walking { lowness * 8.5 } else { 3.0 } + wag - tail_lag;
    let tail_drop = if is_walking { lowness * 4.5 } else { 1.0 };
    CGContextSetRGBStrokeColor(ctx, near_r, near_g, near_b, alpha);
    CGContextSetLineWidth(ctx, 4.6);
    CGContextSetLineCap(ctx, 1);
    CGContextBeginPath(ctx);
    CGContextMoveToPoint(ctx, -23.5, body_y - 12.0);
    CGContextAddQuadCurveToPoint(
        ctx,
        -29.0 - tail_back * 0.4,
        body_y - 20.0 + tail_drop * 0.3,
        -27.5 - tail_back,
        body_y - 28.5 + tail_drop,
    );
    CGContextStrokePath(ctx);

    // 5. Boxy U-shaped torso (flat back, rounded belly)
    CGContextSetRGBFillColor(ctx, near_r, near_g, near_b, alpha);
    draw_rounded_rect(ctx, CGRect::new(-25.5, body_y - 20.0, 44.0, 23.0), 10.5);
    CGContextFillPath(ctx);
    draw_rounded_rect(ctx, CGRect::new(-25.5, body_y - 20.0, 44.0, 12.0), 3.2);
    CGContextFillPath(ctx);

    // 6. Near legs (warm orange, in front of torso): Near-back (Phase B) & Near-front (Phase A)
    draw_dog_leg(ctx, -15.5, body_y - 1.5, swing_b, lift_b, near_r, near_g, near_b, alpha);
    draw_dog_leg(ctx, 14.5, body_y - 1.5, swing_a, lift_a, near_r, near_g, near_b, alpha);

    // 7. Neck, Head, Ears, Snout, Nose, Collar & Tag (nose dips & collar tilts slightly at low point)
    let head_dip = if is_walking {
        lowness * 0.055
    } else if is_sleeping {
        0.14
    } else {
        0.0
    };
    CGContextSaveGState(ctx);
    CGContextTranslateCTM(ctx, 11.0, body_y - 17.0);
    CGContextRotateCTM(ctx, head_dip);
    CGContextTranslateCTM(ctx, -11.0, -(body_y - 17.0));

    let ear_lag = if pet.facing_right { pet.ear_lag as f64 } else { -(pet.ear_lag as f64) };

    // Far upright ear (darker orange)
    CGContextSetRGBFillColor(ctx, far_r, far_g, far_b, alpha);
    draw_rounded_rect(ctx, CGRect::new(13.0 + ear_lag * 0.45, body_y - 55.0, 7.2, 15.0), 3.6);
    CGContextFillPath(ctx);

    // Tall straight neck + head column
    CGContextSetRGBFillColor(ctx, near_r, near_g, near_b, alpha);
    draw_rounded_rect(ctx, CGRect::new(3.5, body_y - 47.0, 16.5, 34.0), 8.0);
    CGContextFillPath(ctx);

    // Rectangular snout with rounded corners (opens jaw slightly when barking!)
    if pet.bark_timer > 0.0 {
        // Upper snout
        draw_rounded_rect(ctx, CGRect::new(11.0, body_y - 42.5, 24.5, 10.0), 5.0);
        CGContextFillPath(ctx);
        // Dark open mouth + tongue
        CGContextSetRGBFillColor(ctx, 0.22, 0.10, 0.09, alpha);
        draw_rounded_rect(ctx, CGRect::new(18.0, body_y - 34.0, 14.0, 7.5), 3.0);
        CGContextFillPath(ctx);
        CGContextSetRGBFillColor(ctx, 0.96, 0.45, 0.56, alpha);
        draw_rounded_rect(ctx, CGRect::new(22.0, body_y - 30.5, 7.0, 4.0), 2.0);
        CGContextFillPath(ctx);
        // Lower jaw
        CGContextSetRGBFillColor(ctx, near_r, near_g, near_b, alpha);
        draw_rounded_rect(ctx, CGRect::new(12.0, body_y - 28.5, 20.5, 5.2), 2.6);
        CGContextFillPath(ctx);
        // Crisp cartoon bark sound waves in front of nose
        CGContextSetRGBStrokeColor(ctx, 0.98, 0.72, 0.25, (pet.bark_timer / 0.45).min(1.0) as f64);
        CGContextSetLineWidth(ctx, 2.0);
        CGContextSetLineCap(ctx, 1);
        for r in [9.0, 15.0] {
            CGContextBeginPath(ctx);
            CGContextAddArc(ctx, 37.0, body_y - 35.0, r, -0.55, 0.55, 0);
            CGContextStrokePath(ctx);
        }
    } else {
        draw_rounded_rect(ctx, CGRect::new(11.0, body_y - 42.0, 24.5, 14.5), 6.2);
        CGContextFillPath(ctx);
    }

    // Near upright ear (warm orange)
    CGContextSetRGBFillColor(ctx, near_r, near_g, near_b, alpha);
    draw_rounded_rect(ctx, CGRect::new(4.5 + ear_lag * 0.45, body_y - 56.0, 7.6, 15.5), 3.8);
    CGContextFillPath(ctx);

    // Large round dark brown nose (#2D1C14)
    CGContextSetRGBFillColor(ctx, 0.17, 0.10, 0.07, alpha);
    CGContextFillEllipseInRect(ctx, CGRect::new(30.0, body_y - 43.2, 7.8, 7.4));

    // Eye expression
    if pet.mood == Mood::Dizzy {
        CGContextSetRGBStrokeColor(ctx, 0.17, 0.10, 0.07, alpha);
        CGContextSetLineWidth(ctx, 2.0);
        CGContextSetLineCap(ctx, 1);
        CGContextBeginPath(ctx);
        CGContextMoveToPoint(ctx, 14.5, body_y - 40.5);
        CGContextAddLineToPoint(ctx, 19.5, body_y - 35.5);
        CGContextMoveToPoint(ctx, 19.5, body_y - 40.5);
        CGContextAddLineToPoint(ctx, 14.5, body_y - 35.5);
        CGContextStrokePath(ctx);
    } else if is_hot {
        // Worried open eye + panting mouth
        CGContextSetRGBFillColor(ctx, 0.17, 0.10, 0.07, alpha);
        CGContextFillEllipseInRect(ctx, CGRect::new(15.0, body_y - 40.5, 4.4, 4.4));
        CGContextSetRGBFillColor(ctx, 0.96, 0.45, 0.56, alpha);
        draw_rounded_rect(ctx, CGRect::new(22.0, body_y - 29.0, 5.5, 4.5), 2.2);
        CGContextFillPath(ctx);
    } else {
        // Closed happy eye drawn as a small downward curve
        CGContextSetRGBStrokeColor(ctx, 0.17, 0.10, 0.07, alpha);
        CGContextSetLineWidth(ctx, 2.1);
        CGContextSetLineCap(ctx, 1);
        CGContextBeginPath(ctx);
        CGContextMoveToPoint(ctx, 14.0, body_y - 38.5);
        CGContextAddQuadCurveToPoint(ctx, 17.2, body_y - 34.8, 20.4, body_y - 38.5);
        CGContextStrokePath(ctx);
    }

    // Rosy cheek blush when purring / petted
    if pet.mood == Mood::Purring {
        CGContextSetRGBFillColor(ctx, 1.0, 0.48, 0.62, 0.65);
        CGContextFillEllipseInRect(ctx, CGRect::new(11.5, body_y - 34.0, 5.5, 3.6));
    }

    // Dark brown collar (tilts slightly at low point) + small olive green round tag
    let collar_tilt = if is_walking { lowness * 0.05 } else { 0.0 };
    CGContextSaveGState(ctx);
    CGContextTranslateCTM(ctx, 11.5, body_y - 23.0);
    CGContextRotateCTM(ctx, collar_tilt);
    CGContextSetRGBFillColor(ctx, 0.18, 0.11, 0.08, alpha);
    draw_rounded_rect(ctx, CGRect::new(-9.0, -2.6, 18.5, 4.8), 2.0);
    CGContextFillPath(ctx);
    // Olive green round tag
    CGContextSetRGBFillColor(ctx, 0.43, 0.56, 0.25, alpha);
    CGContextFillEllipseInRect(ctx, CGRect::new(5.5, 0.8, 6.2, 6.2));
    CGContextRestoreGState(ctx);

    // Tiny flashlight held at chest in pitch dark
    if pet.mood == Mood::Flashlight {
        CGContextSetRGBFillColor(ctx, 0.28, 0.31, 0.38, alpha);
        draw_rounded_rect(ctx, CGRect::new(15.0, body_y - 20.0, 8.0, 4.5), 1.5);
        CGContextFillPath(ctx);
        CGContextSetRGBFillColor(ctx, 1.0, 0.88, 0.35, alpha);
        CGContextFillEllipseInRect(ctx, CGRect::new(21.5, body_y - 20.5, 3.5, 5.5));
    }

    CGContextRestoreGState(ctx); // head
    CGContextRestoreGState(ctx); // dog root
}

extern "C" fn view_draw_rect(_self: id, _cmd: SEL, _dirty: CGRect) {
    let Some(lock) = APP_STATE.get() else { return };
    let Ok(st) = lock.lock() else { return };

    unsafe {
        let ns_ctx = msg_id(cls("NSGraphicsContext") as id, sel("currentContext"));
        if ns_ctx.is_null() {
            return;
        }
        let ctx = msg_id(ns_ctx, sel("CGContext"));
        if ctx.is_null() {
            return;
        }

        // Pure transparent canvas — no bottom telemetry card or bars
        CGContextSetRGBFillColor(ctx, 0.0, 0.0, 0.0, 0.0);
        CGContextFillRect(ctx, CGRect::new(0.0, 0.0, WIN_W, WIN_H));

        let pet = &st.pet;

        // 1. Speech bubble (only visible briefly when reacting)
        if pet.speech_timer > 0.0 {
            let alpha = (pet.speech_timer / 0.5).min(1.0) as f64;
            let b_rect = CGRect::new(10.0, 8.0, WIN_W - 20.0, 38.0);
            CGContextSetRGBFillColor(ctx, 0.08, 0.10, 0.15, 0.90 * alpha);
            draw_rounded_rect(ctx, b_rect, 11.0);
            CGContextFillPath(ctx);

            CGContextSetRGBStrokeColor(ctx, 0.97, 0.64, 0.25, 0.50 * alpha);
            CGContextSetLineWidth(ctx, 1.1);
            draw_rounded_rect(ctx, b_rect, 11.0);
            CGContextStrokePath(ctx);

            draw_text(
                &pet.speech,
                CGRect::new(16.0, 14.0, WIN_W - 32.0, 28.0),
                10.8,
                true,
                0.96,
                0.98,
                1.0,
                alpha,
                true,
            );
        }

        // 2. Flat 2D vector dog (disappears inside the doghouse while sleeping!)
        if !pet.is_hidden_inside_house() {
            draw_vector_dog(ctx, pet);
        }

        // 3. Animated particles
        let cx = WIN_W * 0.5;
        let cy = 112.0 - (pet.jump_offset_y as f64 * 0.65);
        for p in &pet.particles {
            let a = (p.life / p.max_life).clamp(0.0, 1.0) as f64;
            let px_pos = cx + (p.x as f64) * 1.4;
            let py_pos = cy - (p.y as f64) * 1.4;
            match p.kind {
                ParticleKind::Sweat => {
                    CGContextSetRGBFillColor(ctx, 0.38, 0.85, 1.0, a);
                    CGContextFillEllipseInRect(
                        ctx,
                        CGRect::new(px_pos - 3.0, py_pos - 4.0, 6.0, 8.0),
                    );
                }
                ParticleKind::Heart => {
                    draw_text(
                        "❤",
                        CGRect::new(px_pos - 7.0, py_pos - 7.0, 16.0, 16.0),
                        12.5,
                        false,
                        1.0,
                        0.38,
                        0.62,
                        a,
                        true,
                    );
                }
                ParticleKind::Star => {
                    draw_text(
                        "★",
                        CGRect::new(px_pos - 7.0, py_pos - 7.0, 16.0, 16.0),
                        12.5,
                        true,
                        1.0,
                        0.86,
                        0.25,
                        a,
                        true,
                    );
                }
                ParticleKind::SleepZ => {
                    draw_text(
                        "Z",
                        CGRect::new(px_pos - 6.0, py_pos - 7.0, 14.0, 16.0),
                        12.5,
                        true,
                        0.78,
                        0.84,
                        1.0,
                        a,
                        true,
                    );
                }
                ParticleKind::Sparkle => {
                    CGContextSetRGBFillColor(ctx, 1.0, 0.98, 0.72, a);
                    CGContextFillEllipseInRect(
                        ctx,
                        CGRect::new(px_pos - 2.0, py_pos - 2.0, 4.0, 4.0),
                    );
                }
            }
        }
    }
}

extern "C" fn view_mouse_down(self_obj: id, _cmd: SEL, _event: id) {
    let Some(lock) = APP_STATE.get() else { return };
    let Ok(mut st) = lock.lock() else { return };
    if st.pet.is_hidden_inside_house() {
        st.pet.tap_house();
        unsafe {
            msg_void_bool(self_obj, sel("setNeedsDisplay:"), YES);
            msg_void_bool(st.house_view, sel("setNeedsDisplay:"), YES);
        }
        return;
    }
    unsafe {
        let screen_pt = msg_point(cls("NSEvent") as id, sel("mouseLocation"));
        let win_frame = msg_rect(st.window, sel("frame"));
        st.dragging = true;
        st.drag_moved = false;
        st.drag_start_screen = screen_pt;
        st.win_start_origin = win_frame.origin;
        st.last_drag_x = screen_pt.x;
        st.drag_vx = 0.0;
        st.win_vy = 0.0;
    }
}

extern "C" fn view_mouse_dragged(_self: id, _cmd: SEL, _event: id) {
    let Some(lock) = APP_STATE.get() else { return };
    let Ok(mut st) = lock.lock() else { return };
    if !st.dragging {
        return;
    }
    unsafe {
        let cur = msg_point(cls("NSEvent") as id, sel("mouseLocation"));
        let dx = cur.x - st.drag_start_screen.x;
        let dy = cur.y - st.drag_start_screen.y;
        if dx.hypot(dy) > 3.0 {
            st.drag_moved = true;
        }
        let new_x = (st.win_start_origin.x + dx).clamp(st.screen_min_x, st.screen_max_x);
        let new_y = (st.win_start_origin.y + dy).max(st.ground_y);
        st.drag_vx = st.drag_vx * 0.55 + ((cur.x - st.last_drag_x) * 28.0) * 0.45;
        st.last_drag_x = cur.x;
        st.win_x = new_x;
        st.win_y = new_y;
        st.pet.slide_vx = 0.0;
        let f_set: unsafe extern "C" fn(id, SEL, CGPoint) =
            std::mem::transmute(objc_msgSend as *const c_void);
        f_set(st.window, sel("setFrameOrigin:"), CGPoint { x: new_x, y: new_y });
    }
}

extern "C" fn view_mouse_up(self_obj: id, _cmd: SEL, _event: id) {
    let Some(lock) = APP_STATE.get() else { return };
    let Ok(mut st) = lock.lock() else { return };
    let was_click = st.dragging && !st.drag_moved;
    st.dragging = false;
    if was_click {
        st.pet.register_cursor_pet(1.5);
        unsafe {
            msg_void_bool(self_obj, sel("setNeedsDisplay:"), YES);
        }
    } else if !st.pet.is_hidden_inside_house() && st.drag_vx.abs() > 25.0 {
        st.pet.slide_vx += (st.drag_vx as f32).clamp(-420.0, 420.0);
    }
    st.drag_vx = 0.0;
}

extern "C" fn view_mouse_moved(self_obj: id, _cmd: SEL, event: id) {
    let Some(lock) = APP_STATE.get() else { return };
    let Ok(mut st) = lock.lock() else { return };
    if st.pet.is_hidden_inside_house() {
        st.last_pet_cursor = None;
        st.pet_rub_accum = 0.0;
        return;
    }
    unsafe {
        let win_pt = msg_point(event, sel("locationInWindow"));
        let f_conv: unsafe extern "C" fn(id, SEL, CGPoint, id) -> CGPoint =
            std::mem::transmute(objc_msgSend as *const c_void);
        let local = f_conv(self_obj, sel("convertPoint:fromView:"), win_pt, std::ptr::null_mut());

        if local.x >= 50.0 && local.x <= 210.0 && local.y >= 48.0 && local.y <= 175.0 {
            if let Some(prev) = st.last_pet_cursor {
                let dist = (local.x - prev.x).hypot(local.y - prev.y);
                if dist > 2.0 && dist < 80.0 {
                    st.pet_rub_accum += dist;
                    if st.pet_rub_accum >= 45.0 {
                        st.pet_rub_accum = 0.0;
                        st.pet.register_cursor_pet(1.0);
                    }
                }
            }
            st.last_pet_cursor = Some(local);
        } else {
            st.last_pet_cursor = None;
            st.pet_rub_accum = 0.0;
        }
    }
}

extern "C" fn view_key_down(self_obj: id, _cmd: SEL, event: id) {
    let Some(lock) = APP_STATE.get() else { return };
    let Ok(mut st) = lock.lock() else { return };
    unsafe {
        let code_f: unsafe extern "C" fn(id, SEL) -> u16 =
            std::mem::transmute(objc_msgSend as *const c_void);
        let key_code = code_f(event, sel("keyCode"));
        // Arrow left (123) / Arrow right (124) walk MacPet across the desktop
        if key_code == 123 {
            st.pet.nudge_walk(-1.0);
            msg_void_bool(self_obj, sel("setNeedsDisplay:"), YES);
            return;
        } else if key_code == 124 {
            st.pet.nudge_walk(1.0);
            msg_void_bool(self_obj, sel("setNeedsDisplay:"), YES);
            return;
        }

        let chars = msg_id(event, sel("charactersIgnoringModifiers"));
        if let Some(s) = nsstring_to_string(chars) {
            match s.as_str() {
                " " => st.pet.toggle_sit(),
                "a" | "A" | "j" | "J" => st.pet.nudge_walk(-1.0),
                "l" | "L" => st.pet.nudge_walk(1.0),
                "b" | "B" => st.pet.bark(false),
                "g" | "G" => st.pet.drop_treat(),
                "f" | "F" => st.pet.toggle_follow_cursor(),
                "m" | "M" => {
                    st.sound.muted = !st.sound.muted;
                    let msg = if st.sound.muted { "Muted 🔇" } else { "Sound ON 🔊" };
                    st.pet.say(msg, 2.0);
                }
                "t" | "T" => {
                    if !st.hub.trigger_touch_id_pet() {
                        st.hub.overrides.pet_pulse = true;
                    }
                }
                "p" | "P" => st.hub.overrides.pet_pulse = true,
                "h" | "H" => st.hub.overrides.force_hot = !st.hub.overrides.force_hot,
                "d" | "D" => st.hub.overrides.force_dark = !st.hub.overrides.force_dark,
                "n" | "N" => st.pet.toggle_night(),
                "s" | "S" => st.hub.overrides.slam_pulse = true,
                "r" | "R" => st.pet.revive(),
                "q" | "Q" | "\u{1b}" => {
                    let app = msg_id(cls("NSApplication") as id, sel("sharedApplication"));
                    msg_void_id(app, sel("terminate:"), std::ptr::null_mut());
                }
                _ => {}
            }
            msg_void_bool(self_obj, sel("setNeedsDisplay:"), YES);
        }
    }
}

extern "C" fn ctrl_tick(_self: id, _cmd: SEL, _timer: id) {
    let Some(lock) = APP_STATE.get() else { return };
    let Ok(mut st) = lock.lock() else { return };

    let now = Instant::now();
    let dt = now.duration_since(st.last_tick).as_secs_f32().clamp(0.001, 0.1);
    st.last_tick = now;

    // Sample sensors at ~15 Hz so Touch ID & Gyro/Tilt feel immediate
    st.sensor_accum += dt;
    if st.sensor_accum >= 0.066 || st.hub.overrides.slam_pulse || st.hub.overrides.pet_pulse {
        st.sensor_accum = 0.0;
        st.snap = st.hub.sample();
    }

    // Update doghouse horizontal offset so night-homing walks cleanly into the doorway
    st.pet.home_dx = Some((st.house_center_x - (st.win_x + WIN_W * 0.5)) as f32);

    // Update cursor target when Follow Cursor (Fetch) mode is active
    if st.pet.follow_cursor {
        unsafe {
            let cur = msg_point(cls("NSEvent") as id, sel("mouseLocation"));
            st.pet.cursor_target_dx = Some((cur.x - (st.win_x + WIN_W * 0.5)) as f32);
        }
    } else {
        st.pet.cursor_target_dx = None;
    }

    let snap_clone = st.snap.clone();
    st.pet.update(dt, &snap_clone);

    for snd in st.pet.take_sounds() {
        st.sound.play(snd);
    }

    if !st.imu_hint_shown && st.pet.age_secs > 4.8 {
        st.imu_hint_shown = true;
        if !st.snap.motion.is_live {
            st.pet.say("Run with sudo for tilt/gyro! (Use ←/→ to walk)", 4.2);
        }
    }

    // Walk, slide, and apply gravity/bounce physics across the desktop!
    if st.pet.is_hidden_inside_house() {
        st.win_x = st.house_center_x - WIN_W * 0.5;
        st.win_y = st.ground_y;
        st.win_vy = 0.0;
        unsafe {
            let f_set: unsafe extern "C" fn(id, SEL, CGPoint) =
                std::mem::transmute(objc_msgSend as *const c_void);
            f_set(
                st.window,
                sel("setFrameOrigin:"),
                CGPoint {
                    x: st.win_x,
                    y: st.win_y,
                },
            );
        }
    } else if !st.dragging {
        let net_vx = st.pet.move_vx();
        let mut moved = false;
        if net_vx.abs() > 0.5 {
            st.win_x += (net_vx as f64) * (dt as f64);
            if st.win_x <= st.screen_min_x {
                st.win_x = st.screen_min_x;
                st.pet.bounce_x();
            } else if st.win_x >= st.screen_max_x {
                st.win_x = st.screen_max_x;
                st.pet.bounce_x();
            }
            moved = true;
        }
        // Live gravity pull back to desktop ground after dragging/tossing upward
        if st.win_y > st.ground_y || st.win_vy.abs() > 1.0 {
            st.win_vy -= 1450.0 * (dt as f64);
            st.win_y += st.win_vy * (dt as f64);
            if st.win_y <= st.ground_y {
                st.win_y = st.ground_y;
                let impact = (-st.win_vy) as f32;
                if impact > 90.0 {
                    st.pet.trigger_land_squash(impact);
                }
                if impact > 180.0 {
                    st.win_vy = (impact as f64) * 0.34;
                } else {
                    st.win_vy = 0.0;
                }
            }
            moved = true;
        }
        if moved {
            unsafe {
                let f_set: unsafe extern "C" fn(id, SEL, CGPoint) =
                    std::mem::transmute(objc_msgSend as *const c_void);
                f_set(
                    st.window,
                    sel("setFrameOrigin:"),
                    CGPoint {
                        x: st.win_x,
                        y: st.win_y,
                    },
                );
            }
        }
    }

    st.menu_accum += dt;
    if st.menu_accum >= 0.6 {
        st.menu_accum = 0.0;
        unsafe {
            let btn = msg_id(st.status_item, sel("button"));
            if !btn.is_null() {
                let title = nsstring(st.pet.mood.emoji());
                msg_void_id(btn, sel("setTitle:"), title);
            }
        }
    }

    unsafe {
        msg_void_bool(st.view, sel("setNeedsDisplay:"), YES);
        msg_void_bool(st.house_view, sel("setNeedsDisplay:"), YES);
    }
}

extern "C" fn menu_touch_id_pet(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            if !st.hub.trigger_touch_id_pet() {
                st.hub.overrides.pet_pulse = true;
            }
        }
    }
}

extern "C" fn menu_tilt_left(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.hub.overrides.tilt_impulse = -1.2;
        }
    }
}

extern "C" fn menu_tilt_right(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.hub.overrides.tilt_impulse = 1.2;
        }
    }
}

extern "C" fn menu_toggle_heat(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.hub.overrides.force_hot = !st.hub.overrides.force_hot;
        }
    }
}

extern "C" fn menu_toggle_dark(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.hub.overrides.force_dark = !st.hub.overrides.force_dark;
        }
    }
}

extern "C" fn menu_slam(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.hub.overrides.slam_pulse = true;
        }
    }
}

extern "C" fn menu_bark(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.pet.bark(false);
        }
    }
}

extern "C" fn menu_treat(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.pet.drop_treat();
        }
    }
}

extern "C" fn menu_sit(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.pet.toggle_sit();
        }
    }
}

extern "C" fn menu_follow(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.pet.toggle_follow_cursor();
        }
    }
}

extern "C" fn menu_beat(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.hub.overrides.beat_pulse = true;
        }
    }
}

extern "C" fn menu_mute(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.sound.muted = !st.sound.muted;
            let msg = if st.sound.muted { "Muted 🔇" } else { "Sound ON 🔊" };
            st.pet.say(msg, 2.0);
        }
    }
}

extern "C" fn menu_toggle_night(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.pet.toggle_night();
        }
    }
}

extern "C" fn house_draw_rect(_self: id, _cmd: SEL, _dirty: CGRect) {
    let Some(lock) = APP_STATE.get() else { return };
    let Ok(st) = lock.lock() else { return };

    unsafe {
        let ns_ctx = msg_id(cls("NSGraphicsContext") as id, sel("currentContext"));
        if ns_ctx.is_null() {
            return;
        }
        let ctx = msg_id(ns_ctx, sel("CGContext"));
        if ctx.is_null() {
            return;
        }

        CGContextSetRGBFillColor(ctx, 0.0, 0.0, 0.0, 0.0);
        CGContextFillRect(ctx, CGRect::new(0.0, 0.0, HOUSE_W, HOUSE_H));

        CGContextSaveGState(ctx);
        if st.pet.house_shake_timer > 0.0 {
            let s = st.pet.house_shake_timer as f64;
            let jx = (s * 48.0).sin() * 3.5;
            let jy = -(s * 36.0).sin().abs() * 2.5;
            CGContextTranslateCTM(ctx, jx, jy);
        }

        let cx = HOUSE_W * 0.5;
        let sleeping_inside = st.pet.is_hidden_inside_house();

        // 1. Cream tapered front wall (#FAF0DE)
        CGContextSetRGBFillColor(ctx, 0.980, 0.941, 0.871, 1.0);
        CGContextBeginPath(ctx);
        CGContextMoveToPoint(ctx, cx, 23.0);
        CGContextAddLineToPoint(ctx, 21.0, 70.0);
        CGContextAddLineToPoint(ctx, 26.0, 134.0);
        CGContextAddLineToPoint(ctx, HOUSE_W - 26.0, 134.0);
        CGContextAddLineToPoint(ctx, HOUSE_W - 21.0, 70.0);
        CGContextClosePath(ctx);
        CGContextFillPath(ctx);

        // 2. Warm beige under-eave shadow band (#CBBAA4)
        CGContextSetRGBFillColor(ctx, 0.796, 0.729, 0.643, 1.0);
        CGContextBeginPath(ctx);
        CGContextMoveToPoint(ctx, cx, 23.0);
        CGContextAddLineToPoint(ctx, 21.0, 70.0);
        CGContextAddLineToPoint(ctx, 22.0, 79.0);
        CGContextAddLineToPoint(ctx, cx, 34.0);
        CGContextAddLineToPoint(ctx, HOUSE_W - 22.0, 79.0);
        CGContextAddLineToPoint(ctx, HOUSE_W - 21.0, 70.0);
        CGContextClosePath(ctx);
        CGContextFillPath(ctx);

        // 3. Darker crimson inner roof trim (#BA271D)
        CGContextSetRGBFillColor(ctx, 0.729, 0.153, 0.114, 1.0);
        CGContextBeginPath(ctx);
        CGContextMoveToPoint(ctx, cx, 16.0);
        CGContextAddLineToPoint(ctx, 11.0, 71.0);
        CGContextAddLineToPoint(ctx, 21.0, 74.0);
        CGContextAddLineToPoint(ctx, cx, 26.0);
        CGContextAddLineToPoint(ctx, HOUSE_W - 21.0, 74.0);
        CGContextAddLineToPoint(ctx, HOUSE_W - 11.0, 71.0);
        CGContextClosePath(ctx);
        CGContextFillPath(ctx);

        // 4. Bright red stepped pitched roof (#EA4332)
        CGContextSetRGBFillColor(ctx, 0.918, 0.263, 0.196, 1.0);
        CGContextBeginPath(ctx);
        CGContextMoveToPoint(ctx, cx, 8.0);
        CGContextAddLineToPoint(ctx, cx + 18.0, 22.0);
        CGContextAddLineToPoint(ctx, cx + 22.0, 21.0);
        CGContextAddLineToPoint(ctx, cx + 38.0, 35.0);
        CGContextAddLineToPoint(ctx, cx + 42.0, 34.0);
        CGContextAddLineToPoint(ctx, HOUSE_W - 8.0, 66.0);
        CGContextAddLineToPoint(ctx, HOUSE_W - 13.0, 71.0);
        CGContextAddLineToPoint(ctx, cx, 20.0);
        CGContextAddLineToPoint(ctx, 13.0, 71.0);
        CGContextAddLineToPoint(ctx, 8.0, 66.0);
        CGContextAddLineToPoint(ctx, cx - 42.0, 34.0);
        CGContextAddLineToPoint(ctx, cx - 38.0, 35.0);
        CGContextAddLineToPoint(ctx, cx - 22.0, 21.0);
        CGContextAddLineToPoint(ctx, cx - 18.0, 22.0);
        CGContextClosePath(ctx);
        CGContextFillPath(ctx);
        CGContextFillEllipseInRect(ctx, CGRect::new(cx - 4.5, 7.0, 9.0, 9.0));

        // 5. Dark-brown arched doorway (#6D4A3D, deeper when sleeping inside)
        if sleeping_inside {
            CGContextSetRGBFillColor(ctx, 0.30, 0.20, 0.16, 1.0);
        } else {
            CGContextSetRGBFillColor(ctx, 0.427, 0.290, 0.239, 1.0);
        }
        let door_w = 50.0;
        let door_x = cx - door_w * 0.5;
        let arch_cy = 99.0;
        let arch_r = door_w * 0.5;
        CGContextBeginPath(ctx);
        CGContextMoveToPoint(ctx, door_x, 134.0);
        CGContextAddLineToPoint(ctx, door_x, arch_cy);
        CGContextAddArc(ctx, cx, arch_cy, arch_r, std::f64::consts::PI, 0.0, 0);
        CGContextAddLineToPoint(ctx, door_x + door_w, 134.0);
        CGContextClosePath(ctx);
        CGContextFillPath(ctx);

        // 6. Thin dark-brown base trim (#7A5648)
        CGContextSetRGBFillColor(ctx, 0.478, 0.337, 0.282, 1.0);
        CGContextFillRect(ctx, CGRect::new(26.0, 132.0, HOUSE_W - 52.0, 3.8));

        // 7. Bone plaque above the doorway (#F7D5B5 with #D8B08B border)
        let by = 54.0;
        CGContextSetRGBFillColor(ctx, 0.847, 0.690, 0.545, 1.0);
        draw_rounded_rect(ctx, CGRect::new(cx - 17.5, by - 5.0, 35.0, 10.0), 3.0);
        CGContextFillPath(ctx);
        CGContextFillEllipseInRect(ctx, CGRect::new(cx - 21.5, by - 8.5, 9.5, 9.5));
        CGContextFillEllipseInRect(ctx, CGRect::new(cx - 21.5, by - 1.0, 9.5, 9.5));
        CGContextFillEllipseInRect(ctx, CGRect::new(cx + 12.0, by - 8.5, 9.5, 9.5));
        CGContextFillEllipseInRect(ctx, CGRect::new(cx + 12.0, by - 1.0, 9.5, 9.5));

        CGContextSetRGBFillColor(ctx, 0.969, 0.835, 0.710, 1.0);
        draw_rounded_rect(ctx, CGRect::new(cx - 16.0, by - 3.6, 32.0, 7.2), 2.5);
        CGContextFillPath(ctx);
        CGContextFillEllipseInRect(ctx, CGRect::new(cx - 19.8, by - 7.0, 7.0, 7.0));
        CGContextFillEllipseInRect(ctx, CGRect::new(cx - 19.8, by, 7.0, 7.0));
        CGContextFillEllipseInRect(ctx, CGRect::new(cx + 12.8, by - 7.0, 7.0, 7.0));
        CGContextFillEllipseInRect(ctx, CGRect::new(cx + 12.8, by, 7.0, 7.0));
        CGContextRestoreGState(ctx);
    }
}

extern "C" fn house_mouse_down(_self_obj: id, _cmd: SEL, _event: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.pet.tap_house();
            unsafe {
                msg_void_bool(st.house_view, sel("setNeedsDisplay:"), YES);
                msg_void_bool(st.view, sel("setNeedsDisplay:"), YES);
                msg_void_id(st.window, sel("orderFront:"), std::ptr::null_mut());
            }
        }
    }
}

unsafe fn register_house_view_class() -> Class {
    let name = CString::new("MacPetHouseView").unwrap();
    let existing = objc_getClass(name.as_ptr());
    if !existing.is_null() {
        return existing;
    }
    let c = objc_allocateClassPair(cls("NSView"), name.as_ptr(), 0);
    let t_bool = CString::new("c@:").unwrap();
    let t_draw = CString::new("v@:{CGRect={CGPoint=dd}{CGSize=dd}}").unwrap();
    let t_ev = CString::new("v@:@").unwrap();
    class_addMethod(c, sel("isFlipped"), view_is_flipped as *const c_void, t_bool.as_ptr());
    class_addMethod(c, sel("drawRect:"), house_draw_rect as *const c_void, t_draw.as_ptr());
    class_addMethod(c, sel("mouseDown:"), house_mouse_down as *const c_void, t_ev.as_ptr());
    objc_registerClassPair(c);
    c
}

extern "C" fn menu_revive(_self: id, _cmd: SEL, _sender: id) {
    if let Some(lock) = APP_STATE.get() {
        if let Ok(mut st) = lock.lock() {
            st.pet.revive();
        }
    }
}

extern "C" fn menu_quit(_self: id, _cmd: SEL, _sender: id) {
    unsafe {
        let app = msg_id(cls("NSApplication") as id, sel("sharedApplication"));
        msg_void_id(app, sel("terminate:"), std::ptr::null_mut());
    }
}

unsafe fn register_view_class() -> Class {
    let name = CString::new("MacPetView").unwrap();
    let existing = objc_getClass(name.as_ptr());
    if !existing.is_null() {
        return existing;
    }
    let c = objc_allocateClassPair(cls("NSView"), name.as_ptr(), 0);
    let t_bool = CString::new("c@:").unwrap();
    let t_draw = CString::new("v@:{CGRect={CGPoint=dd}{CGSize=dd}}").unwrap();
    let t_ev = CString::new("v@:@").unwrap();

    class_addMethod(c, sel("isFlipped"), view_is_flipped as *const c_void, t_bool.as_ptr());
    class_addMethod(
        c,
        sel("acceptsFirstResponder"),
        view_accepts_first_responder as *const c_void,
        t_bool.as_ptr(),
    );
    class_addMethod(c, sel("drawRect:"), view_draw_rect as *const c_void, t_draw.as_ptr());
    class_addMethod(c, sel("mouseDown:"), view_mouse_down as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("mouseDragged:"), view_mouse_dragged as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("mouseUp:"), view_mouse_up as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("mouseMoved:"), view_mouse_moved as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("keyDown:"), view_key_down as *const c_void, t_ev.as_ptr());
    objc_registerClassPair(c);
    c
}

unsafe fn register_controller_class() -> Class {
    let name = CString::new("MacPetController").unwrap();
    let existing = objc_getClass(name.as_ptr());
    if !existing.is_null() {
        return existing;
    }
    let c = objc_allocateClassPair(cls("NSObject"), name.as_ptr(), 0);
    let t_ev = CString::new("v@:@").unwrap();
    class_addMethod(c, sel("tick:"), ctrl_tick as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("touchIdPet:"), menu_touch_id_pet as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("barkNow:"), menu_bark as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("giveTreat:"), menu_treat as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("toggleSit:"), menu_sit as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("toggleFollow:"), menu_follow as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("simBeat:"), menu_beat as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("toggleMute:"), menu_mute as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("toggleNight:"), menu_toggle_night as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("tiltLeft:"), menu_tilt_left as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("tiltRight:"), menu_tilt_right as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("toggleHeat:"), menu_toggle_heat as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("toggleDark:"), menu_toggle_dark as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("simSlam:"), menu_slam as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("revivePet:"), menu_revive as *const c_void, t_ev.as_ptr());
    class_addMethod(c, sel("quitApp:"), menu_quit as *const c_void, t_ev.as_ptr());
    objc_registerClassPair(c);
    c
}

unsafe fn add_menu_item(menu: id, title: &str, target: id, action: SEL, key: &str) {
    let f_init: unsafe extern "C" fn(id, SEL, id, SEL, id) -> id =
        std::mem::transmute(objc_msgSend as *const c_void);
    let item = msg_id(cls("NSMenuItem") as id, sel("alloc"));
    let item = f_init(
        item,
        sel("initWithTitle:action:keyEquivalent:"),
        nsstring(title),
        action,
        nsstring(key),
    );
    msg_void_id(item, sel("setTarget:"), target);
    msg_void_id(menu, sel("addItem:"), item);
    msg_void(item, sel("release"));
}

pub fn run_desktop(mut hub: SensorHub) {
    unsafe {
        let pool = msg_id(msg_id(cls("NSAutoreleasePool") as id, sel("alloc")), sel("init"));
        let app = msg_id(cls("NSApplication") as id, sel("sharedApplication"));
        msg_void_isize(app, sel("setActivationPolicy:"), 1);

        let screen = msg_id(cls("NSScreen") as id, sel("mainScreen"));
        let screen_rect = if !screen.is_null() {
            msg_rect(screen, sel("visibleFrame"))
        } else {
            CGRect::new(0.0, 0.0, 1440.0, 900.0)
        };
        // Doghouse at bottom-left corner of screen
        let house_x = screen_rect.origin.x + 14.0;
        let house_y = screen_rect.origin.y + 8.0;
        let house_center_x = house_x + HOUSE_W * 0.5;

        let screen_min_x = house_center_x - WIN_W * 0.5 - 8.0;
        let screen_max_x = (screen_rect.origin.x + screen_rect.size.width - WIN_W - 8.0).max(screen_min_x);
        let start_x = (screen_rect.origin.x + (screen_rect.size.width - WIN_W) * 0.5).clamp(screen_min_x, screen_max_x);
        let start_y = screen_rect.origin.y + 8.0;
        let win_rect = CGRect::new(start_x, start_y, WIN_W, WIN_H);

        let f_win_init: unsafe extern "C" fn(id, SEL, CGRect, NSUInteger, NSUInteger, ObjCBool) -> id =
            std::mem::transmute(objc_msgSend as *const c_void);

        // Doghouse window in bottom-right corner (behind dog window)
        let house_window = f_win_init(
            msg_id(cls("NSWindow") as id, sel("alloc")),
            sel("initWithContentRect:styleMask:backing:defer:"),
            CGRect::new(house_x, house_y, HOUSE_W, HOUSE_H),
            0,
            2,
            NO,
        );
        msg_void_bool(house_window, sel("setOpaque:"), NO);
        msg_void_id(
            house_window,
            sel("setBackgroundColor:"),
            msg_id(cls("NSColor") as id, sel("clearColor")),
        );
        msg_void_bool(house_window, sel("setHasShadow:"), NO);
        msg_void_isize(house_window, sel("setLevel:"), 3);
        msg_void_usize(house_window, sel("setCollectionBehavior:"), (1 << 0) | (1 << 4));

        let house_view_cls = register_house_view_class();
        let f_view_init: unsafe extern "C" fn(id, SEL, CGRect) -> id =
            std::mem::transmute(objc_msgSend as *const c_void);
        let house_view = f_view_init(
            msg_id(house_view_cls as id, sel("alloc")),
            sel("initWithFrame:"),
            CGRect::new(0.0, 0.0, HOUSE_W, HOUSE_H),
        );
        msg_void_id(house_window, sel("setContentView:"), house_view);
        msg_void_id(house_window, sel("orderFront:"), std::ptr::null_mut());

        // Dog window in front of doghouse
        let window = f_win_init(
            msg_id(cls("NSWindow") as id, sel("alloc")),
            sel("initWithContentRect:styleMask:backing:defer:"),
            win_rect,
            0,
            2,
            NO,
        );
        msg_void_bool(window, sel("setOpaque:"), NO);
        msg_void_id(
            window,
            sel("setBackgroundColor:"),
            msg_id(cls("NSColor") as id, sel("clearColor")),
        );
        msg_void_bool(window, sel("setHasShadow:"), NO);
        msg_void_isize(window, sel("setLevel:"), 3);
        msg_void_usize(window, sel("setCollectionBehavior:"), (1 << 0) | (1 << 4));
        msg_void_bool(window, sel("setAcceptsMouseMovedEvents:"), YES);

        let view_cls = register_view_class();
        let view = f_view_init(
            msg_id(view_cls as id, sel("alloc")),
            sel("initWithFrame:"),
            CGRect::new(0.0, 0.0, WIN_W, WIN_H),
        );
        let f_track: unsafe extern "C" fn(id, SEL, CGRect, NSUInteger, id, id) -> id =
            std::mem::transmute(objc_msgSend as *const c_void);
        let track = f_track(
            msg_id(cls("NSTrackingArea") as id, sel("alloc")),
            sel("initWithRect:options:owner:userInfo:"),
            CGRect::new(0.0, 0.0, WIN_W, WIN_H),
            0x02 | 0x80 | 0x200,
            view,
            std::ptr::null_mut(),
        );
        msg_void_id(view, sel("addTrackingArea:"), track);
        msg_void(track, sel("release"));

        msg_void_id(window, sel("setContentView:"), view);
        msg_void_id(window, sel("makeKeyAndOrderFront:"), std::ptr::null_mut());

        // Minimal menu bar icon (emoji only) for Quit / Test triggers
        let ctrl_cls = register_controller_class();
        let ctrl = msg_id(msg_id(ctrl_cls as id, sel("alloc")), sel("init"));

        let sbar = msg_id(cls("NSStatusBar") as id, sel("systemStatusBar"));
        let f_status: unsafe extern "C" fn(id, SEL, f64) -> id =
            std::mem::transmute(objc_msgSend as *const c_void);
        let status_item = f_status(sbar, sel("statusItemWithLength:"), -1.0);
        msg_id(status_item, sel("retain"));

        let btn = msg_id(status_item, sel("button"));
        if !btn.is_null() {
            msg_void_id(btn, sel("setTitle:"), nsstring("🐕"));
        }

        let menu = msg_id(msg_id(cls("NSMenu") as id, sel("alloc")), sel("init"));
        add_menu_item(menu, "Bark! (B)", ctrl, sel("barkNow:"), "b");
        add_menu_item(menu, "Give Bone Treat 🦴 (G)", ctrl, sel("giveTreat:"), "g");
        add_menu_item(menu, "Sit / Roam (Space)", ctrl, sel("toggleSit:"), " ");
        add_menu_item(menu, "Follow Cursor (F)", ctrl, sel("toggleFollow:"), "f");
        add_menu_item(menu, "Nighttime / Go Sleep 🏠 (N)", ctrl, sel("toggleNight:"), "n");
        add_menu_item(menu, "Touch ID Pet (T)", ctrl, sel("touchIdPet:"), "t");
        add_menu_item(menu, "Mute / Unmute Sound (M)", ctrl, sel("toggleMute:"), "m");
        msg_void_id(
            menu,
            sel("addItem:"),
            msg_id(cls("NSMenuItem") as id, sel("separatorItem")),
        );
        add_menu_item(menu, "Slide Left (←)", ctrl, sel("tiltLeft:"), "");
        add_menu_item(menu, "Slide Right (→)", ctrl, sel("tiltRight:"), "");
        add_menu_item(menu, "Simulate Beat / Knock", ctrl, sel("simBeat:"), "");
        add_menu_item(menu, "Toggle Heat Spike Sim (H)", ctrl, sel("toggleHeat:"), "h");
        add_menu_item(menu, "Toggle Pitch Dark Sim (D)", ctrl, sel("toggleDark:"), "d");
        add_menu_item(menu, "Simulate Desk Slam (S)", ctrl, sel("simSlam:"), "s");
        add_menu_item(menu, "Revive MacPet (R)", ctrl, sel("revivePet:"), "r");
        msg_void_id(
            menu,
            sel("addItem:"),
            msg_id(cls("NSMenuItem") as id, sel("separatorItem")),
        );
        add_menu_item(menu, "Quit MacPet", ctrl, sel("quitApp:"), "q");
        msg_void_id(status_item, sel("setMenu:"), menu);

        let snap = hub.sample();
        let _ = APP_STATE.set(Mutex::new(AppState {
            hub,
            pet: PetState::new("Mochi"),
            snap,
            sound: SoundPlayer::new(),
            last_tick: Instant::now(),
            sensor_accum: 0.0,
            menu_accum: 0.0,
            imu_hint_shown: false,
            window,
            view,
            house_window,
            house_view,
            house_center_x,
            status_item,
            screen_min_x,
            screen_max_x,
            win_x: start_x,
            win_y: start_y,
            ground_y: start_y,
            win_vy: 0.0,
            dragging: false,
            drag_moved: false,
            drag_start_screen: CGPoint::default(),
            win_start_origin: CGPoint::default(),
            last_drag_x: 0.0,
            drag_vx: 0.0,
            last_pet_cursor: None,
            pet_rub_accum: 0.0,
        }));

        let f_timer: unsafe extern "C" fn(Class, SEL, f64, id, SEL, id, ObjCBool) -> id =
            std::mem::transmute(objc_msgSend as *const c_void);
        f_timer(
            cls("NSTimer"),
            sel("scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:"),
            1.0 / 30.0,
            ctrl,
            sel("tick:"),
            std::ptr::null_mut(),
            YES,
        );

        msg_void(app, sel("run"));
        msg_void(pool, sel("drain"));
    }
}
