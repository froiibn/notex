//! Rust port of the vendored Mozilla/Netscape universal charset detector.
//! Source and original notices: PowerEditor/src/uchardet (MPL 1.1/GPL 2/LGPL 2.1).
//! Keep its ordering, f32 arithmetic, filtering and permissive state-machine
//! behavior, including original decisions that are not modern Unicode rules.
use std::ffi::c_char;

#[cfg(feature = "native-lexer-reference-tests")]
#[unsafe(no_mangle)]
extern "C" fn notex_encoding_table_value(table: i32, index: i32) -> i32 {
    data::reference_table_value(table, index)
}
#[cfg(feature = "native-lexer-reference-tests")]
#[unsafe(no_mangle)]
extern "C" fn notex_encoding_ratio(index: i32) -> u32 {
    data::reference_ratio(index)
}

struct StateModel {
    classes: &'static [u8],
    factor: usize,
    states: &'static [u8],
    lengths: &'static [u8],
    name: &'static str,
}
struct SequenceModel {
    orders: &'static [u8],
    matrix: &'static [u8],
    ratio: f32,
    name: &'static str,
}
#[allow(non_upper_case_globals, dead_code)]
#[path = "encoding_model_data.rs"]
mod data;

struct Machine {
    model: &'static StateModel,
    state: u8,
    length: u8,
}
impl Machine {
    fn new(model: &'static StateModel) -> Self {
        Self {
            model,
            state: 0,
            length: 0,
        }
    }
    fn next(&mut self, byte: u8) -> u8 {
        let class = self.model.classes[byte as usize] as usize;
        if self.state == 0 {
            self.length = self.model.lengths[class];
        }
        self.state = self.model.states[self.state as usize * self.model.factor + class];
        self.state
    }
}

#[derive(Default)]
struct Distribution {
    total: u32,
    frequent: u32,
}
impl Distribution {
    fn add(&mut self, kind: usize, pair: [u8; 2], length: u8) {
        if length != 2 {
            return;
        }
        let a = i32::from(pair[0]);
        let b = i32::from(pair[1]);
        let order = match kind {
            1 => {
                let lead = if (0x81..=0x9f).contains(&a) {
                    a - 0x81
                } else if (0xe0..=0xef).contains(&a) {
                    a - 0xe0 + 31
                } else {
                    return;
                };
                188 * lead + b - 0x40 - i32::from(b > 0x7f)
            }
            2 => {
                if a >= 0xa0 {
                    94 * (a - 0xa1) + b - 0xa1
                } else {
                    return;
                }
            }
            3 => {
                if a >= 0xb0 && b >= 0xa1 {
                    94 * (a - 0xb0) + b - 0xa1
                } else {
                    return;
                }
            }
            4 => {
                if a >= 0xb0 {
                    94 * (a - 0xb0) + b - 0xa1
                } else {
                    return;
                }
            }
            5 => {
                if a >= 0xa4 {
                    157 * (a - 0xa4) + b - if b >= 0xa1 { 0xa1 - 63 } else { 0x40 }
                } else {
                    return;
                }
            }
            6
                if a >= 0xc4 => {
                    94 * (a - 0xc4) + b - 0xa1
                }
            _ => return,
        };
        if order < 0 {
            return;
        }
        self.total += 1;
        let (table, _) = Self::model(kind);
        if table.get(order as usize).is_some_and(|&order| order < 512) {
            self.frequent += 1;
        }
    }
    fn model(kind: usize) -> (&'static [i16], f32) {
        match kind {
            1 | 2 => (
                &data::JISCharToFreqOrder,
                data::JIS_TYPICAL_DISTRIBUTION_RATIO,
            ),
            3 => (
                &data::GB2312CharToFreqOrder,
                data::GB2312_TYPICAL_DISTRIBUTION_RATIO,
            ),
            4 => (
                &data::EUCKRCharToFreqOrder,
                data::EUCKR_TYPICAL_DISTRIBUTION_RATIO,
            ),
            5 => (
                &data::Big5CharToFreqOrder,
                data::BIG5_TYPICAL_DISTRIBUTION_RATIO,
            ),
            6 => (
                &data::EUCTWCharToFreqOrder,
                data::EUCTW_TYPICAL_DISTRIBUTION_RATIO,
            ),
            _ => (&[], 1.0),
        }
    }
    fn confidence(&self, kind: usize) -> f32 {
        if self.total == 0 || self.frequent <= 4 {
            return 0.01;
        }
        if self.total != self.frequent {
            let ratio =
                self.frequent as f32 / ((self.total - self.frequent) as f32 * Self::model(kind).1);
            if ratio < 0.99 {
                return ratio;
            }
        }
        0.99
    }
}

