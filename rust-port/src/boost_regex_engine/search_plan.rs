use super::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Restart {
    Any,
    Line,
    Word,
    Buffer,
    Continue,
}
pub(super) struct Plan {
    pub map: [bool; 256],
    pub nullable: bool,
    pub restart: Restart,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            map: [true; 256],
            nullable: true,
            restart: Restart::Any,
        }
    }
}
impl Plan {
    pub fn compile(regex: &Regex) -> Self {
        let (map, nullable) = first(regex, regex.root, &mut Vec::new());
        Self {
            map,
            nullable,
            restart: restart(regex, regex.root),
        }
    }
}
fn restart(r: &Regex, id: Id) -> Restart {
    match &r.nodes[id] {
        Node::Group(_, child) => restart(r, *child),
        Node::Sequence(ids) | Node::Quoted(ids) => {
            ids.first().map_or(Restart::Any, |id| restart(r, *id))
        }
        Node::Boundary(Boundary::LineStart) => Restart::Line,
        Node::Boundary(Boundary::WordStart) => Restart::Word,
        Node::Boundary(Boundary::TextStart) => Restart::Buffer,
        Node::Boundary(Boundary::Continue) => Restart::Continue,
        _ => Restart::Any,
    }
}
fn first(r: &Regex, id: Id, visiting: &mut Vec<Id>) -> ([bool; 256], bool) {
    walk(r, id, ([true; 256], true), visiting)
}
fn walk(
    r: &Regex,
    id: Id,
    tail: ([bool; 256], bool),
    visiting: &mut Vec<Id>,
) -> ([bool; 256], bool) {
    if visiting.contains(&id) {
        return ([true; 256], true);
    }
    visiting.push(id);
    let result = match &r.nodes[id] {
        Node::Literal(value, case) => (
            std::array::from_fn(|c| {
                if *case {
                    r.traits.lower(c as u16) == r.traits.lower(*value)
                } else {
                    c as u16 == *value
                }
            }),
            false,
        ),
        Node::Class(class) => {
            if class
                .parts
                .iter()
                .any(|p| matches!(p, ClassPart::Collating(..)))
            {
                ([true; 256], false)
            } else {
                (
                    std::array::from_fn(|c| {
                        super::vm::class_matches(r, class, c as u16) != class.negated
                    }),
                    false,
                )
            }
        }
        Node::Any(_) | Node::Grapheme(_) => ([true; 256], false),
        Node::Backref(..) | Node::Look { .. } | Node::Definition => ([true; 256], true),
        Node::Control(Control::Accept) => ([true; 256], true),
        Node::Control(Control::Commit | Control::Prune | Control::Skip(_)) => ([true; 256], tail.1),
        Node::Boundary(Boundary::LineEnd) => (
            std::array::from_fn(|c| matches!(c, 10 | 13 | 12 | 133)),
            tail.1,
        ),
        Node::Boundary(Boundary::SoftEnd) => (std::array::from_fn(|c| matches!(c, 10 | 13)), true),
        Node::Boundary(Boundary::TextEnd) => ([false; 256], true),
        Node::Boundary(Boundary::WordStart) => (
            std::array::from_fn(|c| tail.0[c] && r.traits.kind(c as u16, 0x504, false)),
            tail.1,
        ),
        Node::Boundary(Boundary::WordEnd) => (
            std::array::from_fn(|c| tail.0[c] && !r.traits.kind(c as u16, 0x504, false)),
            tail.1,
        ),
        Node::Group(_, child) => walk(r, *child, tail, visiting),
        Node::Atomic(child) => walk(r, *child, ([true; 256], true), visiting),
        Node::Repeat { child, .. } => {
            let (mut map, null) = walk(r, *child, tail, visiting);
            for (value, tail_value) in map.iter_mut().zip(tail.0) {
                *value |= tail_value;
            }
            (map, tail.1 || null)
        }
        Node::Alternatives(ids) => {
            let mut map = [false; 256];
            let mut null = false;
            for id in ids {
                let (next, n) = walk(r, *id, tail, visiting);
                for c in 0..256 {
                    map[c] |= next[c]
                }
                null |= n;
            }
            (map, null)
        }
        Node::Sequence(ids) | Node::Quoted(ids) => {
            let mut result = tail;
            for id in ids.iter().rev() {
                result = walk(r, *id, result, visiting)
            }
            result
        }
        Node::Conditional(_, yes, no) => {
            let (mut map, a) = walk(r, *yes, tail, visiting);
            let (next, b) = walk(r, *no, tail, visiting);
            for c in 0..256 {
                map[c] |= next[c]
            }
            (map, a || b)
        }
        Node::Call(reference) => r
            .ids(reference)
            .ok()
            .and_then(|ids| ids.first().copied())
            .and_then(|id| r.groups[id])
            .map_or(([true; 256], true), |id| walk(r, id, tail, visiting)),
        _ => tail,
    };
    visiting.pop();
    result
}
