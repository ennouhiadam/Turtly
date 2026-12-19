use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::bytecode::{
    builtin_by_name, CompareOp, Constant, ExceptionEntry, Function, Method, Op, Program, RoundOp,
};
use crate::error::{Error, ErrorKind};
use crate::lexer::lex;
use crate::parser::parse;

#[derive(Clone)]
struct FnDecl {
    name: String,
    params: Vec<Param>,
    body: Vec<Stmt>,
    line: u32,
}

#[derive(Default)]
struct FnPlan {
    local_vars: HashMap<String, u32>,
    declared_globals: HashSet<String>,
    slot_count: u32,
}

#[derive(Clone, Copy)]
enum Target {
    Local(u32),
    Global(u32),
}

#[derive(Clone)]
struct LoopPatch {
    continue_target: u32,
    breaks: Vec<usize>,
}

struct Compiler {
    constants: Vec<Constant>,
    global_vars: HashMap<String, u32>,
    global_names: Vec<String>,
    functions: Vec<FnDecl>,
    function_indices: HashMap<String, u32>,
    record_fields: HashMap<String, Vec<String>>,
    enum_cases: HashMap<String, Vec<String>>,

    code: Vec<Op>,
    lines: Vec<u32>,
    exceptions: Vec<ExceptionEntry>,
    sp: usize,
    local_vars: HashMap<String, u32>,
    declared_globals: HashSet<String>,
    global_consts: HashSet<String>,
    const_names: HashSet<String>,
    declared_names: HashSet<String>,
    slot_names: HashMap<u32, String>,
    max_locals: u32,
    in_function: bool,
    loops: Vec<LoopPatch>,
    start_line: Option<u32>,
}

pub fn compile(source: &str) -> Result<Program, Error> {
    compile_with_options(source, CompileOptions::default())
}

pub fn compile_file(path: impl AsRef<std::path::Path>) -> Result<Program, Error> {
    let path = path.as_ref();
    let source = std::fs::read_to_string(path).map_err(|error| {
        Error::new(
            ErrorKind::Io,
            1,
            format!("I couldn't read `{}`: {error}", path.display()),
        )
    })?;
    compile_with_options(
        &source,
        CompileOptions {
            source_path: Some(path.to_path_buf()),
            start_line: None,
        },
    )
}

#[derive(Debug, Default, Clone)]
pub struct CompileOptions {
    pub source_path: Option<std::path::PathBuf>,
    pub start_line: Option<u32>,
}

pub fn compile_with_options(source: &str, options: CompileOptions) -> Result<Program, Error> {
    let loaded_modules = if options.source_path.is_some() {
        load_modules(source, &options)?
    } else {
        Vec::new()
    };
    let tokens = lex(source)?;
    let normalized = crate::lexer::normalize_source(source);
    let mut statements = parse(tokens).map_err(|e| e.attach_source(&normalized))?;
    statements.retain(|stmt| !matches!(stmt.kind, StmtKind::Import { .. }));
    statements.splice(0..0, loaded_modules);
    compile_statements(source, statements, options)
}

pub fn compile_statements(
    source: &str,
    mut statements: Vec<Stmt>,
    options: CompileOptions,
) -> Result<Program, Error> {
    let normalized = crate::lexer::normalize_source(source);
    statements.retain(|stmt| !matches!(stmt.kind, StmtKind::Import { .. }));
    let mut program = Compiler::new(source)
        .with_start_line(options.start_line)
        .compile(statements)
        .map_err(|e| e.attach_source(&normalized))?;
    program.source = normalized;
    Ok(program)
}

fn load_modules(source: &str, options: &CompileOptions) -> Result<Vec<Stmt>, Error> {
    use std::collections::HashSet;
    use std::fs;

    fn collect_module(
        path: &std::path::Path,
        source: &str,
        loaded: &mut HashSet<std::path::PathBuf>,
        functions: &mut Vec<Stmt>,
    ) -> Result<(), Error> {
        let canonical = fs::canonicalize(path).map_err(|error| {
            Error::new(
                ErrorKind::Compile,
                1,
                format!("I couldn't find module `{}`: {error}", path.display()),
            )
            .attach_source(source)
        })?;
        if !loaded.insert(canonical.clone()) {
            return Err(Error::new(
                ErrorKind::Compile,
                1,
                format!(
                    "Circular or repeated module import: `{}`.",
                    canonical.display()
                ),
            )
            .attach_source(source));
        }

        let text = fs::read_to_string(&canonical).map_err(|error| {
            Error::new(
                ErrorKind::Compile,
                1,
                format!("I couldn't read module `{}`: {error}", canonical.display()),
            )
            .attach_source(source)
        })?;
        let tokens = lex(&text)?;
        let statements = parse(tokens).map_err(|error| error.attach_source(&text))?;
        let base = canonical
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));

        for stmt in &statements {
            if let StmtKind::Import { path, line } = &stmt.kind {
                if std::path::Path::new(path).is_absolute() {
                    return Err(Error::new(
                        ErrorKind::Compile,
                        *line,
                        "Module imports must use paths relative to the importing file.",
                    )
                    .attach_source(&text));
                }
                collect_module(&base.join(path), &text, loaded, functions)?;
            }
        }

        for stmt in statements {
            if let StmtKind::Export { declaration } = &stmt.kind {
                if let StmtKind::Func { name, params, body } = &declaration.kind {
                    functions.push(Stmt::new(
                        StmtKind::Func {
                            name: name.clone(),
                            params: params.clone(),
                            body: body.clone(),
                        },
                        declaration.line,
                    ));
                }
            }
        }
        Ok(())
    }

    let entry_path = options
        .source_path
        .clone()
        .unwrap_or_else(|| std::path::PathBuf::from("main.trtl"));
    let base = entry_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."));
    let tokens = lex(source)?;
    let statements = parse(tokens).map_err(|error| error.attach_source(source))?;
    let mut loaded = HashSet::new();
    let entry_canonical = fs::canonicalize(&entry_path).unwrap_or_else(|_| entry_path.clone());
    loaded.insert(entry_canonical);
    let mut functions = Vec::new();

    for stmt in &statements {
        if let StmtKind::Import { path, line } = &stmt.kind {
            if std::path::Path::new(path).is_absolute() {
                return Err(Error::new(
                    ErrorKind::Compile,
                    *line,
                    "Module imports must use paths relative to the importing file.",
                )
                .attach_source(source));
            }
            collect_module(&base.join(path), source, &mut loaded, &mut functions)?;
        }
    }

    let _ = statements;
    Ok(functions)
}

impl Compiler {
    fn new(_source: &str) -> Self {
        Self {
            constants: Vec::new(),
            global_vars: HashMap::new(),
            global_names: Vec::new(),
            functions: Vec::new(),
            function_indices: HashMap::new(),
            record_fields: HashMap::new(),
            enum_cases: HashMap::new(),
            code: Vec::new(),
            lines: Vec::new(),
            exceptions: Vec::new(),
            sp: 0,
            local_vars: HashMap::new(),
            declared_globals: HashSet::new(),
            global_consts: HashSet::new(),
            const_names: HashSet::new(),
            declared_names: HashSet::new(),
            slot_names: HashMap::new(),
            max_locals: 0,
            in_function: false,
            loops: Vec::new(),
            start_line: None,
        }
    }

    fn with_start_line(mut self, start_line: Option<u32>) -> Self {
        self.start_line = start_line;
        self
    }

    fn err(&self, line: u32, message: impl Into<String>) -> Error {
        Error::new(ErrorKind::Compile, line, message)
    }

    fn compile(mut self, statements: Vec<Stmt>) -> Result<Program, Error> {
        let top_suppressed = contains_suppress_call(&statements);
        self.collect_globals_and_functions(&statements)?;
        let mut function_globals = HashSet::new();
        for decl in &self.functions {
            collect_global_names(&decl.body, &mut function_globals);
        }
        for name in function_globals {
            self.ensure_global_var(&name);
        }
        let global_count = self.global_names.len();

        self.reset_function("<main>", false, top_suppressed);
        for stmt in &statements {
            if let Some(start) = self.start_line {
                if stmt.line < start {
                    continue;
                }
            }
            self.compile_statement(stmt, top_suppressed)?;
        }
        self.emit(Op::Halt, 1);
        self.emit(Op::ReturnNull, 1);
        let max_locals = self.max_locals;
        let local_names = (0..max_locals)
            .map(|slot| {
                self.slot_names
                    .get(&slot)
                    .cloned()
                    .unwrap_or_else(|| "<temporary>".to_string())
            })
            .collect();
        let mut main = Function {
            name: "<main>".to_string(),
            arity: 0,
            max_locals,
            code: std::mem::take(&mut self.code),
            lines: std::mem::take(&mut self.lines),
            exceptions: std::mem::take(&mut self.exceptions),
            local_names,
        };
        optimize_function(&mut main);

        let mut compiled_functions = Vec::with_capacity(self.functions.len());
        for decl in self.functions.clone() {
            let plan = self.plan_function(&decl)?;
            let own_suppressed = contains_suppress_call(&decl.body);
            let protected = top_suppressed || own_suppressed;
            self.reset_function(&decl.name, true, protected);
            self.local_vars = plan.local_vars;
            self.declared_globals = plan.declared_globals;
            self.max_locals = plan.slot_count;
            for param in &decl.params {
                self.declared_names.insert(param.name.clone());
            }
            for (name, slot) in &self.local_vars {
                self.slot_names.insert(*slot, name.clone());
            }
            for stmt in &decl.body {
                self.compile_statement(stmt, protected)?;
            }
            self.emit(Op::ReturnNull, decl.line);
            let max_locals = self.max_locals;
            let local_names = (0..max_locals)
                .map(|slot| {
                    self.slot_names
                        .get(&slot)
                        .cloned()
                        .unwrap_or_else(|| "<temporary>".to_string())
                })
                .collect();
            let mut function = Function {
                name: decl.name.clone(),
                arity: decl.params.len() as u16,
                max_locals,
                code: std::mem::take(&mut self.code),
                lines: std::mem::take(&mut self.lines),
                exceptions: std::mem::take(&mut self.exceptions),
                local_names,
            };
            optimize_function(&mut function);
            compiled_functions.push(function);
        }

        Ok(Program {
            main,
            functions: compiled_functions,
            constants: self.constants,
            global_count: global_count as u32,
            global_names: self.global_names,
            source: String::new(),
        })
    }

