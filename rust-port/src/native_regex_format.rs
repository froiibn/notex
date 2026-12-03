//! Boost format_all replacement syntax evaluated in Rust over native captures.
//! Syntax contract: boost/regex/v5/regex_format.hpp (Boost Software License 1.0).
use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Capture {
    pub data: *const u16,
    pub length: usize,
    pub matched: bool,
    pub number: i32,
}
pub type Query =
    unsafe extern "C" fn(*mut c_void, u32, i32, *const u16, usize, *mut Capture) -> bool;
struct Output(Vec<u16>);
#[derive(Clone, Copy)]
enum State {
    Copy,
    NextLower,
    NextUpper,
    Lower,
    Upper,
    None,
}
struct Formatter<'a> {
    text: &'a [u16],
    position: usize,
    state: State,
    restore: State,
    conditional: bool,
    wide: bool,
    context: *mut c_void,
    query: Query,
    output: Vec<u16>,
}
impl Formatter<'_> {
    fn current(&self) -> u16 {
        self.text.get(self.position).copied().unwrap_or(0)
    }
    fn query(&mut self, operation: u32, index: i32, name: &[u16]) -> Result<Capture, ()> {
        let mut out = Capture {
            data: std::ptr::null(),
            length: 0,
            matched: false,
            number: -1,
        };
        if unsafe {
            (self.query)(
                self.context,
                operation,
                index,
                name.as_ptr(),
                name.len(),
                &mut out,
            )
        } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn put(&mut self, mut value: u16) -> Result<(), ()> {
        let upper = match self.state {
            State::None => return Ok(()),
            State::NextLower => {
                self.state = self.restore;
                Some(false)
            }
            State::NextUpper => {
                self.state = self.restore;
                Some(true)
            }
            State::Lower => Some(false),
            State::Upper => Some(true),
            _ => None,
        };
        if let Some(upper) = upper {
            value = self
                .query(5, (i32::from(value) << 1) | i32::from(upper), &[])?
                .number as u16;
        }
        self.output
            .push(if self.wide { value } else { value & 0xff });
        Ok(())
    }
    fn sub(&mut self, operation: u32, index: i32, name: &[u16]) -> Result<(), ()> {
        let capture = self.query(operation, index, name)?;
        // Native scratch storage can be replaced by the case-conversion callback.
        let units = if capture.length == 0 {
            Vec::new()
        } else {
            if capture.data.is_null() {
                return Err(());
            }
            unsafe { std::slice::from_raw_parts(capture.data, capture.length) }.to_vec()
        };
        for unit in units {
            self.put(unit)?;
        }
        Ok(())
    }
    fn last(&mut self) -> Result<(), ()> {
        let size = self.query(3, 0, &[])?.number;
        self.sub(0, if size > 1 { size - 1 } else { 1 }, &[])
    }
    fn number(&mut self, end: usize, base: u32) -> i32 {
        let start = self.position;
        let limit = i64::MAX as u64 / u64::from(base);
        let mut value = 0_u64;
        while self.position < end {
            let ch = self.current();
            let digit = match ch {
                48..=57 => u32::from(ch - 48),
                65..=70 => u32::from(ch - 65 + 10),
                97..=102 => u32::from(ch - 97 + 10),
                _ => break,
            };
            if digit >= base {
                break;
            }
            value = value * u64::from(base) + u64::from(digit);
            self.position += 1;
            if value > limit {
                return -1;
            }
        }
        if self.position == start {
            -1
        } else {
            value as i32
        }
    }
    fn verb(&mut self, brace: bool) -> Result<bool, ()> {
        if self.position == self.text.len() {
            return Ok(false);
        }
        if brace && self.current() == b'^' as u16 {
            self.position += 1;
        }
        for (name, operation, index) in [
            ("MATCH", 0, 0),
            ("PREMATCH", 0, -1),
            ("POSTMATCH", 0, -2),
            ("LAST_PAREN_MATCH", 4, 0),
            ("LAST_SUBMATCH_RESULT", 0, -3),
            ("^N", 0, -3),
        ] {
            let units: Vec<u16> = name.encode_utf16().collect();
            if self.text[self.position..].starts_with(&units) {
                self.position += units.len();
                if brace {
                    if self.position < self.text.len() && self.current() == b'}' as u16 {
                        self.position += 1;
                    } else {
                        self.position -= units.len();
                        return Ok(false);
                    }
                }
                if operation == 4 {
                    self.last()?
                } else {
                    self.sub(operation, index, &[])?
                }
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn perl(&mut self) -> Result<(), ()> {
        self.position += 1;
        if self.position == self.text.len() {
            return self.put(b'$' as u16);
        }
        let saved = self.position;
        match self.current() {
            38 => {
                self.position += 1;
                self.sub(0, 0, &[])
            }
            96 => {
                self.position += 1;
                self.sub(0, -1, &[])
            }
            39 => {
                self.position += 1;
                self.sub(0, -2, &[])
            }
            36 => {
                self.position += 1;
                self.put(b'$' as u16)
            }
            43 => {
                self.position += 1;
                if self.position < self.text.len() && self.current() == b'{' as u16 {
                    self.position += 1;
                    let base = self.position;
                    while self.position < self.text.len() && self.current() != b'}' as u16 {
                        self.position += 1;
                    }
                    if self.position < self.text.len() {
                        let name = self.text[base..self.position].to_vec();
                        self.position += 1;
                        return self.sub(1, 0, &name);
                    }
                    self.position = base - 1;
                }
                self.last()
            }
            _ => {
                let brace = self.current() == b'{' as u16;
                if brace {
                    self.position += 1;
                }
                let value = self.number(self.text.len(), 10);
                if value < 0
                    || (brace
                        && (self.position == self.text.len() || self.current() != b'}' as u16))
                {
                    if !self.verb(brace)? {
                        self.position = saved - 1;
                        self.put(b'$' as u16)?;
                        self.position += 1;
                    }
                    return Ok(());
                }
                self.sub(0, value, &[])?;
                if brace {
                    self.position += 1;
                }
                Ok(())
            }
        }
    }
    fn escape(&mut self) -> Result<(), ()> {
        let slash = self.position;
        self.position += 1;
        if self.position == self.text.len() {
            return self.put(b'\\' as u16);
        }
        match self.current() {
            97 | 102 | 110 | 114 | 116 | 118 => {
                let value = match self.current() {
                    97 => 7,
                    102 => 12,
                    110 => 10,
                    114 => 13,
                    116 => 9,
                    _ => 11,
                };
                self.position += 1;
                self.put(value)
            }
            101 => {
                self.position += 1;
                self.put(27)
            }
            99 => {
                self.position += 1;
                if self.position == self.text.len() {
                    return self.put(b'c' as u16);
                }
                let value = self.current();
                self.position += 1;
                self.put(if self.wide {
                    value % 32
                } else {
                    ((value as u8 as i8 as i32) % 32) as u8 as u16
                })
            }
            120 => {
                self.position += 1;
                if self.position == self.text.len() {
                    return self.put(b'x' as u16);
                }
                if self.current() == b'{' as u16 {
                    self.position += 1;
                    let value = self.number(self.text.len(), 16);
                    if value < 0 {
                        self.put(b'x' as u16)?;
                        return self.put(b'{' as u16);
                    }
                    if self.position == self.text.len() || self.current() != b'}' as u16 {
                        self.position = slash + 2;
                        return self.put(b'x' as u16);
                    }
                    self.position += 1;
                    self.put(value as u16)
                } else {
                    let value = self.number((self.position + 2).min(self.text.len()), 16);
                    if value < 0 {
                        self.put(b'x' as u16)
                    } else {
                        self.put(value as u16)
                    }
                }
            }
            108 => {
                self.position += 1;
                self.restore = self.state;
                self.state = State::NextLower;
                Ok(())
            }
            117 => {
                self.position += 1;
                self.restore = self.state;
                self.state = State::NextUpper;
                Ok(())
            }
            76 => {
                self.position += 1;
                self.state = State::Lower;
                Ok(())
            }
            85 => {
                self.position += 1;
                self.state = State::Upper;
                Ok(())
            }
            69 => {
                self.position += 1;
                self.state = State::Copy;
                Ok(())
            }
            _ => {
                let value = self.number((self.position + 1).min(self.text.len()), 10);
                if value > 0 {
                    self.sub(0, value, &[])
                } else if value == 0 {
                    self.position -= 1;
                    let octal = self.number((self.position + 4).min(self.text.len()), 8);
                    self.put(octal as u16)
                } else {
                    let value = self.current();
                    self.position += 1;
                    self.put(value)
                }
            }
        }
    }
    fn until_end(&mut self, mut depth: u32) -> Result<(), ()> {
        loop {
            depth += 1;
            self.all(depth)?;
            if self.position == self.text.len() || self.current() == b')' as u16 {
                return Ok(());
            }
            let value = self.current();
            self.position += 1;
            self.put(value)?;
            if self.position == self.text.len() {
                return Ok(());
            }
        }
    }
    fn condition(&mut self, depth: u32) -> Result<(), ()> {
        if self.position == self.text.len() {
            return self.put(b'?' as u16);
        }
        
        let value = if self.current() == b'{' as u16 {
            let base = self.position;
            self.position += 1;
            let mut parsed = self.number(self.text.len(), 10);
            if parsed < 0 {
                while self.position < self.text.len() && self.current() != b'}' as u16 {
                    self.position += 1;
                }
                parsed = self
                    .query(2, 0, &self.text[base + 1..self.position])?
                    .number;
            }
            if parsed < 0 || self.current() != b'}' as u16 {
                self.position = base;
                return self.put(b'?' as u16);
            }
            self.position += 1;
            parsed
        } else {
            self.number((self.position + 2).min(self.text.len()), 10)
        };
        if value < 0 {
            return self.put(b'?' as u16);
        }
        if self.query(0, value, &[])?.matched {
            self.conditional = true;
            self.all(depth + 1)?;
            self.conditional = false;
            if self.position < self.text.len() && self.current() == b':' as u16 {
                self.position += 1;
                let saved = self.state;
                self.state = State::None;
                self.until_end(depth + 1)?;
                self.state = saved;
            }
        } else {
            let saved = self.state;
            self.state = State::None;
            self.conditional = true;
            self.all(depth + 1)?;
            self.conditional = false;
            self.state = saved;
            if self.position < self.text.len() && self.current() == b':' as u16 {
                self.position += 1;
                self.until_end(depth + 1)?;
            }
        }
        Ok(())
    }
    fn all(&mut self, depth: u32) -> Result<(), ()> {
        while self.position < self.text.len() {
            match self.current() {
                92 => self.escape()?,
                40 if depth < 100 => {
                    self.position += 1;
                    let saved = self.conditional;
                    self.conditional = false;
                    self.until_end(depth)?;
                    self.conditional = saved;
                    if self.position == self.text.len() {
                        return Ok(());
                    }
                    self.position += 1;
                }
                41 => return Ok(()),
                58 if self.conditional => return Ok(()),
                63 if depth < 100 => {
                    self.position += 1;
                    self.condition(depth)?;
                }
                36 => self.perl()?,
                _ => {
                    let value = self.current();
                    self.position += 1;
                    self.put(value)?;
                }
            }
        }
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_format(
    text: *const u16,
    length: usize,
    wide: bool,
    context: *mut c_void,
    query: Query,
    result: *mut Capture,
) -> *mut c_void {
    let input = if length == 0 {
        &[]
    } else {
        if text.is_null() {
            return std::ptr::null_mut();
        }
        unsafe { std::slice::from_raw_parts(text, length) }
    };
    let mut formatter = Formatter {
        text: input,
        position: 0,
        state: State::Copy,
        restore: State::Copy,
        conditional: false,
        wide,
        context,
        query,
        output: Vec::new(),
    };
    if formatter.all(0).is_err() {
        return std::ptr::null_mut();
    }
    let owner = Box::new(Output(formatter.output));
    if let Some(result) = unsafe { result.as_mut() } {
        *result = Capture {
            data: owner.0.as_ptr(),
            length: owner.0.len(),
            matched: true,
            number: 0,
        };
    }
    Box::into_raw(owner).cast()
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_format_drop(owner: *mut c_void) {
    if !owner.is_null() {
        drop(unsafe { Box::from_raw(owner.cast::<Output>()) });
    }
}
