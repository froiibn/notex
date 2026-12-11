//! Lexilla's `SubStyles` and `WordClassifier` (lexlib/SubStyles.h).
//! Based on Lexilla by Neil Hodgson. See lexilla/License.txt.
use super::accessor::make_lower_case;
use std::collections::BTreeMap;

pub const SUB_STYLES_FIRST: i32 = 0x80;
pub const SUB_STYLES_AVAILABLE: i32 = 0x40;

pub struct WordClassifier {
    base_style: i32,
    first_style: i32,
    len_styles: i32,
    word_to_style: BTreeMap<Vec<u8>, i32>,
}

impl WordClassifier {
    pub fn new(base_style: i32) -> Self {
        Self {
            base_style,
            first_style: 0,
            len_styles: 0,
            word_to_style: BTreeMap::new(),
        }
    }
    pub fn allocate(&mut self, first_style: i32, len_styles: i32) {
        self.first_style = first_style;
        self.len_styles = len_styles;
        self.word_to_style.clear();
    }
    pub fn base(&self) -> i32 {
        self.base_style
    }
    pub fn start(&self) -> i32 {
        self.first_style
    }
    pub fn last(&self) -> i32 {
        self.first_style + self.len_styles - 1
    }
    pub fn length(&self) -> i32 {
        self.len_styles
    }
    pub fn clear(&mut self) {
        self.first_style = 0;
        self.len_styles = 0;
        self.word_to_style.clear();
    }
    pub fn value_for(&self, word: &[u8]) -> i32 {
        self.word_to_style.get(word).copied().unwrap_or(-1)
    }
    pub fn includes_style(&self, style: i32) -> bool {
        style >= self.first_style && style < self.first_style + self.len_styles
    }
    pub fn remove_style(&mut self, style: i32) {
        self.word_to_style.retain(|_, value| *value != style);
    }
    /// `identifiers` is read up to its first NUL.
    pub fn set_identifiers(&mut self, style: i32, identifiers: Option<&[u8]>, lower_case: bool) {
        self.remove_style(style);
        let Some(identifiers) = identifiers else {
            return;
        };
        let end = identifiers
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(identifiers.len());
        for word in identifiers[..end].split(|&byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n')) {
            if word.is_empty() {
                continue;
            }
            let mut word = word.to_vec();
            if lower_case {
                for byte in &mut word {
                    *byte = make_lower_case(*byte);
                }
            }
            self.word_to_style.insert(word, style);
        }
    }
}

pub struct SubStyles {
    base_styles: Vec<u8>,
    terminated: Vec<u8>,
    style_first: i32,
    styles_available: i32,
    secondary_distance: i32,
    allocated: i32,
    classifiers: Vec<WordClassifier>,
}

impl SubStyles {
    /// `base_styles` excludes the terminating 0.
    pub fn new(base_styles: &[u8]) -> Self {
        Self::with(base_styles, SUB_STYLES_FIRST, SUB_STYLES_AVAILABLE, 0)
    }
    pub fn with(base_styles: &[u8], style_first: i32, styles_available: i32, secondary_distance: i32) -> Self {
        let base_styles = base_styles
            .iter()
            .copied()
            .take_while(|&byte| byte != 0)
            .collect::<Vec<_>>();
        let classifiers = base_styles
            .iter()
            .map(|&style| WordClassifier::new(i32::from(style as i8)))
            .collect();
        let mut terminated = base_styles.clone();
        terminated.push(0);
        Self {
            base_styles,
            terminated,
            style_first,
            styles_available,
            secondary_distance,
            allocated: 0,
            classifiers,
        }
    }
    /// The base styles with a terminating 0, as `GetSubStyleBases` returns them.
    pub fn bases(&self) -> *const std::ffi::c_char {
        self.terminated.as_ptr().cast()
    }
    fn block_from_base_style(&self, base_style: i32) -> Option<usize> {
        self.base_styles
            .iter()
            .position(|&style| i32::from(style as i8) == base_style)
    }
    fn block_from_style(&self, style: i32) -> Option<usize> {
        self.classifiers
            .iter()
            .position(|classifier| classifier.includes_style(style))
    }
    pub fn allocate(&mut self, style_base: i32, number_styles: i32) -> i32 {
        let Some(block) = self.block_from_base_style(style_base) else {
            return -1;
        };
        if self.allocated + number_styles > self.styles_available {
            return -1;
        }
        let start = self.style_first + self.allocated;
        self.allocated += number_styles;
        self.classifiers[block].allocate(start, number_styles);
        start
    }
    pub fn start(&self, style_base: i32) -> i32 {
        self.block_from_base_style(style_base)
            .map_or(-1, |block| self.classifiers[block].start())
    }
    pub fn length(&self, style_base: i32) -> i32 {
        self.block_from_base_style(style_base)
            .map_or(0, |block| self.classifiers[block].length())
    }
    pub fn base_style(&self, sub_style: i32) -> i32 {
        self.block_from_style(sub_style)
            .map_or(sub_style, |block| self.classifiers[block].base())
    }
    pub fn distance_to_secondary_styles(&self) -> i32 {
        self.secondary_distance
    }
    pub fn first_allocated(&self) -> i32 {
        let mut start = 257;
        for classifier in &self.classifiers {
            if classifier.length() > 0 && start > classifier.start() {
                start = classifier.start();
            }
        }
        if start < 256 { start } else { -1 }
    }
    pub fn last_allocated(&self) -> i32 {
        let mut last = -1;
        for classifier in &self.classifiers {
            if classifier.length() > 0 && last < classifier.last() {
                last = classifier.last();
            }
        }
        last
    }
    pub fn set_identifiers(&mut self, style: i32, identifiers: Option<&[u8]>, lower_case: bool) {
        if let Some(block) = self.block_from_style(style) {
            self.classifiers[block].set_identifiers(style, identifiers, lower_case);
        }
    }
    pub fn free(&mut self) {
        self.allocated = 0;
        for classifier in &mut self.classifiers {
            classifier.clear();
        }
    }
    /// The classifier for `base_style`, or the first one when it is not a base.
    pub fn classifier(&self, base_style: i32) -> &WordClassifier {
        &self.classifiers[self.block_from_base_style(base_style).unwrap_or(0)]
    }
}