    fn reset_function(&mut self, name: &str, in_function: bool, protected: bool) {
        self.code.clear();
        self.lines.clear();
        self.exceptions.clear();
        self.sp = 0;
        self.local_vars.clear();
        self.declared_globals.clear();
        self.const_names.clear();
        self.declared_names.clear();
        self.slot_names.clear();
        self.max_locals = 0;
        self.in_function = in_function;
        let _ = name;
        let _ = protected;
        self.loops.clear();
    }

    fn collect_globals_and_functions(&mut self, statements: &[Stmt]) -> Result<(), Error> {
        for stmt in statements {
            self.scan_top_level_stmt(stmt, true, true)?;
        }
        Ok(())
    }

    fn scan_top_level_stmt(
        &mut self,
        stmt: &Stmt,
        top_level: bool,
        _direct: bool,
    ) -> Result<(), Error> {
        match &stmt.kind {
            StmtKind::Let { name, .. } | StmtKind::PathDecl { name, .. } => {
                if top_level {
                    self.ensure_global_var(name);
                }
            }
            StmtKind::DictDecl { name, .. }
            | StmtKind::KeyedDictDecl { name, .. }
            | StmtKind::ListDecl { name, .. } => {
                if top_level {
                    self.ensure_global_var(name);
                }
            }
            StmtKind::Const { name, .. } | StmtKind::ConstPath { name, .. } => {
                if top_level {
                    self.global_consts.insert(name.clone());
                    self.ensure_global_var(name);
                }
            }
            StmtKind::For { name, body, .. } => {
                if top_level {
                    self.ensure_global_var(name);
                    for s in body {
                        self.scan_top_level_stmt(s, true, false)?;
                    }
                }
            }
            StmtKind::If {
                branches,
                else_body,
            } => {
                for (_, body) in branches {
                    for s in body {
                        self.scan_top_level_stmt(s, top_level, false)?;
                    }
                }
                if let Some(body) = else_body {
                    for s in body {
                        self.scan_top_level_stmt(s, top_level, false)?;
                    }
                }
            }
            StmtKind::While { body, .. } | StmtKind::SuppressBlock(body) => {
                for s in body {
                    self.scan_top_level_stmt(s, top_level, false)?;
                }
            }
            StmtKind::Match { cases, .. } => {
                for case in cases {
                    for s in &case.body {
                        self.scan_top_level_stmt(s, top_level, false)?;
                    }
                }
            }
            StmtKind::RecordDecl { name, fields } => {
                if top_level {
                    self.ensure_global_var(name);
                    self.record_fields.insert(name.clone(), fields.clone());
                }
            }
            StmtKind::EnumDecl { name, cases } => {
                if top_level {
                    self.enum_cases.insert(name.clone(), cases.clone());
                }
            }
            StmtKind::Export { declaration } => {
                if let StmtKind::Func { name, params, body } = &declaration.kind {
                    if name == "call" {
                        return Err(self.err(stmt.line, "`call` is reserved because `call.name(...)` is the explicit function call form. Choose another function name."));
                    }
                    if builtin_by_name(name).is_some() {
                        return Err(self.err(stmt.line, format!("`{name}` is already a built-in function. Choose another function name.")));
                    }
                    if self.function_indices.contains_key(name) {
                        return Err(self.err(
                            stmt.line,
                            format!(
                                "There is already a function called `{name}`. Rename one of them."
                            ),
                        ));
                    }
                    let mut seen = HashMap::new();
                    for p in params {
                        if seen.insert(p.name.clone(), ()).is_some() {
                            return Err(self.err(stmt.line, format!("The parameter `{}` appears twice. Give each parameter a different name.", p.name)));
                        }
                    }
                    let index = self.functions.len() as u32;
                    self.function_indices.insert(name.clone(), index);
                    self.functions.push(FnDecl {
                        name: name.clone(),
                        params: params.clone(),
                        body: body.clone(),
                        line: stmt.line,
                    });
                }
            }
            StmtKind::Func { name, params, body } => {
                if name == "call" {
                    return Err(self.err(
                        stmt.line,
                        "`call` is reserved because `call.name(...)` is the explicit function call form. Choose another function name.",
                    ));
                }
                if builtin_by_name(name).is_some() {
                    return Err(self.err(
                        stmt.line,
                        format!(
                            "`{name}` is already a built-in function. Choose another function name."
                        ),
                    ));
                }
                if self.function_indices.contains_key(name) {
                    if let Some(existing) = self.function_indices.get(name).copied() {
                        let index = existing;
                        let captures: Vec<u32> = self.local_vars.values().copied().collect();
                        for slot in &captures {
                            self.emit(Op::LoadLocal(*slot), stmt.line);
                        }
                        self.emit(
                            Op::MakeClosure {
                                function: index,
                                capture_count: captures.len() as u16,
                            },
                            stmt.line,
                        );
                        let slot = self.alloc_temp();
                        self.local_vars.insert(name.clone(), slot);
                        self.emit_store(Target::Local(slot), stmt.line);
                        return Ok(());
                    }
                }
                let mut seen = HashMap::new();
                for p in params {
                    if seen.insert(p.name.clone(), ()).is_some() {
                        return Err(self.err(
                            stmt.line,
                            format!("The parameter `{}` appears twice. Give each parameter a different name.", p.name),
                        ));
                    }
                }
                let index = self.functions.len() as u32;
                self.function_indices.insert(name.clone(), index);
                self.functions.push(FnDecl {
                    name: name.clone(),
                    params: params.clone(),
                    body: body.clone(),
                    line: stmt.line,
                });
            }
            _ => {}
        }
        Ok(())
    }

    fn ensure_global_var(&mut self, name: &str) -> u32 {
        if let Some(slot) = self.global_vars.get(name) {
            return *slot;
        }
        let slot = self.global_names.len() as u32;
        self.global_vars.insert(name.to_string(), slot);
        self.global_names.push(name.to_string());
        slot
    }

    fn plan_function(&self, decl: &FnDecl) -> Result<FnPlan, Error> {
        let mut plan = FnPlan::default();
        collect_global_names(&decl.body, &mut plan.declared_globals);

        for param in &decl.params {
            if plan.declared_globals.contains(&param.name) {
                return Err(self.err(
                    decl.line,
                    format!(
                        "The parameter `{}` can't also be declared `global`. Choose a different parameter name.",
                        param.name
                    ),
                ));
            }
            if self.global_consts.contains(&param.name) {
                return Err(self.err(
                    decl.line,
                    format!(
                        "The parameter `{}` would hide the constant `{}`. Choose a different parameter name.",
                        param.name, param.name
                    ),
                ));
            }
            allocate_named(&mut plan.local_vars, &mut plan.slot_count, &param.name);
        }

        collect_local_names(
            &decl.body,
            &plan.declared_globals,
            &mut plan.local_vars,
            &mut plan.slot_count,
        );
        Ok(plan)
    }

    fn compile_statement(&mut self, stmt: &Stmt, protected: bool) -> Result<(), Error> {
        if self.is_top_level_func(stmt) {
            return Ok(());
        }
        let start = self.code.len() as u32;
        let stack_depth = self.sp as u32;
        self.compile_statement_inner(stmt, protected)?;
        let end = self.code.len() as u32;
        if protected && end > start && !matches!(stmt.kind, StmtKind::TryCatch { .. }) {
            self.add_exception(start, end, end, stack_depth);
        }
        Ok(())
    }

    fn is_top_level_func(&self, stmt: &Stmt) -> bool {
        if self.in_function {
            return false;
        }
        match &stmt.kind {
            StmtKind::Func { .. } => true,
            StmtKind::Export { declaration } => {
                matches!(declaration.kind, StmtKind::Func { .. })
            }
            _ => false,
        }
    }

