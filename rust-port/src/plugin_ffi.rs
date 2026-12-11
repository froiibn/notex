//! Calls into plugin and external lexer DLLs that stop a C++ exception the
//! callee throws before it reaches NoteX, as `catch (...)` did in the former
//! native adapter: the call reports failure (0) and the last error becomes
//! `ERROR_UNHANDLED_EXCEPTION`. Other structured exceptions (access
//! violations and the like) still propagate; this is an ABI guard, not a
//! sandbox.
//!
//! On x64 the guard is a small assembly frame with a structured exception
//! handler. C++ exceptions from MSVC (0xE06D7363) and from GCC/MinGW
//! (0x20474343) are both SEH exceptions there; the handler unwinds to the
//! frame with `RtlUnwindEx`, which runs the destructors of the frames in
//! between. ARM64 still uses the native adapter until its guard can be
//! validated on that hardware.
use crate::plugins::NppData;
use std::ffi::{c_char, c_void};

#[cfg(target_arch = "aarch64")]
unsafe extern "C" {
    pub fn notex_plugin_unicode(callback: *const c_void, value: *mut i32) -> i32;
    pub fn notex_plugin_name(callback: *const c_void, value: *mut *const u16) -> i32;
    pub fn notex_plugin_info(callback: *const c_void, data: NppData) -> i32;
    pub fn notex_plugin_functions(callback: *const c_void, count: *mut i32, value: *mut *mut c_void) -> i32;
    pub fn notex_plugin_command(callback: *const c_void) -> i32;
    pub fn notex_plugin_notify(callback: *const c_void, event: *mut c_void) -> i32;
    pub fn notex_plugin_message(callback: *const c_void, message: u32, w: usize, l: isize) -> i32;
    pub fn notex_external_count(callback: *const c_void, value: *mut i32) -> i32;
    pub fn notex_external_name(callback: *const c_void, index: u32, name: *mut c_char, capacity: i32) -> i32;
    pub fn notex_external_create(callback: *const c_void, name: *const c_char, lexer: *mut *mut c_void) -> i32;
}

#[cfg(target_arch = "x86_64")]
pub use guarded::*;

#[cfg(target_arch = "x86_64")]
mod guarded {
    use super::*;
    use windows_sys::Win32::Foundation::{ERROR_UNHANDLED_EXCEPTION, SetLastError};

    const MSVC_CPP_EXCEPTION: u32 = 0xE06D_7363;
    const GCC_CPP_EXCEPTION: u32 = 0x2047_4343;
    const EXCEPTION_UNWIND: u32 = 0x66; // unwinding | exit unwind | target unwind
    const EXCEPTION_CONTINUE_SEARCH: i32 = 1;

    #[repr(C)]
    struct ExceptionRecord {
        code: u32,
        flags: u32,
        record: *mut ExceptionRecord,
        address: *mut c_void,
        parameters: u32,
        information: [usize; 15],
    }

    #[repr(C)]
    struct DispatcherContext {
        control_pc: u64,
        image_base: u64,
        function_entry: *mut c_void,
        establisher_frame: u64,
        target_ip: u64,
        context_record: *mut c_void,
        language_handler: *mut c_void,
        handler_data: *mut c_void,
        history_table: *mut c_void,
        scope_index: u32,
        fill0: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn RtlUnwindEx(
            target_frame: *mut c_void,
            target_ip: *mut c_void,
            record: *mut ExceptionRecord,
            return_value: *mut c_void,
            context: *mut c_void,
            history: *mut c_void,
        );
        fn OutputDebugStringA(text: *const u8);
    }

    type Body = unsafe extern "C-unwind" fn(*mut c_void);

    unsafe extern "C-unwind" {
        /// Calls `body(data)`; 1 when it returns, 0 when a C++ exception was stopped.
        fn notex_seh_guard(body: Body, data: *mut c_void) -> i32;
    }
    unsafe extern "C" {
        static notex_seh_guard_caught: u8;
    }