struct Context {
    total: u32,
    samples: [u32; 6],
    previous: i32,
    done: bool,
}
impl Context {
    fn new() -> Self {
        Self {
            total: 0,
            samples: [0; 6],
            previous: -1,
            done: false,
        }
    }
    fn add(&mut self, kind: usize, pair: [u8; 2], length: u8) {
        if self.total > 1000 {
            self.done = true;
        }
        if self.done {
            return;
        }
        let order = if length == 2
            && kind == 1
            && pair[0] == 0x82
            && (0x9f..=0xf1).contains(&pair[1])
        {
            i32::from(pair[1]) - 0x9f
        } else if length == 2 && kind == 2 && pair[0] == 0xa4 && (0xa1..=0xf3).contains(&pair[1]) {
            i32::from(pair[1]) - 0xa1
        } else {
            -1
        };
        if order != -1 && self.previous != -1 {
            self.total += 1;
            self.samples
                [data::jp2CharContext[self.previous as usize * 83 + order as usize] as usize] += 1;
        }
        self.previous = order;
    }
    fn confidence(&self) -> f32 {
        if self.total > 4 {
            (self.total - self.samples[0]) as f32 / self.total as f32
        } else {
            -1.0
        }
    }
}

struct Multibyte {
    machine: Machine,
    kind: usize,
    state: u8,
    count: u32,
    distribution: Distribution,
    context: Context,
    last: u8,
}
impl Multibyte {
    fn name(&self) -> &'static str {
        if self.kind == 3 {
            "gb18030"
        } else {
            self.machine.model.name
        }
    }
    fn new(kind: usize, model: &'static StateModel) -> Self {
        Self {
            machine: Machine::new(model),
            kind,
            state: 0,
            count: 0,
            distribution: Distribution::default(),
            context: Context::new(),
            last: 0,
        }
    }
    fn confidence(&self) -> f32 {
        if self.kind == 0 {
            if self.count >= 6 {
                return 0.99;
            }
            let mut unlike = 0.99_f32;
            for _ in 0..self.count {
                unlike *= 0.5;
            }
            return 1.0 - unlike;
        }
        let distribution = self.distribution.confidence(self.kind);
        if self.kind <= 2 {
            let context = self.context.confidence();
            if context > distribution {
                context
            } else {
                distribution
            }
        } else {
            distribution
        }
    }
    fn handle(&mut self, bytes: &[u8]) -> u8 {
        if bytes.is_empty() {
            return self.state;
        }
        for (index, &byte) in bytes.iter().enumerate() {
            let state = self.machine.next(byte);
            // The vendored probers intentionally do not reject eError here.
            if state == 2 {
                self.state = 1;
                break;
            }
            if state == 0 {
                let length = self.machine.length;
                if self.kind == 0 {
                    if length >= 2 {
                        self.count += 1;
                    }
                } else {
                    let pair = [
                        if index == 0 {
                            self.last
                        } else {
                            bytes[index - 1]
                        },
                        byte,
                    ];
                    self.distribution.add(self.kind, pair, length);
                    if self.kind == 1 {
                        // SJIS context uses the current character, unlike its
                        // distribution analyser which always receives two bytes.
                        self.context.add(
                            self.kind,
                            if length == 2 { pair } else { [byte, 0] },
                            length,
                        );
                    } else if self.kind == 2 {
                        self.context.add(self.kind, pair, length);
                    }
                }
            }
        }
        self.last = *bytes.last().unwrap();
        if self.state == 0 {
            let enough = if self.kind == 0 {
                true
            } else if self.kind <= 2 {
                self.context.total > 100
            } else {
                self.distribution.total > 1024
            };
            if enough && self.confidence() > 0.95 {
                self.state = 1;
            }
        }
        self.state
    }
}