    fn compile_statement_inner(&mut self, stmt: &Stmt, protected: bool) -> Result<(), Error> {
        match &stmt.kind {
            StmtKind::Let { name, op, value } => {
                if *op == AssignOp::Plain {
                    self.check_plain_declaration(name, stmt.line)?;
                } else {
                    self.check_const_assignment(name, stmt.line)?;
                }
                let target = if *op == AssignOp::Plain {
                    self.declaration_target(name, stmt.line)?
                } else {
                    self.shortcut_target(name, stmt.line)?
                };
                if *op == AssignOp::Plain {
                    self.compile_expr(value, protected)?;
                } else {
                    self.emit_load(target, stmt.line);
                    self.compile_expr(value, protected)?;
                    let bin = match op {
                        AssignOp::Add => Op::Add,
                        AssignOp::Sub => Op::Sub,
                        AssignOp::Mul => Op::Mul,
                        AssignOp::Div => Op::Div,
                        AssignOp::FloorDiv => Op::FloorDiv,
                        AssignOp::Mod => Op::Mod,
                        AssignOp::Pow => Op::Pow,
                        AssignOp::Plain => {
                            return Err(self.err(
                                stmt.line,
                                "The compiler hit an internal problem with an assignment.",
                            ))
                        }
                    };
                    self.emit(bin, stmt.line);
                }
                self.emit_store(target, stmt.line);
            }
            StmtKind::PathDecl { name, value } => {
                self.check_plain_declaration(name, stmt.line)?;
                let target = self.declaration_target(name, stmt.line)?;
                self.compile_expr(value, protected)?;
                self.emit(Op::ToPath, stmt.line);
                self.emit_store(target, stmt.line);
            }
            StmtKind::DictDecl { name, items } => {
                self.check_plain_declaration(name, stmt.line)?;
                let target = self.declaration_target(name, stmt.line)?;
                for item in items {
                    self.compile_expr(item, protected)?;
                }
                self.emit(Op::MakeDict(items.len() as u16), stmt.line);
                self.emit_store(target, stmt.line);
            }
            StmtKind::ListDecl { name, items } => {
                self.check_plain_declaration(name, stmt.line)?;
                let target = self.declaration_target(name, stmt.line)?;
                for item in items {
                    self.compile_expr(item, protected)?;
                }
                self.emit(Op::MakeList(items.len() as u16), stmt.line);
                self.emit_store(target, stmt.line);
            }
            StmtKind::KeyedDictDecl { name, entries } => {
                self.check_plain_declaration(name, stmt.line)?;
                let target = self.declaration_target(name, stmt.line)?;
                for (key, value) in entries {
                    self.compile_expr(key, protected)?;
                    self.compile_expr(value, protected)?;
                }
                self.emit(Op::MakeKeyedDict(entries.len() as u16), stmt.line);
                self.emit_store(target, stmt.line);
            }
            StmtKind::Const { name, value } | StmtKind::ConstPath { name, value } => {
                self.check_const_declaration(name, stmt.line)?;
                if self.in_function && self.declared_globals.contains(name) {
                    return Err(self.err(
                        stmt.line,
                        format!(
                            "A constant called `{name}` inside a function must be local. Remove `global {name}` or choose another name."
                        ),
                    ));
                }
                let target = self.declaration_target(name, stmt.line)?;
                self.compile_expr(value, protected)?;
                if matches!(&stmt.kind, StmtKind::ConstPath { .. }) {
                    self.emit(Op::ToPath, stmt.line);
                }
                self.emit(Op::Freeze, stmt.line);
                self.emit_store(target, stmt.line);
                self.const_names.insert(name.clone());
                self.declared_names.insert(name.clone());
            }
            StmtKind::IndexSet { base, index, value } => {
                self.compile_expr(base, protected)?;
                self.compile_expr(index, protected)?;
                self.compile_expr(value, protected)?;
                self.emit(Op::IndexSet, stmt.line);
            }
            StmtKind::FieldSet {
                receiver,
                field,
                value,
            } => {
                self.compile_expr(receiver, protected)?;
                self.compile_expr(value, protected)?;
                let constant = self.add_constant(Constant::Text(field.clone()));
                self.emit(Op::FieldSet(constant), stmt.line);
            }
            StmtKind::Global(_) => {}
            StmtKind::If {
                branches,
                else_body,
            } => {
                let mut end_jumps = Vec::new();
                for (condition, body) in branches {
                    self.compile_expr(condition, protected)?;
                    let jump_false = self.emit_jump(Op::JumpIfFalse(0), condition.line);
                    self.compile_block(body, protected)?;
                    end_jumps.push(self.emit_jump(Op::Jump(0), stmt.line));
                    self.patch_jump(jump_false);
                }
                if let Some(body) = else_body {
                    self.compile_block(body, protected)?;
                }
                for jump in end_jumps {
                    self.patch_jump(jump);
                }
            }
            StmtKind::While { condition, body } => {
                let loop_start = self.code.len() as u32;
                self.compile_expr(condition, protected)?;
                let exit = self.emit_jump(Op::JumpIfFalse(0), condition.line);
                self.loops.push(LoopPatch {
                    continue_target: loop_start,
                    breaks: Vec::new(),
                });
                self.compile_block(body, protected)?;
                self.emit_jump(Op::Jump(loop_start), stmt.line);
                let Some(ctx) = self.loops.pop() else {
                    return Err(self.err(
                        stmt.line,
                        "The compiler hit an internal problem with a loop.",
                    ));
                };
                for branch in ctx.breaks {
                    self.patch_to(branch, self.code.len() as u32);
                }
                self.patch_jump(exit);
            }
            StmtKind::Match { subject, cases } => {
                let subject_slot = self.alloc_temp();
                self.compile_expr(subject, protected)?;
                self.emit(Op::StoreLocal(subject_slot), stmt.line);
                let mut end_jumps = Vec::new();
                let mut seen_wildcard = false;
                for case in cases {
                    if seen_wildcard {
                        return Err(self.err(
                            case.line,
                            "This `case` can never run because an earlier `case _` already matches every value.",
                        ));
                    }
                    let wildcard = case
                        .patterns
                        .iter()
                        .any(|pattern| matches!(pattern, Pattern::Wildcard));
                    if wildcard {
                        seen_wildcard = true;
                        self.compile_block(&case.body, protected)?;
                        end_jumps.push(self.emit_jump(Op::Jump(0), case.line));
                        continue;
                    }
                    let mut matched_jumps = Vec::new();
                    for pattern in &case.patterns {
                        self.emit(Op::LoadLocal(subject_slot), case.line);
                        if let Pattern::Enum {
                            name,
                            case: pattern_case,
                        } = pattern
                        {
                            let name_constant = self.add_constant(Constant::Text(name.clone()));
                            let case_constant =
                                self.add_constant(Constant::Text(pattern_case.clone()));
                            self.emit(
                                Op::MakeEnum {
                                    name: name_constant,
                                    case: case_constant,
                                },
                                case.line,
                            );
                        } else {
                            let constant = self.add_constant(pattern_constant(pattern));
                            self.emit(Op::Const(constant), case.line);
                        }
                        self.emit(Op::Eq, case.line);
                        matched_jumps.push(self.emit_jump(Op::JumpIfTrue(0), case.line));
                    }
                    let skip = self.emit_jump(Op::Jump(0), case.line);
                    let body_start = self.code.len() as u32;
                    for jump in matched_jumps {
                        self.patch_to(jump, body_start);
                    }
                    self.compile_block(&case.body, protected)?;
                    end_jumps.push(self.emit_jump(Op::Jump(0), case.line));
                    self.patch_jump(skip);
                }
                for jump in end_jumps {
                    self.patch_jump(jump);
                }
            }
            StmtKind::For {
                name,
                iterable,
                body,
            } => {
                let iter_slot = self.alloc_temp();
                self.compile_expr(iterable, protected)?;
                self.emit(Op::MakeIter(iter_slot), stmt.line);
                let loop_start = self.code.len() as u32;
                self.check_plain_declaration(name, stmt.line)?;
                let (var_slot, var_is_global) = self.loop_var_target(name, stmt.line)?;
                let iter_next = self.code.len();
                self.emit(
                    Op::IterNext {
                        iter_slot,
                        var_slot,
                        var_is_global,
                        end: 0,
                    },
                    stmt.line,
                );
                self.loops.push(LoopPatch {
                    continue_target: loop_start,
                    breaks: Vec::new(),
                });
                self.compile_block(body, protected)?;
                self.emit_jump(Op::Jump(loop_start), stmt.line);
                let exit = self.code.len() as u32;
                self.patch_iter_next(iter_next, exit);
                let Some(ctx) = self.loops.pop() else {
                    return Err(self.err(
                        stmt.line,
                        "The compiler hit an internal problem with a loop.",
                    ));
                };
                for branch in ctx.breaks {
                    self.patch_to(branch, exit);
                }
            }
            StmtKind::Func { .. } => {
                return Err(self.err(
                    stmt.line,
                    "Functions can only be defined at the top level, not inside another function or block.",
                ));
            }
            StmtKind::Return(value) => {
                if !self.in_function {
                    return Err(self.err(stmt.line, "`return` can only be used inside a function."));
                }
                match value {
                    Some(value) => {
                        self.compile_expr(value, protected)?;
                        self.emit(Op::Return, stmt.line);
                    }
                    None => self.emit(Op::ReturnNull, stmt.line),
                }
            }
            StmtKind::Break => {
                if self.loops.is_empty() {
                    return Err(self.err(stmt.line, "`break` can only be used inside a loop."));
                }
                let jump = self.emit_jump(Op::Jump(0), stmt.line);
                if let Some(ctx) = self.loops.last_mut() {
                    ctx.breaks.push(jump);
                }
            }
            StmtKind::Continue => {
                let Some(ctx) = self.loops.last() else {
                    return Err(self.err(stmt.line, "`continue` can only be used inside a loop."));
                };
                let target = ctx.continue_target;
                self.emit_jump(Op::Jump(target), stmt.line);
            }
            StmtKind::Pass => {}
            StmtKind::Stop => {
                self.emit(Op::Halt, stmt.line);
            }
            StmtKind::SuppressBlock(body) => {
                self.compile_block(body, true)?;
            }
            StmtKind::TryCatch {
                try_body,
                catch_name,
                catch_body,
            } => {
                let (catch_slot, catch_global) = if let Some(slot) = self.local_vars.get(catch_name)
                {
                    (*slot, false)
                } else if !self.in_function {
                    let slot = self.ensure_global_var(catch_name);
                    (slot, true)
                } else {
                    let slot = self.max_locals;
                    self.max_locals = self.max_locals.saturating_add(1);
                    self.local_vars.insert(catch_name.clone(), slot);
                    self.slot_names.insert(slot, catch_name.clone());
                    (slot, false)
                };
                let try_start = self.code.len() as u32;
                let stack_depth = self.sp as u32;
                self.compile_block(try_body, false)?;
                let try_end = self.code.len() as u32;
                let catch_jump = self.emit_jump(Op::Jump(0), stmt.line);
                let catch_start = self.code.len() as u32;
                self.emit(
                    Op::RuntimeErrorToValue {
                        dest: catch_slot,
                        global: catch_global,
                    },
                    stmt.line,
                );
                self.compile_block(catch_body, protected)?;
                let catch_end = self.code.len() as u32;
                self.add_exception(try_start, try_end, catch_start, stack_depth);
                self.patch_jump(catch_jump);
                let _ = catch_end;
            }
            StmtKind::Import { .. } => {}
            StmtKind::RecordDecl { .. } | StmtKind::EnumDecl { .. } => {}
            StmtKind::Export { declaration } => {
                self.compile_statement_inner(declaration, protected)?;
            }
            StmtKind::Expr(expr) => {
                if is_suppress_call(expr) {
                    self.emit(Op::Null, stmt.line);
                } else {
                    self.compile_expr(expr, protected)?;
                }
                self.emit(Op::Pop, stmt.line);
            }
        }
        Ok(())
    }

