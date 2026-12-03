//! Lexilla OptionSet storage and policy. C++ keeps typed member-pointer access.
use std::{
    collections::{BTreeMap, HashMap},
    ffi::{CStr, c_char, c_void},
    mem::MaybeUninit,
    sync::{Mutex, MutexGuard, OnceLock},
};

#[derive(Clone)]
struct OptionValue {
    kind: i32,
    // Member pointers can contain native padding. Copy, never interpret it.
    member: Vec<MaybeUninit<u8>>,
    description: Vec<u8>,
    value: Vec<u8>,
}
#[derive(Clone)]
struct Options {
    entries: BTreeMap<Vec<u8>, OptionValue>,
    names: Vec<u8>,
    words: Vec<u8>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            names: vec![0],
            words: vec![0],
        }
    }
}

fn registry() -> MutexGuard<'static, HashMap<usize, Options>> {
    static REGISTRY: OnceLock<Mutex<HashMap<usize, Options>>> = OnceLock::new();
    REGISTRY
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}
unsafe fn text<'a>(value: *const c_char) -> &'a [u8] {
    if value.is_null() {
        &[]
    } else {
        unsafe { CStr::from_ptr(value) }.to_bytes()
    }
}
fn terminated(bytes: &[u8]) -> Vec<u8> {
    let mut value = Vec::with_capacity(bytes.len() + 1);
    value.extend_from_slice(bytes);
    value.push(0);
    value
}

#[unsafe(no_mangle)]
extern "C" fn notex_options_construct(owner: *const c_void) {
    registry().insert(owner as usize, Options::default());
}
#[unsafe(no_mangle)]
extern "C" fn notex_options_drop(owner: *const c_void) {
    registry().remove(&(owner as usize));
}
#[unsafe(no_mangle)]
extern "C" fn notex_options_copy(destination: *const c_void, source: *const c_void) {
    if destination == source {
        return;
    }
    let mut sets = registry();
    let copy = sets.get(&(source as usize)).cloned().unwrap_or_default();
    sets.insert(destination as usize, copy);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_options_define(
    owner: *const c_void,
    name: *const c_char,
    kind: i32,
    member: *const MaybeUninit<u8>,
    member_size: usize,
    description: *const u8,
    description_size: usize,
) {
    // Inputs may borrow this set's previously returned strings. Snapshot before
    // changing any entry or the registration-order list.
    let name = unsafe { text(name) }.to_vec();
    let description = if description_size == 0 {
        vec![0]
    } else {
        terminated(unsafe { std::slice::from_raw_parts(description, description_size) })
    };
    let member = if member_size == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(member, member_size) }.to_vec()
    };
    let mut sets = registry();
    let set = sets.entry(owner as usize).or_default();
    set.entries.insert(
        name.clone(),
        OptionValue {
            kind,
            member,
            description,
            value: vec![0],
        },
    );
    set.names.pop();
    if !set.names.is_empty() {
        set.names.push(b'\n');
    }
    set.names.extend_from_slice(&name);
    set.names.push(0);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_options_query(
    owner: *const c_void,
    name: *const c_char,
    query: u32,
) -> *const c_char {
    let sets = registry();
    let Some(set) = sets.get(&(owner as usize)) else {
        return if query == 2 {
            std::ptr::null()
        } else {
            c"".as_ptr()
        };
    };
    match query {
        0 => set.names.as_ptr().cast(),
        3 => set.words.as_ptr().cast(),
        1 | 2 => set.entries.get(unsafe { text(name) }).map_or(
            if query == 2 {
                std::ptr::null()
            } else {
                c"".as_ptr()
            },
            |entry| {
                if query == 1 {
                    entry.description.as_ptr().cast()
                } else {
                    entry.value.as_ptr().cast()
                }
            },
        ),
        _ => c"".as_ptr(),
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_options_type(owner: *const c_void, name: *const c_char) -> i32 {
    registry()
        .get(&(owner as usize))
        .and_then(|set| set.entries.get(unsafe { text(name) }))
        .map_or(0, |entry| entry.kind)
}

#[repr(C)]
pub struct Prepared {
    kind: i32,
    number: i32,
    member: *const MaybeUninit<u8>,
    member_size: usize,
    value: *const c_char,
    length: usize,
}
unsafe extern "C" {
    fn atoi(value: *const c_char) -> i32;
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_options_prepare(
    owner: *const c_void,
    name: *const c_char,
    value: *const c_char,
    output: *mut Prepared,
) -> bool {
    let mut sets = registry();
    let key = unsafe { text(name) }.to_vec();
    // Unknown properties must not inspect the value pointer.
    let Some(kind) = sets
        .get(&(owner as usize))
        .and_then(|set| set.entries.get(&key))
        .map(|entry| entry.kind)
    else {
        return false;
    };
    let candidate = terminated(unsafe { text(value) });
    let number = if kind == 0 || kind == 1 {
        let parsed = unsafe { atoi(candidate.as_ptr().cast()) };
        if kind == 0 {
            i32::from(parsed != 0)
        } else {
            parsed
        }
    } else {
        0
    };
    let entry = sets
        .get_mut(&(owner as usize))
        .and_then(|set| set.entries.get_mut(&key))
        .expect("looked-up option remains registered");
    // Preserve raw text even when the native typed value will remain unchanged.
    entry.value = candidate;
    if let Some(output) = unsafe { output.as_mut() } {
        *output = Prepared {
            kind: entry.kind,
            number,
            member: entry.member.as_ptr(),
            member_size: entry.member.len(),
            value: entry.value.as_ptr().cast(),
            length: entry.value.len() - 1,
        };
    }
    true
}
#[unsafe(no_mangle)]
extern "C" fn notex_options_number_changed(current: i32, candidate: i32) -> bool {
    current != candidate
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_options_string_changed(
    current: *const u8,
    length: usize,
    candidate: *const u8,
    candidate_length: usize,
) -> bool {
    if length != candidate_length {
        return true;
    }
    length != 0
        && unsafe {
            std::slice::from_raw_parts(current, length)
                != std::slice::from_raw_parts(candidate, length)
        }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_options_words(owner: *const c_void, descriptions: *const *const c_char) {
    let mut words = Vec::new();
    if !descriptions.is_null() {
        let mut index = 0;
        loop {
            let description = unsafe { *descriptions.add(index) };
            if description.is_null() {
                break;
            }
            // OptionSet separates entries by index, including empty first words.
            if index != 0 {
                words.push(b'\n');
            }
            words.extend_from_slice(unsafe { text(description) });
            index += 1;
        }
    }
    words.push(0);
    if let Some(set) = registry().get_mut(&(owner as usize)) {
        set.words = words;
    }
}

// The standalone JoinWordListDescriptions helper has native std::string output.
// Its temporary result uses the same opaque owner protocol as an OptionSet.
#[unsafe(no_mangle)]
extern "C" fn notex_options_live_count() -> usize {
    registry().len()
}