fn multibyte(bytes: &[u8]) -> (u8, f32, &'static str) {
    let mut probers = [
        Multibyte::new(0, &data::UTF8SMModel),
        Multibyte::new(1, &data::SJISSMModel),
        Multibyte::new(2, &data::EUCJPSMModel),
        Multibyte::new(3, &data::GB18030SMModel),
        Multibyte::new(4, &data::EUCKRSMModel),
        Multibyte::new(5, &data::Big5SMModel),
        Multibyte::new(6, &data::EUCTWSMModel),
    ];
    let mut start = 0;
    let mut keep = 0;
    for (pos, &byte) in bytes.iter().enumerate() {
        if byte & 0x80 != 0 {
            if keep == 0 {
                start = pos;
            }
            keep = 2;
        } else if keep != 0 {
            keep -= 1;
            if keep == 0 {
                for prober in &mut probers {
                    if prober.handle(&bytes[start..=pos]) == 1 {
                        return (1, 0.99, prober.name());
                    }
                }
            }
        }
    }
    if keep != 0 {
        for prober in &mut probers {
            if prober.handle(&bytes[start..]) == 1 {
                return (1, 0.99, prober.name());
            }
        }
    }
    let mut confidence = 0.0;
    let mut name = "UTF-8";
    for prober in probers {
        let candidate = prober.confidence();
        if candidate > confidence {
            confidence = candidate;
            name = prober.name();
        }
    }
    (0, confidence, name)
}

fn filter(bytes: &[u8], english: bool) -> Vec<u8> {
    let mut output = Vec::with_capacity(bytes.len());
    let mut previous = 0;
    let mut msb = false;
    let mut tag = false;
    for (pos, &byte) in bytes.iter().enumerate() {
        if english {
            if byte == b'>' {
                tag = false;
            } else if byte == b'<' {
                tag = true;
            }
        }
        if byte & 0x80 != 0 {
            if !english {
                msb = true;
            }
        } else if !byte.is_ascii_alphabetic() {
            if pos > previous && if english { !tag } else { msb } {
                output.extend_from_slice(&bytes[previous..pos]);
                output.push(b' ');
                previous = pos + 1;
                if !english {
                    msb = false;
                }
            } else {
                previous = pos + 1;
            }
        }
    }
    if if english {
        !tag
    } else {
        msb && bytes.len() > previous
    } {
        output.extend_from_slice(&bytes[previous..]);
    }
    output
}

struct SingleByte {
    model: &'static SequenceModel,
    reversed: bool,
    state: u8,
    last: u8,
    total: u32,
    frequent: u32,
    sequences: u32,
    categories: [u32; 4],
}
impl SingleByte {
    fn new(model: &'static SequenceModel, reversed: bool) -> Self {
        Self {
            model,
            reversed,
            state: 0,
            last: 255,
            total: 0,
            frequent: 0,
            sequences: 0,
            categories: [0; 4],
        }
    }
    fn confidence(&self) -> f32 {
        if self.sequences == 0 {
            return 0.01;
        }
        let mut ratio = self.categories[3] as f32 / self.sequences as f32 / self.model.ratio;
        ratio = ratio * self.frequent as f32 / self.total as f32;
        if ratio >= 1.0 { 0.99 } else { ratio }
    }
    fn handle(&mut self, bytes: &[u8]) -> u8 {
        for &byte in bytes {
            let order = self.model.orders[byte as usize];
            if order < 250 {
                self.total += 1;
            }
            if order < 64 {
                self.frequent += 1;
                if self.last < 64 {
                    self.sequences += 1;
                    let index = if self.reversed {
                        order as usize * 64 + self.last as usize
                    } else {
                        self.last as usize * 64 + order as usize
                    };
                    self.categories[self.model.matrix[index] as usize] += 1;
                }
            }
            self.last = order;
        }
        if self.state == 0 && self.sequences > 1024 {
            let confidence = self.confidence();
            if confidence > 0.95 {
                self.state = 1;
            } else if confidence < 0.05 {
                self.state = 2;
            }
        }
        self.state
    }
}

