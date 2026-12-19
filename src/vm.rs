use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

use crate::bytecode::{
    Builtin, CompareOp, Constant, ExceptionEntry, Function, Method, Op, Program, RoundOp,
};
use crate::error::{Error, ErrorKind, StackFrame};
use crate::host::Host;
use crate::limits::{MAX_CALL_DEPTH, MAX_DICT_ITEMS, MAX_TEXT_REPEAT_BYTES};
use crate::value::{
    normalize_path, Closure, DictEntries, DictRef, IterValue, Number, RecordValue, Value,
};

#[inline(always)]
fn compare_numbers(cmp: CompareOp, a: Number, b: Number) -> bool {
    match cmp {
        CompareOp::Eq => a.equals(b),
        CompareOp::Ne => !a.equals(b),
        CompareOp::Lt => a.compare(b) == Some(std::cmp::Ordering::Less),
        CompareOp::Le => matches!(
            a.compare(b),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        ),
        CompareOp::Gt => a.compare(b) == Some(std::cmp::Ordering::Greater),
        CompareOp::Ge => matches!(
            a.compare(b),
            Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
        ),
    }
}

fn seed_rng() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15);
    let pid = std::process::id() as u64;
    let stack = &nanos as *const u64 as u64;
    let mut seed = nanos ^ pid.rotate_left(32) ^ stack;
    if seed == 0 {
        seed = 0x2545_f491_4f6c_dd1d;
    }
    seed
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Coverage {
    pub main: Vec<bool>,
    pub functions: Vec<Vec<bool>>,
}

impl Coverage {
    pub fn total_instructions(&self) -> usize {
        self.main.len() + self.functions.iter().map(Vec::len).sum::<usize>()
    }

    pub fn covered_instructions(&self) -> usize {
        self.main.iter().filter(|hit| **hit).count()
            + self
                .functions
                .iter()
                .map(|function| function.iter().filter(|hit| **hit).count())
                .sum::<usize>()
    }

