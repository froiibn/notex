//! Line layout cache placement and invalidation; native callbacks own shared pointers.
use std::ffi::c_void;
type Callback = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut isize) -> bool;
struct Cache { context: *mut c_void, callback: Callback }
impl Cache {
    fn call(&self, op: u32, a: isize, b: isize) -> Option<isize> {
        let mut result = 0;
        unsafe { (self.callback)(self.context, op, a, b, &mut result) }.then_some(result)
    }
    fn entry(&self, line: isize) -> Option<isize> {
        Some(match self.call(0, 0, 0)? {
            2 => 1 + (line as usize % (self.call(1, 0, 0)? as usize - 1)) as isize,
            3 => line,
            _ => 0,
        })
    }
    fn allocate(&self, screen: isize, document: isize) -> Option<()> {
        let level = self.call(0, 0, 0)?;
        // Match size_t AlignUp, including its defined wrapping at zero.
        let align = |value: usize| value.wrapping_sub(1).wrapping_div(20).wrapping_add(1).wrapping_mul(20);
        let length = match level { 1 => 1, 2 => align(screen.wrapping_add(1) as usize), 3 => align(document as usize), _ => 0 };
        if length != self.call(1, 0, 0)? as usize {
            self.call(3, 3, 0)?;
            self.call(4, length as isize, 0)?;
            if self.call(0, 0, 0)? == 2 {
                let mut index = 1;
                while index < self.call(1, 0, 0)? {
                    let mut increment = 1;
                    if self.call(5, index, 0)? != 0 {
                        let position = self.entry(self.call(6, index, 0)?)?;
                        if position != index {
                            if self.call(5, position, 0)? != 0 {
                                if self.entry(self.call(6, position, 0)?)? == position {
                                    self.call(7, index, 0)?;
                                } else {
                                    self.call(8, index, position)?;
                                    increment = 0;
                                }
                            } else { self.call(9, position, index)?; }
                        }
                    }
                    index += increment;
                }
            }
        }
        Some(())
    }
    fn invalidate(&self, validity: isize) -> Option<()> {
        if self.call(2, 0, 0)? > validity {
            self.call(3, validity, 0)?;
            let length = self.call(1, 0, 0)?;
            for index in 0..length {
                if self.call(5, index, 0)? != 0 { self.call(10, index, validity)?; }
            }
        }
        Some(())
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_layout_cache(context: *mut c_void, callback: Callback, kind: u32, args: *const isize) -> isize {
    let cache = Cache { context, callback };
    let input = |index| unsafe { *args.add(index) };
    let run = || -> Option<isize> {
        match kind {
            0 => return cache.entry(input(0)),
            1 => cache.allocate(input(0), input(1))?,
            2 => { cache.call(3, 0, 0)?; cache.call(11, 0, 0)?; }
            3 => cache.invalidate(input(0))?,
            4 => {
                if cache.call(0, 0, 0)? != input(0) {
                    cache.call(12, input(0), 0)?;
                    cache.call(3, 0, 0)?;
                    cache.call(11, 0, 0)?;
                }
            }
            5 => {
                cache.allocate(input(4), input(5))?;
                if cache.call(13, 0, 0)? != input(3) {
                    cache.invalidate(1)?;
                    cache.call(14, input(3), 0)?;
                }
                cache.call(3, 3, 0)?;
                let mut position = 0;
                if cache.call(0, 0, 0)? == 2 {
                    if !(cache.call(5, 0, 0)? != 0 && cache.call(6, 0, 0)? == input(0)) {
                        let line_position = cache.entry(input(0))?;
                        if input(0) == input(1) {
                            if cache.call(5, 0, 0)? != 0 {
                                let old_position = cache.entry(cache.call(6, 0, 0)?)?;
                                if line_position == old_position { cache.call(8, 0, old_position)?; }
                                else { cache.call(9, old_position, 0)?; }
                            }
                            if cache.call(5, line_position, 0)? != 0 && cache.call(6, line_position, 0)? == input(0) {
                                cache.call(9, 0, line_position)?;
                            }
                        } else { position = line_position; }
                    }
                } else if cache.call(0, 0, 0)? == 3 { position = input(0); }
                if (position as usize) < cache.call(1, 0, 0)? as usize {
                    if cache.call(5, position, 0)? == 0 || cache.call(15, position, 0)? == 0 {
                        cache.call(16, position, 0)?;
                    }
                    cache.call(17, position, 0)?;
                } else { cache.call(18, 0, 0)?; }
            }
            _ => {}
        }
        Some(0)
    };
    run().unwrap_or(0)
}
