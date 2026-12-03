//! Default key binding and lookup/order policy. Native std::map is the ABI view.
use std::ffi::c_void;

#[derive(Clone, Copy)]
#[repr(C)]
struct Binding {
    key: i32,
    modifiers: i32,
    message: u32,
}
type ReadBinding = unsafe extern "C" fn(*const c_void, usize, *mut Binding);
type AssignBinding = unsafe extern "C" fn(*mut c_void, *const Binding) -> bool;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_key_map_initialize(
    context: *mut c_void,
    read: ReadBinding,
    assign: AssignBinding,
) {
    let mut index = 0;
    loop {
        let mut binding = Binding {
            key: 0,
            modifiers: 0,
            message: 0,
        };
        unsafe { read(context, index, &mut binding) };
        if binding.key == 0 || !unsafe { assign(context, &binding) } {
            return;
        }
        index += 1;
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_key_map_less(
    key: i32,
    modifiers: i32,
    other_key: i32,
    other_modifiers: i32,
) -> bool {
    (key, modifiers) < (other_key, other_modifiers)
}
#[unsafe(no_mangle)]
extern "C" fn notex_key_map_result(found: bool, message: u32) -> u32 {
    if found { message } else { 0 }
}
