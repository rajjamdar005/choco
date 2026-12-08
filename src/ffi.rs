#![allow(non_camel_case_types, non_upper_case_globals, dead_code)]

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_int, c_void};

pub type id = *mut c_void;
pub type Class = *mut c_void;
pub type SEL = *mut c_void;
pub type ObjCBool = i8; // Objective-C BOOL on arm64 macOS is signed char
pub type NSInteger = isize;
pub type NSUInteger = usize;
pub type CGFloat = f64;

pub const YES: ObjCBool = 1;
pub const NO: ObjCBool = 0;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGPoint {
    pub x: CGFloat,
    pub y: CGFloat,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGSize {
    pub width: CGFloat,
    pub height: CGFloat,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

pub type NSPoint = CGPoint;
pub type NSSize = CGSize;
pub type NSRect = CGRect;

impl CGRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: CGPoint { x, y },
            size: CGSize { width, height },
        }
    }
}

// CoreFoundation types
pub type CFTypeRef = *const c_void;
pub type CFAllocatorRef = *const c_void;
pub type CFDictionaryRef = *const c_void;
pub type CFMutableDictionaryRef = *mut c_void;
pub type CFArrayRef = *const c_void;
pub type CFStringRef = *const c_void;
pub type CFNumberRef = *const c_void;
pub type CFDataRef = *const c_void;
pub type CFRunLoopRef = *mut c_void;
pub type CFIndex = isize;
pub type Boolean = u8;

pub const kCFStringEncodingUTF8: u32 = 0x0800_0100;
pub const kCFNumberSInt32Type: CFIndex = 3;
pub const kCFNumberSInt64Type: CFIndex = 4;
pub const kCFNumberFloat64Type: CFIndex = 6;
pub const kCFNumberIntType: CFIndex = 9;

