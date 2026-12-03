// Two-probe cache for native Scintilla font measurements.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_char, c_int, c_uint, c_void};
use std::mem::size_of;
use std::slice;
use std::sync::Mutex;

const MAX_CACHED_LENGTH: usize = 40;

struct Entry {
    style: u16,
    clock: u16,
    len: u8,
    unicode: bool,
    storage: Box<[f64]>,
}

impl Entry {
    fn new(style: c_uint, clock: u16, unicode: bool, text: &[u8], positions: &[f64]) -> Self {
        let len = text.len();
        let mut storage = vec![0.0; len + len.div_ceil(size_of::<f64>())].into_boxed_slice();
        storage[..len].copy_from_slice(positions);
        // Store the byte key after the widths in the same allocation.
        let key = unsafe { slice::from_raw_parts_mut(storage[len..].as_mut_ptr().cast(), len) };
        key.copy_from_slice(text);
        Self {
            style: style as u16,
            clock,
            len: len as u8,
            unicode,
            storage,
        }
    }

    unsafe fn retrieve(
        &self,
        style: c_uint,
        unicode: bool,
        text: &[u8],
        positions: *mut f64,
    ) -> bool {
        let len = usize::from(self.len);
        if c_uint::from(self.style) != style || self.unicode != unicode || len != text.len() {
            return false;
        }
        let key = unsafe { slice::from_raw_parts(self.storage[len..].as_ptr().cast::<u8>(), len) };
        if key == text {
            unsafe { positions.copy_from_nonoverlapping(self.storage.as_ptr(), len) };
            return true;
        }
        false
    }
}

struct Cache {
    entries: Vec<Option<Entry>>,
    clock: u16,
}

impl Cache {
    fn new(size: usize) -> Self {
        let mut cache = Self {
            entries: Vec::new(),
            clock: 1,
        };
        cache.entries.resize_with(size, || None);
        cache
    }

    fn clear(&mut self) {
        if self.clock != 1 {
            self.entries.fill_with(|| None);
        }
        self.clock = 1;
    }

    fn select_slot(&self, hash: usize, mut retrieve: impl FnMut(&Entry) -> bool) -> Option<usize> {
        let size = self.entries.len();
        let first = hash % size;
        let second = hash.wrapping_mul(37) % size;
        let older = match (&self.entries[first], &self.entries[second]) {
            (Some(a), _) if retrieve(a) => return None,
            (_, Some(b)) if retrieve(b) => return None,
            (Some(a), Some(b)) if a.clock > b.clock => second,
            (Some(_), None) => second,
            _ => first,
        };
        Some(older)
    }

    fn store(&mut self, slot: usize, style: c_uint, unicode: bool, text: &[u8], positions: &[f64]) {
        if slot >= self.entries.len() {
            return;
        }
        self.clock += 1;
        if self.clock > 60_000 {
            for entry in self.entries.iter_mut().flatten() {
                entry.clock = 1;
            }
            self.clock = 2;
        }
        self.entries[slot] = Some(Entry::new(style, self.clock, unicode, text, positions));
    }
}

type WidthCache = Mutex<Cache>;

#[repr(C)]
struct Request {
    text: *const c_char,
    length: usize,
    positions: *mut f64,
    style: c_uint,
    unicode: bool,
    monospace: bool,
    monospace_width: f64,
}

#[repr(C)]
struct Operations {
    hash: unsafe extern "C" fn(*const c_char, usize, c_uint, bool) -> usize,
    measure: unsafe extern "C" fn(*mut c_void, *const Request) -> bool,
}

#[unsafe(no_mangle)]
extern "C" fn notex_position_cache_create(size: usize) -> *mut WidthCache {
    Box::into_raw(Box::new(Mutex::new(Cache::new(size))))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_position_cache_destroy(cache: *mut WidthCache) {
    drop(unsafe { Box::from_raw(cache) });
}

#[unsafe(no_mangle)]
extern "C" fn notex_position_cache_clear(cache: &WidthCache) {
    cache.lock().unwrap().clear();
}

#[unsafe(no_mangle)]
extern "C" fn notex_position_cache_resize(cache: &WidthCache, size: usize) -> c_int {
    let mut cache = cache.lock().unwrap();
    cache.clear();
    if size > isize::MAX as usize / size_of::<Option<Entry>>() {
        return 1;
    }
    let additional = size.saturating_sub(cache.entries.len());
    if cache.entries.try_reserve_exact(additional).is_err() {
        return 2;
    }
    cache.entries.resize_with(size, || None);
    0
}

#[unsafe(no_mangle)]
extern "C" fn notex_position_cache_size(cache: &WidthCache) -> usize {
    cache.lock().unwrap().entries.len()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_position_cache_measure(
    cache: &WidthCache,
    request: &Request,
    context: *mut c_void,
    ops: &Operations,
) {
    let Request {
        text,
        length,
        positions,
        style,
        unicode,
        monospace,
        monospace_width,
    } = *request;
    let bytes = if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(text.cast(), length) }
    };
    if monospace && bytes.iter().all(|byte| (b' '..=b'~').contains(byte)) {
        for index in 0..length {
            unsafe {
                positions
                    .add(index)
                    .write(monospace_width * (index + 1) as f64)
            };
        }
        return;
    }
    let mut slot = None;
    if (1..MAX_CACHED_LENGTH).contains(&length) {
        let locked = cache.lock().unwrap();
        if !locked.entries.is_empty() {
            let hash = unsafe { (ops.hash)(text, length, style, unicode) };
            let selected = locked.select_slot(hash, |entry| unsafe {
                entry.retrieve(style, unicode, bytes, positions)
            });
            match selected {
                None => return,
                Some(selected) => slot = Some(selected),
            }
        }
    }
    // Platform measurement may be slow or fail. Keep it outside the lock.
    if !unsafe { (ops.measure)(context, request) } {
        return;
    }
    if let Some(slot) = slot {
        let output = unsafe { slice::from_raw_parts(positions, length) };
        cache
            .lock()
            .unwrap()
            .store(slot, style, unicode, bytes, output);
    }
}