    fn compile_block(&mut self, body: &[Stmt], protected: bool) -> Result<(), Error> {
        for stmt in body {
            self.compile_statement(stmt, protected)?;
        }
        Ok(())
    }

    fn check_plain_declaration(&mut self, name: &str, line: u32) -> Result<(), Error> {
        if self.const_names.contains(name) {
            return Err(self.err(
                line,
                format!(
                    "`{name}` is a constant and can't be changed or hidden. Choose another name."
                ),
            ));
        }
        if self.in_function && self.global_consts.contains(name) {
            return Err(self.err(
                line,
                format!(
                    "`{name}` is a constant at the top level and can't be hidden inside a function. Choose another name."
                ),
            ));
        }
        self.declared_names.insert(name.to_string());
        Ok(())
    }

    fn check_const_declaration(&self, name: &str, line: u32) -> Result<(), Error> {
        if self.const_names.contains(name) {
            return Err(self.err(
                line,
                format!("There is already a constant called `{name}`. Choose another name."),
            ));
        }
        if self.declared_names.contains(name) {
            return Err(self.err(
                line,
                format!("`{name}` is already a variable. Choose another name for the constant."),
            ));
        }
        if self.in_function && self.global_consts.contains(name) {
            return Err(self.err(
                line,
                format!(
                    "`{name}` is a constant at the top level and can't be hidden inside a function. Choose another name."
                ),
            ));
        }
        Ok(())
    }

    fn check_const_assignment(&self, name: &str, line: u32) -> Result<(), Error> {
        if self.const_names.contains(name)
            || (self.in_function && self.global_consts.contains(name))
        {
            return Err(self.err(
                line,
                format!("`{name}` is a constant and can't be changed. Choose another name."),
            ));
        }
        Ok(())
    }

    fn declaration_target(&self, name: &str, _line: u32) -> Result<Target, Error> {
        if let Some(slot) = self.local_vars.get(name) {
            return Ok(Target::Local(*slot));
        }
        if !self.in_function || self.declared_globals.contains(name) {
            if let Some(slot) = self.global_vars.get(name) {
                return Ok(Target::Global(*slot));
            }
        }
        Err(self.err(
            0,
            format!("Internal compiler problem: no slot for `{name}`."),
        ))
    }

    fn shortcut_target(&self, name: &str, line: u32) -> Result<Target, Error> {
        if let Some(slot) = self.local_vars.get(name) {
            return Ok(Target::Local(*slot));
        }
        if self.declared_globals.contains(name) || !self.in_function {
            if let Some(slot) = self.global_vars.get(name) {
                return Ok(Target::Global(*slot));
            }
        }
        if self.in_function && self.global_vars.contains_key(name) {
            return Err(self.err(
                line,
                format!(
                    "`{name}` is a global variable. Inside a function, add `global {name}` on its own line before changing it, or use a new local name."
                ),
            ));
        }
        Err(self.err(
            line,
            format!(
                "I don't know a variable called `{name}`. Declare it first with `let {name} = ...;`."
            ),
        ))
    }

    fn loop_var_target(&self, name: &str, line: u32) -> Result<(u32, bool), Error> {
        if let Some(slot) = self.local_vars.get(name) {
            return Ok((*slot, false));
        }
        if self.declared_globals.contains(name) || !self.in_function {
            if let Some(slot) = self.global_vars.get(name) {
                return Ok((*slot, true));
            }
        }
        if self.in_function && self.global_vars.contains_key(name) {
            return Err(self.err(
                line,
                format!(
                    "The loop variable `{name}` would change a global. Add `global {name}` on its own line before the loop, or use a different loop variable name."
                ),
            ));
        }
        Err(self.err(
            line,
            format!("Internal compiler problem: no local slot for loop variable `{name}`."),
        ))
    }

    fn alloc_temp(&mut self) -> u32 {
        let slot = self.max_locals;
        self.max_locals += 1;
        self.slot_names.insert(slot, "<loop>".to_string());
        slot
    }

