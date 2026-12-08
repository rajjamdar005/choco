use crate::ffi::*;
use std::ffi::CString;
use std::os::raw::{c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

#[repr(C)]
struct BlockDescriptor {
    reserved: usize,
    size: usize,
}

#[repr(C)]
struct GlobalBlock {
    isa: *const c_void,
    flags: i32,
    reserved: i32,
    invoke: *const c_void,
    descriptor: *const BlockDescriptor,
}

unsafe impl Sync for BlockDescriptor {}
unsafe impl Sync for GlobalBlock {}

extern "C" {
    static _NSConcreteGlobalBlock: c_void;
}

static TOUCH_ID_PET_SUCCESS: AtomicBool = AtomicBool::new(false);
static TOUCH_ID_PROMPT_ACTIVE: AtomicBool = AtomicBool::new(false);

extern "C" fn la_reply_invoke(_block: *const GlobalBlock, success: ObjCBool, _error: id) {
    if success != 0 {
        TOUCH_ID_PET_SUCCESS.store(true, Ordering::SeqCst);
    }
    TOUCH_ID_PROMPT_ACTIVE.store(false, Ordering::SeqCst);
}

static LA_DESC: BlockDescriptor = BlockDescriptor {
    reserved: 0,
    size: std::mem::size_of::<GlobalBlock>(),
};

#[derive(Clone, Debug)]
pub struct TouchReading {
    pub finger_resting: bool,
    pub touch_id_pet_triggered: bool,
    pub touch_id_available: bool,
    pub presence_sensor_live: bool,
    pub status_note: &'static str,
}

struct BiometricProbeState {
    presence_live: AtomicBool,
    bk_handle: *mut c_void,
    bk_manager: *mut c_void,
    operation: *mut c_void,
    bk_device: *mut c_void,
}

unsafe impl Send for BiometricProbeState {}
unsafe impl Sync for BiometricProbeState {}

static BIOMETRIC_FINGER_DOWN: AtomicBool = AtomicBool::new(false);
static BIOMETRIC_CALLBACK_COUNT: AtomicU64 = AtomicU64::new(0);

extern "C" fn bk_presence_changed(
    _self_obj: id,
    _cmd: SEL,
    _op: id,
    presence_state: ObjCBool,
) {
    BIOMETRIC_FINGER_DOWN.store(presence_state != 0, Ordering::SeqCst);
    BIOMETRIC_CALLBACK_COUNT.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn bk_status_message(_self_obj: id, _cmd: SEL, status: u32) {
    // BiometricKit statusMessage codes:
    // 63 (0x3f) / 1013 = finger placed on sensor; 64 (0x40) / 1014 = finger removed
    match status {
        63 | 1013 | 1 => {
            BIOMETRIC_FINGER_DOWN.store(true, Ordering::SeqCst);
            BIOMETRIC_CALLBACK_COUNT.fetch_add(1, Ordering::SeqCst);
        }
        64 | 1014 | 2 => {
            BIOMETRIC_FINGER_DOWN.store(false, Ordering::SeqCst);
            BIOMETRIC_CALLBACK_COUNT.fetch_add(1, Ordering::SeqCst);
        }
        _ => {}
    }
}

extern "C" fn bk_status_message_client(
    _self_obj: id,
    _cmd: SEL,
    status: u32,
    _client: usize,
) {
    bk_status_message(_self_obj, _cmd, status);
}

extern "C" fn bk_button_pressed(_self_obj: id, _cmd: SEL, pressed: ObjCBool) {
    BIOMETRIC_FINGER_DOWN.store(pressed != 0, Ordering::SeqCst);
    BIOMETRIC_CALLBACK_COUNT.fetch_add(1, Ordering::SeqCst);
}

pub struct TouchReader {
    probe: BiometricProbeState,
    touch_id_available: bool,
}

unsafe impl Send for TouchReader {}

impl TouchReader {
    pub fn new() -> Self {
        let touch_id_available = Self::check_la_biometrics();
        let probe = Self::try_init_biometric_kit();
        Self {
            probe,
            touch_id_available,
        }
    }

    fn check_la_biometrics() -> bool {
        unsafe {
            let pool = msg_id(msg_id(cls("NSAutoreleasePool") as id, sel("alloc")), sel("init"));
            let la_cls = cls("LAContext");
            if la_cls.is_null() {
                msg_void(pool, sel("drain"));
                return false;
            }
            let ctx = msg_id(msg_id(la_cls as id, sel("alloc")), sel("init"));
            if ctx.is_null() {
                msg_void(pool, sel("drain"));
                return false;
            }
            let f: unsafe extern "C" fn(id, SEL, NSInteger, *mut id) -> ObjCBool =
                std::mem::transmute(objc_msgSend as *const c_void);
            let mut err: id = std::ptr::null_mut();
            let can = f(ctx, sel("canEvaluatePolicy:error:"), 1, &mut err) != 0;
            msg_void(ctx, sel("release"));
            msg_void(pool, sel("drain"));
            can
        }
    }

    unsafe fn ensure_delegate_instance() -> id {
        let del_cls_name = CString::new("MacPetBKDelegate").unwrap();
        let mut del_cls = objc_getClass(del_cls_name.as_ptr());
        if del_cls.is_null() {
            del_cls = objc_allocateClassPair(cls("NSObject"), del_cls_name.as_ptr(), 0);
            let t_pres = CString::new("v@:@c").unwrap();
            let t_stat = CString::new("v@:I").unwrap();
            let t_stat_cli = CString::new("v@:IQ").unwrap();
            let t_btn = CString::new("v@:c").unwrap();
            class_addMethod(
                del_cls,
                sel("homeButtonPressed:"),
                bk_button_pressed as *const c_void,
                t_btn.as_ptr(),
            );
            class_addMethod(
                del_cls,
                sel("operation:presenceStateChanged:"),
                bk_presence_changed as *const c_void,
                t_pres.as_ptr(),
            );
            class_addMethod(
                del_cls,
                sel("statusMessage:"),
                bk_status_message as *const c_void,
                t_stat.as_ptr(),
            );
            class_addMethod(
                del_cls,
                sel("statusMessage:client:"),
                bk_status_message_client as *const c_void,
                t_stat_cli.as_ptr(),
            );
            class_addMethod(
                del_cls,
                sel("touchIDButtonPressed:client:"),
                bk_button_pressed as *const c_void,
                t_stat_cli.as_ptr(),
            );
            objc_registerClassPair(del_cls);
        }
        msg_id(msg_id(del_cls as id, sel("alloc")), sel("init"))
    }

    fn try_init_biometric_kit() -> BiometricProbeState {
        unsafe {
            let path = CString::new(
                "/System/Library/PrivateFrameworks/BiometricKit.framework/BiometricKit",
            )
            .unwrap();
            let handle = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY);
            if handle.is_null() {
                return BiometricProbeState {
                    presence_live: AtomicBool::new(false),
                    bk_handle: std::ptr::null_mut(),
                    bk_manager: std::ptr::null_mut(),
                    operation: std::ptr::null_mut(),
                    bk_device: std::ptr::null_mut(),
                };
            }

            let pool = msg_id(msg_id(cls("NSAutoreleasePool") as id, sel("alloc")), sel("init"));
            let del = Self::ensure_delegate_instance();
            let mut live = false;
            let mut op_retained: *mut c_void = std::ptr::null_mut();
            let mut dev_retained: *mut c_void = std::ptr::null_mut();
            let mut mgr_retained: *mut c_void = std::ptr::null_mut();

            // 1. Try modern BKDeviceTouchID + BKPresenceDetectOperation
            let mgr_cls = cls("BKDeviceManager");
            if !mgr_cls.is_null() {
                let devs = msg_id(mgr_cls as id, sel("availableDevices"));
                if !devs.is_null() {
                    let count = msg_usize(devs, sel("count"));
                    let touch_cls = cls("BKDeviceTouchID");
                    for i in 0..count {
                        let f_idx: unsafe extern "C" fn(id, SEL, usize) -> id =
                            std::mem::transmute(objc_msgSend as *const c_void);
                        let desc = f_idx(devs, sel("objectAtIndex:"), i);
                        if desc.is_null() || touch_cls.is_null() {
                            continue;
                        }
                        let mut err: id = std::ptr::null_mut();
                        let f_dev: unsafe extern "C" fn(Class, SEL, id, *mut id) -> id =
                            std::mem::transmute(objc_msgSend as *const c_void);
                        let dev = f_dev(touch_cls, sel("deviceWithDescriptor:error:"), desc, &mut err);
                        if dev.is_null() {
                            continue;
                        }
                        let f_bg: unsafe extern "C" fn(id, SEL, ObjCBool, *mut id) -> ObjCBool =
                            std::mem::transmute(objc_msgSend as *const c_void);
                        let _ = f_bg(dev, sel("enableBackgroundFingerDetection:error:"), YES, &mut err);

                        let f_op: unsafe extern "C" fn(id, SEL, *mut id) -> id =
                            std::mem::transmute(objc_msgSend as *const c_void);
                        let op = f_op(dev, sel("createPresenceDetectOperationWithError:"), &mut err);
                        if !op.is_null() {
                            msg_void_id(op, sel("setDelegate:"), del);
                            let f_start: unsafe extern "C" fn(id, SEL, *mut id) -> ObjCBool =
                                std::mem::transmute(objc_msgSend as *const c_void);
                            if f_start(op, sel("startWithError:"), &mut err) != 0 {
                                msg_id(op, sel("retain"));
                                msg_id(dev, sel("retain"));
                                op_retained = op;
                                dev_retained = dev;
                                live = true;
                                break;
                            }
                        }
                    }
                }
            }

            // 2. Also attach to [BiometricKit manager] for isFingerOn / statusMessage
            let bk_cls = cls("BiometricKit");
            if !bk_cls.is_null() {
                let bk = msg_id(bk_cls as id, sel("manager"));
                if !bk.is_null() && msg_bool(bk, sel("isTouchIDCapable")) {
                    msg_void_id(bk, sel("setDelegate:"), del);
                    msg_void_bool(bk, sel("enableBackgroundFdet:"), YES);
                    let f_det: unsafe extern "C" fn(id, SEL, id) -> c_int =
                        std::mem::transmute(objc_msgSend as *const c_void);
                    let rc = f_det(bk, sel("detectPresenceWithOptions:"), std::ptr::null_mut());
                    if rc == 0 {
                        live = true;
                    }
                    msg_id(bk, sel("retain"));
                    mgr_retained = bk;
                }
            }

            msg_void(pool, sel("drain"));
            BiometricProbeState {
                presence_live: AtomicBool::new(live),
                bk_handle: handle,
                bk_manager: mgr_retained,
                operation: op_retained,
                bk_device: dev_retained,
            }
        }
    }

    /// Triggers an asynchronous Touch ID verification via LocalAuthentication so touching
    /// the Touch ID sensor gives MacPet a verified "headpat" boost!
    pub fn trigger_touch_id_prompt(&self) -> bool {
        if !self.touch_id_available {
            return false;
        }
        if TOUCH_ID_PROMPT_ACTIVE
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return false;
        }

        std::thread::Builder::new()
            .name("macpet-touchid".into())
            .spawn(|| unsafe {
                let pool = msg_id(msg_id(cls("NSAutoreleasePool") as id, sel("alloc")), sel("init"));
                let la_cls = cls("LAContext");
                if la_cls.is_null() {
                    TOUCH_ID_PROMPT_ACTIVE.store(false, Ordering::SeqCst);
                    msg_void(pool, sel("drain"));
                    return;
                }
                let ctx = msg_id(msg_id(la_cls as id, sel("alloc")), sel("init"));
                let reason = nsstring("Rest your finger on Touch ID to pet MacPet!");

                let block = Arc::new(GlobalBlock {
                    isa: &_NSConcreteGlobalBlock as *const c_void,
                    flags: 1 << 28,
                    reserved: 0,
                    invoke: la_reply_invoke as *const c_void,
                    descriptor: &LA_DESC as *const BlockDescriptor,
                });

                let f_eval: unsafe extern "C" fn(id, SEL, NSInteger, id, *const GlobalBlock) =
                    std::mem::transmute(objc_msgSend as *const c_void);
                f_eval(
                    ctx,
                    sel("evaluatePolicy:localizedReason:reply:"),
                    1,
                    reason,
                    Arc::as_ptr(&block),
                );

                for _ in 0..120 {
                    if !TOUCH_ID_PROMPT_ACTIVE.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                TOUCH_ID_PROMPT_ACTIVE.store(false, Ordering::SeqCst);
                msg_void(ctx, sel("release"));
                msg_void(pool, sel("drain"));
            })
            .is_ok()
    }

    pub fn read(&self) -> TouchReading {
        let mut presence_live = self.probe.presence_live.load(Ordering::SeqCst);
        let mut finger_resting = BIOMETRIC_FINGER_DOWN.load(Ordering::SeqCst);

        // Poll direct capacitive finger state if BiometricKit manager / operation is active
        unsafe {
            if !self.probe.bk_manager.is_null() {
                if msg_bool(self.probe.bk_manager, sel("isFingerOn")) {
                    finger_resting = true;
                    presence_live = true;
                }
            }
            if !self.probe.operation.is_null() {
                let f_up: unsafe extern "C" fn(id, SEL, *mut id) -> ObjCBool =
                    std::mem::transmute(objc_msgSend as *const c_void);
                let mut err: id = std::ptr::null_mut();
                if f_up(self.probe.operation, sel("userPresentWithError:"), &mut err) != 0 {
                    finger_resting = true;
                    presence_live = true;
                }
            }
        }

        let touch_id_pet_triggered = TOUCH_ID_PET_SUCCESS.swap(false, Ordering::SeqCst);

        let status_note = if presence_live {
            "Live capacitive Touch ID presence"
        } else if self.touch_id_available {
            "Touch ID ready (T for Auth Pet, rub cursor to pet)"
        } else {
            "Rub cursor or press P to pet"
        };

        TouchReading {
            finger_resting,
            touch_id_pet_triggered,
            touch_id_available: self.touch_id_available,
            presence_sensor_live: presence_live,
            status_note,
        }
    }
}

impl Drop for TouchReader {
    fn drop(&mut self) {
        unsafe {
            if !self.probe.operation.is_null() {
                msg_void(self.probe.operation, sel("cancel"));
                msg_void(self.probe.operation, sel("release"));
            }
            if !self.probe.bk_device.is_null() {
                msg_void(self.probe.bk_device, sel("release"));
            }
            if !self.probe.bk_manager.is_null() {
                msg_void(self.probe.bk_manager, sel("cancel"));
                msg_void(self.probe.bk_manager, sel("release"));
            }
            if !self.probe.bk_handle.is_null() {
                libc::dlclose(self.probe.bk_handle);
            }
        }
    }
}