    // The frame reserves the 32-byte home area plus alignment. The handler
    // unwinds to `notex_seh_guard_caught` with RAX = 0, restoring RSP to the
    // establisher frame (after the prologue) and the nonvolatile registers.
    std::arch::global_asm!(
        ".text",
        ".globl notex_seh_guard",
        ".globl notex_seh_guard_caught",
        ".def notex_seh_guard; .scl 2; .type 32; .endef",
        ".p2align 4",
        ".seh_proc notex_seh_guard",
        "notex_seh_guard:",
        "    sub rsp, 40",
        "    .seh_stackalloc 40",
        "    .seh_endprologue",
        "    .seh_handler notex_seh_guard_handler, @except",
        "    mov rax, rcx",
        "    mov rcx, rdx",
        "    call rax",
        "    mov eax, 1",
        "    nop",
        "notex_seh_guard_caught:",
        "    add rsp, 40",
        "    ret",
        ".seh_endproc",
    );

    #[unsafe(no_mangle)]
    unsafe extern "system" fn notex_seh_guard_handler(
        record: *mut ExceptionRecord,
        frame: *mut c_void,
        context: *mut c_void,
        dispatcher: *mut DispatcherContext,
    ) -> i32 {
        let (code, flags) = unsafe { ((*record).code, (*record).flags) };
        if flags & EXCEPTION_UNWIND == 0 && matches!(code, MSVC_CPP_EXCEPTION | GCC_CPP_EXCEPTION) {
            unsafe {
                RtlUnwindEx(
                    frame,
                    (&raw const notex_seh_guard_caught).cast_mut().cast(),
                    record,
                    std::ptr::null_mut(),
                    context,
                    (*dispatcher).history_table,
                );
            }
        }
        EXCEPTION_CONTINUE_SEARCH
    }

    /// Runs `call`, stopping a C++ exception it raises.
    fn guarded<F: FnMut()>(name: &str, mut call: F) -> i32 {
        unsafe extern "C-unwind" fn body<F: FnMut()>(data: *mut c_void) {
            unsafe { (*data.cast::<F>())() }
        }
        let completed = unsafe { notex_seh_guard(body::<F>, (&raw mut call).cast()) };
        if completed == 0 {
            let mut text = format!("notex: native plugin exception in {name}\n").into_bytes();
            text.push(0);
            unsafe {
                OutputDebugStringA(text.as_ptr());
                SetLastError(ERROR_UNHANDLED_EXCEPTION);
            }
        }
        completed
    }

