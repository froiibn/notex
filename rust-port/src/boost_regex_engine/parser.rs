use super::*;
pub(super) struct Tree {
    pub nodes: Vec<Node>,
    pub root: Id,
    pub groups: Vec<Option<Id>>,
    pub names: BTreeMap<Vec<u16>, Vec<usize>>,
}
pub(super) struct Parser<'a> {
    text: &'a [u16],
    at: usize,
    nodes: Vec<Node>,
    groups: Vec<Option<Id>>,
    names: BTreeMap<Vec<u16>, Vec<usize>>,
    next_group: usize,
    options: Options,
    wide: bool,
    depth: usize,
}
impl<'a> Parser<'a> {
    pub fn new(text: &'a [u16], wide: bool, sensitive: bool, dot: bool) -> Self {
        Self {
            text,
            at: 0,
            nodes: Vec::new(),
            groups: vec![None],
            names: BTreeMap::new(),
            next_group: 1,
            options: Options {
                case: !sensitive,
                dot,
                multiline: true,
                extended: false,
            },
            wide,
            depth: 0,
        }
    }
    fn node(&mut self, node: Node) -> Id {
        let id = self.nodes.len();
        self.nodes.push(node);
        id
    }
    fn ch(&self) -> Option<u16> {
        self.text.get(self.at).copied()
    }
    fn eat(&mut self, value: u8) -> bool {
        if self.ch() == Some(u16::from(value)) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, value: u8) -> Result<()> {
        if self.eat(value) {
            Ok(())
        } else {
            Err(Error::Syntax("missing delimiter"))
        }
    }
    fn skip(&mut self) {
        if self.options.extended {
            loop {
                while self.ch().is_some_and(|c| matches!(c, 9..=13 | 32)) {
                    self.at += 1;
                }
                if self.eat(b'#') {
                    while self
                        .ch()
                        .is_some_and(|c| !matches!(c, 10 | 13 | 12 | 0x85 | 0x2028 | 0x2029))
                    {
                        self.at += 1;
                    }
                } else {
                    break;
                }
            }
        }
    }
    pub fn parse(mut self) -> Result<Tree> {
        let root = self.alt(false)?;
        if self.at != self.text.len() {
            return Err(Error::Syntax("unexpected closing group"));
        }
        self.groups[0] = Some(root);
        Ok(Tree {
            nodes: self.nodes,
            root,
            groups: self.groups,
            names: self.names,
        })
    }
    fn alt(&mut self, reset: bool) -> Result<Id> {
        self.depth += 1;
        if self.depth > 256 {
            return Err(Error::Complexity);
        }
        let base = self.next_group;
        let mut maximum = base;
        let mut branches = Vec::new();
        loop {
            if reset {
                self.next_group = base;
            }
            branches.push(self.sequence()?);
            maximum = maximum.max(self.next_group);
            if !self.eat(b'|') {
                break;
            }
        }
        if reset {
            self.next_group = maximum;
        }
        self.depth -= 1;
        Ok(if branches.len() == 1 {
            branches[0]
        } else {
            self.node(Node::Alternatives(branches))
        })
    }
    fn sequence(&mut self) -> Result<Id> {
        let mut items = Vec::new();
        loop {
            self.skip();
            if self.ch().is_none() || matches!(self.ch(), Some(41 | 124)) {
                break;
            }
            let atom = self.atom()?;
            let mut quoted = match self.nodes[atom].clone() {
                Node::Quoted(ids) => ids,
                Node::Directive => Vec::new(),
                _ => {
                    items.push(self.repeat(atom)?);
                    continue;
                }
            };
            self.skip();
            if let Some(last) = quoted.pop() {
                items.extend(quoted);
                items.push(self.repeat(last)?);
            } else if matches!(self.ch(), Some(42 | 43 | 63 | 123)) {
                let previous = items.pop().ok_or(Error::Syntax("quantifier has no atom"))?;
                items.push(self.repeat(previous)?);
            }
        }
        Ok(if items.is_empty() {
            self.node(Node::Empty)
        } else if items.len() == 1 {
            items[0]
        } else {
            self.node(Node::Sequence(items))
        })
    }
    fn repeat(&mut self, child: Id) -> Result<Id> {
        self.skip();
        let saved = self.at;
        let bounds = if self.eat(b'*') {
            Some((0, usize::MAX))
        } else if self.eat(b'+') {
            Some((1, usize::MAX))
        } else if self.eat(b'?') {
            Some((0, 1))
        } else if self.eat(b'{') {
            if let Some(low) = self.decimal() {
                let high = if self.eat(b',') {
                    self.decimal().unwrap_or(usize::MAX)
                } else {
                    low
                };
                if !self.eat(b'}') {
                    self.at = saved;
                    None
                } else {
                    if low > high {
                        return Err(Error::Syntax("invalid repetition bounds"));
                    }
                    Some((low, high))
                }
            } else {
                self.at = saved;
                None
            }
        } else {
            None
        };
        let Some((min, max)) = bounds else {
            return Ok(child);
        };
        if matches!(
            self.nodes[child],
            Node::Boundary(_) | Node::Keep | Node::Control(_)
        ) {
            return Err(Error::Syntax("cannot repeat assertion"));
        }
        let greedy = !self.eat(b'?');
        let possessive = if greedy { self.eat(b'+') } else { false };
        if matches!(self.ch(), Some(42 | 43 | 63)) {
            return Err(Error::Syntax("repeated quantifier"));
        }
        let repeated = self.node(Node::Repeat {
            child,
            min,
            max,
            greedy,
        });
        Ok(if possessive {
            self.node(Node::Atomic(repeated))
        } else {
            repeated
        })
    }
    fn decimal(&mut self) -> Option<usize> {
        let start = self.at;
        let mut result = 0usize;
        while let Some(c @ 48..=57) = self.ch() {
            result = result.checked_mul(10)?.checked_add(usize::from(c - 48))?;
            self.at += 1;
        }
        if start == self.at { None } else { Some(result) }
    }
    fn atom(&mut self) -> Result<Id> {
        let value = self.ch().ok_or(Error::Syntax("missing atom"))?;
        self.at += 1;
        Ok(match value {
            40 => return self.group(),
            91 => return self.class(),
            92 => return self.escape(false),
            46 => self.node(Node::Any(self.options.dot)),
            94 => self.node(Node::Boundary(if self.options.multiline {
                Boundary::LineStart
            } else {
                Boundary::TextStart
            })),
            36 => self.node(Node::Boundary(if self.options.multiline {
                Boundary::LineEnd
            } else {
                Boundary::SoftEnd
            })),
            42 | 43 | 63 => return Err(Error::Syntax("quantifier has no atom")),
            _ => self.node(Node::Literal(value, self.options.case)),
        })
    }
    fn until(&mut self, end: u8) -> Result<Vec<u16>> {
        let start = self.at;
        while self.ch().is_some_and(|c| c != u16::from(end)) {
            self.at += 1;
        }
        let value = self.text[start..self.at].to_vec();
        self.expect(end)?;
        Ok(value)
    }
    fn reference(&mut self, end: u8) -> Result<Reference> {
        let values = self.until(end)?;
        if values.is_empty() {
            return Err(Error::Syntax("empty reference"));
        }
        let s = String::from_utf16_lossy(&values);
        if let Ok(n) = s.parse::<usize>() {
            Ok(Reference::Number(n))
        } else {
            Ok(Reference::Name(values))
        }
    }
    fn capture(&mut self, name: Option<Vec<u16>>) -> Result<usize> {
        let id = self.next_group;
        self.next_group += 1;
        while self.groups.len() <= id {
            self.groups.push(None)
        }
        if let Some(name) = name {
            if name.is_empty() {
                return Err(Error::Syntax("empty group name"));
            }
            let ids = self.names.entry(name).or_default();
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        Ok(id)
    }
    fn group(&mut self) -> Result<Id> {
        if self.eat(b'*') {
            let text = self.until(b')')?;
            let value = String::from_utf16_lossy(&text);
            let (verb, arg) = value
                .split_once(':')
                .map_or((value.as_str(), None), |(a, b)| {
                    (a, Some(b.encode_utf16().collect::<Vec<_>>()))
                });
            if arg.is_some() {
                return Err(Error::Syntax("control verb does not accept arguments"));
            }
            let op = match verb {
                "FAIL" | "F" => Control::Fail,
                "ACCEPT" => Control::Accept,
                "SKIP" => Control::Skip(arg),
                "COMMIT" => Control::Commit,
                "PRUNE" => Control::Prune,
                "THEN" => Control::Then,
                _ => return Err(Error::Syntax("unknown control verb")),
            };
            return Ok(self.node(Node::Control(op)));
        }
        let saved = self.options;
        if !self.eat(b'?') {
            let capture = self.capture(None)?;
            let child = self.alt(false)?;
            self.expect(b')')?;
            self.options = saved;
            if self.groups[capture].is_none() {
                self.groups[capture] = Some(child)
            }
            return Ok(self.node(Node::Group(capture, child)));
        }
        if self.eat(b'#') {
            while self.ch().is_some() && !self.eat(b')') {
                self.at += 1;
            }
            return Ok(self.node(Node::Directive));
        }
        if self.eat(b'R') {
            self.expect(b')')?;
            return Ok(self.node(Node::Call(Reference::Number(0))));
        }
        if self.eat(b'&') {
            let r = self.reference(b')')?;
            return Ok(self.node(Node::Call(r)));
        }
        if matches!(self.ch(), Some(48..=57)) {
            let number = self
                .decimal()
                .ok_or(Error::Syntax("recursion number is too large"))?;
            self.expect(b')')?;
            return Ok(self.node(Node::Call(Reference::Number(number))));
        }
        if matches!(self.ch(), Some(43 | 45))
            && self
                .text
                .get(self.at + 1)
                .is_some_and(|c| (48..=57).contains(c))
        {
            let forward = self.eat(b'+');
            if !forward {
                self.expect(b'-')?;
            }
            let distance = self
                .decimal()
                .ok_or(Error::Syntax("missing relative call index"))?;
            if distance == 0 {
                return Err(Error::Syntax("zero relative call"));
            }
            let number = if forward {
                self.next_group
                    .checked_sub(1)
                    .and_then(|n| n.checked_add(distance))
            } else {
                self.next_group.checked_sub(distance)
            }
            .ok_or(Error::Syntax("invalid relative call"))?;
            self.expect(b')')?;
            return Ok(self.node(Node::Call(Reference::Number(number))));
        }
        if self.eat(b'(') {
            return self.conditional(saved);
        }
        let mut behind = false;
        let mut negative = false;
        let mut look = false;
        let mut atomic = false;
        let mut reset = false;
        let mut capture = None;
        if self.eat(b':') {
        } else if self.eat(b'|') {
            reset = true;
        } else if self.eat(b'>') {
            atomic = true;
        } else if self.eat(b'=') {
            look = true;
        } else if self.eat(b'!') {
            look = true;
            negative = true;
        } else if self.eat(b'<') {
            if self.eat(b'=') {
                look = true;
                behind = true;
            } else if self.eat(b'!') {
                look = true;
                behind = true;
                negative = true;
            } else {
                let name = self.until(b'>')?;
                capture = Some(self.capture(Some(name))?);
            }
        } else if self.eat(b'\'') {
            let name = self.until(b'\'')?;
            capture = Some(self.capture(Some(name))?);
        } else if self.eat(b'P') {
            if self.eat(b'>') {
                let r = self.reference(b')')?;
                return Ok(self.node(Node::Call(r)));
            } else {
                return Err(Error::Syntax("invalid named group"));
            }
        } else {
            let mut set = true;
            let mut any = false;
            loop {
                match self.ch() {
                    Some(45) => {
                        set = false;
                        self.at += 1;
                    }
                    Some(105) => {
                        self.options.case = set;
                        self.at += 1;
                        any = true;
                    }
                    Some(109) => {
                        self.options.multiline = set;
                        self.at += 1;
                        any = true;
                    }
                    Some(115) => {
                        self.options.dot = set;
                        self.at += 1;
                        any = true;
                    }
                    Some(120) => {
                        self.options.extended = set;
                        self.at += 1;
                        any = true;
                    }
                    _ => break,
                }
            }
            if !any {
                return Err(Error::Syntax("unknown group extension"));
            }
            if self.eat(b')') {
                return Ok(self.node(Node::Empty));
            }
            self.expect(b':')?;
        }
        let child = self.alt(reset)?;
        self.expect(b')')?;
        self.options = saved;
        Ok(if let Some(id) = capture {
            if self.groups[id].is_none() {
                self.groups[id] = Some(child)
            }
            self.node(Node::Group(id, child))
        } else if look {
            if !negative && !behind && matches!(self.nodes[child], Node::Empty) {
                return Err(Error::Syntax("empty positive assertion"));
            }
            self.node(Node::Look {
                child,
                negative,
                behind,
            })
        } else if atomic {
            self.node(Node::Atomic(child))
        } else {
            child
        })
    }
    fn conditional(&mut self, saved: Options) -> Result<Id> {
        let predicate = if self.eat(b'?') {
            let behind = self.eat(b'<');
            let negative = self.eat(b'!');
            if !negative {
                self.expect(b'=')?;
            }
            let child = self.alt(false)?;
            self.expect(b')')?;
            Some(Predicate::Assertion(child, negative, behind))
        } else {
            let raw = self.until(b')')?;
            let text = String::from_utf16_lossy(&raw);
            if text == "DEFINE" {
                None
            } else if text == "R" {
                Some(Predicate::Recursion(None))
            } else if let Some(rest) = text.strip_prefix('R') {
                if let Some(name) = rest.strip_prefix('&') {
                    Some(Predicate::Recursion(Some(Reference::Name(
                        name.encode_utf16().collect(),
                    ))))
                } else if let Ok(index) = rest.parse::<usize>() {
                    Some(Predicate::Recursion(Some(Reference::Number(index))))
                } else {
                    Some(Predicate::Capture(Reference::Name(raw)))
                }
            } else if let Ok(index) = text.parse::<usize>() {
                if index == 0 {
                    return Err(Error::Syntax("zero conditional capture"));
                }
                Some(Predicate::Capture(Reference::Number(index)))
            } else {
                let name = if matches!(raw.first(), Some(60 | 39)) && raw.len() >= 2 {
                    raw[1..raw.len() - 1].to_vec()
                } else {
                    raw
                };
                Some(Predicate::Capture(Reference::Name(name)))
            }
        };
        let yes = self.sequence()?;
        let no = if self.eat(b'|') {
            if predicate.is_none() {
                return Err(Error::Syntax("DEFINE may not have an alternative"));
            }
            self.sequence()?
        } else {
            self.node(Node::Empty)
        };
        self.expect(b')')?;
        self.options = saved;
        Ok(if let Some(predicate) = predicate {
            self.node(Node::Conditional(predicate, yes, no))
        } else {
            self.node(Node::Definition)
        })
    }
    fn class_name(name: &[u16]) -> Option<u32> {
        match String::from_utf16_lossy(name).to_ascii_lowercase().as_str() {
            "alnum" => Some(0x104),
            "alpha" => Some(0x100),
            "blank" => Some(0x40),
            "cntrl" => Some(0x20),
            "d" | "digit" => Some(4),
            "graph" => Some(0x8000),
            "h" => Some(0x1000),
            "l" | "lower" => Some(2),
            "print" => Some(0x4000),
            "punct" => Some(0x10),
            "s" | "space" => Some(8),
            "u" | "upper" => Some(1),
            "unicode" => Some(0x800),
            "v" => Some(0x2000),
            "w" | "word" => Some(0x504),
            "xdigit" => Some(0x80),
            _ => None,
        }
    }
    fn collating(name: &[u16]) -> Result<Vec<u16>> {
        // Boost default POSIX collating names, Boost Software License 1.0.
        const NAMES: &[&str] = &[
            "NUL",
            "SOH",
            "STX",
            "ETX",
            "EOT",
            "ENQ",
            "ACK",
            "alert",
            "backspace",
            "tab",
            "newline",
            "vertical-tab",
            "form-feed",
            "carriage-return",
            "SO",
            "SI",
            "DLE",
            "DC1",
            "DC2",
            "DC3",
            "DC4",
            "NAK",
            "SYN",
            "ETB",
            "CAN",
            "EM",
            "SUB",
            "ESC",
            "IS4",
            "IS3",
            "IS2",
            "IS1",
            "space",
            "exclamation-mark",
            "quotation-mark",
            "number-sign",
            "dollar-sign",
            "percent-sign",
            "ampersand",
            "apostrophe",
            "left-parenthesis",
            "right-parenthesis",
            "asterisk",
            "plus-sign",
            "comma",
            "hyphen",
            "period",
            "slash",
            "zero",
            "one",
            "two",
            "three",
            "four",
            "five",
            "six",
            "seven",
            "eight",
            "nine",
            "colon",
            "semicolon",
            "less-than-sign",
            "equals-sign",
            "greater-than-sign",
            "question-mark",
            "commercial-at",
            "A",
            "B",
            "C",
            "D",
            "E",
            "F",
            "G",
            "H",
            "I",
            "J",
            "K",
            "L",
            "M",
            "N",
            "O",
            "P",
            "Q",
            "R",
            "S",
            "T",
            "U",
            "V",
            "W",
            "X",
            "Y",
            "Z",
            "left-square-bracket",
            "backslash",
            "right-square-bracket",
            "circumflex",
            "underscore",
            "grave-accent",
            "a",
            "b",
            "c",
            "d",
            "e",
            "f",
            "g",
            "h",
            "i",
            "j",
            "k",
            "l",
            "m",
            "n",
            "o",
            "p",
            "q",
            "r",
            "s",
            "t",
            "u",
            "v",
            "w",
            "x",
            "y",
            "z",
            "left-curly-bracket",
            "vertical-line",
            "right-curly-bracket",
            "tilde",
            "DEL",
        ];
        let text = String::from_utf16_lossy(name);
        if let Some(index) = NAMES.iter().position(|value| *value == text) {
            return Ok(vec![index as u16]);
        }
        if name.len() == 1
            || [
                "ae", "Ae", "AE", "ch", "Ch", "CH", "ll", "Ll", "LL", "ss", "Ss", "SS", "nj", "Nj",
                "NJ", "dz", "Dz", "DZ", "lj", "Lj", "LJ",
            ]
            .contains(&text.as_str())
        {
            return Ok(name.to_vec());
        }
        Err(Error::Syntax("unknown collating name"))
    }
    fn class(&mut self) -> Result<Id> {
        if self.text[self.at..].starts_with(&[91, 58, 60, 58, 93, 93]) {
            self.at += 6;
            return Ok(self.node(Node::Boundary(Boundary::WordStart)));
        }
        if self.text[self.at..].starts_with(&[91, 58, 62, 58, 93, 93]) {
            self.at += 6;
            return Ok(self.node(Node::Boundary(Boundary::WordEnd)));
        }
        let negated = self.eat(b'^');
        let mut parts = Vec::new();
        let mut first = true;
        while self.ch().is_some() {
            if self.ch() == Some(93) && !first {
                self.at += 1;
                return Ok(self.node(Node::Class(CharacterClass {
                    negated,
                    parts,
                    case: self.options.case,
                })));
            }
            first = false;
            let part = self.class_part()?;
            if let ClassPart::Character(low) = part {
                if self.eat(b'-') {
                    if self.ch() == Some(93) {
                        parts.push(part);
                        parts.push(ClassPart::Character(45));
                        continue;
                    }
                    if let ClassPart::Character(high) = self.class_part()? {
                        if !self.options.case && high < low {
                            return Err(Error::Syntax("reversed class range"));
                        }
                        parts.push(ClassPart::Range(low, high));
                    } else {
                        return Err(Error::Syntax("class range endpoint is not a character"));
                    }
                } else {
                    parts.push(part)
                }
            } else {
                parts.push(part)
            }
        }
        Err(Error::Syntax("unterminated class"))
    }
    fn class_part(&mut self) -> Result<ClassPart> {
        if self.eat(b'[') {
            if self.eat(b':') {
                let inverse = self.eat(b'^');
                let start = self.at;
                while self.ch().is_some() && self.ch() != Some(58) {
                    self.at += 1;
                }
                let kind = Self::class_name(&self.text[start..self.at])
                    .ok_or(Error::Syntax("unknown POSIX class"))?;
                self.expect(b':')?;
                self.expect(b']')?;
                return Ok(ClassPart::Kind(kind, inverse));
            }
            if self.eat(b'=') {
                let name = self.until(b'=')?;
                self.expect(b']')?;
                let chars = Self::collating(&name)?;
                return Ok(if chars.len() == 1 {
                    ClassPart::Equivalence(chars[0])
                } else {
                    ClassPart::Collating(chars, true)
                });
            }
            if self.eat(b'.') {
                let name = self.until(b'.')?;
                self.expect(b']')?;
                let chars = Self::collating(&name)?;
                return Ok(if chars.len() == 1 {
                    ClassPart::Character(chars[0])
                } else {
                    ClassPart::Collating(chars, false)
                });
            }
            return Ok(ClassPart::Character(91));
        }
        if self.eat(b'\\') {
            let node = self.escape(true)?;
            return match &self.nodes[node] {
                Node::Literal(c, _) => Ok(ClassPart::Character(*c)),
                Node::Class(c) if c.parts.len() == 1 => {
                    let mut part = c.parts[0].clone();
                    if c.negated {
                        if let ClassPart::Kind(_, ref mut inverse) = part {
                            *inverse = !*inverse;
                        } else {
                            return Err(Error::Syntax("invalid class escape"));
                        }
                    }
                    Ok(part)
                }
                _ => Err(Error::Syntax("invalid class escape")),
            };
        }
        let c = self.ch().ok_or(Error::Syntax("missing class item"))?;
        self.at += 1;
        Ok(ClassPart::Character(c))
    }
    fn escape(&mut self, in_class: bool) -> Result<Id> {
        let ch = self.ch().ok_or(Error::Syntax("trailing escape"))?;
        self.at += 1;
        let assertion = match ch {
            65 | 96 => Some(Boundary::TextStart),
            122 | 39 => Some(Boundary::TextEnd),
            90 => Some(Boundary::SoftEnd),
            71 => Some(Boundary::Continue),
            98 if !in_class => Some(Boundary::Word),
            66 if !in_class => Some(Boundary::NotWord),
            60 => Some(Boundary::WordStart),
            62 => Some(Boundary::WordEnd),
            _ => None,
        };
        if let Some(boundary) = assertion {
            return Ok(self.node(Node::Boundary(boundary)));
        }
        if ch == 75 && !in_class {
            return Ok(self.node(Node::Keep));
        }
        if ch == 81 && !in_class {
            let mut items = Vec::new();
            while let Some(value) = self.ch() {
                if value == 92 && self.at + 1 == self.text.len() {
                    return Err(Error::Syntax("unterminated quote escape"));
                }
                if value == 92 && self.text.get(self.at + 1) == Some(&69) {
                    self.at += 2;
                    break;
                }
                self.at += 1;
                items.push(self.node(Node::Literal(value, self.options.case)));
            }
            return Ok(self.node(Node::Quoted(items)));
        }
        if ch == 88 && !in_class {
            return Ok(self.node(Node::Grapheme(self.options.case)));
        }
        if ch == 67 && !in_class {
            return Ok(self.node(Node::Any(true)));
        }
        if ch == 82 && !in_class {
            let cr = self.node(Node::Literal(13, false));
            let lf = self.node(Node::Literal(10, false));
            let pair = self.node(Node::Sequence(vec![cr, lf]));
            let vertical = self.node(Node::Class(CharacterClass {
                negated: false,
                parts: vec![ClassPart::Kind(0x2000, false), ClassPart::Character(0x85)],
                case: false,
            }));
            let alt = self.node(Node::Alternatives(vec![pair, vertical]));
            return Ok(self.node(Node::Atomic(alt)));
        }
        if ch == 112 || ch == 80 {
            let name = if self.eat(b'{') {
                self.until(b'}')?
            } else {
                let c = self.ch().ok_or(Error::Syntax("missing property"))?;
                self.at += 1;
                vec![c]
            };
            let kind = Self::class_name(&name).ok_or(Error::Syntax("unknown property"))?;
            return Ok(self.node(Node::Class(CharacterClass {
                negated: ch == 80,
                parts: vec![ClassPart::Kind(kind, false)],
                case: self.options.case,
            })));
        }
        if matches!(
            ch,
            100 | 68 | 119 | 87 | 115 | 83 | 104 | 72 | 118 | 86 | 108 | 76 | 117 | 85
        ) {
            let low = if ch < 97 { ch + 32 } else { ch };
            let kind = Self::class_name(&[low]).ok_or(Error::Syntax("unknown class escape"))?;
            return Ok(self.node(Node::Class(CharacterClass {
                negated: ch < 97,
                parts: vec![ClassPart::Kind(kind, false)],
                case: self.options.case,
            })));
        }
        if (ch == 107 || ch == 103) && !in_class {
            let delimiter = if self.eat(b'<') {
                b'>'
            } else if self.eat(b'\'') {
                b'\''
            } else if self.eat(b'{') {
                b'}'
            } else {
                0
            };
            let backward = self.eat(b'-');
            let r = if let Some(number) = self.decimal() {
                let number = if backward {
                    self.next_group
                        .checked_sub(number)
                        .ok_or(Error::Syntax("invalid relative backreference"))?
                } else {
                    number
                };
                if number == 0 {
                    return Err(Error::Syntax("zero extended backreference"));
                }
                if delimiter != 0 {
                    self.expect(delimiter)?
                }
                Reference::Number(number)
            } else {
                if delimiter == 0 || backward {
                    return Err(Error::Syntax("invalid extended reference"));
                }
                let name = self.until(delimiter)?;
                if !self.names.contains_key(&name) {
                    return Err(Error::Syntax("unknown preceding named capture"));
                }
                Reference::Name(name)
            };
            return Ok(self.node(Node::Backref(r, self.options.case)));
        }
        if (49..=57).contains(&ch) && !in_class {
            let value = usize::from(ch - 48);
            return Ok(self.node(Node::Backref(Reference::Number(value), self.options.case)));
        }
        let value = match ch {
            97 => 7,
            98 => 8,
            101 => 27,
            102 => 12,
            110 => 10,
            114 => 13,
            116 => 9,
            99 => {
                let c = self
                    .ch()
                    .ok_or(Error::Syntax("missing control character"))?;
                self.at += 1;
                if self.wide {
                    c % 32
                } else {
                    ((c as u8 as i8 as i32) % 32) as u8 as u16
                }
            }
            120 => {
                let braced = self.eat(b'{');
                let start = self.at;
                let mut value = 0u32;
                let mut digits = 0;
                while let Some(c) = self.ch() {
                    let d = match c {
                        48..=57 => u32::from(c - 48),
                        65..=70 => u32::from(c - 65 + 10),
                        97..=102 => u32::from(c - 97 + 10),
                        _ => break,
                    };
                    if !braced && digits == 2 {
                        break;
                    }
                    value = value
                        .checked_mul(16)
                        .and_then(|v| v.checked_add(d))
                        .ok_or(Error::Syntax("hex escape too large"))?;
                    self.at += 1;
                    digits += 1;
                }
                if self.at == start {
                    return Err(Error::Syntax("missing hex value"));
                }
                if braced {
                    self.expect(b'}')?
                }
                if value
                    > if self.wide {
                        65535
                    } else if braced {
                        127
                    } else {
                        255
                    }
                {
                    return Err(Error::Syntax("hex value outside character range"));
                }
                value as u16
            }
            48 => {
                let mut value = 0u16;
                for _ in 0..3 {
                    if let Some(c @ 48..=55) = self.ch() {
                        value = (value << 3) | (c - 48);
                        self.at += 1
                    } else {
                        break;
                    }
                }
                if !self.wide && value > 127 {
                    return Err(Error::Syntax("octal value outside signed char range"));
                }
                value
            }
            78 => {
                self.expect(b'{')?;
                let name = self.until(b'}')?;
                let chars = Self::collating(&name)?;
                if chars.len() != 1 {
                    return Err(Error::Syntax("multi-unit named character"));
                }
                chars[0]
            }
            49..=57 if in_class => {
                return Err(Error::Syntax("octal class escape must start with zero"));
            }
            _ => ch,
        };
        Ok(self.node(Node::Literal(value, self.options.case)))
    }
}