#[derive(Default)]
struct Hebrew {
    logical: i32,
    visual: i32,
}
impl Hebrew {
    fn analyse(bytes: &[u8]) -> Self {
        let mut result = Self::default();
        let mut previous = b' ';
        let mut before = b' ';
        for &byte in bytes {
            let final_letter = matches!(previous, 0xea | 0xed | 0xef | 0xf3 | 0xf5);
            if byte == b' ' {
                if before != b' ' {
                    if final_letter {
                        result.logical += 1;
                    } else if matches!(previous, 0xeb | 0xee | 0xf0 | 0xf4) {
                        result.visual += 1;
                    }
                }
            } else if before == b' ' && final_letter {
                result.visual += 1;
            }
            before = previous;
            previous = byte;
        }
        result
    }
    fn name(&self, logical: &SingleByte, visual: &SingleByte) -> &'static str {
        let final_difference = self.logical - self.visual;
        if final_difference >= 5 {
            return "windows-1255";
        }
        if final_difference <= -5 {
            return "ISO-8859-8";
        }
        let model_difference = logical.confidence() - visual.confidence();
        // MIN_MODEL_DISTANCE is a C++ double literal, unlike model scores.
        if f64::from(model_difference) > 0.01 {
            return "windows-1255";
        }
        if f64::from(model_difference) < -0.01 || final_difference < 0 {
            return "ISO-8859-8";
        }
        "windows-1255"
    }
}

fn single_byte(bytes: &[u8]) -> (u8, f32, &'static str) {
    let bytes = filter(bytes, false);
    let mut probers = [
        SingleByte::new(&data::Win1251Model, false),
        SingleByte::new(&data::Koi8rModel, false),
        SingleByte::new(&data::Latin5Model, false),
        SingleByte::new(&data::MacCyrillicModel, false),
        SingleByte::new(&data::Ibm866Model, false),
        SingleByte::new(&data::Ibm855Model, false),
        SingleByte::new(&data::Latin7Model, false),
        SingleByte::new(&data::Win1253Model, false),
        SingleByte::new(&data::Latin5BulgarianModel, false),
        SingleByte::new(&data::Win1251BulgarianModel, false),
        SingleByte::new(&data::TIS620ThaiModel, false),
        SingleByte::new(&data::Win1255Model, false),
        SingleByte::new(&data::Win1255Model, true),
    ];
    let mut hebrew = Hebrew::default();
    let mut found = None;
    if !bytes.is_empty() {
        for (index, prober) in probers.iter_mut().enumerate() {
            // The Hebrew helper occupies native group index 11 before both models.
            if index == 11 {
                hebrew = Hebrew::analyse(&bytes);
            }
            if prober.handle(&bytes) == 1 {
                found = Some(index);
                break;
            }
        }
    }
    let mut confidence = 0.0;
    let mut best = 0;
    if let Some(index) = found {
        confidence = 0.99;
        best = index;
    } else {
        for (index, prober) in probers.iter().enumerate() {
            if prober.state == 2 {
                continue;
            }
            let candidate = prober.confidence();
            if candidate > confidence {
                confidence = candidate;
                best = index;
            }
        }
    }
    let name = if best >= 11 {
        hebrew.name(&probers[11], &probers[12])
    } else {
        probers[best].model.name
    };
    (u8::from(found.is_some()), confidence, name)
}

fn latin1_confidence(bytes: &[u8]) -> f32 {
    let bytes = filter(bytes, true);
    let mut last = 1;
    let mut counters = [0_u32; 4];
    for byte in bytes {
        let class = data::Latin1_CharToClass[byte as usize] as usize;
        let frequency = data::Latin1ClassModel[last * 8 + class] as usize;
        if frequency == 0 {
            return 0.01;
        }
        counters[frequency] += 1;
        last = class;
    }
    let total = counters.iter().sum::<u32>();
    if total == 0 {
        return 0.0;
    }
    let mut confidence = counters[3] as f32 / total as f32;
    confidence -= counters[1] as f32 * 20.0 / total as f32;
    if confidence < 0.0 {
        confidence = 0.0;
    }
    confidence * 0.5
}