    pub unsafe fn notex_plugin_unicode(callback: *const c_void, value: *mut i32) -> i32 {
        let callback: unsafe extern "C-unwind" fn() -> i32 = unsafe { std::mem::transmute(callback) };
        guarded("isUnicode", || unsafe { *value = callback() })
    }
    pub unsafe fn notex_plugin_name(callback: *const c_void, value: *mut *const u16) -> i32 {
        let callback: unsafe extern "C-unwind" fn() -> *const u16 = unsafe { std::mem::transmute(callback) };
        guarded("getName", || unsafe { *value = callback() })
    }
    pub unsafe fn notex_plugin_info(callback: *const c_void, data: NppData) -> i32 {
        let callback: unsafe extern "C-unwind" fn(NppData) = unsafe { std::mem::transmute(callback) };
        guarded("setInfo", || unsafe { callback(data) })
    }
    pub unsafe fn notex_plugin_functions(callback: *const c_void, count: *mut i32, value: *mut *mut c_void) -> i32 {
        let callback: unsafe extern "C-unwind" fn(*mut i32) -> *mut c_void = unsafe { std::mem::transmute(callback) };
        guarded("getFuncsArray", || unsafe { *value = callback(count) })
    }
    pub unsafe fn notex_plugin_command(callback: *const c_void) -> i32 {
        let callback: unsafe extern "C-unwind" fn() = unsafe { std::mem::transmute(callback) };
        guarded("command", || unsafe { callback() })
    }
    pub unsafe fn notex_plugin_notify(callback: *const c_void, event: *mut c_void) -> i32 {
        let callback: unsafe extern "C-unwind" fn(*mut c_void) = unsafe { std::mem::transmute(callback) };
        guarded("beNotified", || unsafe { callback(event) })
    }
    pub unsafe fn notex_plugin_message(callback: *const c_void, message: u32, w: usize, l: isize) -> i32 {
        let callback: unsafe extern "C-unwind" fn(u32, usize, isize) -> isize = unsafe { std::mem::transmute(callback) };
        guarded("messageProc", || unsafe {
            callback(message, w, l);
        })
    }
    pub unsafe fn notex_external_count(callback: *const c_void, value: *mut i32) -> i32 {
        let callback: unsafe extern "system-unwind" fn() -> i32 = unsafe { std::mem::transmute(callback) };
        guarded("GetLexerCount", || unsafe { *value = callback() })
    }
    pub unsafe fn notex_external_name(callback: *const c_void, index: u32, name: *mut c_char, capacity: i32) -> i32 {
        let callback: unsafe extern "system-unwind" fn(u32, *mut c_char, i32) = unsafe { std::mem::transmute(callback) };
        guarded("GetLexerName", || unsafe { callback(index, name, capacity) })
    }
    pub unsafe fn notex_external_create(callback: *const c_void, name: *const c_char, lexer: *mut *mut c_void) -> i32 {
        let callback: unsafe extern "system-unwind" fn(*const c_char) -> *mut c_void = unsafe { std::mem::transmute(callback) };
        guarded("CreateLexer", || unsafe { *lexer = callback(name) })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[link(name = "kernel32")]
        unsafe extern "system-unwind" {
            fn RaiseException(code: u32, flags: u32, count: u32, arguments: *const usize);
        }

        unsafe extern "C-unwind" fn throws_msvc() -> i32 {
            unsafe { RaiseException(MSVC_CPP_EXCEPTION, 1, 0, std::ptr::null()) };
            7
        }
        unsafe extern "C-unwind" fn throws_gcc() -> i32 {
            unsafe { RaiseException(GCC_CPP_EXCEPTION, 1, 0, std::ptr::null()) };
            7
        }
        unsafe extern "C-unwind" fn returns() -> i32 {
            5
        }

        struct Dropped<'a>(&'a mut bool);
        impl Drop for Dropped<'_> {
            fn drop(&mut self) {
                *self.0 = true;
            }
        }

        #[test]
        fn stops_cpp_exceptions_and_runs_cleanups() {
            let mut value = 0;
            assert_eq!(unsafe { notex_plugin_unicode(returns as *const c_void, &mut value) }, 1);
            assert_eq!(value, 5);
            for thrower in [throws_msvc as unsafe extern "C-unwind" fn() -> i32, throws_gcc] {
                value = 0;
                assert_eq!(unsafe { notex_plugin_unicode(thrower as *const c_void, &mut value) }, 0);
                assert_eq!(value, 0);
            }
            let mut cleaned = false;
            let completed = guarded("test", || {
                let _guard = Dropped(&mut cleaned);
                unsafe { throws_msvc() };
            });
            assert_eq!(completed, 0);
            // MSVC frames run cleanups for any exception being unwound. libgcc
            // runs them only for real GCC exceptions, which a test cannot raise
            // without a C++ throw, so MinGW checks only that the call stops.
            if cfg!(target_env = "msvc") {
                assert!(cleaned, "frames between the throw and the guard run their cleanups");
            }
            // The guard leaves nonvolatile state intact for repeated use.
            for _ in 0..1000 {
                assert_eq!(unsafe { notex_plugin_unicode(throws_gcc as *const c_void, &mut value) }, 0);
            }
        }
    }
}
