//! Native callback adapters contain C++ exceptions before returning to Rust.
use std::ffi::{c_char, c_void};
use crate::plugins::NppData;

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
