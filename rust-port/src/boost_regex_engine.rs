//! The regular expressions of the product, compatible with Boost. Known differences from
//! it are listed at `Patterns::boost` in `tests/engine/regex.rs`.
use std::collections::BTreeMap;
#[path = "boost_regex_engine/input.rs"]
mod input;
pub use input::Input;

#[path = "boost_regex_engine/parser.rs"]
mod parser;
#[path = "boost_regex_engine/search_plan.rs"]
mod search_plan;
#[path = "boost_regex_engine/traits.rs"]
mod traits;
#[path = "boost_regex_engine/vm.rs"]
mod vm;
pub use vm::Match;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Syntax(&'static str),
    Complexity,
    /// The engine panicked, which is a defect of it.
    Internal,
}
type Result<T> = std::result::Result<T, Error>;
type Id = usize;

#[derive(Clone, Copy, Debug)]
struct Options {
    case: bool,
    dot: bool,
    multiline: bool,
    extended: bool,
}
#[derive(Clone, Debug)]
enum Reference {
    Number(usize),
    Name(Vec<u16>),
}
#[derive(Clone, Debug)]
enum Predicate {
    Capture(Reference),
    Assertion(Id, bool, bool),
    Recursion(Option<Reference>),
}
#[derive(Clone, Copy, Debug)]
enum Boundary {
    LineStart,
    LineEnd,
    TextStart,
    TextEnd,
    SoftEnd,
    Word,
    NotWord,
    WordStart,
    WordEnd,
    Continue,
}
#[derive(Clone, Debug)]
enum ClassPart {
    Collating(Vec<u16>, bool),
    Character(u16),
    Range(u16, u16),
    Kind(u32, bool),
    Equivalence(u16),
}
#[derive(Clone, Debug)]
struct CharacterClass {
    negated: bool,
    parts: Vec<ClassPart>,
    case: bool,
}
#[derive(Clone, Debug)]
enum Control {
    Fail,
    Accept,
    Skip(Option<Vec<u16>>),
    Commit,
    Prune,
    Then,
}
#[derive(Clone, Debug)]
enum Node {
    Quoted(Vec<Id>),
    Directive,
    Empty,
    Literal(u16, bool),
    Class(CharacterClass),
    Any(bool),
    Grapheme(bool),
    Boundary(Boundary),
    Sequence(Vec<Id>),
    Alternatives(Vec<Id>),
    Group(usize, Id),
    Repeat {
        child: Id,
        min: usize,
        max: usize,
        greedy: bool,
    },
    Atomic(Id),
    Look {
        child: Id,
        negative: bool,
        behind: bool,
    },
    Backref(Reference, bool),
    Call(Reference),
    Conditional(Predicate, Id, Id),
    Definition,
    Keep,
    Control(Control),
}

pub struct Regex {
    nodes: Vec<Node>,
    root: Id,
    groups: Vec<Option<Id>>,
    names: BTreeMap<Vec<u16>, Vec<usize>>,
    wide: bool,
    traits: traits::Traits,
    program: vm::Program,
    plan: search_plan::Plan,
}
impl Regex {
    pub fn named_capture<T>(&self, name: &[u16], spans: &[Option<T>]) -> Option<usize> {
        let ids = self.names.get(name)?;
        ids.iter()
            .copied()
            .find(|id| spans.get(*id).is_some_and(|value| value.is_some()))
            .or_else(|| ids.first().copied())
    }
    pub fn new(pattern: &[u16], wide: bool, sensitive: bool, dot: bool) -> Result<Self> {
        let tree = parser::Parser::new(pattern, wide, sensitive, dot).parse()?;
        let traits = traits::Traits::new(wide);
        let mut regex = Self {
            nodes: tree.nodes,
            root: tree.root,
            groups: tree.groups,
            names: tree.names,
            wide,
            traits,
            program: vm::Program::default(),
            plan: search_plan::Plan::default(),
        };
        for body in regex.groups.iter().flatten() {
            regex.check_recursion_prefix(*body, None)?;
        }
        regex.program = vm::Program::compile(&regex)?;
        regex.plan = search_plan::Plan::compile(&regex);
        Ok(regex)
    }
    /// An expression whose search panics, to test what contains the panic.
    #[cfg(test)]
    pub fn broken(mut self) -> Self {
        self.program = vm::Program::default();
        self
    }
    pub fn inspect_input(
        &self,
        text: &dyn Input,
        start: usize,
        end: usize,
    ) -> Result<vm::SearchResult> {
        vm::inspect(self, text, start, end)
    }
    fn check_recursion_prefix(&self, id: Id, active: Option<usize>) -> Result<bool> {
        Ok(match &self.nodes[id] {
            Node::Call(reference) => {
                let group = self.ids(reference)?[0];
                if active == Some(group) {
                    return Err(Error::Syntax("infinite zero-consumption recursion"));
                }
                if active.is_some() {
                    true
                } else {
                    self.check_recursion_prefix(
                        self.groups[group].ok_or(Error::Syntax("undefined recursion"))?,
                        Some(group),
                    )?
                }
            }
            Node::Group(_, child) => self.check_recursion_prefix(*child, active)?,
            Node::Sequence(ids) | Node::Quoted(ids) => {
                let mut stop = false;
                for id in ids {
                    if self.check_recursion_prefix(*id, active)? {
                        stop = true;
                        break;
                    }
                }
                stop
            }
            Node::Alternatives(ids) => ids
                .first()
                .map_or(Ok(false), |id| self.check_recursion_prefix(*id, active))?,
            Node::Repeat { child, .. } | Node::Atomic(child) => {
                self.check_recursion_prefix(*child, active)?;
                true
            }
            Node::Literal(..)
            | Node::Class(_)
            | Node::Any(_)
            | Node::Grapheme(_)
            | Node::Look { .. }
            | Node::Backref(..)
            | Node::Definition
            | Node::Conditional(..) => true,
            _ => false,
        })
    }
    fn ids(&self, reference: &Reference) -> Result<Vec<usize>> {
        match reference {
            Reference::Number(id) if *id < self.groups.len() => Ok(vec![*id]),
            Reference::Name(name) => self
                .names
                .get(name)
                .cloned()
                .ok_or(Error::Syntax("unknown capture name")),
            _ => Err(Error::Syntax("unknown capture number")),
        }
    }
    fn width(&self, id: Id) -> Option<usize> {
        match &self.nodes[id] {
            Node::Empty
            | Node::Directive
            | Node::Boundary(_)
            | Node::Look { .. }
            | Node::Definition
            | Node::Keep
            | Node::Control(_) => Some(0),
            Node::Literal(..) | Node::Any(_) => Some(1),
            Node::Class(class) => {
                if class.negated {
                    return Some(1);
                }
                let mut length = None;
                for part in &class.parts {
                    let n = if let ClassPart::Collating(chars, _) = part {
                        chars.len()
                    } else {
                        1
                    };
                    if length.is_some_and(|l| l != n) {
                        return None;
                    }
                    length = Some(n);
                }
                length.or(Some(1))
            }
            Node::Sequence(ids) | Node::Quoted(ids) => ids
                .iter()
                .try_fold(0usize, |sum, id| sum.checked_add(self.width(*id)?)),
            Node::Alternatives(ids) => {
                let first = self.width(*ids.first()?)?;
                if ids.iter().all(|id| self.width(*id) == Some(first)) {
                    Some(first)
                } else {
                    None
                }
            }
            Node::Group(_, child) | Node::Atomic(child) => self.width(*child),
            Node::Repeat {
                child, min, max, ..
            } if min == max => self.width(*child)?.checked_mul(*min),
            _ => None,
        }
    }
}
