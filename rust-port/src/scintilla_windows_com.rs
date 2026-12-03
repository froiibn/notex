//! Windows COM interface selection and adapter failure/status mapping.
#[repr(C)]
struct Guid {
    first: u32,
    second: u16,
    third: u16,
    last: [u8; 8],
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_com_select(guid: *const Guid, enumerator: bool) -> i32 {
    let g = unsafe { &*guid };
    if g.second != 0 || g.third != 0 || g.last != [0xc0, 0, 0, 0, 0, 0, 0, 0x46] {
        return 0;
    }
    if enumerator {
        if g.first == 0 || g.first == 0x103 {
            1
        } else {
            0
        }
    } else {
        match g.first {
            0 | 0x122 => 1,
            0x121 => 2,
            0x10e => 3,
            _ => 0,
        }
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_com_enum_get(direction: u32) -> bool {
    direction == 1
}
#[repr(C)]
struct Failure {
    status: i32,
    result: i32,
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_com_failure(allocation: bool) -> Failure {
    if allocation {
        Failure {
            status: 2,
            result: 0x8007000eu32 as i32,
        }
    } else {
        Failure {
            status: 1,
            result: 0x80004005u32 as i32,
        }
    }
}