    fn compile_expr(&mut self, expr: &Expr, protected: bool) -> Result<(), Error> {
        match &expr.kind {
            ExprKind::Number(n) => {
                let c = self.add_constant(Constant::Number(*n));
                self.emit(Op::Const(c), expr.line);
            }
            ExprKind::Text(s) => {
                let c = self.add_constant(Constant::Text(s.clone()));
                self.emit(Op::Const(c), expr.line);
            }
            ExprKind::Bool(true) => self.emit(Op::True, expr.line),
            ExprKind::Bool(false) => self.emit(Op::False, expr.line),
            ExprKind::Null => self.emit(Op::Null, expr.line),
            ExprKind::Var(name) => {
                if let Some(slot) = self.local_vars.get(name) {
                    self.emit(Op::LoadLocal(*slot), expr.line);
                } else if let Some(slot) = self.global_vars.get(name) {
                    self.emit(Op::LoadGlobal(*slot), expr.line);
                } else if let Some(index) = self.function_indices.get(name).copied() {
                    self.emit(
                        Op::MakeClosure {
                            function: index,
                            capture_count: 0,
                        },
                        expr.line,
                    );
                } else if protected {
                    self.emit_failure(
                        expr.line,
                        format!(
                            "I don't know a variable called `{name}`. Declare it first with `let {name} = ...;`."
                        ),
                    );
                } else {
                    return Err(self.err(
                        expr.line,
                        format!(
                            "I don't know a variable called `{name}`. Declare it first with `let {name} = ...;`."
                        ),
                    ));
                }
            }
            ExprKind::List(items) => {
                for item in items {
                    self.compile_expr(item, protected)?;
                }
                self.emit(Op::MakeDict(items.len() as u16), expr.line);
            }
            ExprKind::KeyedList(entries) => {
                for (key, value) in entries {
                    self.compile_expr(key, protected)?;
                    self.compile_expr(value, protected)?;
                }
                self.emit(Op::MakeKeyedDict(entries.len() as u16), expr.line);
            }
            ExprKind::Index { base, index } => {
                self.compile_expr(base, protected)?;
                self.compile_expr(index, protected)?;
                self.emit(Op::IndexGet, expr.line);
            }
            ExprKind::FieldGet { receiver, field } => {
                if let ExprKind::Var(enum_name) = &receiver.kind {
                    if let Some(cases) = self.enum_cases.get(enum_name).cloned() {
                        if cases.iter().any(|case| case == field) {
                            let name_constant =
                                self.add_constant(Constant::Text(enum_name.clone()));
                            let case_constant = self.add_constant(Constant::Text(field.clone()));
                            self.emit(
                                Op::MakeEnum {
                                    name: name_constant,
                                    case: case_constant,
                                },
                                expr.line,
                            );
                            return Ok(());
                        }
                    }
                }
                self.compile_expr(receiver, protected)?;
                let constant = self.add_constant(Constant::Text(field.clone()));
                self.emit(Op::FieldGet(constant), expr.line);
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
            } => {
                if let ExprKind::Var(enum_name) = &receiver.kind {
                    if let Some(cases) = self.enum_cases.get(enum_name).cloned() {
                        if cases.iter().any(|case| case == method) && args.is_empty() {
                            let name_constant =
                                self.add_constant(Constant::Text(enum_name.clone()));
                            let case_constant = self.add_constant(Constant::Text(method.clone()));
                            self.emit(
                                Op::MakeEnum {
                                    name: name_constant,
                                    case: case_constant,
                                },
                                expr.line,
                            );
                            return Ok(());
                        }
                    }
                }
                let Some(method_id) = Method::by_name(method) else {
                    let msg = format!(
                        "`{method}` isn't a value method. Use `len()`, `contains(...)`, `cap()`, `caps()`, `up()`, `low()`, `count(...)`, `find(...)`, a dictionary's `add(...)` and `remove(...)`, or a path's `file.create(...)`, `file.trash(...)`, `list()`, `write(...)`, and `read()`."
                    );
                    if protected {
                        self.emit_failure(expr.line, msg);
                        return Ok(());
                    }
                    return Err(self.err(expr.line, msg));
                };
                let (min, max) = method_id.arity();
                if args.len() < min || args.len() > max {
                    let expected = if min == max {
                        format!("{min}")
                    } else {
                        format!("{min} or {max}")
                    };
                    let msg = format!(
                        "`{method}` takes {expected} value{}, but I found {}.",
                        if expected == "1" { "" } else { "s" },
                        args.len()
                    );
                    if protected {
                        self.emit_failure(expr.line, msg);
                        return Ok(());
                    }
                    return Err(self.err(expr.line, msg));
                }
                self.compile_expr(receiver, protected)?;
                for arg in args {
                    self.compile_expr(arg, protected)?;
                }
                self.emit(
                    Op::CallMethod {
                        method: method_id,
                        argc: args.len() as u16,
                    },
                    expr.line,
                );
            }
            ExprKind::Call { name, args } => {
                if name == "suppress" {
                    self.emit(Op::Null, expr.line);
                    return Ok(());
                }
                if let Some(builtin) = builtin_by_name(name) {
                    if args.iter().any(|arg| arg.name.is_some()) {
                        let msg = format!(
                            "Built-in functions don't take named arguments. Replace `name = value` with the value itself in `{name}(...)`."
                        );
                        if protected {
                            self.emit_failure(expr.line, msg);
                            return Ok(());
                        }
                        return Err(self.err(expr.line, msg));
                    }
                    let (min, max) = builtin.arity();
                    if args.len() < min || args.len() > max {
                        let expected = if min == max {
                            format!("{min}")
                        } else if max == 255 {
                            format!("at least {min}")
                        } else {
                            format!("{min} or {max}")
                        };
                        let msg = format!(
                            "`{name}` takes {expected} value{}, but I found {}.",
                            if expected == "1" { "" } else { "s" },
                            args.len()
                        );
                        if protected {
                            self.emit_failure(expr.line, msg);
                            return Ok(());
                        }
                        return Err(self.err(expr.line, msg));
                    }
                    for arg in args {
                        self.compile_expr(&arg.value, protected)?;
                    }
                    self.emit(
                        Op::CallBuiltin {
                            builtin,
                            argc: args.len() as u16,
                        },
                        expr.line,
                    );
                    return Ok(());
                }
                if let Some(fields) = self.record_fields.get(name).cloned() {
                    if args.iter().any(|arg| arg.name.is_some()) {
                        return Err(self.err(
                            expr.line,
                            format!(
                                "Record `{name}` takes positional values in field order, without `name = value`."
                            ),
                        ));
                    }
                    if args.len() != fields.len() {
                        return Err(self.err(
                            expr.line,
                            format!(
                                "Record `{name}` needs {} fields, but I found {} values.",
                                fields.len(),
                                args.len()
                            ),
                        ));
                    }
                    for (_field, arg) in fields.iter().zip(args) {
                        self.compile_expr(&arg.value, protected)?;
                    }
                    let encoded = std::iter::once(name.clone())
                        .chain(fields.iter().cloned())
                        .collect::<Vec<_>>()
                        .join("\u{1f}");
                    let name_constant = self.add_constant(Constant::Text(encoded));
                    self.emit(
                        Op::MakeRecord {
                            name: name_constant,
                            fields: fields.len() as u16,
                        },
                        expr.line,
                    );
                    return Ok(());
                }
                if let Some(slot) = self.local_vars.get(name).copied() {
                    if args.iter().any(|arg| arg.name.is_some()) {
                        return Err(self.err(expr.line, "Calling a function value uses positional values only in this milestone."));
                    }
                    self.emit(Op::LoadLocal(slot), expr.line);
                    for arg in args {
                        self.compile_expr(&arg.value, protected)?;
                    }
                    self.emit(
                        Op::CallValue {
                            argc: args.len() as u16,
                        },
                        expr.line,
                    );
                    return Ok(());
                }
                if let Some(slot) = self.global_vars.get(name).copied() {
                    if args.iter().any(|arg| arg.name.is_some()) {
                        return Err(self.err(expr.line, "Calling a function value uses positional values only in this milestone."));
                    }
                    self.emit(Op::LoadGlobal(slot), expr.line);
                    for arg in args {
                        self.compile_expr(&arg.value, protected)?;
                    }
                    self.emit(
                        Op::CallValue {
                            argc: args.len() as u16,
                        },
                        expr.line,
                    );
                    return Ok(());
                }
                if let Some(fields) = self.record_fields.get(name).cloned() {
                    if args.iter().any(|arg| arg.name.is_some()) {
                        return Err(self.err(
                            expr.line,
                            format!(
                                "Record `{name}` takes positional values in field order, without `name = value`."
                            ),
                        ));
                    }
                    if args.len() != fields.len() {
                        return Err(self.err(
                            expr.line,
                            format!(
                                "Record `{name}` needs {} fields, but I found {} values.",
                                fields.len(),
                                args.len()
                            ),
                        ));
                    }
                    for (_field, arg) in fields.iter().zip(args) {
                        self.compile_expr(&arg.value, protected)?;
                    }
                    let encoded = std::iter::once(name.clone())
                        .chain(fields.iter().cloned())
                        .collect::<Vec<_>>()
                        .join("\u{1f}");
                    let name_constant = self.add_constant(Constant::Text(encoded));
                    self.emit(
                        Op::MakeRecord {
                            name: name_constant,
                            fields: fields.len() as u16,
                        },
                        expr.line,
                    );
                    return Ok(());
                }
                let Some(index) = self.function_indices.get(name).copied() else {
                    let msg = format!(
                        "I don't know a function called `{name}`. Define it with `func {name}(...):` (functions can be defined in any order)."
                    );
                    if protected {
                        self.emit_failure(expr.line, msg);
                        return Ok(());
                    }
                    return Err(self.err(expr.line, msg));
                };
                let decl = self.functions[index as usize].clone();
                let mut positional = Vec::new();
                let mut named: HashMap<String, &Expr> = HashMap::new();
                for arg in args {
                    if let Some(arg_name) = &arg.name {
                        if named.insert(arg_name.clone(), &arg.value).is_some() {
                            let msg = format!(
                                "`{arg_name}` is given more than once in this call to `{name}`."
                            );
                            if protected {
                                self.emit_failure(expr.line, msg);
                                return Ok(());
                            }
                            return Err(self.err(expr.line, msg));
                        }
                    } else {
                        if !named.is_empty() {
                            let msg =
                                "Put positional values before named values in a function call."
                                    .to_string();
                            if protected {
                                self.emit_failure(expr.line, msg);
                                return Ok(());
                            }
                            return Err(self.err(expr.line, msg));
                        }
                        positional.push(&arg.value);
                    }
                }
                if let Some(unknown) = named
                    .keys()
                    .find(|key| !decl.params.iter().any(|param| param.name == key.as_str()))
                {
                    let msg = format!("`{name}` has no parameter called `{unknown}`.");
                    if protected {
                        self.emit_failure(expr.line, msg);
                        return Ok(());
                    }
                    return Err(self.err(expr.line, msg));
                }
                if let Some(param) = decl
                    .params
                    .iter()
                    .enumerate()
                    .find_map(|(position, param)| {
                        if positional.get(position).is_some() && named.contains_key(&param.name) {
                            Some(param.name.clone())
                        } else {
                            None
                        }
                    })
                {
                    let msg =
                        format!("`{param}` is given more than once in this call to `{name}`.");
                    if protected {
                        self.emit_failure(expr.line, msg);
                        return Ok(());
                    }
                    return Err(self.err(expr.line, msg));
                }
                if positional.len() > decl.params.len() {
                    let msg = format!(
                        "`{name}` takes {} value{}, but this call gives {}.",
                        decl.params.len(),
                        if decl.params.len() == 1 { "" } else { "s" },
                        positional.len()
                    );
                    if protected {
                        self.emit_failure(expr.line, msg);
                        return Ok(());
                    }
                    return Err(self.err(expr.line, msg));
                }
                let mut count = 0u16;
                for (position, param) in decl.params.iter().enumerate() {
                    if let Some(value) = positional.get(position) {
                        self.compile_expr(value, protected)?;
                    } else if let Some(value) = named.remove(&param.name) {
                        self.compile_expr(value, protected)?;
                    } else if let Some(default) = &param.default {
                        self.compile_expr(default, protected)?;
                    } else {
                        let msg = format!(
                            "`{name}` needs a value for `{}`. Add it to the call, or give the parameter a default in the function definition.",
                            param.name
                        );
                        if protected {
                            self.emit_failure(expr.line, msg);
                            return Ok(());
                        }
                        return Err(self.err(expr.line, msg));
                    }
                    count += 1;
                }
                if let Some((unused, _)) = named.into_iter().next() {
                    let msg = format!("`{name}` has no parameter called `{unused}`.");
                    if protected {
                        self.emit_failure(expr.line, msg);
                        return Ok(());
                    }
                    return Err(self.err(expr.line, msg));
                }
                self.emit(
                    Op::Call {
                        function: index,
                        argc: count,
                    },
                    expr.line,
                );
            }
            ExprKind::CallValue { value, args } => {
                if args.iter().any(|arg| arg.name.is_some()) {
                    return Err(self.err(
                        expr.line,
                        "Calling a function value uses positional values only in this milestone.",
                    ));
                }
                self.compile_expr(value, protected)?;
                for arg in args {
                    self.compile_expr(&arg.value, protected)?;
                }
                self.emit(
                    Op::CallValue {
                        argc: args.len() as u16,
                    },
                    expr.line,
                );
            }
            ExprKind::Round { value, mode } => {
                self.compile_expr(value, protected)?;
                self.emit(Op::Round(RoundOp::from(*mode)), expr.line);
            }
            ExprKind::Unary { op, value } => {
                self.compile_expr(value, protected)?;
                self.emit(
                    match op {
                        UnaryOp::Neg => Op::Neg,
                        UnaryOp::Pos => Op::Pos,
                        UnaryOp::Not => Op::Not,
                    },
                    expr.line,
                );
            }
            ExprKind::Binary { op, left, right } => match op {
                BinaryOp::And => {
                    self.compile_expr(left, protected)?;
                    let jump = self.emit_jump(Op::JumpIfFalseKeep(0), expr.line);
                    self.compile_expr(right, protected)?;
                    self.patch_jump(jump);
                }
                BinaryOp::Or => {
                    self.compile_expr(left, protected)?;
                    let jump = self.emit_jump(Op::JumpIfTrueKeep(0), expr.line);
                    self.compile_expr(right, protected)?;
                    self.patch_jump(jump);
                }
                _ => {
                    self.compile_expr(left, protected)?;
                    self.compile_expr(right, protected)?;
                    self.emit(
                        match op {
                            BinaryOp::Add => Op::Add,
                            BinaryOp::Sub => Op::Sub,
                            BinaryOp::Mul => Op::Mul,
                            BinaryOp::Div => Op::Div,
                            BinaryOp::FloorDiv => Op::FloorDiv,
                            BinaryOp::Mod => Op::Mod,
                            BinaryOp::Pow => Op::Pow,
                            BinaryOp::Eq => Op::Eq,
                            BinaryOp::Ne => Op::Ne,
                            BinaryOp::Lt => Op::Lt,
                            BinaryOp::Le => Op::Le,
                            BinaryOp::Gt => Op::Gt,
                            BinaryOp::Ge => Op::Ge,
                            BinaryOp::In => Op::In,
                            BinaryOp::NotIn => Op::NotIn,
                            BinaryOp::And | BinaryOp::Or => {
                                return Err(self.err(
                                    expr.line,
                                    "The compiler hit an internal problem with an operator.",
                                ))
                            }
                        },
                        expr.line,
                    );
                }
            },
        }
        Ok(())
    }

