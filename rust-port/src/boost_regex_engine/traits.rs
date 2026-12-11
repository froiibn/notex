//! Native locale/character primitives used by the Rust matching algorithm.
//! MSVC mirrors w32_regex_traits; GNU mirrors the default classic CRT facet.
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetUserDefaultLCID() -> u32;
    fn GetStringTypeExA(
        locale: u32,
        kind: u32,
        text: *const u8,
        count: i32,
        types: *mut u16,
    ) -> i32;
    fn GetStringTypeExW(
        locale: u32,
        kind: u32,
        text: *const u16,
        count: i32,
        types: *mut u16,
    ) -> i32;
    fn LCMapStringA(
        locale: u32,
        flags: u32,
        text: *const u8,
        count: i32,
        result: *mut u8,
        capacity: i32,
    ) -> i32;
    fn LCMapStringW(
        locale: u32,
        flags: u32,
        text: *const u16,
        count: i32,
        result: *mut u16,
        capacity: i32,
    ) -> i32;
}
unsafe extern "C" {
    fn _isctype(value: i32, mask: i32) -> i32;
    fn iswctype(value: u16, mask: u16) -> i32;
    fn tolower(value: i32) -> i32;
    fn towlower(value: u16) -> u16;
}
pub(super) struct Traits {
    wide: bool,
    locale: u32,
    narrow_types: [u16; 256],
    narrow_lower: [u8; 256],
}
impl Traits {
    fn primary(&self, text: &[u16]) -> Vec<u8> {
        if !cfg!(target_env = "msvc") {
            return text
                .iter()
                .flat_map(|c| self.lower(*c).to_le_bytes())
                .collect();
        }
        let mut buffer = [0_u16; 128];
        let count = if self.wide {
            unsafe {
                LCMapStringW(
                    self.locale,
                    0x400,
                    text.as_ptr(),
                    text.len() as i32,
                    buffer.as_mut_ptr(),
                    256,
                )
            }
        } else {
            let bytes: Vec<u8> = text.iter().map(|c| *c as u8).collect();
            unsafe {
                LCMapStringA(
                    self.locale,
                    0x400,
                    bytes.as_ptr(),
                    bytes.len() as i32,
                    buffer.as_mut_ptr().cast(),
                    256,
                )
            }
        };
        if count <= 0 {
            return text
                .iter()
                .flat_map(|c| self.lower(*c).to_le_bytes())
                .collect();
        }
        let bytes =
            unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), count as usize) };
        let end = bytes
            .iter()
            .position(|c| *c == 1 || *c == 0)
            .unwrap_or(bytes.len());
        bytes[..end].to_vec()
    }
    pub fn equivalent(&self, a: &[u16], b: &[u16]) -> bool {
        self.primary(a) == self.primary(b)
    }
    pub fn new(wide: bool) -> Self {
        let locale = unsafe { GetUserDefaultLCID() };
        let mut value = Self {
            wide,
            locale,
            narrow_types: [0; 256],
            narrow_lower: std::array::from_fn(|i| i as u8),
        };
        if cfg!(target_env = "msvc") && !wide {
            let bytes: [u8; 256] = std::array::from_fn(|i| i as u8);
            unsafe {
                GetStringTypeExA(
                    locale,
                    1,
                    bytes.as_ptr(),
                    256,
                    value.narrow_types.as_mut_ptr(),
                );
            }
            let count = unsafe {
                LCMapStringA(
                    locale,
                    0x100,
                    bytes.as_ptr(),
                    256,
                    value.narrow_lower.as_mut_ptr(),
                    256,
                )
            };
            if count > 0 && count < 256 {
                for (index, lower) in value.narrow_lower.iter_mut().enumerate().skip(count as usize) {
                    *lower = index as u8;
                }
            }
        }
        value
    }
    fn flags(&self, value: u16) -> u16 {
        if cfg!(target_env = "msvc") {
            if !self.wide {
                return self.narrow_types[usize::from(value & 255)];
            }
            let mut flags = 0;
            unsafe {
                GetStringTypeExW(self.locale, 1, &value, 1, &mut flags);
            }
            flags
        } else {
            let mut flags = 0;
            for mask in [1u16, 2, 4, 8, 16, 32, 64, 128, 256] {
                let yes = if self.wide {
                    unsafe { iswctype(value, mask) }
                } else {
                    unsafe { _isctype(i32::from(value & 255), i32::from(mask)) }
                };
                if yes != 0 {
                    flags |= mask;
                }
            }
            flags
        }
    }
    pub fn lower(&self, value: u16) -> u16 {
        if cfg!(target_env = "msvc") {
            if !self.wide {
                return u16::from(self.narrow_lower[usize::from(value & 255)]);
            }
            let mut output = value;
            if unsafe { LCMapStringW(self.locale, 0x100, &value, 1, &mut output, 1) } == 0 {
                value
            } else {
                output
            }
        } else if self.wide {
            unsafe { towlower(value) }
        } else {
            unsafe { tolower(i32::from(value & 255)) as u8 as u16 }
        }
    }
    pub fn separator(&self, value: u16) -> bool {
        matches!(value, 10 | 13 | 12) || (self.wide && matches!(value, 0x85 | 0x2028 | 0x2029))
    }
    pub fn kind(&self, value: u16, mut mask: u32, case: bool) -> bool {
        // CRT _ALPHA includes upper/lower bits; Win32 C1_ALPHA carries its own
        // bit, with upper/lower implying the same classification.
        if mask & 0x100 != 0 {
            mask |= 3;
        }
        if case && mask & 3 != 0 {
            mask |= 3;
        }
        let flags = u32::from(self.flags(value));
        if mask == 0x8000 {
            return flags & (!0x68 & 0x1ff) != 0 || value == 95;
        }
        if mask == 0x4000 {
            return flags & (!0x20 & 0x1ff) != 0 || value == 95;
        }
        flags & (mask & 0x3ff) != 0
            || mask & 0x400 != 0 && value == 95
            || mask & 0x800 != 0 && value >= 256
            || mask & 0x2000 != 0 && (self.separator(value) || value == 11)
            || mask & 0x1000 != 0 && flags & 8 != 0 && !(self.separator(value) || value == 11)
    }
    pub fn combining(&self, value: u16) -> bool {
        if !self.wide {
            return false;
        }
        // Original Boost is_combining_implementation table, Boost Software License 1.0.
        const RANGES: &[(u16, u16)] = &[
            (0x300, 0x361),
            (0x483, 0x486),
            (0x903, 0x903),
            (0x93e, 0x940),
            (0x949, 0x94c),
            (0x982, 0x983),
            (0x9be, 0x9c0),
            (0x9c7, 0x9cc),
            (0x9d7, 0x9d7),
            (0xa3e, 0xa40),
            (0xa83, 0xa83),
            (0xabe, 0xac0),
            (0xac9, 0xacc),
            (0xb02, 0xb03),
            (0xb3e, 0xb3e),
            (0xb40, 0xb40),
            (0xb47, 0xb4c),
            (0xb57, 0xb57),
            (0xb83, 0xb83),
            (0xbbe, 0xbbf),
            (0xbc1, 0xbcc),
            (0xbd7, 0xbd7),
            (0xc01, 0xc03),
            (0xc41, 0xc44),
            (0xc82, 0xc83),
            (0xcbe, 0xcbe),
            (0xcc0, 0xcc4),
            (0xcc7, 0xccb),
            (0xcd5, 0xcd6),
            (0xd02, 0xd03),
            (0xd3e, 0xd40),
            (0xd46, 0xd4c),
            (0xd57, 0xd57),
            (0xf7f, 0xf7f),
            (0x20d0, 0x20e1),
            (0x3099, 0x309a),
            (0xfe20, 0xfe23),
            (0xffff, 0xffff),
        ];
        RANGES.iter().any(|&(a, b)| value >= a && value <= b)
    }
}