    pub fn merge(&mut self, other: &Coverage) {
        if self.main.len() < other.main.len() {
            self.main.resize(other.main.len(), false);
        }
        for (hit, other_hit) in self.main.iter_mut().zip(&other.main) {
            *hit = *hit || *other_hit;
        }
        if self.functions.len() < other.functions.len() {
            self.functions.resize_with(other.functions.len(), Vec::new);
        }
        for (function, other_function) in self.functions.iter_mut().zip(&other.functions) {
            if function.len() < other_function.len() {
                function.resize(other_function.len(), false);
            }
            for (hit, other_hit) in function.iter_mut().zip(other_function) {
                *hit = *hit || *other_hit;
            }
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct RunConfig {
    pub show_suppressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugStopReason {
    Entry,
    Breakpoint,
    Step,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DebugOutcome {
    Paused { reason: DebugStopReason, line: u32 },
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugAction {
    Continue,
    StepIn,
    StepOver,
    StepOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugFrameInfo {
    pub id: usize,
    pub name: String,
    pub line: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DebugMode {
    Continue,
    StepIn,
    StepOver,
    StepOut,
}

struct DebugState {
    breakpoints: BTreeSet<u32>,
    entry_pending: bool,
    mode: DebugMode,
    target_depth: usize,
    last_checked: Option<(usize, usize, u32)>,
    stop_location: Option<(usize, usize, u32)>,
    pending_outcome: Option<(DebugStopReason, u32)>,
    started: bool,
    start_at_top: bool,
    paused: bool,
}

#[derive(Clone, Copy)]
struct Frame {
    function: Option<u32>,
    ip: usize,
    base: usize,
    call_pc: usize,
}

enum Step {
    Continue,
    Jump(u32),
    Enter,
    Leave,
    Halt,
}

pub struct Vm<'a> {
    program: Rc<Program>,
    host: &'a mut dyn Host,
    config: RunConfig,
    stack: Vec<Value>,
    globals: Vec<Value>,
    frames: Vec<Frame>,
    rng: u64,
    caught_error: Option<Error>,
    coverage: Option<Coverage>,
    returned_value: Option<Value>,
    debug: Option<DebugState>,
}

impl<'a> Vm<'a> {
    pub fn new(program: Program, host: &'a mut dyn Host, config: RunConfig) -> Self {
        Self {
            program: Rc::new(program),
            host,
            config,
            stack: Vec::new(),
            globals: Vec::new(),
            frames: Vec::new(),
            rng: seed_rng(),
            caught_error: None,
            coverage: None,
            returned_value: None,
            debug: None,
        }
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    pub fn set_globals(&mut self, values: Vec<Value>) {
        self.globals = values;
    }

    pub fn globals(&self) -> &[Value] {
        &self.globals
    }

    pub fn global_value(&self, name: &str) -> Option<Value> {
        let index = self
            .program
            .global_names
            .iter()
            .position(|known| known == name)?;
        self.globals.get(index).cloned()
    }

    pub fn enable_coverage(&mut self) {
        self.coverage = Some(Coverage {
            main: vec![false; self.program.main.code.len()],
            functions: self
                .program
                .functions
                .iter()
                .map(|function| vec![false; function.code.len()])
                .collect(),
        });
    }

    pub fn coverage(&self) -> Option<&Coverage> {
        self.coverage.as_ref()
    }

    pub fn enable_debug(&mut self, stop_on_entry: bool) {
        self.debug = Some(DebugState {
            breakpoints: BTreeSet::new(),
            entry_pending: stop_on_entry,
            mode: DebugMode::Continue,
            target_depth: 0,
            last_checked: None,
            stop_location: None,
            pending_outcome: None,
            started: false,
            start_at_top: false,
            paused: false,
        });
    }

    pub fn set_debug_breakpoints(&mut self, lines: impl IntoIterator<Item = u32>) {
        if let Some(debug) = &mut self.debug {
            debug.breakpoints = lines.into_iter().collect();
        }
    }

    pub fn debug_resume(&mut self, action: DebugAction) {
        let depth = self.frames.len();
        if let Some(debug) = &mut self.debug {
            debug.paused = false;
            debug.start_at_top = true;
            debug.mode = match action {
                DebugAction::Continue => DebugMode::Continue,
                DebugAction::StepIn => DebugMode::StepIn,
                DebugAction::StepOver => DebugMode::StepOver,
                DebugAction::StepOut => DebugMode::StepOut,
            };
            debug.target_depth = match action {
                DebugAction::StepOver => depth,
                DebugAction::StepOut => depth.saturating_sub(1),
                DebugAction::Continue | DebugAction::StepIn => 0,
            };
        }
    }

    pub fn run_debug(&mut self) -> Result<DebugOutcome, Error> {
        let started = match &self.debug {
            Some(debug) => debug.started,
            None => {
                return Err(Error::new(
                    ErrorKind::Runtime,
                    1,
                    "Debug mode is not enabled for this machine.",
                )
                .attach_source(&self.program.source));
            }
        };
        if !started {
            if self.globals.len() != self.program.global_count as usize {
                self.globals = vec![Value::Uninit; self.program.global_count as usize];
            }
            self.stack.clear();
            self.stack.extend(std::iter::repeat_n(
                Value::Uninit,
                self.program.main.max_locals as usize,
            ));
            self.frames.clear();
            self.frames.push(Frame {
                function: None,
                ip: 0,
                base: 0,
                call_pc: 0,
            });
            self.caught_error = None;
            self.returned_value = None;
            if let Some(debug) = &mut self.debug {
                debug.started = true;
            }
        }
        self.execute_loop()?;
        if let Some(debug) = &mut self.debug {
            if let Some((reason, line)) = debug.pending_outcome.take() {
                return Ok(DebugOutcome::Paused { reason, line });
            }
        }
        Ok(DebugOutcome::Finished)
    }

    pub fn debug_stack(&self) -> Vec<DebugFrameInfo> {
        let total = self.frames.len();
        let mut frames = Vec::with_capacity(total);
        for index in (0..total).rev() {
            let frame = self.frames[index];
            let function = self.function_for(&frame);
            let name = if function.name == "<main>" {
                "main".to_string()
            } else {
                function.name.clone()
            };
            let line = if index + 1 == total {
                function.line_at(frame.ip)
            } else {
                function.line_at(self.frames[index + 1].call_pc)
            };
            frames.push(DebugFrameInfo {
                id: index,
                name,
                line,
            });
        }
        frames
    }

    pub fn debug_locals(&self, frame_id: usize) -> Option<Vec<(String, Value)>> {
        let frame = *self.frames.get(frame_id)?;
        let function = self.function_for(&frame);
        let mut locals = Vec::new();
        let mut seen = HashSet::new();
        for (slot, name) in function.local_names.iter().enumerate() {
            if name.starts_with('<') || !seen.insert(name.clone()) {
                continue;
            }
            let Some(value) = self.stack.get(frame.base.saturating_add(slot)) else {
                continue;
            };
            if matches!(value, Value::Uninit) {
                continue;
            }
            locals.push((name.clone(), value.clone()));
        }
        Some(locals)
    }

    pub fn debug_globals(&self) -> Vec<(String, Value)> {
        let mut globals = Vec::new();
        for (index, name) in self.program.global_names.iter().enumerate() {
            let Some(value) = self.globals.get(index) else {
                continue;
            };
            if matches!(value, Value::Uninit) {
                continue;
            }
            globals.push((name.clone(), value.clone()));
        }
        globals
    }

    fn debug_pause_check(
        &mut self,
        frame_idx: usize,
        pc: usize,
        function: &Function,
    ) -> Option<(DebugStopReason, u32)> {
        let line = function.line_at(pc);
        let depth = self.frames.len();
        let base = self
            .frames
            .get(frame_idx)
            .map(|frame| frame.base)
            .unwrap_or(0);
        let debug = self.debug.as_mut()?;
        if !debug.started || debug.paused {
            return None;
        }
        let current = (depth, base, line);
        let previous = debug.last_checked;
        debug.last_checked = Some(current);
        let mut reason = None;
        if debug.entry_pending {
            debug.entry_pending = false;
            reason = Some(DebugStopReason::Entry);
        } else if debug.breakpoints.contains(&line) && previous != Some(current) {
            reason = Some(DebugStopReason::Breakpoint);
        } else {
            match debug.mode {
                DebugMode::Continue => {}
                DebugMode::StepIn => {
                    if Some(current) != debug.stop_location {
                        reason = Some(DebugStopReason::Step);
                    }
                }
                DebugMode::StepOver => {
                    if depth <= debug.target_depth && Some(current) != debug.stop_location {
                        reason = Some(DebugStopReason::Step);
                    }
                }
                DebugMode::StepOut => {
                    if depth <= debug.target_depth {
                        reason = Some(DebugStopReason::Step);
                    }
                }
            }
        }
        if let Some(reason) = reason {
            debug.paused = true;
            debug.stop_location = Some(current);
            debug.pending_outcome = Some((reason, line));
            return Some((reason, line));
        }
        None
    }

    pub fn run(&mut self) -> Result<(), Error> {
        if self.globals.len() != self.program.global_count as usize {
            self.globals = vec![Value::Uninit; self.program.global_count as usize];
        }
        self.stack.clear();
        self.stack.extend(std::iter::repeat_n(
            Value::Uninit,
            self.program.main.max_locals as usize,
        ));
        self.frames.clear();
        self.frames.push(Frame {
            function: None,
            ip: 0,
            base: 0,
            call_pc: 0,
        });
        self.caught_error = None;
        self.returned_value = None;
        self.execute_loop()
    }

    pub fn run_function(&mut self, name: &str) -> Result<Value, Error> {
        self.run_function_with_args(name, Vec::new())
    }

    pub fn run_function_with_args(&mut self, name: &str, args: Vec<Value>) -> Result<Value, Error> {
        if self.globals.len() != self.program.global_count as usize {
            self.globals = vec![Value::Uninit; self.program.global_count as usize];
        }
        let Some(index) = self
            .program
            .functions
            .iter()
            .position(|function| function.name == name)
        else {
            return Err(Error::new(
                ErrorKind::Runtime,
                1,
                format!("I couldn't find a function called `{name}`."),
            )
            .attach_source(&self.program.source));
        };
        let arity = self.program.functions[index].arity as usize;
        if arity != args.len() {
            let line = self.program.functions[index].line_at(0);
            let called = if args.is_empty() {
                "none".to_string()
            } else {
                format!("{}", args.len())
            };
            return Err(Error::new(
                ErrorKind::Runtime,
                line,
                format!(
                    "`{name}` needs {arity} value{}, but I called it with {called}.",
                    if arity == 1 { "" } else { "s" }
                ),
            )
            .attach_source(&self.program.source));
        }
        let max_locals = self.program.functions[index].max_locals as usize;
        self.stack.clear();
        self.stack.extend(args);
        if self.stack.len() < max_locals {
            self.stack.extend(std::iter::repeat_n(
                Value::Uninit,
                max_locals - self.stack.len(),
            ));
        }
        self.frames.clear();
        self.frames.push(Frame {
            function: Some(index as u32),
            ip: 0,
            base: 0,
            call_pc: 0,
        });
        self.caught_error = None;
        self.returned_value = None;
        self.execute_loop()?;
        Ok(self.returned_value.take().unwrap_or(Value::Null))
    }

    fn execute_loop(&mut self) -> Result<(), Error> {
        let program = Rc::clone(&self.program);
        let start_idx = match &self.debug {
            Some(debug) if debug.start_at_top => self.frames.len().saturating_sub(1),
            _ => 0,
        };
        if let Some(debug) = &mut self.debug {
            debug.start_at_top = false;
        }
        let first = self
            .frames
            .get(start_idx)
            .copied()
            .expect("the execute loop needs an entry frame");
        let mut frame_idx = start_idx;
        let mut function = match first.function {
            Some(index) => &program.functions[index as usize],
            None => &program.main,
        };
        let mut base = first.base;
        let mut pc = first.ip;

        macro_rules! reload {
            () => {{
                frame_idx = self.frames.len().saturating_sub(1);
                function = match self.frames[frame_idx].function {
                    Some(index) => &program.functions[index as usize],
                    None => &program.main,
                };
                base = self.frames[frame_idx].base;
                pc = self.frames[frame_idx].ip;
            }};
        }

        macro_rules! hot_try {
            ($result:expr) => {
                match $result {
                    Ok(value) => value,
                    Err(err) => {
                        if !self.handle_error(frame_idx, pc, &err)? {
                            return Err(err);
                        }
                        reload!();
                        continue;
                    }
                }
            };
        }

        loop {
            if self.debug_pause_check(frame_idx, pc, function).is_some() {
                if let Some(frame) = self.frames.get_mut(frame_idx) {
                    frame.ip = pc;
                }
                return Ok(());
            }
            let owner = self.frames.get(frame_idx).and_then(|frame| frame.function);
            if let Some(coverage) = &mut self.coverage {
                match owner {
                    Some(index) => {
                        if let Some(hits) = coverage.functions.get_mut(index as usize) {
                            if let Some(hit) = hits.get_mut(pc) {
                                *hit = true;
                            }
                        }
                    }
                    None => {
                        if let Some(hit) = coverage.main.get_mut(pc) {
                            *hit = true;
                        }
                    }
                }
            }
            let op = match function.code.get(pc) {
                Some(op) => *op,
                None => {
                    return Err(Error::new(
                        ErrorKind::Runtime,
                        function.line_at(pc.saturating_sub(1)),
                        "The program ran past the end of its bytecode. This is an internal compiler problem.",
                    )
                    .attach_source(&program.source))
                }
            };

            match op {
                Op::RuntimeErrorToValue { dest, global } => {
                    let error = match self.caught_error.clone() {
                        Some(error) => error,
                        None => Error::new(
                            ErrorKind::Runtime,
                            function.line_at(pc),
                            "The catch block has no runtime error.",
                        ),
                    };
                    let kind = match error.kind {
                        ErrorKind::Runtime | ErrorKind::Compile => "runtime",
                        ErrorKind::Io => "host",
                        ErrorKind::Lex | ErrorKind::Parse | ErrorKind::Usage => "name",
                    };
                    let mut stack = String::new();
                    for frame in &error.stack {
                        if !stack.is_empty() {
                            stack.push('\n');
                        }
                        stack.push_str(&format!("at {} (line {})", frame.function, frame.line));
                    }
                    if error.stack_omitted > 0 {
                        if !stack.is_empty() {
                            stack.push('\n');
                        }
                        stack.push_str(&format!("... and {} more calls", error.stack_omitted));
                    }
                    let value = Value::keyed_dict(vec![
                        (Value::text("message"), Value::text(error.message)),
                        (Value::text("line"), Value::int(error.line as i64)),
                        (Value::text("kind"), Value::text(kind)),
                        (Value::text("stack"), Value::text(stack)),
                    ]);
                    if global {
                        if dest as usize >= self.globals.len() {
                            self.globals.resize(dest as usize + 1, Value::Uninit);
                        }
                        self.globals[dest as usize] = value;
                    } else {
                        let slot = base.saturating_add(dest as usize);
                        if slot >= self.stack.len() {
                            self.stack.resize(slot.saturating_add(1), Value::Uninit);
                        }
                        self.stack[slot] = value;
                    }
                    pc += 1;
                    continue;
                }
                Op::Jump(target) => {
                    pc = target as usize;
                    continue;
                }
                Op::Pop => {
                    self.stack.pop();
                    pc += 1;
                    continue;
                }
                Op::Add | Op::Sub => {
                    let len = self.stack.len();
                    if len >= 2 {
                        let result = match (&self.stack[len - 2], &self.stack[len - 1]) {
                            (Value::Number(a), Value::Number(b)) => {
                                if matches!(op, Op::Add) {
                                    a.checked_add(*b)
                                } else {
                                    a.checked_sub(*b)
                                }
                            }
                            _ => None,
                        };
                        if let Some(value) = result {
                            unsafe { self.stack.set_len(len - 2) };
                            self.stack.push(Value::Number(value));
                            pc += 1;
                            continue;
                        }
                    }
                }
                Op::AddReturn => {
                    let len = self.stack.len();
                    if len >= 2 {
                        if let (Value::Number(a), Value::Number(b)) =
                            (&self.stack[len - 2], &self.stack[len - 1])
                        {
                            if let Some(value) = a.checked_add(*b) {
                                if self.frames.len() > 1 {
                                    unsafe { self.stack.set_len(len - 2) };
                                    self.finish_return(Value::Number(value));
                                    reload!();
                                    continue;
                                }
                                let line = function.line_at(pc);
                                hot_try!(self.return_from_frame(Value::Number(value), line));
                                return Ok(());
                            }
                        }
                    }

                    let line = function.line_at(pc);
                    let _ = hot_try!(self.execute(Op::Add, frame_idx, pc, line));
                    let value = self.pop();
                    if self.frames.len() > 1 {
                        self.finish_return(value);
                        reload!();
                        continue;
                    }
                    self.stack.push(value);
                    let _ = hot_try!(self.execute(Op::Return, frame_idx, pc, line));
                    continue;
                }
                Op::CompareLocalConstReturnLocal {
                    slot,
                    constant,
                    cmp,
                    target,
                    return_slot,
                } => {
                    let fast = match (
                        self.stack.get(base.wrapping_add(slot as usize)),
                        program.constants.get(constant as usize),
                    ) {
                        (Some(Value::Number(a)), Some(Constant::Number(b))) => {
                            Some(compare_numbers(cmp, *a, *b))
                        }
                        _ => None,
                    };
                    if let Some(result) = fast {
                        if !result {
                            pc = target as usize;
                            continue;
                        }
                        if return_slot == slot {
                            if let Some(Value::Number(n)) =
                                self.stack.get(base.wrapping_add(slot as usize))
                            {
                                if self.frames.len() > 1 {
                                    self.finish_return(Value::Number(*n));
                                    reload!();
                                    continue;
                                }
                                let line = function.line_at(pc);
                                hot_try!(self.return_from_frame(Value::Number(*n), line));
                                return Ok(());
                            }
                        }
                    }
                    let line = function.line_at(pc);
                    let left = hot_try!(self.load_local_value(frame_idx, slot, line));
                    let right = self.constant_value(constant);
                    if hot_try!(self.compare_bool(cmp, &left, &right, line)) {
                        let value = hot_try!(self.load_local_value(frame_idx, return_slot, line));
                        if self.frames.len() > 1 {
                            self.finish_return(value);
                            reload!();
                            continue;
                        }
                        hot_try!(self.return_from_frame(value, line));
                        return Ok(());
                    }
                    pc = target as usize;
                    continue;
                }
                Op::CompareLocalConstJump {
                    slot,
                    constant,
                    cmp,
                    target,
                } => {
                    let fast = match (
                        self.stack.get(base.wrapping_add(slot as usize)),
                        program.constants.get(constant as usize),
                    ) {
                        (Some(Value::Number(a)), Some(Constant::Number(b))) => {
                            Some(compare_numbers(cmp, *a, *b))
                        }
                        _ => None,
                    };
                    if let Some(result) = fast {
                        pc = if result { pc + 1 } else { target as usize };
                        continue;
                    }
                }
                Op::CompareGlobalConstJump {
                    slot,
                    constant,
                    cmp,
                    target,
                } => {
                    let fast = match (
                        self.globals.get(slot as usize),
                        program.constants.get(constant as usize),
                    ) {
                        (Some(Value::Number(a)), Some(Constant::Number(b))) => {
                            Some(compare_numbers(cmp, *a, *b))
                        }
                        _ => None,
                    };
                    if let Some(result) = fast {
                        pc = if result { pc + 1 } else { target as usize };
                        continue;
                    }
                }
                Op::AddLocalConst { slot, constant } => {
                    let fast = match (
                        self.stack.get(base.wrapping_add(slot as usize)),
                        program.constants.get(constant as usize),
                    ) {
                        (Some(Value::Number(a)), Some(Constant::Number(b))) => a.checked_add(*b),
                        _ => None,
                    };
                    if let Some(value) = fast {
                        self.stack.push(Value::Number(value));
                        pc += 1;
                        continue;
                    }
                }
                Op::SubLocalConst { slot, constant } => {
                    let fast = match (
                        self.stack.get(base.wrapping_add(slot as usize)),
                        program.constants.get(constant as usize),
                    ) {
                        (Some(Value::Number(a)), Some(Constant::Number(b))) => a.checked_sub(*b),
                        _ => None,
                    };
                    if let Some(value) = fast {
                        self.stack.push(Value::Number(value));
                        pc += 1;
                        continue;
                    }
                }
                Op::AddGlobalConst { slot, constant } => {
                    let fast = match (
                        self.globals.get(slot as usize),
                        program.constants.get(constant as usize),
                    ) {
                        (Some(Value::Number(a)), Some(Constant::Number(b))) => a.checked_add(*b),
                        _ => None,
                    };
                    if let Some(value) = fast {
                        self.stack.push(Value::Number(value));
                        pc += 1;
                        continue;
                    }
                }
                Op::SubGlobalConst { slot, constant } => {
                    let fast = match (
                        self.globals.get(slot as usize),
                        program.constants.get(constant as usize),
                    ) {
                        (Some(Value::Number(a)), Some(Constant::Number(b))) => a.checked_sub(*b),
                        _ => None,
                    };
                    if let Some(value) = fast {
                        self.stack.push(Value::Number(value));
                        pc += 1;
                        continue;
                    }
                }
                Op::AddLocalConstStoreLocal {
                    dest,
                    slot,
                    constant,
                } => {
                    let dest_index = base.wrapping_add(dest as usize);
                    let fast = match (
                        self.stack.get(base.wrapping_add(slot as usize)),
                        program.constants.get(constant as usize),
                    ) {
                        (Some(Value::Number(a)), Some(Constant::Number(b))) => a.checked_add(*b),
                        _ => None,
                    };
                    if let Some(value) = fast {
                        if let Some(cell) = self.stack.get_mut(dest_index) {
                            *cell = Value::Number(value);
                            pc += 1;
                            continue;
                        }
                    }
                }
                Op::AddGlobalConstStoreGlobal {
                    dest,
                    slot,
                    constant,
                } => {
                    let fast = match (
                        self.globals.get(slot as usize),
                        program.constants.get(constant as usize),
                    ) {
                        (Some(Value::Number(a)), Some(Constant::Number(b))) => a.checked_add(*b),
                        _ => None,
                    };
                    if let Some(value) = fast {
                        if let Some(cell) = self.globals.get_mut(dest as usize) {
                            *cell = Value::Number(value);
                            pc += 1;
                            continue;
                        }
                    }
                }
                Op::AddLocalLocalStoreLocal { dest, left, right } => {
                    let dest_index = base.wrapping_add(dest as usize);
                    let fast = match (
                        self.stack.get(base.wrapping_add(left as usize)),
                        self.stack.get(base.wrapping_add(right as usize)),
                    ) {
                        (Some(Value::Number(a)), Some(Value::Number(b))) => a.checked_add(*b),
                        _ => None,
                    };
                    if let Some(value) = fast {
                        if let Some(cell) = self.stack.get_mut(dest_index) {
                            *cell = Value::Number(value);
                            pc += 1;
                            continue;
                        }
                    }
                }
                Op::AddGlobalGlobalStoreGlobal { dest, left, right } => {
                    let fast = match (
                        self.globals.get(left as usize),
                        self.globals.get(right as usize),
                    ) {
                        (Some(Value::Number(a)), Some(Value::Number(b))) => a.checked_add(*b),
                        _ => None,
                    };
                    if let Some(value) = fast {
                        if let Some(cell) = self.globals.get_mut(dest as usize) {
                            *cell = Value::Number(value);
                            pc += 1;
                            continue;
                        }
                    }
                }
                Op::Call { function: f, argc } => {
                    let argc = argc as usize;
                    if let Some(target) = program.functions.get(f as usize) {
                        if target.arity as usize == argc
                            && self.frames.len() < MAX_CALL_DEPTH
                            && self.stack.len() >= argc
                        {
                            let new_idx = self.enter_frame(f, argc, target.max_locals as usize, pc);
                            frame_idx = new_idx;
                            function = target;
                            base = self.frames[new_idx].base;
                            pc = 0;
                            continue;
                        }
                    }
                }
                Op::Call1LocalSubConst {
                    function: f,
                    slot,
                    constant,
                } => {
                    if self.frames.len() < MAX_CALL_DEPTH {
                        let index = base.wrapping_add(slot as usize);
                        if let (Some(Value::Number(a)), Some(Constant::Number(b))) = (
                            self.stack.get(index),
                            program.constants.get(constant as usize),
                        ) {
                            if let Some(value) = a.checked_sub(*b) {
                                if let Some(target) = program.functions.get(f as usize) {
                                    if target.arity == 1 && !self.stack.is_empty() {
                                        self.stack.push(Value::Number(value));
                                        let new_idx =
                                            self.enter_frame(f, 1, target.max_locals as usize, pc);
                                        frame_idx = new_idx;
                                        function = target;
                                        base = self.frames[new_idx].base;
                                        pc = 0;
                                        continue;
                                    }
                                }
                            }
                        }
                    }
                }
                Op::Call1GlobalSubConst {
                    function: f,
                    slot,
                    constant,
                } => {
                    if self.frames.len() < MAX_CALL_DEPTH {
                        if let (Some(Value::Number(a)), Some(Constant::Number(b))) = (
                            self.globals.get(slot as usize),
                            program.constants.get(constant as usize),
                        ) {
                            if let Some(value) = a.checked_sub(*b) {
                                if let Some(target) = program.functions.get(f as usize) {
                                    if target.arity == 1 && !self.stack.is_empty() {
                                        self.stack.push(Value::Number(value));
                                        let new_idx =
                                            self.enter_frame(f, 1, target.max_locals as usize, pc);
                                        frame_idx = new_idx;
                                        function = target;
                                        base = self.frames[new_idx].base;
                                        pc = 0;
                                        continue;
                                    }
                                }
                            }
                        }
                    }
                }
                Op::Call1Const {
                    function: f,
                    constant,
                } => {
                    if self.frames.len() < MAX_CALL_DEPTH {
                        if let Some(target) = program.functions.get(f as usize) {
                            if target.arity == 1 && !self.stack.is_empty() {
                                self.stack.push(self.constant_value(constant));
                                let new_idx =
                                    self.enter_frame(f, 1, target.max_locals as usize, pc);
                                frame_idx = new_idx;
                                function = target;
                                base = self.frames[new_idx].base;
                                pc = 0;
                                continue;
                            }
                        }
                    }
                }
                Op::Call1Local { function: f, slot } => {
                    if self.frames.len() < MAX_CALL_DEPTH {
                        let index = base.wrapping_add(slot as usize);
                        if let Some(value) = self.stack.get(index).cloned() {
                            if !matches!(value, Value::Uninit) {
                                if let Some(target) = program.functions.get(f as usize) {
                                    if target.arity == 1 && !self.stack.is_empty() {
                                        self.stack.push(value);
                                        let new_idx =
                                            self.enter_frame(f, 1, target.max_locals as usize, pc);
                                        frame_idx = new_idx;
                                        function = target;
                                        base = self.frames[new_idx].base;
                                        pc = 0;
                                        continue;
                                    }
                                }
                            }
                        }
                    }
                }
                Op::Call1Global { function: f, slot } => {
                    if self.frames.len() < MAX_CALL_DEPTH {
                        if let Some(value) = self.globals.get(slot as usize).cloned() {
                            if !matches!(value, Value::Uninit) {
                                if let Some(target) = program.functions.get(f as usize) {
                                    if target.arity == 1 && !self.stack.is_empty() {
                                        self.stack.push(value);
                                        let new_idx =
                                            self.enter_frame(f, 1, target.max_locals as usize, pc);
                                        frame_idx = new_idx;
                                        function = target;
                                        base = self.frames[new_idx].base;
                                        pc = 0;
                                        continue;
                                    }
                                }
                            }
                        }
                    }
                }
                Op::ReturnLocal(slot) => {
                    if self.frames.len() > 1 {
                        let value = self
                            .stack
                            .get(base.saturating_add(slot as usize))
                            .cloned()
                            .filter(|value| !matches!(value, Value::Uninit));
                        if let Some(value) = value {
                            self.finish_return(value);
                            frame_idx = self.frames.len() - 1;
                            function = match self.frames[frame_idx].function {
                                Some(index) => &program.functions[index as usize],
                                None => &program.main,
                            };
                            base = self.frames[frame_idx].base;
                            pc = self.frames[frame_idx].ip;
                            continue;
                        }
                    }
                }
                Op::ReturnGlobal(slot) => {
                    if self.frames.len() > 1 {
                        let value = self
                            .globals
                            .get(slot as usize)
                            .cloned()
                            .filter(|value| !matches!(value, Value::Uninit));
                        if let Some(value) = value {
                            self.finish_return(value);
                            frame_idx = self.frames.len() - 1;
                            function = match self.frames[frame_idx].function {
                                Some(index) => &program.functions[index as usize],
                                None => &program.main,
                            };
                            base = self.frames[frame_idx].base;
                            pc = self.frames[frame_idx].ip;
                            continue;
                        }
                    }
                }
                Op::Return | Op::ReturnNull if self.frames.len() > 1 => {
                    let value = if matches!(op, Op::Return) {
                        self.pop()
                    } else {
                        Value::Null
                    };
                    self.finish_return(value);
                    frame_idx = self.frames.len() - 1;
                    function = match self.frames[frame_idx].function {
                        Some(index) => &program.functions[index as usize],
                        None => &program.main,
                    };
                    base = self.frames[frame_idx].base;
                    pc = self.frames[frame_idx].ip;
                    continue;
                }
                _ => {}
            }

            let line = function.line_at(pc);
            let step = self.execute(op, frame_idx, pc, line);
            match step {
                Ok(Step::Continue) => pc += 1,
                Ok(Step::Jump(target)) => pc = target as usize,
                Ok(Step::Enter) => {
                    frame_idx = self.frames.len().saturating_sub(1);
                    function = match self.frames[frame_idx].function {
                        Some(index) => &program.functions[index as usize],
                        None => &program.main,
                    };
                    base = self.frames[frame_idx].base;
                    pc = 0;
                }
                Ok(Step::Leave) => {
                    if self.frames.is_empty() {
                        return Ok(());
                    }
                    frame_idx = self.frames.len().saturating_sub(1);
                    function = match self.frames[frame_idx].function {
                        Some(index) => &program.functions[index as usize],
                        None => &program.main,
                    };
                    base = self.frames[frame_idx].base;
                    pc = self.frames[frame_idx].ip;
                }
                Ok(Step::Halt) => return Ok(()),
                Err(err) => {
                    if !self.handle_error(frame_idx, pc, &err)? {
                        return Err(err);
                    }
                    frame_idx = self.frames.len().saturating_sub(1);
                    function = match self.frames[frame_idx].function {
                        Some(index) => &program.functions[index as usize],
                        None => &program.main,
                    };
                    base = self.frames[frame_idx].base;
                    pc = self.frames[frame_idx].ip;
                }
            }
        }
    }

    #[inline(always)]
    fn enter_frame(&mut self, function: u32, argc: usize, max_locals: usize, pc: usize) -> usize {
        let base = self.stack.len() - argc;
        if max_locals > argc {
            self.stack
                .extend(std::iter::repeat_n(Value::Uninit, max_locals - argc));
        }
        if let Some(caller) = self.frames.last_mut() {
            caller.ip = pc + 1;
        }
        self.frames.push(Frame {
            function: Some(function),
            ip: 0,
            base,
            call_pc: pc,
        });
        self.frames.len() - 1
    }

    #[inline(always)]
    fn finish_return(&mut self, value: Value) {
        let Some(frame) = self.frames.pop() else {
            self.stack.push(value);
            return;
        };
        let keep = frame.base.saturating_add(1);
        if keep <= self.stack.len() {
            self.stack.truncate(keep);
            self.stack[frame.base] = value;
        } else {
            self.stack.truncate(frame.base.min(self.stack.len()));
            self.stack.push(value);
        }
    }

    fn function_for(&self, frame: &Frame) -> &Function {
        match frame.function {
            Some(index) => &self.program.functions[index as usize],
            None => &self.program.main,
        }
    }

    #[cold]
    fn execute(&mut self, op: Op, frame_idx: usize, pc: usize, line: u32) -> Result<Step, Error> {
        match op {
            Op::Const(index) => {
                let value = match self.program.constants.get(index as usize) {
                    Some(Constant::Number(n)) => Value::Number(*n),
                    Some(Constant::Text(s)) => Value::text(s.clone()),
                    Some(Constant::Bool(b)) => Value::Bool(*b),
                    Some(Constant::Null) => Value::Null,
                    None => Value::Null,
                };
                self.stack.push(value);
            }
            Op::Null => self.stack.push(Value::Null),
            Op::True => self.stack.push(Value::Bool(true)),
            Op::False => self.stack.push(Value::Bool(false)),
            Op::LoadGlobal(slot) => {
                let value = self
                    .globals
                    .get(slot as usize)
                    .cloned()
                    .unwrap_or(Value::Uninit);
                if matches!(value, Value::Uninit) {
                    let name = self
                        .program
                        .global_names
                        .get(slot as usize)
                        .cloned()
                        .unwrap_or_else(|| "this variable".to_string());
                    return Err(self.runtime_error(
                        line,
                        format!(
                            "`{name}` doesn't have a value yet. Put `let {name} = ...;` before you use it."
                        ),
                    ));
                }
                self.stack.push(value);
            }
            Op::StoreGlobal(slot) => {
                let value = self.pop();
                if let Some(cell) = self.globals.get_mut(slot as usize) {
                    *cell = value;
                }
            }
            Op::LoadLocal(slot) => {
                let frame = self.frames[frame_idx];
                let index = frame.base.saturating_add(slot as usize);
                let value = self.stack.get(index).cloned().unwrap_or(Value::Uninit);
                if matches!(value, Value::Uninit) {
                    let name = self
                        .function_for(&frame)
                        .local_names
                        .get(slot as usize)
                        .cloned()
                        .unwrap_or_else(|| "this variable".to_string());
                    return Err(self.runtime_error(
                        line,
                        format!(
                            "`{name}` doesn't have a value yet. Put `let {name} = ...;` before you use it."
                        ),
                    ));
                }
                self.stack.push(value);
            }
            Op::StoreLocal(slot) => {
                let value = self.pop();
                let base = self.frames[frame_idx].base;
                let index = base.saturating_add(slot as usize);
                if index < self.stack.len() {
                    self.stack[index] = value;
                }
            }
            Op::Pop => {
                self.pop();
            }
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::FloorDiv | Op::Mod | Op::Pow => {
                let right = self.pop();
                let left = self.pop();
                let value = self.binary_arithmetic(op, left, right, line)?;
                self.stack.push(value);
            }
            Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::In | Op::NotIn => {
                let right = self.pop();
                let left = self.pop();
                let value = self.compare(op, left, right, line)?;
                self.stack.push(value);
            }
            Op::Neg => {
                let value = self.pop();
                match value {
                    Value::Number(n) => match n.checked_neg() {
                        Some(value) => self.stack.push(Value::Number(value)),
                        None => {
                            return Err(self.runtime_error(
                                line,
                                "That negative number is too large for a whole number. Use float(...) if you need a decimal number.",
                            ))
                        }
                    },
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "I can't put a minus sign in front of {}. Use a number. To turn text into a number, use int(...) or float(...).",
                                article(other.type_name())
                            ),
                        ))
                    }
                }
            }
            Op::Pos => {
                let value = self.pop();
                match value {
                    Value::Number(n) => self.stack.push(Value::Number(n)),
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "I can't put a plus sign in front of {}. Use a number.",
                                article(other.type_name())
                            ),
                        ))
                    }
                }
            }
            Op::Not => {
                let value = self.pop();
                let truth = self.truthy(&value, line)?;
                self.stack.push(Value::Bool(!truth));
            }
            Op::JumpIfFalse(target) => {
                let value = self.pop();
                if !self.truthy(&value, line)? {
                    return Ok(Step::Jump(target));
                }
            }
            Op::JumpIfFalseKeep(target) => {
                let Some(value) = self.stack.last().cloned() else {
                    return Err(self.internal_error(line));
                };
                if !self.truthy(&value, line)? {
                    return Ok(Step::Jump(target));
                } else {
                    self.pop();
                }
            }
            Op::JumpIfTrue(target) => {
                let value = self.pop();
                if self.truthy(&value, line)? {
                    return Ok(Step::Jump(target));
                }
            }
            Op::JumpIfTrueKeep(target) => {
                let Some(value) = self.stack.last().cloned() else {
                    return Err(self.internal_error(line));
                };
                if self.truthy(&value, line)? {
                    return Ok(Step::Jump(target));
                } else {
                    self.pop();
                }
            }
            Op::Jump(target) => {
                return Ok(Step::Jump(target));
            }
            Op::Call { function, argc } => {
                self.call_function(function, argc, pc, line)?;
                return Ok(Step::Enter);
            }
            Op::CallBuiltin { builtin, argc } => {
                let count = argc as usize;
                if self.stack.len() < count {
                    return Err(self.internal_error(line));
                }
                let start = self.stack.len() - count;
                let args: Vec<Value> = self.stack.drain(start..).collect();
                let value = self.call_builtin(builtin, args, line)?;
                self.stack.push(value);
            }
            Op::CallValue { argc } => {
                let count = argc as usize;
                let value_index = self.stack.len().saturating_sub(count.saturating_add(1));
                let value = self.stack[value_index].clone();
                match value {
                    Value::Closure(closure) => {
                        let captures = closure.captures.borrow().clone();
                        self.stack.remove(value_index);
                        self.call_closure(closure.function, &captures, argc, pc, line)?;
                        return Ok(Step::Enter);
                    }
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "I tried to call {}, but it isn't a function.",
                                article(other.type_name())
                            ),
                        ))
                    }
                }
            }
            Op::MakeClosure {
                function,
                capture_count,
            } => {
                let count = capture_count as usize;
                let start = self.stack.len().saturating_sub(count);
                let captures = self.stack.drain(start..).collect();
                self.stack.push(Value::Closure(Rc::new(Closure {
                    function,
                    captures: Rc::new(RefCell::new(captures)),
                })));
            }
            Op::CallMethod { method, argc } => {
                let count = argc as usize;
                if self.stack.len() < count.saturating_add(1) {
                    return Err(self.internal_error(line));
                }
                let start = self.stack.len() - count;
                let args: Vec<Value> = self.stack.drain(start..).collect();
                let receiver = self.pop();
                let value = self.call_method(receiver, method, args, line)?;
                self.stack.push(value);
            }
            Op::Return => {
                let value = self.pop();
                self.return_from_frame(value, line)?;
                return Ok(Step::Leave);
            }
            Op::ReturnNull => {
                self.return_from_frame(Value::Null, line)?;
                return Ok(Step::Leave);
            }
            Op::Halt => return Ok(Step::Halt),
            Op::MakeRecord { name, fields } => {
                let count = fields as usize;
                if self.stack.len() < count {
                    return Err(self.internal_error(line));
                }
                let start = self.stack.len() - count;
                let values = self.stack.split_off(start);
                let encoded = match self.program.constants.get(name as usize) {
                    Some(Constant::Text(encoded)) => encoded.clone(),
                    _ => return Err(self.internal_error(line)),
                };
                let mut parts = encoded.split('\u{1f}');
                let record_name = parts.next().unwrap_or("Record").to_string();
                let field_names = parts.collect::<Vec<_>>();
                let record_fields = field_names
                    .iter()
                    .zip(values)
                    .map(|(field_name, value)| (Rc::from((*field_name).to_string()), value))
                    .collect();
                self.stack.push(Value::Record(Rc::new(RecordValue {
                    name: Rc::from(record_name),
                    fields: RefCell::new(record_fields),
                    readonly: std::cell::Cell::new(false),
                })));
            }
            Op::MakeEnum { name, case } => {
                let name = match self.program.constants.get(name as usize) {
                    Some(Constant::Text(name)) => name.clone(),
                    _ => return Err(self.internal_error(line)),
                };
                let case = match self.program.constants.get(case as usize) {
                    Some(Constant::Text(case)) => case.clone(),
                    _ => return Err(self.internal_error(line)),
                };
                self.stack.push(Value::Enum {
                    name: Rc::from(name),
                    case: Rc::from(case),
                });
            }
            Op::MakeList(count) => {
                let count = count as usize;
                if count > MAX_DICT_ITEMS {
                    return Err(self.runtime_error(
                        line,
                        format!("A list can hold at most {MAX_DICT_ITEMS} items."),
                    ));
                }
                if self.stack.len() < count {
                    return Err(self.internal_error(line));
                }
                let start = self.stack.len() - count;
                let items = self.stack.split_off(start);
                self.stack.push(Value::list(items));
            }
            Op::MakeDict(count) => {
                let count = count as usize;
                if count > MAX_DICT_ITEMS {
                    return Err(self.runtime_error(
                        line,
                        format!("A dictionary can hold at most {MAX_DICT_ITEMS} items."),
                    ));
                }
                if self.stack.len() < count {
                    return Err(self.internal_error(line));
                }
                let start = self.stack.len() - count;
                let items = self.stack.split_off(start);
                self.stack.push(Value::dict(items));
            }
            Op::MakeKeyedDict(count) => {
                let count = count as usize;
                if count > MAX_DICT_ITEMS {
                    return Err(self.runtime_error(
                        line,
                        format!("A dictionary can hold at most {MAX_DICT_ITEMS} items."),
                    ));
                }
                let total = count.saturating_mul(2);
                if self.stack.len() < total {
                    return Err(self.internal_error(line));
                }
                let start = self.stack.len() - total;
                let values = self.stack.split_off(start);
                let mut entries = Vec::with_capacity(count);
                let mut values = values.into_iter();
                while let (Some(key), Some(value)) = (values.next(), values.next()) {
                    entries.push((key, value));
                }
                self.stack.push(Value::keyed_dict(entries));
            }
            Op::Freeze => {
                let value = self.pop();
                value.freeze_deep();
                self.stack.push(value);
            }
            Op::ToPath => {
                let value = self.pop();
                match value {
                    Value::Text(s) => self.stack.push(Value::path(normalize_path(&s))),
                    Value::Path(s) => self.stack.push(Value::Path(s)),
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "A path must start from text, for example path p = \"assets/logo.png\"; not {}.",
                                article(other.type_name())
                            ),
                        ))
                    }
                }
            }
            Op::FieldGet(field) => {
                let field = match self.program.constants.get(field as usize) {
                    Some(Constant::Text(field)) => field.clone(),
                    _ => return Err(self.internal_error(line)),
                };
                let receiver = self.pop();
                match receiver {
                    Value::Record(record) => {
                        let fields = record.fields.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That record is busy being read.")
                        })?;
                        let value = fields
                            .iter()
                            .find(|(name, _)| name.as_ref() == &*field)
                            .map(|(_, value)| value.clone())
                            .ok_or_else(|| {
                                self.runtime_error(
                                    line,
                                    format!("That record has no field named `{field}`."),
                                )
                            })?;
                        self.stack.push(value);
                    }
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "A field can only be read from a record, but I found {}.",
                                article(other.type_name())
                            ),
                        ))
                    }
                }
            }
            Op::FieldSet(field) => {
                let field = match self.program.constants.get(field as usize) {
                    Some(Constant::Text(field)) => field.clone(),
                    _ => return Err(self.internal_error(line)),
                };
                let value = self.pop();
                let receiver = self.pop();
                let record = match receiver {
                    Value::Record(record) => record,
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "A field can only be changed on a record, but I found {}.",
                                article(other.type_name())
                            ),
                        ))
                    }
                };
                if record.readonly.get() {
                    return Err(self.runtime_error(
                        line,
                        "This record belongs to a constant, so it can't be changed.",
                    ));
                }
                let mut fields = record
                    .fields
                    .try_borrow_mut()
                    .map_err(|_| self.runtime_error(line, "That record is busy being changed."))?;
                let Some((_, slot)) = fields.iter_mut().find(|(name, _)| name.as_ref() == &*field)
                else {
                    return Err(self.runtime_error(
                        line,
                        format!("That record has no field named `{field}`."),
                    ));
                };
                *slot = value;
            }
            Op::IndexGet => {
                let index = self.pop();
                let base = self.pop();
                let value = self.index_get(base, index, line)?;
                self.stack.push(value);
            }
            Op::IndexSet => {
                let value = self.pop();
                let index = self.pop();
                let base = self.pop();
                self.index_set(base, index, value, line)?;
            }
            Op::MakeIter(dest) => {
                let source = self.pop();
                let iter = self.make_iterator(source, line)?;
                let index = self.frames[frame_idx].base.saturating_add(dest as usize);
                if index < self.stack.len() {
                    self.stack[index] = iter;
                } else {
                    return Err(self.internal_error(line));
                }
            }
            Op::IterNext {
                iter_slot,
                var_slot,
                var_is_global,
                end,
            } => {
                let base = self.frames[frame_idx].base;
                let iter_index = base.saturating_add(iter_slot as usize);
                let iter = self.stack.get(iter_index).cloned().unwrap_or(Value::Uninit);
                let next = self.iterator_next(&iter, line)?;
                match next {
                    Some(value) => {
                        if var_is_global {
                            if let Some(cell) = self.globals.get_mut(var_slot as usize) {
                                *cell = value;
                            }
                        } else {
                            let index = base.saturating_add(var_slot as usize);
                            if index < self.stack.len() {
                                self.stack[index] = value;
                            }
                        }
                    }
                    None => return Ok(Step::Jump(end)),
                }
            }
            Op::RuntimeErrorToValue { dest, global } => {
                let error = self.caught_error.clone().unwrap_or_else(|| {
                    Error::new(
                        ErrorKind::Runtime,
                        line,
                        "The catch block has no runtime error.",
                    )
                });
                let kind = match error.kind {
                    ErrorKind::Runtime | ErrorKind::Compile => "runtime",
                    ErrorKind::Io => "host",
                    ErrorKind::Lex | ErrorKind::Parse | ErrorKind::Usage => "name",
                };
                let mut stack = String::new();
                for frame in &error.stack {
                    if !stack.is_empty() {
                        stack.push('\n');
                    }
                    stack.push_str(&format!("at {} (line {})", frame.function, frame.line));
                }
                if error.stack_omitted > 0 {
                    if !stack.is_empty() {
                        stack.push('\n');
                    }
                    stack.push_str(&format!("... and {} more calls", error.stack_omitted));
                }
                let value = Value::keyed_dict(vec![
                    (Value::text("message"), Value::text(error.message)),
                    (Value::text("line"), Value::int(error.line as i64)),
                    (Value::text("kind"), Value::text(kind)),
                    (Value::text("stack"), Value::text(stack)),
                ]);
                if global {
                    if dest as usize >= self.globals.len() {
                        self.globals.resize(dest as usize + 1, Value::Uninit);
                    }
                    self.globals[dest as usize] = value;
                } else {
                    let index = self.frames[frame_idx].base.saturating_add(dest as usize);
                    if index >= self.stack.len() {
                        self.stack.resize(index.saturating_add(1), Value::Uninit);
                    }
                    self.stack[index] = value;
                }
            }
            Op::Fail(message) => {
                let text = match self.program.constants.get(message as usize) {
                    Some(Constant::Text(s)) => s.clone(),
                    _ => "This code isn't available.".to_string(),
                };
                return Err(self.runtime_error(line, text));
            }
            Op::Round(mode) => {
                let value = self.pop();
                let number = self.require_number(value, "round", line)?;
                let places = match mode {
                    RoundOp::Near(n) | RoundOp::Cut(n) => n,
                };
                let rounded = match number {
                    Number::Int(n) => Value::int(n),
                    Number::Float(n) => {
                        let near = matches!(mode, RoundOp::Near(_));
                        let value = decimal_round(n, places, near)
                            .map_err(|e| self.runtime_error(line, e))?;
                        if places == 0 {
                            trunc_i64(value)
                                .map(Value::int)
                                .ok_or_else(|| self.overflow_error(line, false))?
                        } else {
                            Value::float(value)
                        }
                    }
                };
                self.stack.push(rounded);
            }
            Op::CompareLocalConstJump {
                slot,
                constant,
                cmp,
                target,
            } => {
                let base = self.frames[frame_idx].base;
                let index = base.saturating_add(slot as usize);
                let fast = match (
                    self.stack.get(index),
                    self.program.constants.get(constant as usize),
                ) {
                    (Some(Value::Number(a)), Some(Constant::Number(b))) => {
                        Some(compare_numbers(cmp, *a, *b))
                    }
                    _ => None,
                };
                if let Some(result) = fast {
                    if !result {
                        return Ok(Step::Jump(target));
                    }
                    return Ok(Step::Continue);
                }
                let left = self.load_local_value(frame_idx, slot, line)?;
                let right = self.constant_value(constant);
                if !self.compare_bool(cmp, &left, &right, line)? {
                    return Ok(Step::Jump(target));
                }
            }
            Op::CompareLocalConstReturnLocal {
                slot,
                constant,
                cmp,
                target,
                return_slot,
            } => {
                let left = self.load_local_value(frame_idx, slot, line)?;
                let right = self.constant_value(constant);
                if self.compare_bool(cmp, &left, &right, line)? {
                    let value = self.load_local_value(frame_idx, return_slot, line)?;
                    self.return_from_frame(value, line)?;
                    return Ok(Step::Leave);
                }
                return Ok(Step::Jump(target));
            }
            Op::AddReturn => {
                let right = self.pop();
                let left = self.pop();
                let value = self.binary_arithmetic(Op::Add, left, right, line)?;
                self.return_from_frame(value, line)?;
                return Ok(Step::Leave);
            }
            Op::CompareGlobalConstJump {
                slot,
                constant,
                cmp,
                target,
            } => {
                let fast = match (
                    self.globals.get(slot as usize),
                    self.program.constants.get(constant as usize),
                ) {
                    (Some(Value::Number(a)), Some(Constant::Number(b))) => {
                        Some(compare_numbers(cmp, *a, *b))
                    }
                    _ => None,
                };
                if let Some(result) = fast {
                    if !result {
                        return Ok(Step::Jump(target));
                    }
                    return Ok(Step::Continue);
                }
                let left = self.load_global_value(slot, line)?;
                let right = self.constant_value(constant);
                if !self.compare_bool(cmp, &left, &right, line)? {
                    return Ok(Step::Jump(target));
                }
            }
            Op::AddLocalConst { slot, constant } => {
                let base = self.frames[frame_idx].base;
                let index = base.saturating_add(slot as usize);
                if let (Some(Value::Number(a)), Some(Constant::Number(b))) = (
                    self.stack.get(index),
                    self.program.constants.get(constant as usize),
                ) {
                    if let Some(value) = a.checked_add(*b) {
                        self.stack.push(Value::Number(value));
                        return Ok(Step::Continue);
                    }
                }
                let left = self.load_local_value(frame_idx, slot, line)?;
                let right = self.constant_value(constant);
                let value = self.binary_arithmetic(Op::Add, left, right, line)?;
                self.stack.push(value);
            }
            Op::AddGlobalConst { slot, constant } => {
                if let (Some(Value::Number(a)), Some(Constant::Number(b))) = (
                    self.globals.get(slot as usize),
                    self.program.constants.get(constant as usize),
                ) {
                    if let Some(value) = a.checked_add(*b) {
                        self.stack.push(Value::Number(value));
                        return Ok(Step::Continue);
                    }
                }
                let left = self.load_global_value(slot, line)?;
                let right = self.constant_value(constant);
                let value = self.binary_arithmetic(Op::Add, left, right, line)?;
                self.stack.push(value);
            }
            Op::SubLocalConst { slot, constant } => {
                let base = self.frames[frame_idx].base;
                let index = base.saturating_add(slot as usize);
                if let (Some(Value::Number(a)), Some(Constant::Number(b))) = (
                    self.stack.get(index),
                    self.program.constants.get(constant as usize),
                ) {
                    if let Some(value) = a.checked_sub(*b) {
                        self.stack.push(Value::Number(value));
                        return Ok(Step::Continue);
                    }
                }
                let left = self.load_local_value(frame_idx, slot, line)?;
                let right = self.constant_value(constant);
                let value = self.binary_arithmetic(Op::Sub, left, right, line)?;
                self.stack.push(value);
            }
            Op::SubGlobalConst { slot, constant } => {
                if let (Some(Value::Number(a)), Some(Constant::Number(b))) = (
                    self.globals.get(slot as usize),
                    self.program.constants.get(constant as usize),
                ) {
                    if let Some(value) = a.checked_sub(*b) {
                        self.stack.push(Value::Number(value));
                        return Ok(Step::Continue);
                    }
                }
                let left = self.load_global_value(slot, line)?;
                let right = self.constant_value(constant);
                let value = self.binary_arithmetic(Op::Sub, left, right, line)?;
                self.stack.push(value);
            }
            Op::AddLocalConstStoreLocal {
                dest,
                slot,
                constant,
            } => {
                let base = self.frames[frame_idx].base;
                let index = base.saturating_add(slot as usize);
                let dest_index = base.wrapping_add(dest as usize);
                if let (Some(Value::Number(a)), Some(Constant::Number(b))) = (
                    self.stack.get(index),
                    self.program.constants.get(constant as usize),
                ) {
                    if let Some(value) = a.checked_add(*b) {
                        if dest_index < self.stack.len() {
                            self.stack[dest_index] = Value::Number(value);
                            return Ok(Step::Continue);
                        }
                    }
                }
                let left = self.load_local_value(frame_idx, slot, line)?;
                let right = self.constant_value(constant);
                let value = self.binary_arithmetic(Op::Add, left, right, line)?;
                self.store_local_value(frame_idx, dest, value);
            }
            Op::AddGlobalConstStoreGlobal {
                dest,
                slot,
                constant,
            } => {
                if let (Some(Value::Number(a)), Some(Constant::Number(b))) = (
                    self.globals.get(slot as usize),
                    self.program.constants.get(constant as usize),
                ) {
                    if let Some(value) = a.checked_add(*b) {
                        if let Some(cell) = self.globals.get_mut(dest as usize) {
                            *cell = Value::Number(value);
                            return Ok(Step::Continue);
                        }
                    }
                }
                let left = self.load_global_value(slot, line)?;
                let right = self.constant_value(constant);
                let value = self.binary_arithmetic(Op::Add, left, right, line)?;
                self.store_global_value(dest, value);
            }
            Op::AddLocalLocalStoreLocal { dest, left, right } => {
                let base = self.frames[frame_idx].base;
                let left_index = base.saturating_add(left as usize);
                let right_index = base.saturating_add(right as usize);
                let dest_index = base.wrapping_add(dest as usize);
                if let (Some(Value::Number(a)), Some(Value::Number(b))) =
                    (self.stack.get(left_index), self.stack.get(right_index))
                {
                    if let Some(value) = a.checked_add(*b) {
                        if dest_index < self.stack.len() {
                            self.stack[dest_index] = Value::Number(value);
                            return Ok(Step::Continue);
                        }
                    }
                }
                let a = self.load_local_value(frame_idx, left, line)?;
                let b = self.load_local_value(frame_idx, right, line)?;
                let value = self.binary_arithmetic(Op::Add, a, b, line)?;
                self.store_local_value(frame_idx, dest, value);
            }
            Op::AddGlobalGlobalStoreGlobal { dest, left, right } => {
                if let (Some(Value::Number(a)), Some(Value::Number(b))) = (
                    self.globals.get(left as usize),
                    self.globals.get(right as usize),
                ) {
                    if let Some(value) = a.checked_add(*b) {
                        if let Some(cell) = self.globals.get_mut(dest as usize) {
                            *cell = Value::Number(value);
                            return Ok(Step::Continue);
                        }
                    }
                }
                let a = self.load_global_value(left, line)?;
                let b = self.load_global_value(right, line)?;
                let value = self.binary_arithmetic(Op::Add, a, b, line)?;
                self.store_global_value(dest, value);
            }
            Op::ReturnLocal(slot) => {
                let value = self.load_local_value(frame_idx, slot, line)?;
                self.return_from_frame(value, line)?;
                return Ok(Step::Leave);
            }
            Op::ReturnGlobal(slot) => {
                let value = self.load_global_value(slot, line)?;
                self.return_from_frame(value, line)?;
                return Ok(Step::Leave);
            }
            Op::Call1Local { function, slot } => {
                let value = self.load_local_value(frame_idx, slot, line)?;
                self.stack.push(value);
                self.call_function(function, 1, pc, line)?;
                return Ok(Step::Enter);
            }
            Op::Call1Global { function, slot } => {
                let value = self.load_global_value(slot, line)?;
                self.stack.push(value);
                self.call_function(function, 1, pc, line)?;
                return Ok(Step::Enter);
            }
            Op::Call1Const { function, constant } => {
                let value = self.constant_value(constant);
                self.stack.push(value);
                self.call_function(function, 1, pc, line)?;
                return Ok(Step::Enter);
            }
            Op::Call1LocalSubConst {
                function,
                slot,
                constant,
            } => {
                let base = self.frames[frame_idx].base;
                let index = base.saturating_add(slot as usize);
                if let (Some(Value::Number(a)), Some(Constant::Number(b))) = (
                    self.stack.get(index),
                    self.program.constants.get(constant as usize),
                ) {
                    if let Some(value) = a.checked_sub(*b) {
                        self.stack.push(Value::Number(value));
                        self.call_function(function, 1, pc, line)?;
                        return Ok(Step::Enter);
                    }
                }
                let left = self.load_local_value(frame_idx, slot, line)?;
                let right = self.constant_value(constant);
                let value = self.binary_arithmetic(Op::Sub, left, right, line)?;
                self.stack.push(value);
                self.call_function(function, 1, pc, line)?;
                return Ok(Step::Enter);
            }
            Op::Call1GlobalSubConst {
                function,
                slot,
                constant,
            } => {
                if let (Some(Value::Number(a)), Some(Constant::Number(b))) = (
                    self.globals.get(slot as usize),
                    self.program.constants.get(constant as usize),
                ) {
                    if let Some(value) = a.checked_sub(*b) {
                        self.stack.push(Value::Number(value));
                        self.call_function(function, 1, pc, line)?;
                        return Ok(Step::Enter);
                    }
                }
                let left = self.load_global_value(slot, line)?;
                let right = self.constant_value(constant);
                let value = self.binary_arithmetic(Op::Sub, left, right, line)?;
                self.stack.push(value);
                self.call_function(function, 1, pc, line)?;
                return Ok(Step::Enter);
            }
        }
        Ok(Step::Continue)
    }

    #[inline(always)]
    fn constant_value(&self, index: u32) -> Value {
        match self.program.constants.get(index as usize) {
            Some(Constant::Number(n)) => Value::Number(*n),
            Some(Constant::Text(s)) => Value::text(s.clone()),
            Some(Constant::Bool(b)) => Value::Bool(*b),
            Some(Constant::Null) => Value::Null,
            None => Value::Null,
        }
    }

    #[inline(always)]
    fn load_global_value(&self, slot: u32, line: u32) -> Result<Value, Error> {
        let value = self
            .globals
            .get(slot as usize)
            .cloned()
            .unwrap_or(Value::Uninit);
        if matches!(value, Value::Uninit) {
            let name = self
                .program
                .global_names
                .get(slot as usize)
                .cloned()
                .unwrap_or_else(|| "this variable".to_string());
            return Err(self.runtime_error(
                line,
                format!(
                    "`{name}` doesn't have a value yet. Put `let {name} = ...;` before you use it."
                ),
            ));
        }
        Ok(value)
    }

    #[inline(always)]
    fn load_local_value(&self, frame_idx: usize, slot: u32, line: u32) -> Result<Value, Error> {
        let frame = self.frames[frame_idx];
        let index = frame.base.saturating_add(slot as usize);
        let value = self.stack.get(index).cloned().unwrap_or(Value::Uninit);
        if matches!(value, Value::Uninit) {
            let name = self
                .function_for(&frame)
                .local_names
                .get(slot as usize)
                .cloned()
                .unwrap_or_else(|| "this variable".to_string());
            return Err(self.runtime_error(
                line,
                format!(
                    "`{name}` doesn't have a value yet. Put `let {name} = ...;` before you use it."
                ),
            ));
        }
        Ok(value)
    }

    #[inline(always)]
    fn store_global_value(&mut self, slot: u32, value: Value) {
        if let Some(cell) = self.globals.get_mut(slot as usize) {
            *cell = value;
        }
    }

    #[inline(always)]
    fn store_local_value(&mut self, frame_idx: usize, slot: u32, value: Value) {
        let base = self.frames[frame_idx].base;
        let index = base.saturating_add(slot as usize);
        if index < self.stack.len() {
            self.stack[index] = value;
        }
    }

    fn compare_bool(
        &self,
        cmp: CompareOp,
        left: &Value,
        right: &Value,
        line: u32,
    ) -> Result<bool, Error> {
        if let (Value::Number(a), Value::Number(b)) = (left, right) {
            return Ok(compare_numbers(cmp, *a, *b));
        }
        match self.compare(cmp.to_op(), left.clone(), right.clone(), line)? {
            Value::Bool(value) => Ok(value),
            _ => Err(self.internal_error(line)),
        }
    }

    #[inline(always)]
    fn call_function(
        &mut self,
        function: u32,
        argc: u16,
        pc: usize,
        line: u32,
    ) -> Result<(), Error> {
        if self.frames.len() >= MAX_CALL_DEPTH {
            return Err(self.runtime_error(
                line,
                format!(
                    "I stopped after {MAX_CALL_DEPTH} nested function calls. This usually means a function is calling itself forever. Check its stopping condition."
                ),
            ));
        }
        let Some(proto) = self.program.functions.get(function as usize) else {
            return Err(self.internal_error(line));
        };
        let arity = proto.arity as usize;
        let max_locals = proto.max_locals as usize;
        if arity != argc as usize {
            return Err(self.internal_error(line));
        }
        if self.stack.len() < argc as usize {
            return Err(self.internal_error(line));
        }
        let base = self.stack.len() - argc as usize;
        if max_locals > arity {
            self.stack
                .extend(std::iter::repeat_n(Value::Uninit, max_locals - arity));
        }
        if let Some(caller) = self.frames.last_mut() {
            caller.ip = pc + 1;
        }
        self.frames.push(Frame {
            function: Some(function),
            ip: 0,
            base,
            call_pc: pc,
        });
        Ok(())
    }

    #[inline(always)]
    fn call_closure(
        &mut self,
        function: u32,
        captures: &[Value],
        argc: u16,
        pc: usize,
        line: u32,
    ) -> Result<(), Error> {
        if self.frames.len() >= MAX_CALL_DEPTH {
            return Err(self.runtime_error(
                line,
                format!(
                    "I stopped after {MAX_CALL_DEPTH} nested function calls. This usually means a function is calling itself forever. Check its stopping condition.",
                ),
            ));
        }
        let Some(proto) = self.program.functions.get(function as usize) else {
            return Err(self.internal_error(line));
        };
        let arity = proto.arity as usize;
        let max_locals = proto.max_locals as usize;
        if arity != argc as usize {
            return Err(self.runtime_error(
                line,
                format!(
                    "This function needs {arity} arguments, but I found {}.",
                    argc
                ),
            ));
        }
        if self.stack.len() < argc as usize {
            return Err(self.internal_error(line));
        }
        let base = self.stack.len().saturating_sub(argc as usize);
        if argc as usize != arity {
            return Err(self.internal_error(line));
        }
        if captures.len() > max_locals.saturating_sub(arity) {
            return Err(self.internal_error(line));
        }
        self.stack.extend(captures.iter().cloned());
        if max_locals > arity.saturating_add(captures.len()) {
            self.stack.extend(std::iter::repeat_n(
                Value::Uninit,
                max_locals - arity - captures.len(),
            ))
        }
        if let Some(caller) = self.frames.last_mut() {
            caller.ip = pc + 1;
        }
        self.frames.push(Frame {
            function: Some(function),
            ip: 0,
            base,
            call_pc: pc,
        });
        Ok(())
    }

    #[inline(always)]
    fn return_from_frame(&mut self, value: Value, line: u32) -> Result<(), Error> {
        if self.frames.is_empty() {
            return Err(self.internal_error(line));
        }
        if self.frames.len() == 1 {
            self.frames.pop();
            self.stack.clear();
            self.returned_value = Some(value);
            return Ok(());
        }
        let Some(frame) = self.frames.pop() else {
            return Err(self.internal_error(line));
        };
        let keep = frame.base.saturating_add(1);
        if keep <= self.stack.len() {
            self.stack.truncate(keep);
            self.stack[frame.base] = value;
        } else {
            self.stack.truncate(frame.base.min(self.stack.len()));
            self.stack.push(value);
        }
        Ok(())
    }

    fn pop(&mut self) -> Value {
        self.stack.pop().unwrap_or(Value::Null)
    }

    fn runtime_error(&self, line: u32, message: impl Into<String>) -> Error {
        let error =
            Error::new(ErrorKind::Runtime, line, message).attach_source(&self.program.source);
        if self.frames.len() <= 1 {
            return error;
        }
        const MAX_FRAMES: usize = 20;
        let total = self.frames.len();
        let mut stack = Vec::with_capacity(total.min(MAX_FRAMES));
        for index in (0..total).rev().take(MAX_FRAMES) {
            let frame = self.frames[index];
            let function = self.function_for(&frame);
            let frame_line = if index + 1 == total {
                line
            } else {
                function.line_at(self.frames[index + 1].call_pc)
            };
            let name = if function.name == "<main>" {
                "main program".to_string()
            } else {
                function.name.clone()
            };
            stack.push(StackFrame {
                function: name,
                line: frame_line,
            });
        }
        let omitted = total.saturating_sub(MAX_FRAMES);
        error.with_stack(stack, omitted)
    }

    fn internal_error(&self, line: u32) -> Error {
        self.runtime_error(
            line,
            "The virtual machine hit an internal problem. Please report this program and its output.",
        )
    }

    fn truthy(&self, value: &Value, line: u32) -> Result<bool, Error> {
        value.truthy().map_err(|_| {
            self.runtime_error(
                line,
                "This value doesn't have a true/false meaning yet. Give the variable a value first.",
            )
        })
    }

    fn require_number(&self, value: Value, what: &str, line: u32) -> Result<Number, Error> {
        match value {
            Value::Number(n) => Ok(n),
            other => Err(self.runtime_error(
                line,
                format!(
                    "`{what}` needs a number, but I found {}. To turn text into a number, use int(...) or float(...).",
                    article(other.type_name())
                ),
            )),
        }
    }

    fn overflow_error(&self, line: u32, both_ints: bool) -> Error {
        if both_ints {
            self.runtime_error(
                line,
                "That answer is too large for a whole number. Use float(...) if you need a decimal number.",
            )
        } else {
            self.runtime_error(line, "That answer is too large for Turtly.")
        }
    }

    fn handle_error(
        &mut self,
        origin_frame: usize,
        origin_pc: usize,
        err: &Error,
    ) -> Result<bool, Error> {
        let mut check_frame = origin_frame;
        let mut check_pc = origin_pc;
        loop {
            let entry = self.find_exception(check_frame, check_pc);
            if let Some(entry) = entry {
                let frame = self.frames[check_frame];
                let function = self.function_for(&frame);
                let depth = frame
                    .base
                    .saturating_add(function.max_locals as usize)
                    .saturating_add(entry.stack_depth as usize)
                    .min(self.stack.len());
                self.stack.truncate(depth);
                self.caught_error = Some(err.clone());
                self.frames[check_frame].ip = entry.dest as usize;
                if self.config.show_suppressed {
                    let notice =
                        format!("Suppressed error at line {}: {}\n", err.line, err.message);
                    let _ = self.host.write_stderr(&notice);
                }
                return Ok(true);
            }
            if check_frame == 0 {
                return Ok(false);
            }
            let child_call_pc = self.frames[check_frame].call_pc;
            self.frames.truncate(check_frame);
            check_frame -= 1;
            check_pc = child_call_pc;
        }
    }

    fn find_exception(&self, frame_idx: usize, pc: usize) -> Option<ExceptionEntry> {
        let frame = self.frames.get(frame_idx)?;
        let function = self.function_for(frame);
        let mut best: Option<ExceptionEntry> = None;
        for entry in &function.exceptions {
            if (entry.start as usize) <= pc && pc < entry.end as usize {
                let better = match &best {
                    None => true,
                    Some(current) => {
                        let span = entry.end - entry.start;
                        let current_span = current.end - current.start;
                        span < current_span || (span == current_span && entry.start > current.start)
                    }
                };
                if better {
                    best = Some(entry.clone());
                }
            }
        }
        best
    }

    fn binary_arithmetic(
        &self,
        op: Op,
        left: Value,
        right: Value,
        line: u32,
    ) -> Result<Value, Error> {
        match op {
            Op::Add => {
                if let (Value::Number(a), Value::Number(b)) = (&left, &right) {
                    let both_ints = a.is_int() && b.is_int();
                    return a
                        .checked_add(*b)
                        .map(Value::Number)
                        .ok_or_else(|| self.overflow_error(line, both_ints));
                }
                if left.is_texty() || right.is_texty() {
                    return Ok(Value::text(format!(
                        "{}{}",
                        left.display(),
                        right.display()
                    )));
                }
                Err(self.runtime_error(
                    line,
                    format!(
                        "I can't add {} and {}. Use numbers, or text/path/dictionary values if you want to glue their displayed forms together.",
                        article(left.type_name()),
                        article(right.type_name())
                    ),
                ))
            }
            Op::Sub => {
                let (a, b) = match (left, right) {
                    (Value::Number(a), Value::Number(b)) => (a, b),
                    (a, b) => {
                        let hint = if (matches!(a, Value::Text(_) | Value::Path(_))
                            && matches!(b, Value::Number(_)))
                            || (matches!(b, Value::Text(_) | Value::Path(_))
                                && matches!(a, Value::Number(_)))
                        {
                            " To turn text into a number use int(...) or float(...).".to_string()
                        } else {
                            " Use numbers for arithmetic.".to_string()
                        };
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "I can't subtract {} from {}.{}",
                                article(b.type_name()),
                                article(a.type_name()),
                                hint
                            ),
                        ));
                    }
                };
                let both_ints = a.is_int() && b.is_int();
                a.checked_sub(b)
                    .map(Value::Number)
                    .ok_or_else(|| self.overflow_error(line, both_ints))
            }
            Op::Mul => match (left, right) {
                (Value::Number(a), Value::Number(b)) => {
                    let both_ints = a.is_int() && b.is_int();
                    a.checked_mul(b)
                        .map(Value::Number)
                        .ok_or_else(|| self.overflow_error(line, both_ints))
                }
                (Value::Text(s), Value::Number(n)) | (Value::Number(n), Value::Text(s)) => {
                    if !n.is_int() || n.compare(Number::Int(0)) == Some(std::cmp::Ordering::Less) {
                        return Err(self.runtime_error(
                            line,
                            "I can only repeat text a whole, non-negative number of times, for example \"ab\" * 3.",
                        ));
                    }
                    let Some(count) = n.as_i64().and_then(|v| usize::try_from(v).ok()) else {
                        return Err(self.runtime_error(
                            line,
                            "That repeated text would be too big.",
                        ));
                    };
                    let bytes = s.len().saturating_mul(count);
                    if bytes > MAX_TEXT_REPEAT_BYTES {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "That repeated text would be too big (over {MAX_TEXT_REPEAT_BYTES} bytes)."
                            ),
                        ));
                    }
                    Ok(Value::text(s.repeat(count)))
                }
                (a, b) => Err(self.runtime_error(
                    line,
                    format!(
                        "I can't multiply {} by {}. `*` repeats text or multiplies two numbers. To turn text into a number use int(...) or float(...).",
                        article(a.type_name()),
                        article(b.type_name())
                    ),
                )),
            },
            Op::Div | Op::FloorDiv | Op::Mod | Op::Pow => {
                let (a, b) = match (left, right) {
                    (Value::Number(a), Value::Number(b)) => (a, b),
                    (a, b) => {
                        let symbol = op_symbol(op);
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "I can't use `{symbol}` with {} and {}. Numbers only. To turn text into a number use int(...) or float(...).",
                                article(a.type_name()),
                                article(b.type_name())
                            ),
                        ));
                    }
                };
                let zero = b.compare(Number::Int(0)) == Some(std::cmp::Ordering::Equal);
                match op {
                    Op::Div => {
                        if zero {
                            return Err(self.runtime_error(line, "I can't divide by zero."));
                        }
                        a.checked_div(b)
                            .map(Value::Number)
                            .ok_or_else(|| self.overflow_error(line, false))
                    }
                    Op::FloorDiv => {
                        if zero {
                            return Err(self.runtime_error(
                                line,
                                "I can't divide by zero with `~/`.",
                            ));
                        }
                        let both_ints = a.is_int() && b.is_int();
                        a.checked_floor_div(b).map(Value::Number).ok_or_else(|| {
                            self.overflow_error(line, both_ints)
                        })
                    }
                    Op::Mod => {
                        if zero {
                            return Err(self.runtime_error(
                                line,
                                "I can't take a remainder with zero (`% 0`).",
                            ));
                        }
                        let both_ints = a.is_int() && b.is_int();
                        a.checked_mod(b)
                            .map(Value::Number)
                            .ok_or_else(|| self.overflow_error(line, both_ints))
                    }
                    Op::Pow => {
                        let both_ints = a.is_int() && b.is_int();
                        a.checked_pow(b)
                            .map(Value::Number)
                            .ok_or_else(|| {
                                if both_ints {
                                    self.runtime_error(
                                        line,
                                        "That power is too large for a whole number. Use float(...) if you need a decimal number.",
                                    )
                                } else {
                                    self.runtime_error(
                                        line,
                                        "That power has no ordinary number answer (or is too large). For example, a negative number can't be raised to a fractional power.",
                                    )
                                }
                            })
                    }
                    _ => Err(self.internal_error(line)),
                }
            }
            _ => Err(self.internal_error(line)),
        }
    }

    fn compare(&self, op: Op, left: Value, right: Value, line: u32) -> Result<Value, Error> {
        match op {
            Op::Eq => Ok(Value::Bool(left.equals(&right))),
            Op::Ne => Ok(Value::Bool(!left.equals(&right))),
            Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                let ordering = match (&left, &right) {
                    (Value::Number(a), Value::Number(b)) => a.compare(*b),
                    (Value::Text(a), Value::Text(b)) => Some(a.cmp(b)),
                    (Value::Path(a), Value::Path(b)) => Some(a.cmp(b)),
                    _ => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "I can't compare {} with {} using `{}`. Compare two numbers, two text values, or two paths.",
                                article(left.type_name()),
                                article(right.type_name()),
                                op_symbol(op)
                            ),
                        ))
                    }
                };
                let Some(ordering) = ordering else {
                    return Err(self.runtime_error(line, "This comparison has no answer."));
                };
                let result = match op {
                    Op::Lt => ordering.is_lt(),
                    Op::Le => ordering.is_le(),
                    Op::Gt => ordering.is_gt(),
                    Op::Ge => ordering.is_ge(),
                    _ => false,
                };
                Ok(Value::Bool(result))
            }
            Op::In | Op::NotIn => {
                let found = match &right {
                    Value::Dict(items) => {
                        let items = items.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That dictionary is busy being changed.")
                        })?;
                        match &items.entries {
                            DictEntries::List(items) => {
                                items.iter().any(|item| item.equals(&left))
                            }
                            DictEntries::Keyed(entries) => {
                                entries.iter().any(|(key, _)| key.equals(&left))
                            }
                        }
                    }
                    Value::Text(text) => match &left {
                        Value::Text(part) => text.contains(&**part),
                        other => {
                            return Err(self.runtime_error(
                                line,
                                format!(
                                    "`in` checks text for a piece of text, but I found {}.",
                                    article(other.type_name())
                                ),
                            ))
                        }
                    },
                    Value::List(items) => {
                        let items = items.items.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That list is busy being changed.")
                        })?;
                        items.iter().any(|item| item.equals(&left))
                    }
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "`in` checks whether a value is inside a list, dictionary, or piece of text, but the right side is {}.",
                                article(other.type_name())
                            ),
                        ))
                    }
                };
                Ok(Value::Bool(if op == Op::NotIn { !found } else { found }))
            }
            _ => Err(self.internal_error(line)),
        }
    }

    fn dict_base(&self, base: Value, line: u32) -> Result<DictRef, Error> {
        match base {
            Value::Dict(dict) => Ok(dict),
            other => Err(self.runtime_error(
                line,
                format!(
                    "Only a list or dictionary can be indexed with `[...]`, but I found {}.",
                    article(other.type_name())
                ),
            )),
        }
    }

    fn method_dict(&self, base: Value, method: &str, line: u32) -> Result<DictRef, Error> {
        match base {
            Value::Dict(dict) => Ok(dict),
            other => Err(self.runtime_error(
                line,
                format!(
                    "`{method}` is only for dictionaries, but I found {}.",
                    article(other.type_name())
                ),
            )),
        }
    }

    fn list_position(&self, index: &Value, len: usize, line: u32) -> Result<usize, Error> {
        let number = match index {
            Value::Number(n) => *n,
            other => {
                return Err(self.runtime_error(
                    line,
                    format!(
                        "A list or dictionary position must be a whole number, but I found {}.",
                        article(other.type_name())
                    ),
                ))
            }
        };
        let Some(mut position) = number.as_i64() else {
            return Err(self.runtime_error(
                line,
                "A list or dictionary position must be a whole number, like 1 or -1.",
            ));
        };
        if position < 0 {
            position += len as i64;
        } else {
            position -= 1;
        }
        if position < 0 || position >= len as i64 {
            let places = if len == 0 {
                "This list or dictionary has no items.".to_string()
            } else {
                format!(
                    "This list or dictionary has {} item{} (positions 1 to {}).",
                    len,
                    if len == 1 { "" } else { "s" },
                    len
                )
            };
            return Err(self.runtime_error(
                line,
                format!(
                    "There is no list or dictionary position {}. {places}",
                    number.text()
                ),
            ));
        }
        Ok(position as usize)
    }

    fn missing_key(&self, key: &Value, line: u32) -> Error {
        self.runtime_error(
            line,
            format!("There is no key `{}` in this dictionary.", key.display()),
        )
    }

    fn readonly_error(&self, line: u32) -> Error {
        self.runtime_error(
            line,
            "This dictionary belongs to a constant, so it can't be changed.",
        )
    }

    fn index_get(&self, base: Value, index: Value, line: u32) -> Result<Value, Error> {
        if let Value::List(items) = base {
            let items = items
                .items
                .try_borrow()
                .map_err(|_| self.runtime_error(line, "That list is busy being changed."))?;
            let position = self.list_position(&index, items.len(), line)?;
            return Ok(items[position].clone());
        }
        let dict = self.dict_base(base, line)?;
        let items = dict
            .try_borrow()
            .map_err(|_| self.runtime_error(line, "That dictionary is busy being changed."))?;
        match &items.entries {
            DictEntries::List(items) => {
                let position = self.list_position(&index, items.len(), line)?;
                Ok(items[position].clone())
            }
            DictEntries::Keyed(entries) => entries
                .iter()
                .find(|(key, _)| key.equals(&index))
                .map(|(_, value)| value.clone())
                .ok_or_else(|| self.missing_key(&index, line)),
        }
    }

    fn index_set(&self, base: Value, index: Value, value: Value, line: u32) -> Result<(), Error> {
        if let Value::List(list) = base {
            let mut items = list
                .items
                .try_borrow_mut()
                .map_err(|_| self.runtime_error(line, "That list is busy being changed."))?;
            if list.readonly.get() {
                return Err(self.runtime_error(
                    line,
                    "This list belongs to a constant, so it can't be changed.",
                ));
            }
            let position = self.list_position(&index, items.len(), line)?;
            items[position] = value;
            return Ok(());
        }
        let dict = self.dict_base(base, line)?;
        let mut items = dict
            .try_borrow_mut()
            .map_err(|_| self.runtime_error(line, "That dictionary is busy being changed."))?;
        if items.readonly {
            return Err(self.readonly_error(line));
        }
        match &mut items.entries {
            DictEntries::List(items) => {
                let position = self.list_position(&index, items.len(), line)?;
                items[position] = value;
            }
            DictEntries::Keyed(entries) => {
                if let Some((_, slot)) = entries.iter_mut().find(|(key, _)| key.equals(&index)) {
                    *slot = value;
                } else {
                    if entries.len() >= MAX_DICT_ITEMS {
                        return Err(self.runtime_error(
                            line,
                            format!("A dictionary can hold at most {MAX_DICT_ITEMS} items."),
                        ));
                    }
                    entries.push((index, value));
                }
            }
        }
        Ok(())
    }

    fn dict_add(&self, base: Value, value: Value, line: u32) -> Result<(), Error> {
        let dict = self.method_dict(base, "add", line)?;
        let mut items = dict
            .try_borrow_mut()
            .map_err(|_| self.runtime_error(line, "That dictionary is busy being changed."))?;
        if items.readonly {
            return Err(self.readonly_error(line));
        }
        match &mut items.entries {
            DictEntries::List(items) => {
                if items.len() >= MAX_DICT_ITEMS {
                    return Err(self.runtime_error(
                        line,
                        format!("A dictionary can hold at most {MAX_DICT_ITEMS} items."),
                    ));
                }
                items.push(value);
                Ok(())
            }
            DictEntries::Keyed(_) => Err(self.runtime_error(
                line,
                "`add` is for positional dictionaries. Use `dictionary[key] = value;` for a keyed dictionary.",
            )),
        }
    }

    fn dict_remove(&self, base: Value, index: Value, line: u32) -> Result<(), Error> {
        let dict = self.method_dict(base, "remove", line)?;
        let mut items = dict
            .try_borrow_mut()
            .map_err(|_| self.runtime_error(line, "That dictionary is busy being changed."))?;
        if items.readonly {
            return Err(self.readonly_error(line));
        }
        match &mut items.entries {
            DictEntries::List(items) => {
                let position = self.list_position(&index, items.len(), line)?;
                items.remove(position);
            }
            DictEntries::Keyed(entries) => {
                let Some(position) = entries.iter().position(|(key, _)| key.equals(&index)) else {
                    return Err(self.missing_key(&index, line));
                };
                entries.remove(position);
            }
        }
        Ok(())
    }

    fn make_iterator(&self, source: Value, line: u32) -> Result<Value, Error> {
        let iter = match source {
            Value::Range { start, stop } => IterValue::Range {
                next: Some(start),
                stop,
            },
            Value::Text(text) => IterValue::Text {
                chars: text.chars().collect(),
                index: 0,
            },
            Value::Dict(items) => IterValue::Dict { items, index: 0 },
            Value::List(items) => IterValue::List { items, index: 0 },
            Value::Path(_) => {
                return Err(self.runtime_error(
                    line,
                    "I can't loop over a path. Loop over its text with str(...), a list, a dictionary, or range(a, b).",
                ))
            }
            other => {
                return Err(self.runtime_error(
                    line,
                    format!(
                        "I can't loop over {}. Loop over a list, dictionary, text, or range(a, b).",
                        article(other.type_name())
                    ),
                ))
            }
        };
        Ok(Value::Iterator(Rc::new(RefCell::new(iter))))
    }

    fn iterator_next(&self, iter: &Value, line: u32) -> Result<Option<Value>, Error> {
        let Value::Iterator(iter) = iter else {
            return Err(self.internal_error(line));
        };
        let mut state = iter
            .try_borrow_mut()
            .map_err(|_| self.runtime_error(line, "That loop is busy."))?;
        match &mut *state {
            IterValue::Range {
                next: next_slot,
                stop,
            } => {
                let Some(current) = *next_slot else {
                    return Ok(None);
                };
                if current > *stop {
                    *next_slot = None;
                    return Ok(None);
                }
                *next_slot = current.checked_add(1);
                Ok(Some(Value::int(current)))
            }
            IterValue::Text { chars, index } => {
                if *index >= chars.len() {
                    return Ok(None);
                }
                let value = Value::text(chars[*index].to_string());
                *index += 1;
                Ok(Some(value))
            }
            IterValue::List { items, index } => {
                let items = items
                    .items
                    .try_borrow()
                    .map_err(|_| self.runtime_error(line, "That list is busy being iterated."))?;
                if *index >= items.len() {
                    return Ok(None);
                }
                let value = items[*index].clone();
                *index += 1;
                Ok(Some(value))
            }
            IterValue::Dict { items, index } => {
                let items = items.try_borrow().map_err(|_| {
                    self.runtime_error(line, "That dictionary is busy being changed.")
                })?;
                if *index >= items.len() {
                    return Ok(None);
                }
                let value = match &items.entries {
                    DictEntries::List(values) => values[*index].clone(),
                    DictEntries::Keyed(entries) => entries[*index].0.clone(),
                };
                *index += 1;
                Ok(Some(value))
            }
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn method_text(&self, receiver: Value, method: Method, line: u32) -> Result<String, Error> {
        match receiver {
            Value::Text(text) => Ok(text.to_string()),
            other => Err(self.runtime_error(
                line,
                format!(
                    "`{}` works on text, but I found {}.",
                    method.name(),
                    article(other.type_name())
                ),
            )),
        }
    }

    fn call_method(
        &mut self,
        receiver: Value,
        method: Method,
        args: Vec<Value>,
        line: u32,
    ) -> Result<Value, Error> {
        match method {
            Method::Len => {
                let len = match &receiver {
                    Value::Text(text) => text.chars().count(),
                    Value::Path(text) => text.chars().count(),
                    Value::Dict(items) => items
                        .try_borrow()
                        .map_err(|_| {
                            self.runtime_error(line, "That dictionary is busy being changed.")
                        })?
                        .len(),
                    Value::List(items) => items
                        .items
                        .try_borrow()
                        .map_err(|_| self.runtime_error(line, "That list is busy being changed."))?
                        .len(),
                    Value::Range { start, stop } => {
                        if stop < start {
                            0
                        } else {
                            usize::try_from((*stop as i128) - (*start as i128) + 1)
                                .unwrap_or(usize::MAX)
                        }
                    }
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "`len()` counts characters in text, items in a list or dictionary, or values in a range, not {}.",
                                article(other.type_name())
                            ),
                        ))
                    }
                };
                Ok(Value::int(i64::try_from(len).unwrap_or(i64::MAX)))
            }
            Method::Contains => {
                let Some(needle) = args.first() else {
                    return Err(self.internal_error(line));
                };
                match &receiver {
                    Value::Text(text) => match needle {
                        Value::Text(part) => Ok(Value::Bool(text.contains(&**part))),
                        other => Err(self.runtime_error(
                            line,
                            format!(
                                "`contains(...)` on text needs text, but I found {}.",
                                article(other.type_name())
                            ),
                        )),
                    },
                    Value::Dict(items) => {
                        let items = items.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That dictionary is busy being changed.")
                        })?;
                        Ok(Value::Bool(match &items.entries {
                            DictEntries::List(values) => {
                                values.iter().any(|item| item.equals(needle))
                            }
                            DictEntries::Keyed(entries) => {
                                entries.iter().any(|(key, _)| key.equals(needle))
                            }
                        }))
                    }
                    Value::List(items) => {
                        let items = items.items.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That list is busy being changed.")
                        })?;
                        Ok(Value::Bool(items.iter().any(|item| item.equals(needle))))
                    }
                    other => Err(self.runtime_error(
                        line,
                        format!(
                            "`contains(...)` works on text, a list, or a dictionary, but I found {}.",
                            article(other.type_name())
                        ),
                    )),
                }
            }
            Method::Cap | Method::Caps | Method::Up | Method::Low => {
                let text = self.method_text(receiver, method, line)?;
                let result = match method {
                    Method::Cap => {
                        let mut chars = text.chars();
                        match chars.next() {
                            Some(first) => {
                                let mut out: String = first.to_uppercase().collect::<String>();
                                out.extend(chars.flat_map(|c| c.to_lowercase()));
                                out
                            }
                            None => String::new(),
                        }
                    }
                    Method::Caps => {
                        let mut out = String::with_capacity(text.len());
                        let mut word_start = true;
                        for ch in text.chars() {
                            if word_start && ch.is_alphanumeric() {
                                out.extend(ch.to_uppercase());
                                word_start = false;
                            } else if ch.is_alphanumeric() {
                                out.extend(ch.to_lowercase());
                            } else {
                                out.push(ch);
                                word_start = true;
                            }
                        }
                        out
                    }
                    Method::Up => text.chars().flat_map(|c| c.to_uppercase()).collect(),
                    Method::Low => text.chars().flat_map(|c| c.to_lowercase()).collect(),
                    _ => return Err(self.internal_error(line)),
                };
                Ok(Value::text(result))
            }
            Method::Count => {
                let Some(needle) = args.first() else {
                    return Err(self.internal_error(line));
                };
                match &receiver {
                    Value::Text(text) => match needle {
                        Value::Text(part) => {
                            if part.is_empty() {
                                Ok(Value::int(text.chars().count() as i64 + 1))
                            } else {
                                Ok(Value::int(text.matches(&**part).count() as i64))
                            }
                        }
                        other => Err(self.runtime_error(
                            line,
                            format!(
                                "`count(...)` on text needs text, but I found {}.",
                                article(other.type_name())
                            ),
                        )),
                    },
                    Value::Dict(items) => {
                        let items = items.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That dictionary is busy being changed.")
                        })?;
                        let count = match &items.entries {
                            DictEntries::List(values) => {
                                values.iter().filter(|item| item.equals(needle)).count()
                            }
                            DictEntries::Keyed(entries) => {
                                entries.iter().filter(|(key, _)| key.equals(needle)).count()
                            }
                        };
                        Ok(Value::int(count as i64))
                    }
                    Value::List(items) => {
                        let items = items.items.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That list is busy being changed.")
                        })?;
                        let count = items.iter().filter(|item| item.equals(needle)).count();
                        Ok(Value::int(count as i64))
                    }
                    other => Err(self.runtime_error(
                        line,
                        format!(
                            "`count(...)` works on text, a list, or a dictionary, but I found {}.",
                            article(other.type_name())
                        ),
                    )),
                }
            }
            Method::Find => {
                let Some(needle) = args.first() else {
                    return Err(self.internal_error(line));
                };
                match &receiver {
                    Value::Text(text) => match needle {
                        Value::Text(part) => {
                            let index = text
                                .find(&**part)
                                .map(|byte| text[..byte].chars().count() as i64 + 1);
                            Ok(Value::int(index.unwrap_or(-1)))
                        }
                        other => Err(self.runtime_error(
                            line,
                            format!(
                                "`find(...)` on text needs text, but I found {}.",
                                article(other.type_name())
                            ),
                        )),
                    },
                    Value::Dict(items) => {
                        let items = items.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That dictionary is busy being changed.")
                        })?;
                        let found = match &items.entries {
                            DictEntries::List(values) => values
                                .iter()
                                .position(|item| item.equals(needle))
                                .map(|index| index as i64 + 1)
                                .unwrap_or(-1),
                            DictEntries::Keyed(entries) => entries
                                .iter()
                                .position(|(key, _)| key.equals(needle))
                                .map(|index| index as i64 + 1)
                                .unwrap_or(-1),
                        };
                        Ok(Value::int(found))
                    }
                    Value::List(items) => {
                        let items = items.items.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That list is busy being changed.")
                        })?;
                        let found = items
                            .iter()
                            .position(|item| item.equals(needle))
                            .map(|index| index as i64 + 1)
                            .unwrap_or(-1);
                        Ok(Value::int(found))
                    }
                    other => Err(self.runtime_error(
                        line,
                        format!(
                            "`find(...)` works on text, a list, or a dictionary, but I found {}.",
                            article(other.type_name())
                        ),
                    )),
                }
            }
            Method::Add => {
                let Some(value) = args.first() else {
                    return Err(self.internal_error(line));
                };
                match receiver {
                    Value::List(list) => {
                        let mut items = list.items.try_borrow_mut().map_err(|_| {
                            self.runtime_error(line, "That list is busy being changed.")
                        })?;
                        if list.readonly.get() {
                            return Err(self.runtime_error(
                                line,
                                "This list belongs to a constant, so it can't be changed.",
                            ));
                        }
                        if items.len() >= MAX_DICT_ITEMS {
                            return Err(self.runtime_error(
                                line,
                                format!("A list can hold at most {MAX_DICT_ITEMS} items."),
                            ));
                        }
                        items.push(value.clone());
                        Ok(Value::Null)
                    }
                    receiver => {
                        self.dict_add(receiver, value.clone(), line)?;
                        Ok(Value::Null)
                    }
                }
            }
            Method::Remove => {
                let Some(index) = args.first() else {
                    return Err(self.internal_error(line));
                };
                match receiver {
                    Value::List(list) => {
                        let position = match index {
                            Value::Number(Number::Int(value)) => *value,
                            other => {
                                return Err(self.runtime_error(
                                    line,
                                    format!(
                                        "A list position needs a whole number, but I found {}.",
                                        article(other.type_name())
                                    ),
                                ))
                            }
                        };
                        let mut items = list.items.try_borrow_mut().map_err(|_| {
                            self.runtime_error(line, "That list is busy being changed.")
                        })?;
                        if list.readonly.get() {
                            return Err(self.runtime_error(
                                line,
                                "This list belongs to a constant, so it can't be changed.",
                            ));
                        }
                        let index = if position < 0 {
                            items.len() as i64 + position
                        } else {
                            position - 1
                        };
                        if index < 0 || index >= items.len() as i64 {
                            return Err(
                                self.runtime_error(line, "That list position is outside the list.")
                            );
                        }
                        Ok(items.remove(index as usize))
                    }
                    receiver => {
                        self.dict_remove(receiver, index.clone(), line)?;
                        Ok(Value::Null)
                    }
                }
            }
            Method::FileCreate => {
                let Some(name) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let name = self.method_text_arg(name, method, line)?;
                let contents = match args.get(1) {
                    Some(value) => Some(self.method_text_arg(value, method, line)?),
                    None => None,
                };
                let directory = self.method_path(receiver, method, line)?;
                self.host
                    .file_create(&directory, &name, contents.as_deref())
                    .map_err(|error| self.runtime_error(line, error))?;
                Ok(Value::Null)
            }
            Method::FileTrash => {
                let Some(name) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let name = self.method_text_arg(name, method, line)?;
                let directory = self.method_path(receiver, method, line)?;
                self.host
                    .file_trash(&directory, &name)
                    .map_err(|error| self.runtime_error(line, error))?;
                Ok(Value::Null)
            }
            Method::List => {
                let directory = self.method_path(receiver, method, line)?;
                let names = self
                    .host
                    .dir_list(&directory)
                    .map_err(|error| self.runtime_error(line, error))?;
                Ok(Value::dict(
                    names.into_iter().map(Value::text).collect::<Vec<_>>(),
                ))
            }
            Method::Write => {
                let Some(contents) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let contents = self.method_text_arg(contents, method, line)?;
                let file = self.method_path(receiver, method, line)?;
                self.host
                    .file_write(&file, &contents)
                    .map_err(|error| self.runtime_error(line, error))?;
                Ok(Value::Null)
            }
            Method::Split => {
                let Value::Text(text) = receiver else {
                    return Err(self.runtime_error(line, "`split(...)` works on text."));
                };
                let Some(separator) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let Value::Text(separator) = separator else {
                    return Err(self.runtime_error(line, "The split separator must be text."));
                };
                let parts = if separator.is_empty() {
                    text.chars().map(|ch| Value::text(ch.to_string())).collect()
                } else {
                    text.split(&**separator).map(Value::text).collect()
                };
                Ok(Value::list(parts))
            }
            Method::Join => {
                let separator = match args.first() {
                    Some(Value::Text(separator)) => separator.to_string(),
                    None => "".to_string(),
                    Some(other) => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "The join separator needs text, but I found {}.",
                                article(other.type_name())
                            ),
                        ))
                    }
                };
                match receiver {
                    Value::List(list) => {
                        let items = list.items.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That list is busy being read.")
                        })?;
                        let text = items
                            .iter()
                            .map(Value::display)
                            .collect::<Vec<_>>()
                            .join(&separator);
                        Ok(Value::text(text))
                    }
                    Value::Dict(dict) => {
                        let dict = dict.try_borrow().map_err(|_| {
                            self.runtime_error(line, "That dictionary is busy being read.")
                        })?;
                        let text = match &dict.entries {
                            DictEntries::List(items) => items
                                .iter()
                                .map(Value::display)
                                .collect::<Vec<_>>()
                                .join(&separator),
                            DictEntries::Keyed(entries) => entries
                                .iter()
                                .map(|(key, _)| key.display())
                                .collect::<Vec<_>>()
                                .join(&separator),
                        };
                        Ok(Value::text(text))
                    }
                    other => Err(self.runtime_error(
                        line,
                        format!(
                            "`join(...)` works on a list or dictionary, but I found {}.",
                            article(other.type_name())
                        ),
                    )),
                }
            }
            Method::Trim => {
                let Value::Text(text) = receiver else {
                    return Err(self.runtime_error(line, "`trim()` works on text."));
                };
                Ok(Value::text(text.trim()))
            }
            Method::Replace => {
                let Value::Text(text) = receiver else {
                    return Err(self.runtime_error(line, "`replace(...)` works on text."));
                };
                let (Some(old), Some(new)) = (args.first(), args.get(1)) else {
                    return Err(self.internal_error(line));
                };
                let (Value::Text(old), Value::Text(new)) = (old, new) else {
                    return Err(self.runtime_error(line, "Both replace values must be text."));
                };
                Ok(Value::text(text.replace(&**old, new)))
            }
            Method::StartsWith => {
                let Value::Text(text) = receiver else {
                    return Err(self.runtime_error(line, "`starts_with(...)` works on text."));
                };
                let Some(Value::Text(prefix)) = args.first() else {
                    return Err(self.runtime_error(line, "The starts_with value must be text."));
                };
                Ok(Value::Bool(text.starts_with(&**prefix)))
            }
            Method::EndsWith => {
                let Value::Text(text) = receiver else {
                    return Err(self.runtime_error(line, "`ends_with(...)` works on text."));
                };
                let Some(Value::Text(suffix)) = args.first() else {
                    return Err(self.runtime_error(line, "The ends_with value must be text."));
                };
                Ok(Value::Bool(text.ends_with(&**suffix)))
            }
            Method::Read => {
                let file = self.method_path(receiver, method, line)?;
                let contents = self
                    .host
                    .file_read(&file)
                    .map_err(|error| self.runtime_error(line, error))?;
                Ok(Value::text(contents))
            }
            Method::ListInsert => {
                let (Some(position), Some(value)) = (args.first(), args.get(1)) else {
                    return Err(self.internal_error(line));
                };
                let Value::List(list) = receiver else {
                    return Err(self.runtime_error(line, "`insert(...)` works on a list."));
                };
                let position = match position {
                    Value::Number(Number::Int(value)) => *value,
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "An insert position needs a whole number, but I found {}.",
                                article(other.type_name())
                            ),
                        ))
                    }
                };
                let mut items = list
                    .items
                    .try_borrow_mut()
                    .map_err(|_| self.runtime_error(line, "That list is busy being changed."))?;
                if list.readonly.get() {
                    return Err(self.runtime_error(
                        line,
                        "This list belongs to a constant, so it can't be changed.",
                    ));
                }
                let position = if position < 0 {
                    items.len() as i64 + position
                } else {
                    position - 1
                };
                if position < 0 || position > items.len() as i64 {
                    return Err(
                        self.runtime_error(line, "That insert position is outside the list.")
                    );
                }
                if items.len() >= MAX_DICT_ITEMS {
                    return Err(self.runtime_error(
                        line,
                        format!("A list can hold at most {MAX_DICT_ITEMS} items."),
                    ));
                }
                items.insert(position as usize, value.clone());
                Ok(Value::Null)
            }
            Method::ListPop => {
                let Value::List(list) = receiver else {
                    return Err(self.runtime_error(line, "`pop()` works on a list."));
                };
                let mut items = list
                    .items
                    .try_borrow_mut()
                    .map_err(|_| self.runtime_error(line, "That list is busy being changed."))?;
                if list.readonly.get() {
                    return Err(self.runtime_error(
                        line,
                        "This list belongs to a constant, so it can't be changed.",
                    ));
                }
                items
                    .pop()
                    .ok_or_else(|| self.runtime_error(line, "A pop() call found an empty list."))
            }
            Method::ListSort => {
                let Value::List(list) = receiver else {
                    return Err(self.runtime_error(line, "`sort()` works on a list."));
                };
                let mut items = list
                    .items
                    .try_borrow_mut()
                    .map_err(|_| self.runtime_error(line, "That list is busy being changed."))?;
                if list.readonly.get() {
                    return Err(self.runtime_error(
                        line,
                        "This list belongs to a constant, so it can't be changed.",
                    ));
                }
                let all_numbers = items.iter().all(|item| matches!(item, Value::Number(_)));
                let all_text = items.iter().all(|item| matches!(item, Value::Text(_)));
                if !all_numbers && !all_text {
                    return Err(self.runtime_error(
                        line,
                        "`sort()` needs a list containing only numbers or only text.",
                    ));
                }
                if all_numbers {
                    items.sort_by(|a, b| match (a, b) {
                        (Value::Number(a), Value::Number(b)) => {
                            a.compare(*b).unwrap_or(std::cmp::Ordering::Equal)
                        }
                        _ => std::cmp::Ordering::Equal,
                    });
                } else {
                    items.sort_by(|a, b| match (a, b) {
                        (Value::Text(a), Value::Text(b)) => a.cmp(b),
                        _ => std::cmp::Ordering::Equal,
                    });
                }
                Ok(Value::Null)
            }
            Method::ListSum => {
                let Value::List(list) = receiver else {
                    return Err(self.runtime_error(line, "`sum()` works on a list."));
                };
                let items = list
                    .items
                    .try_borrow()
                    .map_err(|_| self.runtime_error(line, "That list is busy being read."))?;
                let mut sum = Number::Int(0);
                for item in items.iter() {
                    let Some(number) = item.as_number() else {
                        return Err(self
                            .runtime_error(line, "`sum()` needs a list containing only numbers."));
                    };
                    sum = sum.checked_add(number).ok_or_else(|| {
                        self.runtime_error(line, "A sum is too large for Turtly.")
                    })?;
                }
                Ok(Value::Number(sum))
            }
            Method::ListKeys | Method::ListValues => {
                let dict = match receiver {
                    Value::Dict(dict) => dict,
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "`{}` works on a keyed dictionary, but I found {}.",
                                method.name(),
                                article(other.type_name())
                            ),
                        ))
                    }
                };
                let items = dict
                    .try_borrow()
                    .map_err(|_| self.runtime_error(line, "That dictionary is busy being read."))?;
                match (&method, &items.entries) {
                    (Method::ListKeys, DictEntries::Keyed(entries)) => Ok(Value::list(
                        entries.iter().map(|(key, _)| key.clone()).collect(),
                    )),
                    (Method::ListValues, DictEntries::Keyed(entries)) => Ok(Value::list(
                        entries.iter().map(|(_, value)| value.clone()).collect(),
                    )),
                    (_, DictEntries::List(_)) => Err(self.runtime_error(
                        line,
                        "`keys()` and `values()` need a keyed dictionary. Positional dictionaries are indexed by position.",
                    )),
                    _ => Err(self.internal_error(line)),
                }
            }
            Method::ListEnumerate => match receiver {
                Value::List(list) => {
                    let items = list
                        .items
                        .try_borrow()
                        .map_err(|_| self.runtime_error(line, "That list is busy being read."))?;
                    let entries = items
                        .iter()
                        .enumerate()
                        .map(|(index, value)| {
                            Value::dict(vec![Value::int(index as i64 + 1), value.clone()])
                        })
                        .collect();
                    Ok(Value::list(entries))
                }
                Value::Dict(dict) => {
                    let items = dict.try_borrow().map_err(|_| {
                        self.runtime_error(line, "That dictionary is busy being read.")
                    })?;
                    let entries = match &items.entries {
                        DictEntries::List(values) => values
                            .iter()
                            .enumerate()
                            .map(|(index, value)| {
                                Value::dict(vec![Value::int(index as i64 + 1), value.clone()])
                            })
                            .collect(),
                        DictEntries::Keyed(entries) => entries
                            .iter()
                            .map(|(key, value)| Value::dict(vec![key.clone(), value.clone()]))
                            .collect(),
                    };
                    Ok(Value::list(entries))
                }
                other => Err(self.runtime_error(
                    line,
                    format!(
                        "`enumerate()` works on a list or dictionary, but I found {}.",
                        article(other.type_name())
                    ),
                )),
            },
            Method::ListMap | Method::ListFilter | Method::ListReduce => {
                let Some(function) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let Value::List(_) = receiver else {
                    return Err(self.runtime_error(
                        line,
                        "`map()`, `filter()`, and `reduce()` work on a list.",
                    ));
                };
                if !matches!(function, Value::Closure(_)) {
                    return Err(self.runtime_error(
                        line,
                        "`map()`, `filter()`, and `reduce()` require a function value.",
                    ));
                }
                Err(self.runtime_error(line, "List map/filter/reduce execution is available after closure capture frames are implemented."))
            }
        }
    }

    fn method_path(&self, receiver: Value, method: Method, line: u32) -> Result<String, Error> {
        match receiver {
            Value::Path(text) => Ok(text.to_string()),
            other => Err(self.runtime_error(
                line,
                format!(
                    "`{}` works on a path, but I found {}.",
                    method.name(),
                    article(other.type_name())
                ),
            )),
        }
    }

    fn method_text_arg(&self, value: &Value, method: Method, line: u32) -> Result<String, Error> {
        match value {
            Value::Text(text) => Ok(text.to_string()),
            other => Err(self.runtime_error(
                line,
                format!(
                    "`{}` needs text here, but I found {}.",
                    method.name(),
                    article(other.type_name())
                ),
            )),
        }
    }

    fn call_builtin(
        &mut self,
        builtin: Builtin,
        args: Vec<Value>,
        line: u32,
    ) -> Result<Value, Error> {
        match builtin {
            Builtin::Output | Builtin::OutputNl => {
                let mut text = args
                    .iter()
                    .map(Value::display)
                    .collect::<Vec<_>>()
                    .join(" ");
                if builtin == Builtin::OutputNl {
                    text.push('\n');
                }
                self.host.write(&text).map_err(|e| {
                    self.runtime_error(line, format!("I couldn't write output: {e}"))
                })?;
                Ok(Value::Null)
            }
            Builtin::Input => {
                let prompt = args.first().map(Value::display).unwrap_or_default();
                match self.host.read_line(&prompt).map_err(|e| {
                    self.runtime_error(line, format!("I couldn't read input: {e}"))
                })? {
                    Some(line) => Ok(Value::text(line)),
                    None => Err(self.runtime_error(
                        line,
                        "input(...) reached the end of the input. There isn't another line to read.",
                    )),
                }
            }
            Builtin::Len => {
                let Some(value) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let len = match value {
                    Value::Text(s) => s.chars().count(),
                    Value::Path(s) => s.chars().count(),
                    Value::Dict(items) => items
                        .try_borrow()
                        .map_err(|_| {
                            self.runtime_error(line, "That dictionary is busy being changed.")
                        })?
                        .len(),
                    Value::List(items) => items
                        .items
                        .try_borrow()
                        .map_err(|_| {
                            self.runtime_error(line, "That list is busy being changed.")
                        })?
                        .len(),
                    Value::Range { start, stop } => {
                        if stop < start {
                            0
                        } else {
                            usize::try_from((*stop as i128) - (*start as i128) + 1)
                                .unwrap_or(usize::MAX)
                        }
                    }
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "`len(...)` counts characters in text, items in a list or dictionary, or values in a range, not {}.",
                                article(other.type_name())
                            ),
                        ))
                    }
                };
                Ok(Value::int(i64::try_from(len).unwrap_or(i64::MAX)))
            }
            Builtin::Str => Ok(Value::text(
                args.first().map(Value::display).unwrap_or_default(),
            )),
            Builtin::Int => {
                let Some(value) = args.first() else {
                    return Err(self.internal_error(line));
                };
                match value {
                    Value::Number(Number::Int(n)) => Ok(Value::int(*n)),
                    Value::Number(Number::Float(n)) => {
                        trunc_i64(*n).map(Value::int).ok_or_else(|| {
                            self.runtime_error(
                                line,
                                "That number is too large to turn into a whole number.",
                            )
                        })
                    }
                    Value::Text(s) => {
                        let trimmed = s.trim();
                        let mut chars = trimmed.chars();
                        let first = chars.next();
                        let body = match first {
                            Some('+') | Some('-') => chars.as_str(),
                            _ => trimmed,
                        };
                        if body.is_empty() || !body.chars().all(|c| c.is_ascii_digit()) {
                            let hint = if trimmed.contains('.')
                                || trimmed.contains('e')
                                || trimmed.contains('E')
                            {
                                format!(
                                    "I can't turn `{trimmed}` into a whole number. Use int(\"42\") for a whole number, or float(\"{trimmed}\") for a decimal number."
                                )
                            } else {
                                format!(
                                    "I can't turn `{trimmed}` into a whole number. Use a whole number like int(\"42\")."
                                )
                            };
                            return Err(self.runtime_error(line, hint));
                        }
                        let parsed: i64 = trimmed.parse().map_err(|_| {
                            self.runtime_error(line, "That whole number is too large for Turtly.")
                        })?;
                        Ok(Value::int(parsed))
                    }
                    other => Err(self.runtime_error(
                        line,
                        format!(
                            "int(...) needs a number or text, not {}.",
                            article(other.type_name())
                        ),
                    )),
                }
            }
            Builtin::Float | Builtin::Flt => {
                let Some(value) = args.first() else {
                    return Err(self.internal_error(line));
                };
                match value {
                    Value::Number(n) => Ok(Value::float(n.as_f64())),
                    Value::Text(s) => {
                        let trimmed = s.trim();
                        if trimmed.is_empty() {
                            return Err(self.runtime_error(
                                line,
                                "I can't turn empty text into a number. Use something like float(\"3.5\").",
                            ));
                        }
                        let parsed: f64 = trimmed.parse().map_err(|_| {
                            self.runtime_error(
                                line,
                                format!("I can't turn `{trimmed}` into a decimal number. Use something like float(\"3.5\")."),
                            )
                        })?;
                        if !parsed.is_finite() {
                            return Err(
                                self.runtime_error(line, "That number is too large for Turtly.")
                            );
                        }
                        Ok(Value::float(parsed))
                    }
                    other => Err(self.runtime_error(
                        line,
                        format!(
                            "float(...) needs a number or text, not {}.",
                            article(other.type_name())
                        ),
                    )),
                }
            }
            Builtin::Bool | Builtin::Boolean => {
                let Some(value) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let truthy = value.truthy().map_err(|_| {
                    self.runtime_error(
                        line,
                        "This value doesn't have a true/false meaning yet. Give the variable a value first.",
                    )
                })?;
                Ok(Value::Bool(truthy))
            }
            Builtin::Abs => {
                let Some(value) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let n = self.require_number(value.clone(), builtin.name(), line)?;
                match n {
                    Number::Int(n) => n
                        .checked_abs()
                        .map(Value::int)
                        .ok_or_else(|| self.overflow_error(line, true)),
                    Number::Float(n) => Ok(Value::float(n.abs())),
                }
            }
            Builtin::Floor | Builtin::Ceil => {
                let Some(value) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let n = self.require_number(value.clone(), builtin.name(), line)?;
                let whole = match n {
                    Number::Int(n) => n,
                    Number::Float(n) => {
                        let rounded = if builtin == Builtin::Floor {
                            n.floor()
                        } else {
                            n.ceil()
                        };
                        trunc_i64(rounded).ok_or_else(|| self.overflow_error(line, false))?
                    }
                };
                Ok(Value::int(whole))
            }
            Builtin::Sqrt => {
                let Some(value) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let n = self
                    .require_number(value.clone(), builtin.name(), line)?
                    .as_f64();
                if n < 0.0 {
                    return Err(self.runtime_error(
                        line,
                        "sqrt(...) needs a number that is zero or bigger; negative numbers have no ordinary square root.",
                    ));
                }
                let result = n.sqrt();
                if !result.is_finite() {
                    return Err(
                        self.runtime_error(line, "The answer from sqrt is too large for Turtly.")
                    );
                }
                Ok(Value::float(result))
            }
            Builtin::Min | Builtin::Max => {
                if args.len() != 2 {
                    return Err(self.internal_error(line));
                }
                let a = self.require_number(args[0].clone(), builtin.name(), line)?;
                let b = self.require_number(args[1].clone(), builtin.name(), line)?;
                let ordering = a.compare(b).ok_or_else(|| {
                    self.runtime_error(line, "These two numbers can't be compared.")
                })?;
                let chosen = if builtin == Builtin::Min {
                    if ordering.is_le() {
                        a
                    } else {
                        b
                    }
                } else if ordering.is_ge() {
                    a
                } else {
                    b
                };
                Ok(Value::Number(chosen))
            }
            Builtin::Range => {
                if args.len() != 2 {
                    return Err(self.internal_error(line));
                }
                let a = self.require_number(args[0].clone(), "range", line)?;
                let b = self.require_number(args[1].clone(), "range", line)?;
                let Some(start) = a.as_i64() else {
                    return Err(self.runtime_error(
                        line,
                        "range(a, b) needs whole numbers. For example, range(0, 10).",
                    ));
                };
                let Some(stop) = b.as_i64() else {
                    return Err(self.runtime_error(
                        line,
                        "range(a, b) numbers are too large. Keep them within the whole-number range.",
                    ));
                };
                Ok(Value::Range { start, stop })
            }
            Builtin::Round => {
                let Some(value) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let n = self.require_number(value.clone(), "round", line)?;
                match n {
                    Number::Int(n) => Ok(Value::int(n)),
                    Number::Float(n) => trunc_i64(n.round())
                        .map(Value::int)
                        .ok_or_else(|| self.overflow_error(line, false)),
                }
            }
            Builtin::Random => {
                if args.len() == 1 {
                    match &args[0] {
                        Value::Dict(items) => {
                            let items = items.try_borrow().map_err(|_| {
                                self.runtime_error(line, "That dictionary is busy being changed.")
                            })?;
                            if items.is_empty() {
                                return Err(self.runtime_error(
                                    line,
                                    "random(...) needs a dictionary with at least one item.",
                                ));
                            }
                            let index = (self.next_u64() % items.len() as u64) as usize;
                            let value = match &items.entries {
                                DictEntries::List(values) => values[index].clone(),
                                DictEntries::Keyed(entries) => entries[index].1.clone(),
                            };
                            Ok(value)
                        }
                        Value::Text(text) => {
                            let count = text.chars().count();
                            if count == 0 {
                                return Err(self.runtime_error(
                                    line,
                                    "random(...) needs text with at least one character.",
                                ));
                            }
                            let index = (self.next_u64() % count as u64) as usize;
                            Ok(Value::text(
                                text.chars()
                                    .nth(index)
                                    .map(|c| c.to_string())
                                    .unwrap_or_default(),
                            ))
                        }
                        other => Err(self.runtime_error(
                            line,
                            format!(
                                "random(...) with one value needs a dictionary or text, not {}.",
                                article(other.type_name())
                            ),
                        )),
                    }
                } else if args.len() == 2 {
                    let a = self.require_number(args[0].clone(), "random", line)?;
                    let b = self.require_number(args[1].clone(), "random", line)?;
                    if a.is_int() && b.is_int() {
                        let (low, high) = match (a.as_i64(), b.as_i64()) {
                            (Some(low), Some(high)) => (low, high),
                            _ => {
                                return Err(self.runtime_error(
                                    line,
                                    "random(a, b) whole-number bounds are too large.",
                                ))
                            }
                        };
                        if low > high {
                            return Err(self.runtime_error(
                                line,
                                "random(a, b) needs the first whole number to be no bigger than the second.",
                            ));
                        }
                        let span = (high as i128 - low as i128 + 1) as u128;
                        let offset = (self.next_u64() as u128) % span;
                        let value = low as i128 + offset as i128;
                        Ok(Value::int(value as i64))
                    } else {
                        let (low, high) = (a.as_f64(), b.as_f64());
                        if low > high {
                            return Err(self.runtime_error(
                                line,
                                "random(a, b) needs the first number to be no bigger than the second.",
                            ));
                        }
                        let fraction = (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
                        Ok(Value::float(low + (high - low) * fraction))
                    }
                } else {
                    Err(self.internal_error(line))
                }
            }
            Builtin::Sleep => {
                let seconds = match args.first() {
                    Some(Value::Number(n)) => n.as_f64(),
                    _ => {
                        return Err(self
                            .runtime_error(line, "sleep(seconds) needs a single number argument."))
                    }
                };
                if !seconds.is_finite() || seconds < 0.0 {
                    return Err(self.runtime_error(
                        line,
                        "sleep(seconds) needs a number that is zero or more.",
                    ));
                }
                let duration = std::time::Duration::try_from_secs_f64(seconds).map_err(|_| {
                    self.runtime_error(line, "sleep(seconds) is too large to wait.")
                })?;
                std::thread::sleep(duration);
                Ok(Value::Null)
            }
            Builtin::Now => {
                let seconds = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_secs_f64())
                    .unwrap_or(0.0);
                Ok(Value::float(seconds))
            }
            Builtin::Assert => {
                let Some(condition) = args.first() else {
                    return Err(self.internal_error(line));
                };
                let truthy = condition.truthy().map_err(|_| {
                    self.runtime_error(
                        line,
                        "`assert(...)` needs a condition that can be true or false. Give the variable a value first.",
                    )
                })?;
                if truthy {
                    return Ok(Value::Null);
                }
                let message = match args.get(1) {
                    Some(Value::Text(text)) => format!("Assertion failed: {text}"),
                    Some(other) => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "The message for `assert(...)` must be text, but I found {}.",
                                article(other.type_name())
                            ),
                        ))
                    }
                    None => "Assertion failed.".to_string(),
                };
                Err(self.runtime_error(line, message))
            }
            Builtin::AssertEq => {
                let (Some(actual), Some(expected)) = (args.first(), args.get(1)) else {
                    return Err(self.internal_error(line));
                };
                if actual.equals(expected) {
                    return Ok(Value::Null);
                }
                Err(self.runtime_error(
                    line,
                    format!(
                        "`assert_eq` failed: expected {}, but found {}.",
                        describe_assert_value(expected),
                        describe_assert_value(actual)
                    ),
                ))
            }
            Builtin::Sin | Builtin::Cos | Builtin::Tan | Builtin::Log | Builtin::Exp => {
                let number = match args.first() {
                    Some(Value::Number(number)) => number.as_f64(),
                    other => {
                        return Err(self.runtime_error(
                            line,
                            format!(
                                "This numeric function needs a number, but I found {}.",
                                article(other.map(Value::type_name).unwrap_or("nothing"))
                            ),
                        ))
                    }
                };
                if !number.is_finite() {
                    return Err(
                        self.runtime_error(line, "This numeric function needs a finite number.")
                    );
                }
                let result = match builtin {
                    Builtin::Sin => number.sin(),
                    Builtin::Cos => number.cos(),
                    Builtin::Tan => number.tan(),
                    Builtin::Log => number.ln(),
                    Builtin::Exp => number.exp(),
                    _ => return Err(self.internal_error(line)),
                };
                if !result.is_finite() {
                    return Err(
                        self.runtime_error(line, "The numeric result is too large or undefined.")
                    );
                }
                Ok(Value::float(result))
            }
            Builtin::Clamp => {
                if args.len() != 3 {
                    return Err(self.internal_error(line));
                }
                let value = self.require_number(args[0].clone(), "clamp", line)?;
                let low = self.require_number(args[1].clone(), "clamp", line)?;
                let high = self.require_number(args[2].clone(), "clamp", line)?;
                if low.as_f64() > high.as_f64() {
                    return Err(
                        self.runtime_error(line, "clamp(value, low, high) needs low <= high.")
                    );
                }
                let result = value.as_f64().clamp(low.as_f64(), high.as_f64());
                if value.is_int() && low.is_int() && high.is_int() {
                    Ok(Value::int(result as i64))
                } else {
                    Ok(Value::float(result))
                }
            }
        }
    }
}