    fn emit_failure(&mut self, line: u32, message: impl Into<String>) {
        let msg = self.add_constant(Constant::Text(message.into()));
        self.emit(Op::Fail(msg), line);
    }

    fn emit_load(&mut self, target: Target, line: u32) {
        match target {
            Target::Local(slot) => self.emit(Op::LoadLocal(slot), line),
            Target::Global(slot) => self.emit(Op::LoadGlobal(slot), line),
        }
    }

    fn emit_store(&mut self, target: Target, line: u32) {
        match target {
            Target::Local(slot) => self.emit(Op::StoreLocal(slot), line),
            Target::Global(slot) => self.emit(Op::StoreGlobal(slot), line),
        }
    }

    fn add_constant(&mut self, constant: Constant) -> u32 {
        if let Some(index) = self.constants.iter().position(|c| c == &constant) {
            return index as u32;
        }
        let index = self.constants.len() as u32;
        self.constants.push(constant);
        index
    }

    fn emit(&mut self, op: Op, line: u32) {
        self.code.push(op);
        self.lines.push(line);
        self.apply_stack_effect();
    }

    fn apply_stack_effect(&mut self) {
        let effect = match self.code.last() {
            Some(
                Op::Const(_)
                | Op::Null
                | Op::True
                | Op::False
                | Op::LoadGlobal(_)
                | Op::LoadLocal(_)
                | Op::Fail(_),
            ) => 1isize,
            Some(Op::StoreGlobal(_) | Op::StoreLocal(_) | Op::Pop) => -1,
            Some(
                Op::Add
                | Op::Sub
                | Op::Mul
                | Op::Div
                | Op::FloorDiv
                | Op::Mod
                | Op::Pow
                | Op::Eq
                | Op::Ne
                | Op::Lt
                | Op::Le
                | Op::Gt
                | Op::Ge
                | Op::In
                | Op::NotIn
                | Op::JumpIfFalse(_)
                | Op::JumpIfFalseKeep(_)
                | Op::JumpIfTrue(_)
                | Op::JumpIfTrueKeep(_)
                | Op::IndexGet
                | Op::MakeIter(_),
            ) => -1,
            Some(
                Op::Call { argc, .. } | Op::CallBuiltin { argc, .. } | Op::CallMethod { argc, .. },
            ) => 1 - (*argc as isize),
            Some(Op::Return) => -1,
            Some(Op::MakeDict(count)) => 1 - (*count as isize),
            Some(Op::MakeList(count)) => 1 - (*count as isize),
            Some(Op::MakeKeyedDict(count)) => 1 - 2 * (*count as isize),
            Some(Op::IndexSet) => -3,
            Some(Op::FieldSet(_)) => -2,
            _ => 0,
        };
        if effect < 0 {
            self.sp = self.sp.saturating_sub(effect.unsigned_abs());
        } else {
            self.sp += effect as usize;
        }
    }

    fn emit_jump(&mut self, op: Op, line: u32) -> usize {
        let index = self.code.len();
        self.emit(op, line);
        index
    }

    fn patch_to(&mut self, index: usize, target: u32) {
        if let Some(op) = self.code.get_mut(index) {
            match op {
                Op::Jump(dest)
                | Op::JumpIfFalse(dest)
                | Op::JumpIfFalseKeep(dest)
                | Op::JumpIfTrue(dest)
                | Op::JumpIfTrueKeep(dest) => *dest = target,
                Op::IterNext { end, .. } => *end = target,
                _ => {}
            }
        }
    }

    fn patch_jump(&mut self, index: usize) {
        let target = self.code.len() as u32;
        self.patch_to(index, target);
    }

    fn patch_iter_next(&mut self, index: usize, target: u32) {
        self.patch_to(index, target);
    }

    fn add_exception(&mut self, start: u32, end: u32, dest: u32, stack_depth: u32) {
        if self.exceptions.iter().any(|e| {
            e.start == start && e.end == end && e.dest == dest && e.stack_depth == stack_depth
        }) {
            return;
        }
        self.exceptions.push(ExceptionEntry {
            start,
            end,
            dest,
            stack_depth,
        });
    }
}

