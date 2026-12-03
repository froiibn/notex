//! Complete Document search controller; existing Rust engines perform matching.
use std::ffi::c_void;
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Frame {
    pub left: *const u8,
    pub left_len: usize,
    pub right: *const u8,
    pub total: usize,
    pub folded: *mut u8,
    pub folded_len: usize,
    pub word: bool,
    pub word_start: bool,
    pub case_sensitive: bool,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            left: std::ptr::null(),
            left_len: 0,
            right: std::ptr::null(),
            total: 0,
            folded: std::ptr::null_mut(),
            folded_len: 0,
            word: false,
            word_start: false,
            case_sensitive: false,
        }
    }
}
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Frame, *mut isize) -> bool;
pub type Fold = unsafe extern "C" fn(*mut c_void, *mut u8, usize, *const u8, usize) -> usize;
type WordExact = unsafe extern "C" fn(*mut c_void, isize) -> i32;
type WordFolded = unsafe extern "C" fn(*mut c_void, isize, isize) -> i32;
#[derive(Clone, Copy)]
#[repr(C)]
struct Match {
    position: isize,
    length: isize,
}
unsafe extern "C" {
    fn notex_document_find_exact_forward(
        left: *const u8,
        left_len: usize,
        right: *const u8,
        right_len: usize,
        start: usize,
        limit: usize,
        pattern: *const u8,
        pattern_len: usize,
        context: *mut c_void,
        accept: Option<WordExact>,
    ) -> isize;
    fn notex_document_find_at_boundaries(
        left: *const u8,
        left_len: usize,
        right: *const u8,
        right_len: usize,
        page: i32,
        start: isize,
        end: isize,
        limit: isize,
        forward: bool,
        pattern: *const u8,
        pattern_len: usize,
        context: *mut c_void,
        accept: Option<WordExact>,
    ) -> isize;
    fn notex_document_find_folded_utf8(
        left: *const u8,
        left_len: usize,
        right: *const u8,
        right_len: usize,
        start: isize,
        end: isize,
        limit: isize,
        forward: bool,
        pattern: *const u8,
        pattern_len: usize,
        storage: usize,
        context: *mut c_void,
        fold: Fold,
        accept: Option<WordFolded>,
    ) -> Match;
    fn notex_document_find_folded_legacy(
        left: *const u8,
        left_len: usize,
        right: *const u8,
        right_len: usize,
        page: i32,
        start: isize,
        end: isize,
        limit: isize,
        forward: bool,
        pattern: *const u8,
        pattern_len: usize,
        storage: usize,
        context: *mut c_void,
        fold: Fold,
        accept: Option<WordFolded>,
    ) -> Match;
}
struct Search {
    context: *mut c_void,
    callback: Callback,
    fold: Fold,
    frame: Frame,
    length: isize,
}
impl Search {
    fn q(&mut self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, &mut self.frame, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn find(
        &mut self,
        min: isize,
        max: isize,
        pattern: *const u8,
        flags: i32,
    ) -> Result<isize, ()> {
        if self.q(0, 0, 0)? <= 0 {
            return Ok(min);
        }
        self.frame.case_sensitive = flags & 4 != 0;
        self.frame.word = flags & 2 != 0;
        self.frame.word_start = flags & 0x100000 != 0;
        if flags & 0x200000 != 0 {
            if self.q(1, 0, 0)? == 0 {
                self.q(2, 0, 0)?;
            }
            return self.q(3, min, max);
        }
        let forward = min <= max;
        let increment = if forward { 1 } else { -1 };
        let start = self.q(4, min, increment)?;
        let end = self.q(4, max, increment)?;
        self.length = self.q(0, 0, 0)?;
        let length = self.length;
        let limit = start.max(end);
        let pos = if forward {
            start
        } else {
            self.q(5, start, increment)?
        };
        self.q(6, 0, 0)?;
        let view = self.frame;
        let right_len = view.total - view.left_len;
        let right = if right_len == 0 {
            std::ptr::null()
        } else {
            view.right.wrapping_add(view.left_len)
        };
        let check = self.frame.word || self.frame.word_start;
        // Match callbacks mutate a separate frame; no mutable borrow of this
        // controller is re-entered through a raw pointer during engine calls.
        let mut checks = Search {
            context: self.context,
            callback: self.callback,
            fold: self.fold,
            frame: self.frame,
            length,
        };
        let opaque = &mut checks as *mut Search as *mut c_void;
        if self.frame.case_sensitive {
            let end_search = if start <= end { end - length + 1 } else { end };
            let first = unsafe { *pattern };
            let fast = forward
                && (self.q(7, 0, 0)? == 0
                    || (self.q(7, 0, 0)? == 65001 && !(0x80..=0xbf).contains(&first)));
            return Ok(unsafe {
                if fast {
                    notex_document_find_exact_forward(
                        view.left,
                        view.left_len,
                        right,
                        right_len,
                        pos as usize,
                        limit as usize,
                        pattern,
                        length as usize,
                        opaque,
                        check.then_some(accept_exact),
                    )
                } else {
                    let page = self.q(7, 0, 0)? as i32;
                    notex_document_find_at_boundaries(
                        view.left,
                        view.left_len,
                        right,
                        right_len,
                        page,
                        pos,
                        end_search,
                        limit,
                        forward,
                        pattern,
                        length as usize,
                        opaque,
                        check.then_some(accept_exact),
                    )
                }
            });
        }
        let utf8 = self.q(7, 0, 0)? == 65001;
        let dbcs = if utf8 { false } else { self.q(7, 0, 0)? != 0 };
        let capacity = if utf8 {
            (length.wrapping_add(1)).wrapping_mul(16).wrapping_add(1)
        } else if dbcs {
            (length.wrapping_add(1)).wrapping_mul(8).wrapping_add(1)
        } else {
            length.wrapping_add(1)
        };
        self.q(8, capacity, 0)?;
        let folded_length = self.q(9, length, 0)? as usize;
        let frame = self.frame;
        self.q(11, 0, 0)?;
        let found = unsafe {
            if utf8 {
                notex_document_find_folded_utf8(
                    view.left,
                    view.left_len,
                    right,
                    right_len,
                    pos,
                    end,
                    limit,
                    forward,
                    frame.folded,
                    folded_length,
                    frame.folded_len,
                    opaque,
                    fold_candidate,
                    check.then_some(accept_folded),
                )
            } else {
                let page = self.q(7, 0, 0)? as i32;
                let (end, folded_length) = if dbcs {
                    (end, folded_length)
                } else {
                    (
                        if start <= end { end - length + 1 } else { end },
                        length as usize,
                    )
                };
                notex_document_find_folded_legacy(
                    view.left,
                    view.left_len,
                    right,
                    right_len,
                    page,
                    pos,
                    end,
                    limit,
                    forward,
                    frame.folded,
                    folded_length,
                    frame.folded_len,
                    opaque,
                    fold_candidate,
                    check.then_some(accept_folded),
                )
            }
        };
        if found.position != -1 && (utf8 || dbcs) {
            self.q(10, found.length, 0)?;
        }
        Ok(found.position)
    }
}
unsafe extern "C" fn accept_exact(opaque: *mut c_void, position: isize) -> i32 {
    let search = unsafe { &mut *opaque.cast::<Search>() };
    search
        .q(12, position, search.length)
        .map(|v| v as i32)
        .unwrap_or(-1)
}
unsafe extern "C" fn accept_folded(opaque: *mut c_void, position: isize, length: isize) -> i32 {
    unsafe { &mut *opaque.cast::<Search>() }
        .q(12, position, length)
        .map(|v| v as i32)
        .unwrap_or(-1)
}
unsafe extern "C" fn fold_candidate(
    opaque: *mut c_void,
    output: *mut u8,
    capacity: usize,
    input: *const u8,
    length: usize,
) -> usize {
    let search = unsafe { &mut *opaque.cast::<Search>() };
    unsafe { (search.fold)(search.context, output, capacity, input, length) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_document_find_policy(
    context: *mut c_void,
    min: isize,
    max: isize,
    pattern: *const u8,
    flags: i32,
    callback: Callback,
    fold: Fold,
) -> isize {
    Search {
        context,
        callback,
        fold,
        frame: Frame::default(),
        length: 0,
    }
    .find(min, max, pattern, flags)
    .unwrap_or(-1)
}
