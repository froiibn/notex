use super::*;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub spans: Vec<Option<(usize, usize)>>,
    pub last_closed: usize,
}
#[derive(Clone)]
enum Test {
    Capture(Vec<usize>),
    Look {
        program: usize,
        negative: bool,
        width: Option<usize>,
    },
    Recursion(Option<Vec<usize>>),
}
#[derive(Clone)]
enum Primitive {
    Literal(u16, bool),
    Any(bool),
    Class(CharacterClass),
}
#[derive(Clone)]
enum Instruction {
    FastRepeat {
        atom: Primitive,
        min: usize,
        max: usize,
        greedy: bool,
    },
    End,
    Return,
    Literal(u16, bool),
    Class(CharacterClass),
    Any(bool),
    Grapheme(bool),
    Boundary(Boundary),
    Split(usize, usize),
    Jump(usize),
    Open(usize),
    Close(usize),
    AtomicStart,
    AtomicEnd,
    Keep,
    Backref(Vec<usize>, bool),
    Call(usize),
    Test(Test, usize, usize),
    Look {
        program: usize,
        negative: bool,
        width: Option<usize>,
    },
    RepeatStart(usize),
    RepeatChoice {
        slot: usize,
        min: usize,
        max: usize,
        greedy: bool,
        body: usize,
        end: usize,
    },
    RepeatEnd {
        slot: usize,
        min: usize,
        choice: usize,
        end: usize,
    },
    Control(Control),
}
#[derive(Default)]
pub(super) struct Program {
    blocks: Vec<Vec<Instruction>>,
    root_call: usize,
    repeats: usize,
    leading: Option<usize>,
}
struct Compiler<'a> {
    regex: &'a Regex,
    program: Program,
}
impl Program {
    pub fn compile(regex: &Regex) -> Result<Self> {
        let groups = regex.groups.len();
        let mut compiler = Compiler {
            regex,
            program: Program {
                blocks: vec![Vec::new(); groups + 1],
                root_call: groups,
                repeats: 0,
                leading: None,
            },
        };
        for id in 0..groups {
            let mut code = Vec::new();
            if id > 0 {
                code.push(Instruction::Open(id));
            }
            let body = regex.groups[id].ok_or(Error::Syntax("undefined group"))?;
            compiler.visit(body, &mut code)?;
            if id > 0 {
                code.push(Instruction::Close(id));
            }
            code.push(if id == 0 {
                Instruction::End
            } else {
                Instruction::Return
            });
            compiler.program.blocks[id] = code;
        }
        let mut code = Vec::new();
        compiler.visit(regex.root, &mut code)?;
        code.push(Instruction::Return);
        compiler.program.blocks[groups] = code;
        if !regex
            .nodes
            .iter()
            .any(|node| matches!(node, Node::Backref(..)))
        {
            for (pc, instruction) in compiler.program.blocks[0].iter().enumerate() {
                match instruction {
                    Instruction::Open(_)
                    | Instruction::Close(_)
                    | Instruction::Boundary(
                        Boundary::LineStart
                        | Boundary::LineEnd
                        | Boundary::Word
                        | Boundary::NotWord
                        | Boundary::WordStart
                        | Boundary::WordEnd
                        | Boundary::TextStart
                        | Boundary::TextEnd
                        | Boundary::Continue,
                    )
                    | Instruction::Look { .. }
                    | Instruction::AtomicStart => {}
                    Instruction::FastRepeat { .. } => {
                        compiler.program.leading = Some(pc);
                        break;
                    }
                    _ => break,
                }
            }
        }
        Ok(compiler.program)
    }
}
impl Compiler<'_> {
    fn look(
        &mut self,
        child: Id,
        negative: bool,
        behind: bool,
    ) -> Result<(usize, bool, Option<usize>)> {
        let width = if behind {
            Some(
                self.regex
                    .width(child)
                    .ok_or(Error::Syntax("lookbehind must have fixed width"))?,
            )
        } else {
            None
        };
        let id = self.program.blocks.len();
        self.program.blocks.push(Vec::new());
        let mut code = Vec::new();
        self.visit(child, &mut code)?;
        code.push(Instruction::End);
        self.program.blocks[id] = code;
        Ok((id, negative, width))
    }
    fn predicate(&mut self, predicate: Predicate) -> Result<Test> {
        Ok(match predicate {
            Predicate::Capture(r) => Test::Capture(self.regex.ids(&r)?),
            Predicate::Recursion(r) => {
                Test::Recursion(r.as_ref().map(|r| self.regex.ids(r)).transpose()?)
            }
            Predicate::Assertion(child, negative, behind) => {
                let (program, negative, width) = self.look(child, negative, behind)?;
                Test::Look {
                    program,
                    negative,
                    width,
                }
            }
        })
    }
    fn visit(&mut self, id: Id, code: &mut Vec<Instruction>) -> Result<()> {
        match self.regex.nodes[id].clone() {
            Node::Empty | Node::Directive | Node::Definition => {}
            Node::Literal(c, case) => code.push(Instruction::Literal(c, case)),
            Node::Class(c) => {
                for part in &c.parts {
                    if let ClassPart::Range(a, b) = *part
                        && if c.case {
                            self.regex.traits.lower(a) > self.regex.traits.lower(b)
                        } else {
                            a > b
                        } {
                            return Err(Error::Syntax("reversed case-normalized class range"));
                        }
                }
                code.push(Instruction::Class(c));
            }
            Node::Any(dot) => code.push(Instruction::Any(dot)),
            Node::Grapheme(case) => code.push(Instruction::Grapheme(case)),
            Node::Boundary(b) => code.push(Instruction::Boundary(b)),
            Node::Sequence(ids) | Node::Quoted(ids) => {
                for id in ids {
                    self.visit(id, code)?
                }
            }
            Node::Alternatives(ids) => {
                let mut ends = Vec::new();
                let count = ids.len();
                for (index, id) in ids.into_iter().enumerate() {
                    if index + 1 < count {
                        let split = code.len();
                        code.push(Instruction::Split(split + 1, 0));
                        self.visit(id, code)?;
                        ends.push(code.len());
                        code.push(Instruction::Jump(0));
                        let next = code.len();
                        if let Instruction::Split(_, second) = &mut code[split] {
                            *second = next;
                        }
                    } else {
                        self.visit(id, code)?
                    }
                }
                let end = code.len();
                for at in ends {
                    code[at] = Instruction::Jump(end)
                }
            }
            Node::Group(group, child) => {
                code.push(Instruction::Open(group));
                self.visit(child, code)?;
                code.push(Instruction::Close(group));
            }
            Node::Repeat {
                child,
                min,
                max,
                greedy,
            } => {
                let atom = match &self.regex.nodes[child] {
                    Node::Literal(c, case) => Some(Primitive::Literal(*c, *case)),
                    Node::Any(dot) => Some(Primitive::Any(*dot)),
                    Node::Class(class)
                        if !class
                            .parts
                            .iter()
                            .any(|p| matches!(p, ClassPart::Collating(..))) =>
                    {
                        Some(Primitive::Class(class.clone()))
                    }
                    _ => None,
                };
                if let Some(atom) = atom {
                    self.visit(child, &mut Vec::new())?;
                    code.push(Instruction::FastRepeat {
                        atom,
                        min,
                        max,
                        greedy,
                    });
                    return Ok(());
                }
                let slot = self.program.repeats;
                self.program.repeats += 1;
                code.push(Instruction::RepeatStart(slot));
                let choice = code.len();
                code.push(Instruction::End);
                let body = code.len();
                self.visit(child, code)?;
                let repeat_end = code.len();
                code.push(Instruction::End);
                let end = code.len();
                code[choice] = Instruction::RepeatChoice {
                    slot,
                    min,
                    max,
                    greedy,
                    body,
                    end,
                };
                code[repeat_end] = Instruction::RepeatEnd {
                    slot,
                    min,
                    choice,
                    end,
                };
            }
            Node::Atomic(child) => {
                code.push(Instruction::AtomicStart);
                self.visit(child, code)?;
                code.push(Instruction::AtomicEnd);
            }
            Node::Look {
                child,
                negative,
                behind,
            } => {
                let (program, negative, width) = self.look(child, negative, behind)?;
                code.push(Instruction::Look {
                    program,
                    negative,
                    width,
                });
            }
            Node::Backref(r, case) => code.push(Instruction::Backref(self.regex.ids(&r)?, case)),
            Node::Call(r) => {
                let id = *self
                    .regex
                    .ids(&r)?
                    .first()
                    .ok_or(Error::Syntax("empty call target"))?;
                code.push(Instruction::Call(id));
            }
            Node::Conditional(predicate, yes, no) => {
                let predicate = self.predicate(predicate)?;
                let at = code.len();
                code.push(Instruction::End);
                let truth = code.len();
                self.visit(yes, code)?;
                let jump = code.len();
                code.push(Instruction::End);
                let falsity = code.len();
                self.visit(no, code)?;
                let end = code.len();
                code[at] = Instruction::Test(predicate, truth, falsity);
                code[jump] = Instruction::Jump(end);
            }
            Node::Keep => code.push(Instruction::Keep),
            Node::Control(control) => code.push(Instruction::Control(control)),
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
struct Repeat {
    count: usize,
    position: usize,
}
#[derive(Clone)]
struct Frame {
    start: usize,
    program: usize,
    pc: usize,
    group: usize,
    position: usize,
    captures: Vec<Option<(usize, usize)>>,
    open: Vec<Option<usize>>,
    repeats: Vec<Repeat>,
    last_closed: usize,
}
type AtomicCheckpoint = (usize, Vec<Option<(usize, usize)>>);

#[derive(Clone)]
struct State {
    position: usize,
    start: usize,
    captures: Vec<Option<(usize, usize)>>,
    open: Vec<Option<usize>>,
    repeats: Vec<Repeat>,
    calls: Vec<Frame>,
    atomic: Vec<AtomicCheckpoint>,
    persistent: Vec<Option<(usize, usize)>>,
    marks: BTreeMap<Vec<u16>, usize>,
    last_closed: usize,
    skip: Option<usize>,
    commit: bool,
}
struct Job {
    program: usize,
    pc: usize,
    state: State,
    fast: Option<Fast>,
}
/// A repeat of one primitive, of which a job saves the position after `count` times.
struct Fast {
    atom: Primitive,
    count: usize,
    bound: usize,
    greedy: bool,
    origin: usize,
    visited: Vec<usize>,
}
struct Machine<'a> {
    regex: &'a Regex,
    text: &'a dyn Input,
    end: usize,
    search_start: usize,
    steps: usize,
    limit: usize,
    failed: Option<State>,
    restart: Option<usize>,
}
impl Machine<'_> {
    fn primitive(&self, atom: &Primitive, position: usize) -> bool {
        if position >= self.end {
            return false;
        }
        let value = self.text.unit(position).unwrap();
        match atom {
            Primitive::Literal(c, case) => {
                if *case {
                    self.regex.traits.lower(*c) == self.regex.traits.lower(value)
                } else {
                    *c == value
                }
            }
            Primitive::Any(dot) => *dot || !self.regex.traits.separator(value),
            Primitive::Class(class) => {
                self.class(class, value) != class.negated
                    && (!self.regex.wide || !self.text.same(position, self.text.next(position)))
            }
        }
    }
    fn class(&self, class: &CharacterClass, value: u16) -> bool {
        class_matches(self.regex, class, value)
    }
    fn boundary(&self, boundary: Boundary, position: usize) -> bool {
        let previous = if self.text.same(position, 0) {
            None
        } else {
            self.text.previous(position).and_then(|p| self.text.unit(p))
        };
        let current = self.text.unit(position).filter(|_| position < self.end);
        let word = |c: Option<u16>| c.is_some_and(|c| self.regex.traits.kind(c, 0x504, false));
        match boundary {
            Boundary::TextStart => self.text.same(position, 0),
            Boundary::TextEnd => self.text.same(position, self.end),
            Boundary::SoftEnd => {
                let mut at = position;
                while at < self.end {
                    if !self
                        .text
                        .unit(at)
                        .is_some_and(|c| self.regex.traits.separator(c))
                    {
                        return false;
                    }
                    at = self.text.next(at);
                }
                true
            }
            Boundary::LineStart => {
                self.text.same(position, 0)
                    || previous.is_some_and(|c| {
                        self.regex.traits.separator(c) && !(c == 13 && current == Some(10))
                    })
            }
            Boundary::LineEnd => {
                self.text.same(position, self.end)
                    || current.is_some_and(|c| {
                        self.regex.traits.separator(c) && !(c == 10 && previous == Some(13))
                    })
            }
            Boundary::Word => word(previous) != word(current),
            Boundary::NotWord => word(previous) == word(current),
            Boundary::WordStart => !word(previous) && word(current),
            Boundary::WordEnd => word(previous) && !word(current),
            Boundary::Continue => self.text.same(position, self.search_start),
        }
    }
    fn look(
        &mut self,
        program: usize,
        negative: bool,
        width: Option<usize>,
        state: &State,
    ) -> Result<Option<State>> {
        let Some(start) = width.map_or(Some(state.position), |width| {
            self.text.rewind(state.position, width)
        }) else {
            return Ok(if negative { Some(state.clone()) } else { None });
        };
        let mut child = state.clone();
        child.position = start;
        let (found, _, _) = self.run(program, child, None)?;
        Ok(if negative {
            if found.is_none() {
                Some(state.clone())
            } else {
                None
            }
        } else {
            found.map(|mut found| {
                found.position = state.position;
                found
            })
        })
    }
    fn test(&mut self, test: Test, state: &State) -> Result<Option<State>> {
        Ok(match test {
            Test::Capture(ids) => {
                if ids.iter().any(|id| state.captures[*id].is_some()) {
                    Some(state.clone())
                } else {
                    None
                }
            }
            Test::Recursion(ids) => {
                if state
                    .calls
                    .iter()
                    .any(|frame| ids.as_ref().is_none_or(|ids| ids.contains(&frame.group)))
                {
                    Some(state.clone())
                } else {
                    None
                }
            }
            Test::Look {
                program,
                negative,
                width,
            } => return self.look(program, negative, width, state),
        })
    }
    fn run(
        &mut self,
        mut program: usize,
        mut state: State,
        required_end: Option<usize>,
    ) -> Result<(Option<State>, Option<usize>, bool)> {
        let mut pc = 0;
        let mut jobs: Vec<Job> = Vec::new();
        let mut skip = None;
        let mut committed = false;
        loop {
            self.steps += 1;
            if self.steps > self.limit || jobs.len() > 1_000_000 || state.calls.len() > 256 {
                return Err(Error::Complexity);
            }
            let instruction = self.regex.program.blocks[program]
                .get(pc)
                .ok_or(Error::Syntax("invalid program counter"))?
                .clone();
            let mut failed = false;
            match instruction {
                Instruction::End => {
                    if required_end.is_none_or(|end| self.text.same(end, state.position)) {
                        return Ok((Some(state), skip, committed));
                    }
                    failed = true;
                }
                Instruction::Return => {
                    let frame = state
                        .calls
                        .pop()
                        .ok_or(Error::Syntax("return without call"))?;
                    state.captures = frame.captures;
                    state.start = frame.start;
                    state.open = frame.open;
                    state.repeats = frame.repeats;
                    state.last_closed = frame.last_closed;
                    program = frame.program;
                    pc = frame.pc;
                    continue;
                }
                Instruction::Literal(value, case) => {
                    if state.position < self.end
                        && if case {
                            self.regex.traits.lower(value)
                                == self
                                    .regex
                                    .traits
                                    .lower(self.text.unit(state.position).unwrap())
                        } else {
                            Some(value) == self.text.unit(state.position)
                        }
                    {
                        state.position = self.text.next(state.position);
                    } else {
                        failed = true;
                    }
                }
                Instruction::Class(class) => {
                    let pair = class.parts.iter().find_map(|part| {
                        if let ClassPart::Collating(chars, equivalence) = part {
                            let end = self.text.advance(state.position, chars.len());
                            if end <= self.end
                                && if *equivalence {
                                    self.regex.traits.equivalent(
                                        &self.text.values(state.position, end).unwrap_or_default(),
                                        chars,
                                    )
                                } else {
                                    self.text
                                        .values(state.position, end)
                                        .unwrap_or_default()
                                        .iter()
                                        .zip(chars)
                                        .all(|(a, b)| {
                                            if class.case {
                                                self.regex.traits.lower(*a)
                                                    == self.regex.traits.lower(*b)
                                            } else {
                                                a == b
                                            }
                                        })
                                }
                            {
                                Some(chars.len())
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    });
                    let single = state.position < self.end
                        && self.class(&class, self.text.unit(state.position).unwrap());
                    if state.position < self.end
                        && (!self.regex.wide
                            || !self.text.same(
                                state.position,
                                self.text.advance(state.position, pair.unwrap_or(1)),
                            ))
                        && if class.negated {
                            pair.is_none() && !single
                        } else {
                            pair.is_some() || single
                        }
                    {
                        state.position = self.text.advance(
                            state.position,
                            if class.negated { 1 } else { pair.unwrap_or(1) },
                        );
                    } else {
                        failed = true;
                    }
                }
                Instruction::Any(dot) => {
                    if state.position < self.end
                        && (dot
                            || !self
                                .regex
                                .traits
                                .separator(self.text.unit(state.position).unwrap()))
                    {
                        state.position = self.text.next(state.position);
                    } else {
                        failed = true;
                    }
                }
                Instruction::Grapheme(case) => {
                    let fold = |c| if case { self.regex.traits.lower(c) } else { c };
                    if self.text.same(state.position, self.end)
                        || self
                            .regex
                            .traits
                            .combining(fold(self.text.unit(state.position).unwrap()))
                    {
                        failed = true;
                    } else {
                        state.position = self.text.next(state.position);
                        while state.position < self.end
                            && self
                                .regex
                                .traits
                                .combining(fold(self.text.unit(state.position).unwrap()))
                        {
                            state.position = self.text.next(state.position);
                        }
                    }
                }
                Instruction::Boundary(boundary) => {
                    // Boost steps back and forth for \b and \B, which in malformed text
                    // moves the position back, even before the start of the match.
                    failed = !self.boundary(boundary, state.position);
                }
                Instruction::Split(first, second) => {
                    jobs.push(Job {
                        program,
                        pc: second,
                        state: state.clone(),
                        fast: None,
                    });
                    pc = first;
                    continue;
                }
                Instruction::Jump(next) => {
                    pc = next;
                    continue;
                }
                Instruction::Open(group) => {
                    state.open[group] = Some(state.position);
                    state.captures[group] = None;
                }
                Instruction::Close(group) => {
                    state.captures[group] = Some((
                        state.open[group].take().unwrap_or(state.position),
                        state.position,
                    ));
                    state.last_closed = group;
                }
                Instruction::AtomicStart => state.atomic.push((jobs.len(), state.captures.clone())),
                Instruction::AtomicEnd => {
                    let (length, before) = state
                        .atomic
                        .pop()
                        .ok_or(Error::Syntax("atomic end without start"))?;
                    jobs.truncate(length);
                    // Boost's committed atomic captures remain visible when an
                    // outer alternative/restart later succeeds. Preserve this
                    // observable behavior instead of modern-engine semantics.
                    for (id, old) in before.iter().enumerate().skip(1) {
                        if *old != state.captures[id] {
                            state.persistent[id] = state.captures[id];
                            for job in &mut jobs {
                                job.state.captures[id] = state.captures[id];
                                job.state.persistent[id] = state.captures[id];
                            }
                        }
                    }
                }
                Instruction::Keep => state.start = state.position,
                Instruction::Backref(ids, case) => {
                    if let Some((start, end)) = ids.iter().find_map(|id| state.captures[*id]) {
                        let mut source = start;
                        let mut target = state.position;
                        while !self.text.same(source, end) {
                            if target >= self.end {
                                failed = true;
                                break;
                            }
                            let a = self.text.unit(source).unwrap();
                            let b = self.text.unit(target).unwrap();
                            if if case {
                                self.regex.traits.lower(a) != self.regex.traits.lower(b)
                            } else {
                                a != b
                            } {
                                failed = true;
                                break;
                            }
                            source = self.text.next(source);
                            target = self.text.next(target);
                        }
                        if !failed {
                            state.position = target;
                        }
                    } else {
                        failed = true;
                    }
                }
                Instruction::Call(group) => {
                    if state.calls.iter().any(|frame| {
                        frame.group == group && self.text.same(frame.position, state.position)
                    }) {
                        failed = true;
                    } else {
                        state.calls.push(Frame {
                            start: state.start,
                            program,
                            pc: pc + 1,
                            group,
                            position: state.position,
                            captures: state.captures.clone(),
                            open: state.open.clone(),
                            repeats: state.repeats.clone(),
                            last_closed: state.last_closed,
                        });
                        program = if group == 0 {
                            self.regex.program.root_call
                        } else {
                            group
                        };
                        pc = 0;
                        continue;
                    }
                }
                Instruction::Look {
                    program: child,
                    negative,
                    width,
                } => {
                    if let Some(found) = self.look(child, negative, width, &state)? {
                        state = found;
                    } else {
                        failed = true;
                    }
                }
                Instruction::Test(test, yes, no) => {
                    if let Some(found) = self.test(test, &state)? {
                        state = found;
                        pc = yes;
                    } else {
                        pc = no;
                    }
                    continue;
                }
                Instruction::FastRepeat {
                    atom,
                    min,
                    max,
                    greedy,
                } => {
                    let origin = state.position;
                    let mut count = 0;
                    while count < min && self.primitive(&atom, state.position) {
                        state.position = self.text.next(state.position);
                        count += 1;
                        self.steps += 1;
                    }
                    if count < min {
                        failed = true
                    } else {
                        if greedy {
                            while count < max && self.primitive(&atom, state.position) {
                                state.position = self.text.next(state.position);
                                count += 1;
                                self.steps += 1;
                            }
                            if program == 0 && self.regex.program.leading == Some(pc) && count < max
                            {
                                self.restart = Some(state.position)
                            }
                        }
                        if if greedy {
                            count > min
                        } else {
                            count < max && self.primitive(&atom, state.position)
                        } {
                            jobs.push(Job {
                                program,
                                pc: pc + 1,
                                state: state.clone(),
                                fast: Some(Fast {
                                    atom,
                                    count,
                                    bound: if greedy { min } else { max },
                                    greedy,
                                    origin,
                                    visited: Vec::new(),
                                }),
                            });
                        }
                    }
                }
                Instruction::RepeatStart(slot) => {
                    state.repeats[slot] = Repeat {
                        count: 0,
                        position: state.position,
                    }
                }
                Instruction::RepeatChoice {
                    slot,
                    min,
                    max,
                    greedy,
                    body,
                    end,
                } => {
                    let count = state.repeats[slot].count;
                    if count < min {
                        pc = body;
                    } else if count >= max {
                        pc = end;
                    } else if greedy {
                        jobs.push(Job {
                            program,
                            pc: end,
                            state: state.clone(),
                            fast: None,
                        });
                        pc = body;
                    } else {
                        jobs.push(Job {
                            program,
                            pc: body,
                            state: state.clone(),
                            fast: None,
                        });
                        pc = end;
                    }
                    continue;
                }
                Instruction::RepeatEnd {
                    slot,
                    min,
                    choice,
                    end,
                } => {
                    let repeated = &mut state.repeats[slot];
                    repeated.count += 1;
                    let empty = self.text.same(repeated.position, state.position);
                    repeated.position = state.position;
                    pc = if empty && repeated.count >= min {
                        end
                    } else {
                        choice
                    };
                    continue;
                }
                Instruction::Control(control) => match control {
                    Control::Fail => failed = true,
                    Control::Accept => {
                        for (id, open) in state.open.iter().enumerate() {
                            if let Some(start) = open {
                                state.captures[id] = Some((*start, state.position));
                                state.last_closed = id;
                            }
                        }
                        return Ok((Some(state), skip, committed));
                    }
                    Control::Skip(name) => {
                        skip = Some(
                            name.as_ref()
                                .and_then(|name| state.marks.get(name).copied())
                                .unwrap_or(state.position),
                        );
                        state.skip = skip;
                        jobs.clear();
                    }
                    Control::Commit => {
                        committed = true;
                        state.commit = true;
                        jobs.clear();
                    }
                    Control::Prune | Control::Then => jobs.clear(),
                },
            }
            if failed {
                if let Some(mut job) = jobs.pop() {
                    if let Some(mut fast) = job.fast.take() {
                        job.state.position = if fast.greedy {
                            self.text
                                .retreat(fast.origin, job.state.position, &mut fast.visited)
                        } else {
                            self.text.next(job.state.position)
                        };
                        if if fast.greedy {
                            fast.count -= 1;
                            fast.count > fast.bound
                        } else {
                            fast.count += 1;
                            fast.count < fast.bound
                                && self.primitive(&fast.atom, job.state.position)
                        } {
                            jobs.push(Job {
                                program: job.program,
                                pc: job.pc,
                                state: job.state.clone(),
                                fast: Some(fast),
                            });
                        }
                    }
                    program = job.program;
                    pc = job.pc;
                    state = job.state;
                } else {
                    self.failed = Some(state);
                    return Ok((None, skip, committed));
                }
            } else {
                pc += 1;
            }
        }
    }
}
pub struct SearchResult {
    pub found: Option<Match>,
    pub attempted: Option<usize>,
    pub failed_spans: Vec<Option<(usize, usize)>>,
    pub last_closed: usize,
}
pub(super) fn inspect(
    regex: &Regex,
    text: &dyn Input,
    start: usize,
    end: usize,
) -> Result<SearchResult> {
    use super::search_plan::Restart;
    let mut machine = Machine {
        regex,
        text,
        end,
        search_start: start,
        steps: 0,
        limit: 10_000_000usize.saturating_add(end.saturating_sub(start).saturating_mul(512)),
        failed: None,
        restart: None,
    };
    let mut position = start;
    // Where the scan came from, which `previous` may miss in malformed text.
    let mut before = None;
    let mut attempted = None;
    let mut initial = true;
    while position <= end {
        let at_end = text.same(position, end);
        let can_start = at_end && regex.plan.nullable
            || !at_end
                && text
                    .unit(position)
                    .is_some_and(|c| c >= 256 || regex.plan.map[c as usize]);
        let should = match regex.plan.restart {
            Restart::Buffer => initial,
            Restart::Continue => initial,
            Restart::Line => {
                initial
                    || can_start
                        && before
                            .or_else(|| text.previous(position))
                            .and_then(|p| text.unit(p))
                            .is_some_and(|c| regex.traits.separator(c))
            }
            Restart::Word => {
                initial
                    || !at_end
                        && can_start
                        && text
                            .unit(position)
                            .is_some_and(|c| regex.traits.kind(c, 0x504, false))
                        && before
                            .or_else(|| text.previous(position))
                            .and_then(|p| text.unit(p))
                            .is_none_or(|c| !regex.traits.kind(c, 0x504, false))
            }
            Restart::Any => can_start,
        };
        initial = false;
        if should {
            attempted = Some(position);
            let state = State {
                position,
                start: position,
                captures: vec![None; regex.groups.len()],
                open: vec![None; regex.groups.len()],
                repeats: vec![Repeat::default(); regex.program.repeats],
                calls: Vec::new(),
                atomic: Vec::new(),
                persistent: vec![None; regex.groups.len()],
                marks: BTreeMap::new(),
                last_closed: 0,
                skip: None,
                commit: false,
            };
            machine.restart = None;
            let (found, skip, committed) = machine.run(0, state, None)?;
            if let Some(mut found) = found {
                found.captures[0] = Some((found.start, found.position));
                return Ok(SearchResult {
                    found: Some(Match {
                        spans: found.captures,
                        last_closed: found.last_closed,
                    }),
                    attempted,
                    failed_spans: Vec::new(),
                    last_closed: 0,
                });
            }
            if committed {
                break;
            }
            if let Some(skip) = skip {
                position = skip.max(text.next(position));
                before = None;
                continue;
            }
            if let Some(restart) = machine.restart {
                position = restart;
            }
        }
        if matches!(regex.plan.restart, Restart::Buffer | Restart::Continue) {
            break;
        }
        before = Some(position);
        position = text.next(position);
    }
    let (failed_spans, _failed_start, last_closed) = machine
        .failed
        .map_or((vec![None; regex.groups.len()], end, 0), |s| {
            (s.persistent, s.start, 0)
        });
    Ok(SearchResult {
        found: None,
        attempted,
        failed_spans,
        last_closed,
    })
}

pub(super) fn class_matches(regex: &Regex, class: &CharacterClass, value: u16) -> bool {
    let lower = regex.traits.lower(value);
    class.parts.iter().any(|part| match *part {
        ClassPart::Collating(..) => false,
        ClassPart::Character(c) => value == c || class.case && lower == regex.traits.lower(c),
        ClassPart::Range(a, b) => {
            if class.case {
                lower >= regex.traits.lower(a) && lower <= regex.traits.lower(b)
            } else {
                value >= a && value <= b
            }
        }
        ClassPart::Kind(kind, inverse) => regex.traits.kind(value, kind, class.case) != inverse,
        ClassPart::Equivalence(c) => regex.traits.equivalent(&[value], &[c]),
    })
}