pub(crate) fn detect_name(bytes: &[u8]) -> &'static str {
    if bytes.is_empty() {
        return "";
    }
    if bytes.len() > 2 {
        if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
            return "UTF-8";
        }
        if bytes.starts_with(&[0xfe, 0xff]) || bytes.starts_with(&[0xff, 0xfe]) {
            return "UTF-16";
        }
    }
    let mut input = 0;
    let mut last = 0;
    for &byte in bytes {
        if byte & 0x80 != 0 && byte != 0xa0 {
            input = 2;
        } else {
            if input == 0 && (byte == 0x1b || (byte == b'{' && last == b'~')) {
                input = 1;
            }
            last = byte;
        }
    }
    if input == 1 {
        let mut machines = [
            Machine::new(&data::HZSMModel),
            Machine::new(&data::ISO2022CNSMModel),
            Machine::new(&data::ISO2022JPSMModel),
            Machine::new(&data::ISO2022KRSMModel),
        ];
        for &byte in bytes {
            for machine in machines.iter_mut().rev() {
                if machine.next(byte) == 2 {
                    return machine.model.name;
                }
            }
        }
        return "";
    }
    if input != 2 {
        return "";
    }
    let mb = multibyte(bytes);
    if mb.0 == 1 {
        return mb.2;
    }
    let sb = single_byte(bytes);
    if sb.0 == 1 {
        return sb.2;
    }
    let mut best = (mb.1, mb.2);
    if sb.1 > best.0 {
        best = (sb.1, sb.2);
    }
    let latin = latin1_confidence(bytes);
    if latin > best.0 {
        best = (latin, "windows-1252");
    }
    if best.0 > 0.60 { best.1 } else { "" }
}

pub(crate) fn from_alias(alias: &[u8]) -> i32 {
    let alias = alias.split(|&byte| byte == 0).next().unwrap_or_default();
    if alias.eq_ignore_ascii_case(b"utf-8") || alias.eq_ignore_ascii_case(b"utf8") {
        return 65001;
    }
    for &(page, aliases) in &data::ENCODINGS {
        for token in aliases.split(' ').filter(|token| !token.is_empty()) {
            if alias.eq_ignore_ascii_case(token.as_bytes()) {
                return page;
            }
        }
    }
    -1
}
pub(crate) fn from_index(index: i32) -> i32 {
    usize::try_from(index)
        .ok()
        .and_then(|index| data::ENCODINGS.get(index))
        .map_or(-1, |entry| entry.0)
}
pub(crate) fn to_index(page: i32) -> i32 {
    if page == -1 {
        -1
    } else {
        data::ENCODINGS
            .iter()
            .position(|entry| entry.0 == page)
            .map_or(-1, |index| index as i32)
    }
}

unsafe fn input<'a>(bytes: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(bytes, length) }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_original_detect_code_page(bytes: *const u8, length: usize) -> i32 {
    let name = detect_name(unsafe { input(bytes, length) });
    // Preserve the original app's explicit TIS-620 exclusion and alias map,
    // including unsupported detector names such as KOI8-R and ISO-2022-JP.
    if name == "TIS-620" {
        -1
    } else {
        from_alias(name.as_bytes())
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_encoding_name(
    bytes: *const u8,
    length: usize,
    out: *mut c_char,
    capacity: usize,
) -> usize {
    let name = detect_name(unsafe { input(bytes, length) }).as_bytes();
    if capacity > 0 && !out.is_null() {
        let count = name.len().min(capacity - 1);
        unsafe {
            std::ptr::copy_nonoverlapping(name.as_ptr(), out.cast(), count);
            *out.add(count) = 0;
        }
    }
    name.len()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_encoding_from_alias(bytes: *const u8, length: usize) -> i32 {
    from_alias(unsafe { input(bytes, length) })
}
#[unsafe(no_mangle)]
extern "C" fn notex_encoding_from_index(index: i32) -> i32 {
    from_index(index)
}
#[unsafe(no_mangle)]
extern "C" fn notex_encoding_to_index(page: i32) -> i32 {
    to_index(page)
}