extern "C" {
    // Objective-C Runtime
    pub fn objc_getClass(name: *const c_char) -> Class;
    pub fn objc_allocateClassPair(superclass: Class, name: *const c_char, extra_bytes: usize) -> Class;
    pub fn objc_registerClassPair(cls: Class);
    pub fn class_addMethod(
        cls: Class,
        name: SEL,
        imp: *const c_void,
        types: *const c_char,
    ) -> ObjCBool;
    pub fn class_addIvar(
        cls: Class,
        name: *const c_char,
        size: usize,
        alignment: u8,
        types: *const c_char,
    ) -> ObjCBool;
    pub fn object_getInstanceVariable(
        obj: id,
        name: *const c_char,
        out_value: *mut *mut c_void,
    ) -> *mut c_void;
    pub fn object_setInstanceVariable(
        obj: id,
        name: *const c_char,
        value: *mut c_void,
    ) -> *mut c_void;
    pub fn sel_registerName(name: *const c_char) -> SEL;
    pub fn objc_msgSend();

    // CoreFoundation
    pub static kCFAllocatorDefault: CFAllocatorRef;
    pub static kCFTypeDictionaryKeyCallBacks: c_void;
    pub static kCFTypeDictionaryValueCallBacks: c_void;
    pub static kCFRunLoopDefaultMode: CFStringRef;

    pub fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    pub fn CFRelease(cf: CFTypeRef);
    pub fn CFGetTypeID(cf: CFTypeRef) -> usize;
    pub fn CFArrayGetCount(the_array: CFArrayRef) -> CFIndex;
    pub fn CFArrayGetValueAtIndex(the_array: CFArrayRef, idx: CFIndex) -> *const c_void;
    pub fn CFDictionaryCreateMutable(
        allocator: CFAllocatorRef,
        capacity: CFIndex,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFMutableDictionaryRef;
    pub fn CFDictionarySetValue(
        the_dict: CFMutableDictionaryRef,
        key: *const c_void,
        value: *const c_void,
    );
    pub fn CFDictionaryGetValue(the_dict: CFDictionaryRef, key: *const c_void) -> *const c_void;
    pub fn CFStringCreateWithCString(
        alloc: CFAllocatorRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    pub fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: CFIndex,
        encoding: u32,
    ) -> Boolean;
    pub fn CFStringGetTypeID() -> usize;
    pub fn CFNumberCreate(
        allocator: CFAllocatorRef,
        the_type: CFIndex,
        value_ptr: *const c_void,
    ) -> CFNumberRef;
    pub fn CFNumberGetValue(
        number: CFNumberRef,
        the_type: CFIndex,
        value_ptr: *mut c_void,
    ) -> Boolean;
    pub fn CFNumberGetTypeID() -> usize;
    pub fn CFDataGetLength(the_data: CFDataRef) -> CFIndex;
    pub fn CFDataGetBytePtr(the_data: CFDataRef) -> *const u8;
    pub fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    pub fn CFRunLoopRunInMode(
        mode: CFStringRef,
        seconds: c_double,
        return_after_source_handled: Boolean,
    ) -> i32;

    // IOHIDEventSystemClient (SPI in IOKit.framework)
    pub fn IOHIDEventSystemClientCreate(allocator: CFAllocatorRef) -> *mut c_void;
    pub fn IOHIDEventSystemClientSetMatching(
        client: *mut c_void,
        matching: CFDictionaryRef,
    ) -> c_int;
    pub fn IOHIDEventSystemClientCopyServices(client: *mut c_void) -> CFArrayRef;
    pub fn IOHIDServiceClientCopyEvent(
        service: *const c_void,
        event_type: i64,
        matching: i32,
        options: i64,
    ) -> *mut c_void;
    pub fn IOHIDServiceClientCopyProperty(
        service: *const c_void,
        key: CFStringRef,
    ) -> CFTypeRef;
    pub fn IOHIDEventGetFloatValue(event: *const c_void, field: u32) -> f64;
    pub fn IOHIDEventGetIntegerValue(event: *const c_void, field: u32) -> i64;

    // IOKit Registry & IOHIDDevice (spank / AppleSPUHIDDriver style)
    pub static kIOMainPortDefault: u32;
    pub fn IOServiceMatching(name: *const c_char) -> CFMutableDictionaryRef;
    pub fn IOServiceGetMatchingServices(
        main_port: u32,
        matching: CFDictionaryRef,
        existing: *mut u32,
    ) -> c_int;
    pub fn IOIteratorNext(iterator: u32) -> u32;
    pub fn IOObjectRelease(object: u32) -> c_int;
    pub fn IORegistryEntryCreateCFProperty(
        entry: u32,
        key: CFStringRef,
        allocator: CFAllocatorRef,
        options: u32,
    ) -> CFTypeRef;
    pub fn IORegistryEntrySetCFProperty(
        entry: u32,
        property_name: CFStringRef,
        property: CFTypeRef,
    ) -> c_int;
    pub fn IOHIDDeviceCreate(allocator: CFAllocatorRef, service: u32) -> *mut c_void;

    // IOHIDManager (public IOKit HID)
    pub fn IOHIDCheckAccess(request_type: u32) -> u32;
    pub fn IOHIDRequestAccess(request_type: u32) -> Boolean;
    pub fn IOHIDManagerCreate(allocator: CFAllocatorRef, options: u32) -> *mut c_void;
    pub fn IOHIDManagerSetDeviceMatching(manager: *mut c_void, matching: CFDictionaryRef);
    pub fn IOHIDManagerOpen(manager: *mut c_void, options: u32) -> c_int;
    pub fn IOHIDManagerClose(manager: *mut c_void, options: u32) -> c_int;
    pub fn IOHIDManagerScheduleWithRunLoop(
        manager: *mut c_void,
        run_loop: CFRunLoopRef,
        run_loop_mode: CFStringRef,
    );
    pub fn IOHIDManagerCopyDevices(manager: *mut c_void) -> *const c_void; // CFSetRef
    pub fn CFSetGetCount(the_set: *const c_void) -> CFIndex;
    pub fn CFSetGetValues(the_set: *const c_void, values: *mut *const c_void);
    pub fn IOHIDDeviceOpen(device: *mut c_void, options: u32) -> c_int;
    pub fn IOHIDDeviceClose(device: *mut c_void, options: u32) -> c_int;
    pub fn IOHIDDeviceSetProperty(
        device: *mut c_void,
        key: CFStringRef,
        property: CFTypeRef,
    ) -> Boolean;
    pub fn IOHIDDeviceGetProperty(device: *mut c_void, key: CFStringRef) -> CFTypeRef;
    pub fn IOHIDDeviceRegisterInputReportCallback(
        device: *mut c_void,
        report: *mut u8,
        report_length: CFIndex,
        callback: extern "C" fn(
            context: *mut c_void,
            result: c_int,
            sender: *mut c_void,
            report_type: c_int,
            report_id: u32,
            report: *const u8,
            report_length: CFIndex,
        ),
        context: *mut c_void,
    );
    pub fn IOHIDDeviceScheduleWithRunLoop(
        device: *mut c_void,
        run_loop: CFRunLoopRef,
        run_loop_mode: CFStringRef,
    );

    // Power Sources (public IOKit)
    pub fn IOPSCopyPowerSourcesInfo() -> CFTypeRef;
    pub fn IOPSCopyPowerSourcesList(blob: CFTypeRef) -> CFArrayRef;
    pub fn IOPSGetPowerSourceDescription(blob: CFTypeRef, ps: CFTypeRef) -> CFDictionaryRef;

    // CoreGraphics drawing helpers
    pub fn CGContextSetRGBFillColor(ctx: *mut c_void, r: CGFloat, g: CGFloat, b: CGFloat, a: CGFloat);
    pub fn CGContextSetRGBStrokeColor(ctx: *mut c_void, r: CGFloat, g: CGFloat, b: CGFloat, a: CGFloat);
    pub fn CGContextSetLineWidth(ctx: *mut c_void, width: CGFloat);
    pub fn CGContextSetLineCap(ctx: *mut c_void, cap: c_int);
    pub fn CGContextSetLineJoin(ctx: *mut c_void, join: c_int);
    pub fn CGContextFillRect(ctx: *mut c_void, rect: CGRect);
    pub fn CGContextFillEllipseInRect(ctx: *mut c_void, rect: CGRect);
    pub fn CGContextStrokeEllipseInRect(ctx: *mut c_void, rect: CGRect);
    pub fn CGContextBeginPath(ctx: *mut c_void);
    pub fn CGContextMoveToPoint(ctx: *mut c_void, x: CGFloat, y: CGFloat);
    pub fn CGContextAddLineToPoint(ctx: *mut c_void, x: CGFloat, y: CGFloat);
    pub fn CGContextAddQuadCurveToPoint(
        ctx: *mut c_void,
        cpx: CGFloat,
        cpy: CGFloat,
        x: CGFloat,
        y: CGFloat,
    );
    pub fn CGContextAddArc(
        ctx: *mut c_void,
        x: CGFloat,
        y: CGFloat,
        radius: CGFloat,
        start_angle: CGFloat,
        end_angle: CGFloat,
        clockwise: c_int,
    );
    pub fn CGContextClosePath(ctx: *mut c_void);
    pub fn CGContextFillPath(ctx: *mut c_void);
    pub fn CGContextStrokePath(ctx: *mut c_void);
    pub fn CGContextSaveGState(ctx: *mut c_void);
    pub fn CGContextRestoreGState(ctx: *mut c_void);
    pub fn CGContextTranslateCTM(ctx: *mut c_void, tx: CGFloat, ty: CGFloat);
    pub fn CGContextRotateCTM(ctx: *mut c_void, angle: CGFloat);
    pub fn CGContextScaleCTM(ctx: *mut c_void, sx: CGFloat, sy: CGFloat);

    // AudioToolbox AudioQueue
    pub fn AudioQueueNewInput(
        in_format: *const AudioStreamBasicDescription,
        in_callback_proc: extern "C" fn(
            in_user_data: *mut c_void,
            in_aq: *mut c_void,
            in_buffer: *mut AudioQueueBuffer,
            in_start_time: *const c_void,
            in_num_packets: u32,
            in_packet_desc: *const c_void,
        ),
        in_user_data: *mut c_void,
        in_callback_run_loop: CFRunLoopRef,
        in_callback_run_loop_mode: CFStringRef,
        in_flags: u32,
        out_aq: *mut *mut c_void,
    ) -> i32;
    pub fn AudioQueueAllocateBuffer(
        in_aq: *mut c_void,
        in_buffer_byte_size: u32,
        out_buffer: *mut *mut AudioQueueBuffer,
    ) -> i32;
    pub fn AudioQueueEnqueueBuffer(
        in_aq: *mut c_void,
        in_buffer: *mut AudioQueueBuffer,
        in_num_packet_descs: u32,
        in_packet_descs: *const c_void,
    ) -> i32;
    pub fn AudioQueueStart(in_aq: *mut c_void, in_start_time: *const c_void) -> i32;
    pub fn AudioQueueStop(in_aq: *mut c_void, in_immediate: Boolean) -> i32;
    pub fn AudioQueueDispose(in_aq: *mut c_void, in_immediate: Boolean) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AudioStreamBasicDescription {
    pub m_sample_rate: f64,
    pub m_format_id: u32,
    pub m_format_flags: u32,
    pub m_bytes_per_packet: u32,
    pub m_frames_per_packet: u32,
    pub m_bytes_per_frame: u32,
    pub m_channels_per_frame: u32,
    pub m_bits_per_channel: u32,
    pub m_reserved: u32,
}

#[repr(C)]
pub struct AudioQueueBuffer {
    pub m_audio_data_bytes_capacity: u32,
    pub m_audio_data: *mut c_void,
    pub m_audio_data_byte_size: u32,
    pub m_user_data: *mut c_void,
    pub m_packet_description_capacity: u32,
    pub m_packet_descriptions: *mut c_void,
    pub m_packet_description_count: u32,
}

// Helper utilities

#[inline]
pub unsafe fn sel(name: &str) -> SEL {
    let c = CString::new(name).expect("sel name");
    sel_registerName(c.as_ptr())
}

#[inline]
pub unsafe fn cls(name: &str) -> Class {
    let c = CString::new(name).expect("class name");
    objc_getClass(c.as_ptr())
}

#[inline]
pub unsafe fn msg_id(obj: id, s: SEL) -> id {
    let f: unsafe extern "C" fn(id, SEL) -> id = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

#[inline]
pub unsafe fn msg_void(obj: id, s: SEL) {
    let f: unsafe extern "C" fn(id, SEL) = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

#[inline]
pub unsafe fn msg_isize(obj: id, s: SEL) -> isize {
    let f: unsafe extern "C" fn(id, SEL) -> isize = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

#[inline]
pub unsafe fn msg_usize(obj: id, s: SEL) -> usize {
    let f: unsafe extern "C" fn(id, SEL) -> usize = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

#[inline]
pub unsafe fn msg_bool(obj: id, s: SEL) -> bool {
    let f: unsafe extern "C" fn(id, SEL) -> ObjCBool = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s) != 0
}

#[inline]
pub unsafe fn msg_id_id(obj: id, s: SEL, a: id) -> id {
    let f: unsafe extern "C" fn(id, SEL, id) -> id = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s, a)
}

#[inline]
pub unsafe fn msg_void_id(obj: id, s: SEL, a: id) {
    let f: unsafe extern "C" fn(id, SEL, id) = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s, a)
}

#[inline]
pub unsafe fn msg_void_bool(obj: id, s: SEL, a: ObjCBool) {
    let f: unsafe extern "C" fn(id, SEL, ObjCBool) = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s, a)
}

#[inline]
pub unsafe fn msg_void_isize(obj: id, s: SEL, a: isize) {
    let f: unsafe extern "C" fn(id, SEL, isize) = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s, a)
}

#[inline]
pub unsafe fn msg_void_usize(obj: id, s: SEL, a: usize) {
    let f: unsafe extern "C" fn(id, SEL, usize) = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s, a)
}

