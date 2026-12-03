//! Byte/style interleaving and text-range output, preserving native buffers.
use std::ffi::c_void;
#[repr(C)]
pub struct Frame {
    pub text: *mut u8,
    pub length: usize,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            text: std::ptr::null_mut(),
            length: 0,
        }
    }
}
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Frame, *mut isize) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
    frame: Frame,
}
impl Editor {
    fn q(&mut self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, &mut self.frame, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn add(&mut self, input: *const u8, length: isize) -> Result<(), ()> {
        let count = length / 2;
        self.q(0, count, 0)?;
        let text = self.frame.text;
        for index in 0..count {
            unsafe { *text.add(index as usize) = *input.add(index as usize * 2) };
        }
        let inserted = self.q(1, 0, 0)?;
        // Document insertion can re-enter and change the caller's input buffer.
        // Read style bytes only after that callback; retain no borrowed Rust slice.
        for index in 0..count {
            unsafe { *text.add(index as usize) = *input.add(index as usize * 2 + 1) };
        }
        self.q(2, 0, 0)?;
        self.q(3, count, 0)?;
        let caret = self.q(4, 0, 0)?;
        self.q(5, caret + inserted, 0)?;
        Ok(())
    }
    fn read(&mut self, kind: u32, output: *mut u8, start: isize, end: isize) -> Result<isize, ()> {
        if kind == 0 {
            let mut place = 0isize;
            for position in start..end {
                let byte = self.q(0, position, 0)? as u8;
                unsafe { *output.wrapping_offset(place) = byte };
                place = place.wrapping_add(1);
                let style = self.q(1, position, 0)? as u8;
                unsafe { *output.wrapping_offset(place) = style };
                place = place.wrapping_add(1);
            }
            unsafe {
                *output.wrapping_offset(place) = 0;
                *output.wrapping_offset(place.wrapping_add(1)) = 0;
            }
            Ok(place)
        } else {
            let end = if end == -1 { self.q(10, 0, 0)? } else { end };
            let length = end - start;
            self.q(11, start, length)?;
            unsafe {
                *output.wrapping_offset(length) = 0;
            }
            Ok(length)
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_add_styled(
    context: *mut c_void,
    input: *const u8,
    length: isize,
    callback: Callback,
) {
    let _ = Editor {
        context,
        callback,
        frame: Frame::default(),
    }
    .add(input, length);
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_read_text(
    context: *mut c_void,
    kind: u32,
    output: *mut u8,
    start: isize,
    end: isize,
    callback: Callback,
) -> isize {
    Editor {
        context,
        callback,
        frame: Frame::default(),
    }
    .read(kind, output, start, end)
    .unwrap_or(0)
}