fn optimize_function(function: &mut Function) {
    let old = std::mem::take(&mut function.code);
    let old_lines = std::mem::take(&mut function.lines);
    if old.len() < 2 {
        function.code = old;
        function.lines = old_lines;
        return;
    }

    let mut boundary = vec![false; old.len() + 1];
    for op in &old {
        match *op {
            Op::Jump(target)
            | Op::JumpIfFalse(target)
            | Op::JumpIfFalseKeep(target)
            | Op::JumpIfTrue(target)
            | Op::JumpIfTrueKeep(target) => {
                if let Some(slot) = boundary.get_mut(target as usize) {
                    *slot = true;
                }
            }
            Op::CompareLocalConstJump { target, .. }
            | Op::CompareGlobalConstJump { target, .. }
            | Op::CompareLocalConstReturnLocal { target, .. } => {
                if let Some(slot) = boundary.get_mut(target as usize) {
                    *slot = true;
                }
            }
            Op::IterNext { end, .. } => {
                if let Some(slot) = boundary.get_mut(end as usize) {
                    *slot = true;
                }
            }
            _ => {}
        }
    }
    for entry in &function.exceptions {
        for index in [entry.start, entry.end, entry.dest] {
            if let Some(slot) = boundary.get_mut(index as usize) {
                *slot = true;
            }
        }
    }

    let mut map = vec![usize::MAX; old.len() + 1];
    let mut code = Vec::with_capacity(old.len());
    let mut lines = Vec::with_capacity(old.len());
    let mut i = 0usize;
    while i < old.len() {
        if let Some((count, replacement)) = peephole(&old, i, &boundary) {
            let new_index = code.len();
            for slot in map.iter_mut().take(i + count).skip(i) {
                *slot = new_index;
            }
            lines.push(old_lines.get(i + count - 1).copied().unwrap_or(1));
            code.push(replacement);
            i += count;
        } else {
            map[i] = code.len();
            lines.push(old_lines.get(i).copied().unwrap_or(1));
            code.push(old[i]);
            i += 1;
        }
    }
    map[old.len()] = code.len();

    for op in &mut code {
        remap_targets(op, &map);
    }
    for entry in &mut function.exceptions {
        entry.start = remap_index(entry.start, &map);
        entry.end = remap_index(entry.end, &map);
        entry.dest = remap_index(entry.dest, &map);
    }

    function.code = code;
    function.lines = lines;
}

fn remap_index(index: u32, map: &[usize]) -> u32 {
    map.get(index as usize)
        .copied()
        .filter(|mapped| *mapped != usize::MAX)
        .unwrap_or(index as usize) as u32
}

fn remap_targets(op: &mut Op, map: &[usize]) {
    match op {
        Op::Jump(target)
        | Op::JumpIfFalse(target)
        | Op::JumpIfFalseKeep(target)
        | Op::JumpIfTrue(target)
        | Op::JumpIfTrueKeep(target) => *target = remap_index(*target, map),
        Op::CompareLocalConstJump { target, .. }
        | Op::CompareGlobalConstJump { target, .. }
        | Op::CompareLocalConstReturnLocal { target, .. } => *target = remap_index(*target, map),
        Op::IterNext { end, .. } => *end = remap_index(*end, map),
        _ => {}
    }
}

fn peephole(code: &[Op], i: usize, boundary: &[bool]) -> Option<(usize, Op)> {
    let at = |offset: usize| code.get(i + offset).copied();
    let clear = |count: usize| {
        (i + 1..i + count).all(|index| !boundary.get(index).copied().unwrap_or(true))
    };

    if clear(2) {
        if let (Some(Op::Add), Some(Op::Return)) = (at(0), at(1)) {
            return Some((2, Op::AddReturn));
        }
    }

    if clear(6) {
        if let (
            Some(Op::LoadLocal(slot)),
            Some(Op::Const(constant)),
            Some(cmp_op),
            Some(Op::JumpIfFalse(target)),
            Some(Op::LoadLocal(return_slot)),
            Some(Op::Return),
        ) = (at(0), at(1), at(2), at(3), at(4), at(5))
        {
            if let Some(cmp) = CompareOp::from_op(cmp_op) {
                return Some((
                    6,
                    Op::CompareLocalConstReturnLocal {
                        slot,
                        constant,
                        cmp,
                        target,
                        return_slot,
                    },
                ));
            }
        }
    }
    if clear(5) {
        if let (
            Some(Op::LoadLocal(slot)),
            Some(Op::Const(constant)),
            Some(cmp_op),
            Some(Op::JumpIfFalse(target)),
            Some(Op::ReturnLocal(return_slot)),
        ) = (at(0), at(1), at(2), at(3), at(4))
        {
            if let Some(cmp) = CompareOp::from_op(cmp_op) {
                return Some((
                    5,
                    Op::CompareLocalConstReturnLocal {
                        slot,
                        constant,
                        cmp,
                        target,
                        return_slot,
                    },
                ));
            }
        }
    }

    if clear(4) {
        if let (
            Some(Op::LoadLocal(slot)),
            Some(Op::Const(constant)),
            Some(Op::Sub),
            Some(Op::Call { function, argc: 1 }),
        ) = (at(0), at(1), at(2), at(3))
        {
            return Some((
                4,
                Op::Call1LocalSubConst {
                    function,
                    slot,
                    constant,
                },
            ));
        }
        if let (
            Some(Op::LoadGlobal(slot)),
            Some(Op::Const(constant)),
            Some(Op::Sub),
            Some(Op::Call { function, argc: 1 }),
        ) = (at(0), at(1), at(2), at(3))
        {
            return Some((
                4,
                Op::Call1GlobalSubConst {
                    function,
                    slot,
                    constant,
                },
            ));
        }
    }
    if clear(2) {
        if let (Some(Op::LoadLocal(slot)), Some(Op::Call { function, argc: 1 })) = (at(0), at(1)) {
            return Some((2, Op::Call1Local { function, slot }));
        }
        if let (Some(Op::LoadGlobal(slot)), Some(Op::Call { function, argc: 1 })) = (at(0), at(1)) {
            return Some((2, Op::Call1Global { function, slot }));
        }
        if let (Some(Op::Const(constant)), Some(Op::Call { function, argc: 1 })) = (at(0), at(1)) {
            return Some((2, Op::Call1Const { function, constant }));
        }
    }

    if clear(4) {
        if let (
            Some(Op::LoadLocal(slot)),
            Some(Op::Const(constant)),
            Some(cmp_op),
            Some(Op::JumpIfFalse(target)),
        ) = (at(0), at(1), at(2), at(3))
        {
            if let Some(cmp) = CompareOp::from_op(cmp_op) {
                return Some((
                    4,
                    Op::CompareLocalConstJump {
                        slot,
                        constant,
                        cmp,
                        target,
                    },
                ));
            }
        }
        if let (
            Some(Op::LoadGlobal(slot)),
            Some(Op::Const(constant)),
            Some(cmp_op),
            Some(Op::JumpIfFalse(target)),
        ) = (at(0), at(1), at(2), at(3))
        {
            if let Some(cmp) = CompareOp::from_op(cmp_op) {
                return Some((
                    4,
                    Op::CompareGlobalConstJump {
                        slot,
                        constant,
                        cmp,
                        target,
                    },
                ));
            }
        }
    }

    if clear(4) {
        if let (
            Some(Op::LoadLocal(slot)),
            Some(Op::Const(constant)),
            Some(Op::Add),
            Some(Op::StoreLocal(dest)),
        ) = (at(0), at(1), at(2), at(3))
        {
            return Some((
                4,
                Op::AddLocalConstStoreLocal {
                    dest,
                    slot,
                    constant,
                },
            ));
        }
        if let (
            Some(Op::LoadGlobal(slot)),
            Some(Op::Const(constant)),
            Some(Op::Add),
            Some(Op::StoreGlobal(dest)),
        ) = (at(0), at(1), at(2), at(3))
        {
            return Some((
                4,
                Op::AddGlobalConstStoreGlobal {
                    dest,
                    slot,
                    constant,
                },
            ));
        }
        if let (
            Some(Op::LoadLocal(left)),
            Some(Op::LoadLocal(right)),
            Some(Op::Add),
            Some(Op::StoreLocal(dest)),
        ) = (at(0), at(1), at(2), at(3))
        {
            return Some((4, Op::AddLocalLocalStoreLocal { dest, left, right }));
        }
        if let (
            Some(Op::LoadGlobal(left)),
            Some(Op::LoadGlobal(right)),
            Some(Op::Add),
            Some(Op::StoreGlobal(dest)),
        ) = (at(0), at(1), at(2), at(3))
        {
            return Some((4, Op::AddGlobalGlobalStoreGlobal { dest, left, right }));
        }
    }

    if clear(3) {
        if let (Some(Op::LoadLocal(slot)), Some(Op::Const(constant)), Some(Op::Add)) =
            (at(0), at(1), at(2))
        {
            return Some((3, Op::AddLocalConst { slot, constant }));
        }
        if let (Some(Op::LoadGlobal(slot)), Some(Op::Const(constant)), Some(Op::Add)) =
            (at(0), at(1), at(2))
        {
            return Some((3, Op::AddGlobalConst { slot, constant }));
        }
        if let (Some(Op::LoadLocal(slot)), Some(Op::Const(constant)), Some(Op::Sub)) =
            (at(0), at(1), at(2))
        {
            return Some((3, Op::SubLocalConst { slot, constant }));
        }
        if let (Some(Op::LoadGlobal(slot)), Some(Op::Const(constant)), Some(Op::Sub)) =
            (at(0), at(1), at(2))
        {
            return Some((3, Op::SubGlobalConst { slot, constant }));
        }
    }

    if clear(2) {
        if let (Some(Op::LoadLocal(slot)), Some(Op::Return)) = (at(0), at(1)) {
            return Some((2, Op::ReturnLocal(slot)));
        }
        if let (Some(Op::LoadGlobal(slot)), Some(Op::Return)) = (at(0), at(1)) {
            return Some((2, Op::ReturnGlobal(slot)));
        }
    }

    None
}

