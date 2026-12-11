//! Lexilla's `OptionSet<T>` (lexlib/OptionSet.h): named lexer properties bound
//! to fields of an options structure.
//! Based on Lexilla by Neil Hodgson. See lexilla/License.txt.
use super::accessor::c_atoi;
use std::{
    collections::BTreeMap,
    ffi::{CStr, CString, c_char},
};

pub const SC_TYPE_BOOLEAN: i32 = 0;
pub const SC_TYPE_INTEGER: i32 = 1;
pub const SC_TYPE_STRING: i32 = 2;

pub enum Field<T> {
    Bool(fn(&mut T) -> &mut bool),
    Int(fn(&mut T) -> &mut i32),
    Str(fn(&mut T) -> &mut Vec<u8>),
}

struct Definition<T> {
    field: Field<T>,
    value: CString,
    description: CString,
}

impl<T> Definition<T> {
    fn kind(&self) -> i32 {
        match self.field {
            Field::Bool(_) => SC_TYPE_BOOLEAN,
            Field::Int(_) => SC_TYPE_INTEGER,
            Field::Str(_) => SC_TYPE_STRING,
        }
    }
}

pub struct OptionSet<T> {
    definitions: BTreeMap<Vec<u8>, Definition<T>>,
    names: CString,
    word_lists: CString,
}

impl<T> Default for OptionSet<T> {
    fn default() -> Self {
        Self {
            definitions: BTreeMap::new(),
            names: CString::default(),
            word_lists: CString::default(),
        }
    }
}

fn without_nul(text: &[u8]) -> Vec<u8> {
    text.iter().copied().take_while(|&byte| byte != 0).collect()
}

/// Lexilla's `JoinWordListDescriptions`.
pub fn join_word_list_descriptions(descriptions: &[&CStr]) -> CString {
    let joined = descriptions
        .iter()
        .map(|description| description.to_bytes())
        .collect::<Vec<_>>()
        .join(&b'\n');
    CString::new(joined).expect("descriptions have no NUL")
}

impl<T> OptionSet<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn define(&mut self, name: &str, field: Field<T>, description: &str) {
        let key = name.as_bytes().to_vec();
        self.definitions.insert(
            key,
            Definition {
                field,
                value: CString::default(),
                description: CString::new(description).expect("description has no NUL"),
            },
        );
        let mut names = self.names.as_bytes().to_vec();
        if !names.is_empty() {
            names.push(b'\n');
        }
        names.extend_from_slice(name.as_bytes());
        self.names = CString::new(names).expect("names have no NUL");
    }
    pub fn define_bool(&mut self, name: &str, field: fn(&mut T) -> &mut bool, description: &str) {
        self.define(name, Field::Bool(field), description);
    }
    pub fn define_int(&mut self, name: &str, field: fn(&mut T) -> &mut i32, description: &str) {
        self.define(name, Field::Int(field), description);
    }
    pub fn define_str(&mut self, name: &str, field: fn(&mut T) -> &mut Vec<u8>, description: &str) {
        self.define(name, Field::Str(field), description);
    }
    pub fn define_word_list_sets(&mut self, descriptions: &[&CStr]) {
        self.word_lists = join_word_list_descriptions(descriptions);
    }

    pub fn property_names(&self) -> *const c_char {
        self.names.as_ptr()
    }
    pub fn property_type(&self, name: &[u8]) -> i32 {
        self.definitions
            .get(name)
            .map_or(SC_TYPE_BOOLEAN, Definition::kind)
    }
    pub fn describe_property(&self, name: &[u8]) -> *const c_char {
        self.definitions
            .get(name)
            .map_or(c"".as_ptr(), |definition| definition.description.as_ptr())
    }
    /// Stores the value and updates the field; returns whether the field changed.
    pub fn property_set(&mut self, base: &mut T, name: &[u8], value: &[u8]) -> bool {
        let Some(definition) = self.definitions.get_mut(name) else {
            return false;
        };
        let value = without_nul(value);
        definition.value = CString::new(value.clone()).expect("value without NUL");
        match definition.field {
            Field::Bool(field) => {
                let option = c_atoi(&value) != 0;
                let target = field(base);
                if *target != option {
                    *target = option;
                    return true;
                }
            }
            Field::Int(field) => {
                let option = c_atoi(&value);
                let target = field(base);
                if *target != option {
                    *target = option;
                    return true;
                }
            }
            Field::Str(field) => {
                let target = field(base);
                if *target != value {
                    *target = value;
                    return true;
                }
            }
        }
        false
    }
    /// The stored text, or null for an unknown property.
    pub fn property_get(&self, name: &[u8]) -> *const c_char {
        self.definitions
            .get(name)
            .map_or(std::ptr::null(), |definition| definition.value.as_ptr())
    }
    pub fn describe_word_list_sets(&self) -> *const c_char {
        self.word_lists.as_ptr()
    }
}