fn describe_assert_value(value: &Value) -> String {
    match value {
        Value::Text(text) => format!("{text:?}"),
        _ => value.display(),
    }
}

fn article(name: &str) -> String {
    let word = match name.chars().next() {
        Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
        _ => "a",
    };
    format!("{word} {name}")
}

fn op_symbol(op: Op) -> &'static str {
    match op {
        Op::Add => "+",
        Op::Sub => "-",
        Op::Mul => "*",
        Op::Div => "/",
        Op::FloorDiv => "~/",
        Op::Mod => "%",
        Op::Pow => "**",
        Op::Lt => "<",
        Op::Le => "<=",
        Op::Gt => ">",
        Op::Ge => ">=",
        Op::Eq => "==",
        Op::Ne => "!=",
        _ => "?",
    }
}

fn trunc_i64(n: f64) -> Option<i64> {
    let truncated = n.trunc();
    if truncated.is_finite()
        && truncated >= i64::MIN as f64
        && truncated < 9_223_372_036_854_775_808.0
    {
        Some(truncated as i64)
    } else {
        None
    }
}

fn decimal_round(value: f64, places: u32, near: bool) -> Result<f64, String> {
    if !value.is_finite() {
        return Err("round(...) needs an ordinary finite number.".to_string());
    }
    if value == 0.0 {
        return Ok(0.0);
    }
    if value == value.trunc() {
        return Ok(value);
    }
    let negative = value < 0.0;
    let s = format!("{}", value.abs());
    let (mantissa, exponent) = if let Some((m, e)) = s.split_once(['e', 'E']) {
        let exp: i32 = e
            .parse()
            .map_err(|_| "I couldn't read this number for rounding.".to_string())?;
        (m.to_string(), exp)
    } else {
        (s.clone(), 0)
    };
    let int_len = mantissa.find('.').unwrap_or(mantissa.len()) as i32;
    let mut digits: Vec<u8> = mantissa
        .chars()
        .filter(|c| c.is_ascii_digit())
        .map(|c| c as u8 - b'0')
        .collect();
    let mut dec_pos = int_len + exponent;
    if dec_pos < 1 {
        let zeros = (1 - dec_pos) as usize;
        let mut prefixed = vec![0u8; zeros];
        prefixed.extend_from_slice(&digits);
        digits = prefixed;
        dec_pos = 1;
    }
    let cut = dec_pos as usize + places as usize;
    if cut > digits.len() {
        return Ok(value);
    }
    if near {
        let next = digits.get(cut).copied().unwrap_or(0);
        digits.truncate(cut);
        if next >= 5 {
            let mut carry = true;
            for digit in digits.iter_mut().rev() {
                if *digit == 9 {
                    *digit = 0;
                } else {
                    *digit += 1;
                    carry = false;
                    break;
                }
            }
            if carry {
                digits.insert(0, 1);
                dec_pos += 1;
            }
        }
    } else {
        digits.truncate(cut);
    }
    if digits.is_empty() {
        return Ok(0.0);
    }
    let pos = dec_pos as usize;
    if pos > digits.len() {
        return Ok(value);
    }
    let integer: String = digits[..pos].iter().map(|d| (b'0' + *d) as char).collect();
    let fraction: String = digits[pos..].iter().map(|d| (b'0' + *d) as char).collect();
    let mut text = String::new();
    let integer = integer.trim_start_matches('0');
    if integer.is_empty() {
        text.push('0');
    } else {
        text.push_str(integer);
    }
    if !fraction.is_empty() {
        text.push('.');
        text.push_str(&fraction);
    }
    let parsed: f64 = text
        .parse()
        .map_err(|_| "I couldn't build the rounded number.".to_string())?;
    if !parsed.is_finite() {
        return Err("The rounded number is too large for Turtly.".to_string());
    }
    if parsed == 0.0 {
        return Ok(0.0);
    }
    Ok(if negative { -parsed } else { parsed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile;
    use crate::host::InMemoryHost;

    fn run(src: &str) -> Result<(String, String), Error> {
        let program = compile(src)?;
        let mut host = InMemoryHost::new();
        Vm::new(program, &mut host, RunConfig::default()).run()?;
        Ok((host.stdout().to_string(), host.stderr().to_string()))
    }

    fn run_with_inputs(src: &str, inputs: &[&str]) -> Result<String, Error> {
        let program = compile(src)?;
        let mut host = InMemoryHost::with_inputs(inputs.iter().copied());
        Vm::new(program, &mut host, RunConfig::default()).run()?;
        Ok(host.stdout().to_string())
    }

    #[test]
    fn hello_world() {
        let (out, _) = run("output(\"Hello, world!\");\n").unwrap();
        assert_eq!(out, "Hello, world!");
    }

    #[test]
    fn spec_loop_example() {
        let (out, _) = run(
            "let x=0;\nwhile x<5:\n    let x=x+1;\n    output.nl(x);\noutput(\"Finished✌️!\");\n",
        )
        .unwrap();
        assert_eq!(out, "1\n2\n3\n4\n5\nFinished✌️!");
    }

    #[test]
    fn one_line_loop_example() {
        let (out, _) =
            run("let x=0;\nwhile x<5: let x=x+1; output.nl(x);\noutput(\"Finished✌️!\");\n")
                .unwrap();
        assert_eq!(out, "1\n2\n3\n4\n5\nFinished✌️!");
    }

    #[test]
    fn suppress_block_skips_failing_statement() {
        let (out, _) =
            run("suppress:\n    output.nl(1 / 0);\n    output.nl(\"still runs\");\n").unwrap();
        assert_eq!(out, "still runs\n");
    }

    #[test]
    fn suppress_statement_covers_whole_function() {
        let (out, _) =
            run("func hotel(room):\n    let room = c;\n    suppress();\noutput.nl(hotel(5));\n")
                .unwrap();
        assert_eq!(out, "null\n");
    }

    #[test]
    fn syntax_error_cannot_be_suppressed() {
        let e = compile("func f():\n    let room = 51c;\n    suppress();\n").unwrap_err();
        assert!(e.message.contains("valid number"));
    }

    #[test]
    fn show_suppressed_logs() {
        let program = compile("suppress:\n    output(1 / 0);\n").unwrap();
        let mut host = InMemoryHost::new();
        Vm::new(
            program,
            &mut host,
            RunConfig {
                show_suppressed: true,
            },
        )
        .run()
        .unwrap();
        assert!(host.stderr().contains("line 2"));
        assert!(host.stderr().contains("divide by zero"));
    }

    #[test]
    fn short_circuit_and_returns_operand() {
        let (out, _) = run("func side():\n    output(\"S\");\n    return 1;\noutput(0 and side());\noutput(\"|\");\noutput(1 or side());\noutput(\"|\");\noutput(2 and 3);\noutput(0 or 4);\n").unwrap();
        assert_eq!(out, "0|1|34");
    }

    #[test]
    fn modulo_floor_div_and_power() {
        let (out, _) = run("output(7 % 3, -7 % 3, 7 % -3); output(\" \"); output(7 ~/ 2, -7 ~/ 2); output(\" \"); output(2 ** 3);\n").unwrap();
        assert_eq!(out, "1 2 -2 3 -4 8");
    }

    #[test]
    fn round_modes_avoid_binary_cut_bug() {
        let (out, _) =
            run("output(round(52.1396[near:2]), round(52.1396[cut:2]), round(0.29[cut:2]));\n")
                .unwrap();
        assert_eq!(out, "52.14 52.13 0.29");
    }

    #[test]
    fn text_multiplication() {
        let (out, _) = run("output(\"ab\" * 3);\noutput(\"|\");\noutput(\"ab\" * 0);\n").unwrap();
        assert_eq!(out, "ababab|");
    }

    #[test]
    fn dict_operations_and_display() {
        let (out, _) = run(
            "dict fruits = [\"apple\", 'grape', 50+\" Calories\", 20];\n\
             output(fruits);\n\
             output(\"|\" + fruits[-1]);\n\
             fruits[2] = \"melon\";\n\
             fruits.add(7);\n\
             fruits.remove(1);\n\
             output.nl();\n\
             output(fruits);\n",
        )
        .unwrap();
        assert_eq!(
            out,
            "[apple, grape, 50 Calories, 20]|20\n[melon, 50 Calories, 20, 7]"
        );
    }

    #[test]
    fn for_loops_over_dict_text_and_range() {
        let (out, _) = run("dict x = [10, 20];\nfor v in x: output(v);\n\
             for c in \"hé\": output(c);\n\
             output(\"|\");\n\
             for i in range(2, 5): output(i);\n")
        .unwrap();
        assert_eq!(out, "1020hé|2345");
    }

    #[test]
    fn functions_global_let_rule() {
        let e = run("let score = 1;\nfunc bump():\n    let score += 4;\nbump();\noutput(score);\n")
            .unwrap_err();
        assert!(e.message.contains("global score"));
    }

    #[test]
    fn function_local_let_does_not_touch_global_when_name_absent() {
        let (out, _) =
            run("func f():\n    let x = 3;\n    let x += 2;\n    return x;\noutput(f());\n")
                .unwrap();
        assert_eq!(out, "5");
    }

    #[test]
    fn input_reads_lines() {
        let out = run_with_inputs(
            "let n = input(\"Name? \"); output(\"Hi \" + n);\n",
            &["Ana"],
        )
        .unwrap();
        assert_eq!(out, "Hi Ana");
    }

    #[test]
    fn deep_recursion_is_friendly() {
        let e = run("func f(n): return f(n + 1);\nf(1);\n").unwrap_err();
        assert!(e.message.contains("nested function calls"));
        assert_eq!(e.kind, ErrorKind::Runtime);
    }

    #[test]
    fn reading_before_value_is_friendly() {
        let e = run("output(x);\nlet x = 1;\n").unwrap_err();
        assert!(e.message.contains("doesn't have a value yet"));
        assert_eq!(e.line, 1);
    }

    #[test]
    fn dict_add_changes_dictionary_through_variable() {
        let (out, _) = run("dict x = [1];\nx.add(2);\noutput(x);\n").unwrap();
        assert_eq!(out, "[1, 2]");
    }

    #[test]
    fn percent_division_by_zero_errors() {
        let e = run("output(1 % 0);\n").unwrap_err();
        assert!(e.message.contains("remainder"));
    }

    #[test]
    fn path_normalisation_and_addition() {
        let (out, _) = run(
            "path p = \"~\\\\game\\\\\\\\assets\\\\Logo.ico\";\noutput(p);\noutput(\"|\" + p);\n",
        )
        .unwrap();
        assert_eq!(out, "~/game/assets/Logo.ico|~/game/assets/Logo.ico");
    }

    #[test]
    fn stop_ends_function_and_program() {
        let (out, _) =
            run("func f():\n    stop;\n    return 1;\noutput(f());\noutput(\"after\");\n").unwrap();
        assert_eq!(out, "");
    }

    #[test]
    fn source_line_attached_to_runtime_error() {
        let e = run("output(1);\noutput(1 / 0);\n").unwrap_err();
        assert_eq!(e.line, 2);
        assert_eq!(e.source_line.as_deref(), Some("output(1 / 0);"));
    }

    #[test]
    fn decimal_edge_cases() {
        assert_eq!(decimal_round(52.1396, 2, true).unwrap(), 52.14);
        assert_eq!(decimal_round(52.1396, 2, false).unwrap(), 52.13);
        assert_eq!(decimal_round(0.29, 2, false).unwrap(), 0.29);
        assert_eq!(decimal_round(9.99, 1, true).unwrap(), 10.0);
        assert_eq!(decimal_round(-2.5, 0, true).unwrap(), -3.0);
        assert_eq!(decimal_round(0.005, 2, true).unwrap(), 0.01);
        assert_eq!(decimal_round(0.0049, 2, true).unwrap(), 0.0);
    }

    #[test]
    fn run_function_calls_named_top_level_functions() {
        let program = compile(
            "let base = 10;\nfunc add(a, b):\n    return a + b;\nfunc use_global():\n    return base + 5;\n",
        )
        .unwrap();
        let mut host = InMemoryHost::new();
        let mut vm = Vm::new(program, &mut host, RunConfig::default());
        vm.run().unwrap();
        assert_eq!(vm.run_function("use_global").unwrap().display(), "15");
        let error = vm.run_function("add").unwrap_err();
        assert!(error.message.contains("needs 2 values"));
        let missing = vm.run_function("missing").unwrap_err();
        assert!(missing.message.contains("couldn't find a function"));
    }

    #[test]
    fn coverage_tracks_executed_instructions() {
        let program = compile(
            "func pick(flag):\n    if flag:\n        return 1;\n    return 2;\noutput(pick(true));\n",
        )
        .unwrap();
        let mut host = InMemoryHost::new();
        let mut vm = Vm::new(program, &mut host, RunConfig::default());
        vm.enable_coverage();
        vm.run().unwrap();
        let coverage = vm.coverage().unwrap();
        let covered = coverage.covered_instructions();
        let total = coverage.total_instructions();
        assert!(covered > 0);
        assert!(covered < total);
    }

    #[test]
    fn assert_builtins_report_friendly_failures() {
        assert!(run(
            "assert(1);\nassert_eq(1 + 1, 2);\nassert_eq([1, 2], [1, 2]);\nassert(true, \"fine\");\n"
        )
        .is_ok());
        let failed = run("assert(false, \"custom message\");\n").unwrap_err();
        assert_eq!(failed.kind, ErrorKind::Runtime);
        assert_eq!(failed.message, "Assertion failed: custom message");
        let false_condition = run("assert(0);\n").unwrap_err();
        assert_eq!(false_condition.message, "Assertion failed.");
        let unequal = run("assert_eq(2, 3);\n").unwrap_err();
        assert_eq!(
            unequal.message,
            "`assert_eq` failed: expected 3, but found 2."
        );
        let bad_message = run("assert(false, 5);\n").unwrap_err();
        assert!(bad_message
            .message
            .contains("message for `assert(...)` must be text"));
    }
}