fn allocate_named(map: &mut HashMap<String, u32>, next: &mut u32, name: &str) {
    if !map.contains_key(name) {
        map.insert(name.to_string(), *next);
        *next += 1;
    }
}

fn collect_global_names(body: &[Stmt], names: &mut HashSet<String>) {
    for stmt in body {
        match &stmt.kind {
            StmtKind::Global(declared) => {
                for name in declared {
                    names.insert(name.clone());
                }
            }
            StmtKind::If {
                branches,
                else_body,
            } => {
                for (_, b) in branches {
                    collect_global_names(b, names);
                }
                if let Some(b) = else_body {
                    collect_global_names(b, names);
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::SuppressBlock(body) => collect_global_names(body, names),
            StmtKind::TryCatch {
                try_body,
                catch_body,
                ..
            } => {
                collect_global_names(try_body, names);
                collect_global_names(catch_body, names);
            }
            StmtKind::Export { declaration } => {
                collect_global_names(std::slice::from_ref(declaration.as_ref()), names);
            }
            StmtKind::Import { .. } => {}
            StmtKind::Match { cases, .. } => {
                for case in cases {
                    collect_global_names(&case.body, names);
                }
            }
            _ => {}
        }
    }
}

fn collect_local_names(
    body: &[Stmt],
    declared_globals: &HashSet<String>,
    locals: &mut HashMap<String, u32>,
    slot_count: &mut u32,
) {
    for stmt in body {
        match &stmt.kind {
            StmtKind::Let { name, op, .. } => {
                if declared_globals.contains(name) {
                    continue;
                }
                if *op == AssignOp::Plain || locals.contains_key(name) {
                    allocate_named(locals, slot_count, name);
                }
            }
            StmtKind::PathDecl { name, .. } => {
                if !declared_globals.contains(name) {
                    allocate_named(locals, slot_count, name);
                }
            }
            StmtKind::DictDecl { name, .. }
            | StmtKind::KeyedDictDecl { name, .. }
            | StmtKind::ListDecl { name, .. } => {
                if !declared_globals.contains(name) {
                    allocate_named(locals, slot_count, name);
                }
            }
            StmtKind::Const { name, .. } | StmtKind::ConstPath { name, .. } => {
                if !declared_globals.contains(name) {
                    allocate_named(locals, slot_count, name);
                }
            }
            StmtKind::For { name, body, .. } => {
                if !declared_globals.contains(name) {
                    allocate_named(locals, slot_count, name);
                }
                collect_local_names(body, declared_globals, locals, slot_count);
            }
            StmtKind::While { body, .. } | StmtKind::SuppressBlock(body) => {
                collect_local_names(body, declared_globals, locals, slot_count);
            }
            StmtKind::TryCatch {
                try_body,
                catch_name,
                catch_body,
            } => {
                collect_local_names(try_body, declared_globals, locals, slot_count);
                allocate_named(locals, slot_count, catch_name);
                collect_local_names(catch_body, declared_globals, locals, slot_count);
            }
            StmtKind::Export { declaration } => {
                collect_local_names(
                    std::slice::from_ref(declaration.as_ref()),
                    declared_globals,
                    locals,
                    slot_count,
                );
            }
            StmtKind::Import { .. } => {}
            StmtKind::If {
                branches,
                else_body,
            } => {
                for (_, b) in branches {
                    collect_local_names(b, declared_globals, locals, slot_count);
                }
                if let Some(b) = else_body {
                    collect_local_names(b, declared_globals, locals, slot_count);
                }
            }
            StmtKind::Match { cases, .. } => {
                for case in cases {
                    collect_local_names(&case.body, declared_globals, locals, slot_count);
                }
            }
            StmtKind::Func { .. } => {}
            _ => {}
        }
    }
}

fn pattern_constant(pattern: &Pattern) -> Constant {
    match pattern {
        Pattern::Wildcard => Constant::Null,
        Pattern::Null => Constant::Null,
        Pattern::Bool(value) => Constant::Bool(*value),
        Pattern::Number(value) => Constant::Number(*value),
        Pattern::Text(value) => Constant::Text(value.clone()),
        Pattern::Enum { name, case } => Constant::Text(format!("{}.{}", name, case)),
    }
}

fn contains_suppress_call(body: &[Stmt]) -> bool {
    body.iter().any(stmt_contains_suppress)
}

fn stmt_contains_suppress(stmt: &Stmt) -> bool {
    match &stmt.kind {
        StmtKind::Expr(expr) => is_suppress_call(expr),
        StmtKind::If {
            branches,
            else_body,
        } => {
            branches
                .iter()
                .any(|(_, body)| contains_suppress_call(body))
                || else_body
                    .as_ref()
                    .map(|b| contains_suppress_call(b))
                    .unwrap_or(false)
        }
        StmtKind::While { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::SuppressBlock(body) => contains_suppress_call(body),
        StmtKind::Match { cases, .. } => {
            cases.iter().any(|case| contains_suppress_call(&case.body))
        }
        _ => false,
    }
}

fn is_suppress_call(expr: &Expr) -> bool {
    matches!(
        &expr.kind,
        ExprKind::Call { name, args } if name == "suppress" && args.is_empty()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytecode::Op;

    fn program(src: &str) -> Program {
        compile(src).unwrap()
    }

    fn try_program(src: &str) -> Result<Program, Error> {
        compile(src)
    }

    #[test]
    fn globals_are_slots_and_function_locals_are_separate() {
        let p = program("let g = 1;\nfunc f(a): let b = a + g; return b;\noutput(f(2));\n");
        assert!(p.functions[0].max_locals >= 2);
        assert!(p.functions[0]
            .code
            .iter()
            .any(|op| matches!(op, Op::LoadGlobal(_))));
    }

    #[test]
    fn try_catch_bytecode_has_range() {
        let p = try_program("try:\n    output.nl(10 / 0);\ncatch error:\n    output.nl(error[\"kind\"]);\noutput.nl(\"done\");\n").unwrap();
        eprintln!("code={:?}", p.main.code);
        eprintln!("exceptions={:?}", p.main.exceptions);
        assert!(!p.main.exceptions.is_empty());
    }

    #[test]
    fn try_catch_runtime_bytecode() {
        let p = try_program("try:\n    output.nl(10 / 0);\ncatch error:\n    output.nl(error[\"kind\"]);\noutput.nl(\"done\");\n").unwrap();
        eprintln!("code={:?}", p.main.code);
        eprintln!("exceptions={:?}", p.main.exceptions);
    }

    #[test]
    fn unknown_function_is_a_compile_error() {
        let e = compile("output(nope());\n").unwrap_err();
        assert!(e.message.contains("don't know a function"));
        assert_eq!(e.line, 1);
    }

    #[test]
    fn unknown_function_under_suppress_compiles_to_failure() {
        let p = try_program("suppress:\n    output(nope());\n").unwrap();
        assert!(p.main.code.iter().any(|op| matches!(op, Op::Fail(_))));
        assert!(!p.main.exceptions.is_empty());
    }

    #[test]
    fn statement_suppress_protects_earlier_lines() {
        let p =
            try_program("func f():\n    output(1 / 0);\n    suppress();\noutput(f());\n").unwrap();
        assert!(!p.functions[0].exceptions.is_empty());
    }

    #[test]
    fn forward_calls_work() {
        let p = try_program("func a(x): return b(x);\nfunc b(x): return x + 1;\noutput(a(2));\n")
            .unwrap();
        assert_eq!(p.functions.len(), 2);
    }

    #[test]
    fn arity_is_checked_at_compile_time() {
        let e = compile("func f(a): return a;\noutput(f(1, 2));\n").unwrap_err();
        assert!(e.message.contains("takes 1 value"));
    }

    #[test]
    fn function_named_like_builtin_is_rejected() {
        let e = compile("func len(x): return x;\n").unwrap_err();
        assert!(e.message.contains("built-in"));
    }

    #[test]
    fn chained_comparison_is_parse_error() {
        let e = compile("output(1 < 2 < 3);\n").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Parse);
    }
}