#[inline]
pub unsafe fn msg_void_f64(obj: id, s: SEL, a: f64) {
    let f: unsafe extern "C" fn(id, SEL, f64) = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s, a)
}

#[inline]
pub unsafe fn msg_rect(obj: id, s: SEL) -> CGRect {
    let f: unsafe extern "C" fn(id, SEL) -> CGRect = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

#[inline]
pub unsafe fn msg_point(obj: id, s: SEL) -> CGPoint {
    let f: unsafe extern "C" fn(id, SEL) -> CGPoint = std::mem::transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

#[inline]
pub unsafe fn nsstring(s: &str) -> id {
    let c = CString::new(s).unwrap_or_else(|_| CString::new("").unwrap());
    let ns_str_cls = cls("NSString");
    let f: unsafe extern "C" fn(Class, SEL, *const c_char) -> id =
        std::mem::transmute(objc_msgSend as *const c_void);
    f(ns_str_cls, sel("stringWithUTF8String:"), c.as_ptr())
}

#[inline]
pub unsafe fn nsstring_to_string(obj: id) -> Option<String> {
    if obj.is_null() {
        return None;
    }
    let f: unsafe extern "C" fn(id, SEL) -> *const c_char =
        std::mem::transmute(objc_msgSend as *const c_void);
    let ptr = f(obj, sel("UTF8String"));
    if ptr.is_null() {
        None
    } else {
        Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
    }
}

#[inline]
pub unsafe fn cfstring(s: &str) -> CFStringRef {
    let c = CString::new(s).unwrap_or_else(|_| CString::new("").unwrap());
    CFStringCreateWithCString(kCFAllocatorDefault, c.as_ptr(), kCFStringEncodingUTF8)
}

#[inline]
pub unsafe fn cfstring_to_string(s: CFStringRef) -> Option<String> {
    if s.is_null() || CFGetTypeID(s) != CFStringGetTypeID() {
        return None;
    }
    let mut buf = [0u8; 512];
    let ok = CFStringGetCString(
        s,
        buf.as_mut_ptr() as *mut c_char,
        buf.len() as CFIndex,
        kCFStringEncodingUTF8,
    );
    if ok != 0 {
        let cstr = CStr::from_ptr(buf.as_ptr() as *const c_char);
        Some(cstr.to_string_lossy().into_owned())
    } else {
        None
    }
}

#[inline]
pub unsafe fn cfnumber_i32(val: i32) -> CFNumberRef {
    CFNumberCreate(
        kCFAllocatorDefault,
        kCFNumberSInt32Type,
        (&val as *const i32) as *const c_void,
    )
}

#[inline]
pub unsafe fn cfnumber_to_f64(num: CFTypeRef) -> Option<f64> {
    if num.is_null() || CFGetTypeID(num) != CFNumberGetTypeID() {
        return None;
    }
    let mut out: f64 = 0.0;
    if CFNumberGetValue(num, kCFNumberFloat64Type, (&mut out as *mut f64) as *mut c_void) != 0 {
        Some(out)
    } else {
        None
    }
}

#[inline]
pub unsafe fn cf_matching_dict(usage_page: i32, usage: i32) -> CFMutableDictionaryRef {
    let dict = CFDictionaryCreateMutable(
        kCFAllocatorDefault,
        2,
        &kCFTypeDictionaryKeyCallBacks as *const c_void,
        &kCFTypeDictionaryValueCallBacks as *const c_void,
    );
    let k_page = cfstring("PrimaryUsagePage");
    let k_usage = cfstring("PrimaryUsage");
    let v_page = cfnumber_i32(usage_page);
    let v_usage = cfnumber_i32(usage);
    CFDictionarySetValue(dict, k_page, v_page);
    CFDictionarySetValue(dict, k_usage, v_usage);
    CFRelease(k_page);
    CFRelease(k_usage);
    CFRelease(v_page);
    CFRelease(v_usage);
    dict
}

/// Helper to read Mac CPU usage percentage across all cores using Mach host_processor_info.
pub struct CpuLoadSampler {
    prev_ticks: Option<[u64; 4]>,
}

impl CpuLoadSampler {
    pub fn new() -> Self {
        Self { prev_ticks: None }
    }

    #[allow(deprecated)]
    pub fn sample_percent(&mut self) -> f32 {
        unsafe {
            let mut num_cpus: libc::natural_t = 0;
            let mut cpu_info: *mut libc::integer_t = std::ptr::null_mut();
            let mut num_cpu_info: libc::mach_msg_type_number_t = 0;
            let host = libc::mach_host_self();
            let kr = libc::host_processor_info(
                host,
                libc::PROCESSOR_CPU_LOAD_INFO,
                &mut num_cpus,
                &mut cpu_info,
                &mut num_cpu_info,
            );
            if kr != libc::KERN_SUCCESS || cpu_info.is_null() {
                return 0.0;
            }
            let mut totals = [0u64; 4];
            let states = libc::CPU_STATE_MAX as usize; // 4: USER, SYSTEM, IDLE, NICE
            for i in 0..(num_cpus as usize) {
                let base = i * states;
                for s in 0..4 {
                    let v = *cpu_info.add(base + s);
                    totals[s] += v.max(0) as u64;
                }
            }
            let size = (num_cpu_info as usize) * std::mem::size_of::<libc::integer_t>();
            libc::vm_deallocate(libc::mach_task_self(), cpu_info as libc::vm_address_t, size);

            let pct = if let Some(prev) = self.prev_ticks {
                let du = totals[0].saturating_sub(prev[0]);
                let ds = totals[1].saturating_sub(prev[1]);
                let di = totals[2].saturating_sub(prev[2]);
                let dn = totals[3].saturating_sub(prev[3]);
                let total = du + ds + di + dn;
                if total == 0 {
                    0.0
                } else {
                    ((du + ds + dn) as f32 / total as f32) * 100.0
                }
            } else {
                0.0
            };
            self.prev_ticks = Some(totals);
            pct
        }
    }
}
