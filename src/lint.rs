use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::ast::*;
use crate::compiler::{compile_with_options, CompileOptions};
use crate::error::Error;
use crate::json::Json;
use crate::lexer::{lex, normalize_source};
use crate::parser::parse;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    pub line_start: u32,
    pub line_end: u32,
    pub replacement: String,
}

#[derive(Debug, Clone)]
pub struct LintDiagnostic {
    pub line: u32,
    pub column: Option<usize>,
    pub rule: &'static str,
    pub severity: Severity,
    pub message: String,
    pub fix: Option<Fix>,
}

impl LintDiagnostic {
    fn warning(line: u32, rule: &'static str, message: impl Into<String>) -> Self {
        Self {
            line,
            column: None,
            rule,
            severity: Severity::Warning,
            message: message.into(),
            fix: None,
        }
    }

    fn with_fix(mut self, fix: Fix) -> Self {
        self.fix = Some(fix);
        self
    }
}

pub struct RuleInfo {
    pub name: &'static str,
    pub summary: &'static str,
    pub fixable: bool,
}

pub const RULES: &[RuleInfo] = &[
    RuleInfo {
        name: "compile-error",
        summary: "Lexer, parser, import, and compiler errors from `turtly check`.",
        fixable: false,
    },
    RuleInfo {
        name: "unused-variable",
        summary: "A top-level or local variable or constant is declared but never read.",
        fixable: false,
    },
    RuleInfo {
        name: "unused-parameter",
        summary: "A function parameter is never read in the function body.",
        fixable: false,
    },
    RuleInfo {
        name: "unused-function",
        summary: "A non-exported top-level function is never referenced.",
        fixable: false,
    },
    RuleInfo {
        name: "unused-type",
        summary: "A record or enum declaration is never referenced.",
        fixable: false,
    },
    RuleInfo {
        name: "unused-import",
        summary: "An imported module exports no functions or none of its exports are used.",
        fixable: true,
    },
    RuleInfo {
        name: "unused-global",
        summary: "A `global` declaration is never used in its function.",
        fixable: false,
    },
    RuleInfo {
        name: "unreachable-code",
        summary: "The first statement after `return`, `break`, `continue`, or `stop` in a block.",
        fixable: false,
    },
    RuleInfo {
        name: "empty-block",
        summary: "A control-flow block contains only `pass`.",
        fixable: false,
    },
    RuleInfo {
        name: "self-assignment",
        summary: "`let name = name;` assigns a variable to itself.",
        fixable: false,
    },
];

#[derive(Default)]
struct Declarations {
    variables: HashMap<String, u32>,
    functions: HashMap<String, (u32, bool)>,
    types: HashMap<String, u32>,
}

struct LocalDecl {
    line: u32,
    parameter: bool,
}

pub fn lint_source(path: &Path, source: &str) -> Vec<LintDiagnostic> {
    let normalized = normalize_source(source);
    let options = CompileOptions {
        source_path: Some(path.to_path_buf()),
        start_line: None,
    };
    if let Err(error) = compile_with_options(source, options) {
        return vec![compile_diagnostic(&error)];
    }
    let statements = match lex(&normalized).and_then(parse) {
        Ok(statements) => statements,
        Err(error) => return vec![compile_diagnostic(&error.attach_source(&normalized))],
    };
    let mut diagnostics = Vec::new();
    let mut declarations = Declarations::default();
    let mut top_refs = HashSet::new();
    let mut symbol_refs = HashSet::new();
    collect_top_level(
        &statements,
        &mut declarations,
        &mut top_refs,
        &mut symbol_refs,
    );
    for statement in &statements {
        if let StmtKind::Func { params, body, .. } = &statement.kind {
            analyze_function(
                statement.line,
                params,
                body,
                &mut top_refs,
                &mut symbol_refs,
                &mut diagnostics,
            );
        } else if let StmtKind::Export { declaration } = &statement.kind {
            if let StmtKind::Func { params, body, .. } = &declaration.kind {
                analyze_function(
                    statement.line,
                    params,
                    body,
                    &mut top_refs,
                    &mut symbol_refs,
                    &mut diagnostics,
                );
            }
        }
    }
    for (name, line) in &declarations.variables {
        if ignored_name(name) || top_refs.contains(name) {
            continue;
        }
        diagnostics.push(LintDiagnostic::warning(
            *line,
            "unused-variable",
            format!("`{name}` is declared but never used in this file."),
        ));
    }
    for (name, (line, exported)) in &declarations.functions {
        if *exported
            || ignored_name(name)
            || name.starts_with("test_")
            || matches!(name.as_str(), "before_each" | "after_each")
            || symbol_refs.contains(name)
        {
            continue;
        }
        diagnostics.push(LintDiagnostic::warning(
            *line,
            "unused-function",
            format!("`{name}` is never called or used. Export it or remove it."),
        ));
    }
    for (name, line) in &declarations.types {
        if ignored_name(name) || symbol_refs.contains(name) {
            continue;
        }
        diagnostics.push(LintDiagnostic::warning(
            *line,
            "unused-type",
            format!("The type `{name}` is declared but never used in this file."),
        ));
    }
    for statement in &statements {
        check_statement(statement, &mut diagnostics);
    }
    for statement in &statements {
        if let StmtKind::Import {
            path: import_path,
            line,
        } = &statement.kind
        {
            check_import(
                path,
                import_path,
                *line,
                &symbol_refs,
                &normalized,
                &mut diagnostics,
            );
        }
    }
    diagnostics
        .sort_by_key(|diagnostic| (diagnostic.line, diagnostic.rule, diagnostic.message.clone()));
    diagnostics
}

fn compile_diagnostic(error: &Error) -> LintDiagnostic {
    LintDiagnostic {
        line: error.line,
        column: error.column,
        rule: "compile-error",
        severity: Severity::Error,
        message: error.message.clone(),
        fix: None,
    }
}

fn ignored_name(name: &str) -> bool {
    name == "_" || name.starts_with('_')
}

fn collect_top_level(
    statements: &[Stmt],
    declarations: &mut Declarations,
    top_refs: &mut HashSet<String>,
    symbol_refs: &mut HashSet<String>,
) {
    for statement in statements {
        match &statement.kind {
            StmtKind::Func { name, .. } => {
                declarations
                    .functions
                    .entry(name.clone())
                    .or_insert((statement.line, false));
            }
            StmtKind::Export { declaration } => {
                if let StmtKind::Func { name, .. } = &declaration.kind {
                    declarations
                        .functions
                        .entry(name.clone())
                        .or_insert((statement.line, true));
                }
            }
            StmtKind::RecordDecl { name, .. } | StmtKind::EnumDecl { name, .. } => {
                declarations
                    .types
                    .entry(name.clone())
                    .or_insert(statement.line);
            }
            StmtKind::Let { name, op, value } => {
                if *op == AssignOp::Plain {
                    declarations
                        .variables
                        .entry(name.clone())
                        .or_insert(statement.line);
                } else {
                    top_refs.insert(name.clone());
                }
                collect_top_expr_refs(value, top_refs, symbol_refs);
            }
            StmtKind::PathDecl { name, value }
            | StmtKind::Const { name, value }
            | StmtKind::ConstPath { name, value } => {
                declarations
                    .variables
                    .entry(name.clone())
                    .or_insert(statement.line);
                collect_top_expr_refs(value, top_refs, symbol_refs);
            }
            StmtKind::DictDecl { name, items } | StmtKind::ListDecl { name, items } => {
                declarations
                    .variables
                    .entry(name.clone())
                    .or_insert(statement.line);
                for item in items {
                    collect_top_expr_refs(item, top_refs, symbol_refs);
                }
            }
            StmtKind::KeyedDictDecl { name, entries } => {
                declarations
                    .variables
                    .entry(name.clone())
                    .or_insert(statement.line);
                for (key, value) in entries {
                    collect_top_expr_refs(key, top_refs, symbol_refs);
                    collect_top_expr_refs(value, top_refs, symbol_refs);
                }
            }
            StmtKind::IndexSet { base, index, value } => {
                collect_top_expr_refs(base, top_refs, symbol_refs);
                collect_top_expr_refs(index, top_refs, symbol_refs);
                collect_top_expr_refs(value, top_refs, symbol_refs);
            }
            StmtKind::FieldSet {
                receiver, value, ..
            } => {
                collect_top_expr_refs(receiver, top_refs, symbol_refs);
                collect_top_expr_refs(value, top_refs, symbol_refs);
            }
            StmtKind::If {
                branches,
                else_body,
            } => {
                for (condition, body) in branches {
                    collect_top_expr_refs(condition, top_refs, symbol_refs);
                    collect_top_level(body, declarations, top_refs, symbol_refs);
                }
                if let Some(body) = else_body {
                    collect_top_level(body, declarations, top_refs, symbol_refs);
                }
            }
            StmtKind::While { condition, body } => {
                collect_top_expr_refs(condition, top_refs, symbol_refs);
                collect_top_level(body, declarations, top_refs, symbol_refs);
            }
            StmtKind::For {
                name,
                iterable,
                body,
            } => {
                declarations
                    .variables
                    .entry(name.clone())
                    .or_insert(statement.line);
                collect_top_expr_refs(iterable, top_refs, symbol_refs);
                collect_top_level(body, declarations, top_refs, symbol_refs);
            }
            StmtKind::Match { subject, cases } => {
                collect_top_expr_refs(subject, top_refs, symbol_refs);
                for case in cases {
                    collect_symbol_pattern_refs(&case.patterns, symbol_refs);
                    collect_top_level(&case.body, declarations, top_refs, symbol_refs);
                }
            }
            StmtKind::Return(value) => {
                if let Some(value) = value {
                    collect_top_expr_refs(value, top_refs, symbol_refs);
                }
            }
            StmtKind::SuppressBlock(body) => {
                collect_top_level(body, declarations, top_refs, symbol_refs);
            }
            StmtKind::TryCatch {
                try_body,
                catch_name,
                catch_body,
            } => {
                collect_top_level(try_body, declarations, top_refs, symbol_refs);
                declarations
                    .variables
                    .entry(catch_name.clone())
                    .or_insert(statement.line);
                collect_top_level(catch_body, declarations, top_refs, symbol_refs);
            }
            StmtKind::Expr(expr) => collect_top_expr_refs(expr, top_refs, symbol_refs),
            StmtKind::Global(_)
            | StmtKind::Import { .. }
            | StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Pass
            | StmtKind::Stop => {}
        }
    }
}

fn collect_symbol_pattern_refs(patterns: &[Pattern], symbol_refs: &mut HashSet<String>) {
    for pattern in patterns {
        if let Pattern::Enum { name, .. } = pattern {
            symbol_refs.insert(name.clone());
        }
    }
}

fn collect_top_expr_refs(
    expr: &Expr,
    top_refs: &mut HashSet<String>,
    symbol_refs: &mut HashSet<String>,
) {
    let mut names = HashSet::new();
    collect_expr_names(expr, &mut names);
    for name in names {
        top_refs.insert(name.clone());
        symbol_refs.insert(name);
    }
}

fn collect_expr_names(expr: &Expr, names: &mut HashSet<String>) {
    match &expr.kind {
        ExprKind::Var(name) => {
            names.insert(name.clone());
        }
        ExprKind::Call { name, args } => {
            names.insert(name.clone());
            for arg in args {
                collect_expr_names(&arg.value, names);
            }
        }
        ExprKind::List(items) => {
            for item in items {
                collect_expr_names(item, names);
            }
        }
        ExprKind::KeyedList(entries) => {
            for (key, value) in entries {
                collect_expr_names(key, names);
                collect_expr_names(value, names);
            }
        }
        ExprKind::Index { base, index } => {
            collect_expr_names(base, names);
            collect_expr_names(index, names);
        }
        ExprKind::FieldGet { receiver, .. } => collect_expr_names(receiver, names),
        ExprKind::MethodCall { receiver, args, .. } => {
            collect_expr_names(receiver, names);
            for arg in args {
                collect_expr_names(arg, names);
            }
        }
        ExprKind::CallValue { value, args } => {
            collect_expr_names(value, names);
            for arg in args {
                collect_expr_names(&arg.value, names);
            }
        }
        ExprKind::Round { value, .. } => collect_expr_names(value, names),
        ExprKind::Unary { value, .. } => collect_expr_names(value, names),
        ExprKind::Binary { left, right, .. } => {
            collect_expr_names(left, names);
            collect_expr_names(right, names);
        }
        ExprKind::Number(_) | ExprKind::Text(_) | ExprKind::Bool(_) | ExprKind::Null => {}
    }
}

fn collect_global_names(body: &[Stmt], names: &mut HashMap<String, u32>) {
    for statement in body {
        match &statement.kind {
            StmtKind::Global(declared) => {
                for name in declared {
                    names.entry(name.clone()).or_insert(statement.line);
                }
            }
            StmtKind::If {
                branches,
                else_body,
            } => {
                for (_, branch) in branches {
                    collect_global_names(branch, names);
                }
                if let Some(body) = else_body {
                    collect_global_names(body, names);
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::SuppressBlock(body) => collect_global_names(body, names),
            StmtKind::Match { cases, .. } => {
                for case in cases {
                    collect_global_names(&case.body, names);
                }
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                ..
            } => {
                collect_global_names(try_body, names);
                collect_global_names(catch_body, names);
            }
            StmtKind::Export { declaration } => {
                if let StmtKind::Func { body, .. } = &declaration.kind {
                    collect_global_names(body, names);
                }
            }
            StmtKind::Func { .. } => {}
            _ => {}
        }
    }
}

fn collect_local_declarations(
    body: &[Stmt],
    globals: &HashSet<String>,
    locals: &mut HashMap<String, LocalDecl>,
) {
    for statement in body {
        match &statement.kind {
            StmtKind::Let { name, op, .. } => {
                if *op == AssignOp::Plain && !globals.contains(name) {
                    locals.entry(name.clone()).or_insert(LocalDecl {
                        line: statement.line,
                        parameter: false,
                    });
                }
            }
            StmtKind::PathDecl { name, .. }
            | StmtKind::Const { name, .. }
            | StmtKind::ConstPath { name, .. }
            | StmtKind::DictDecl { name, .. }
            | StmtKind::KeyedDictDecl { name, .. }
            | StmtKind::ListDecl { name, .. } => {
                if !globals.contains(name) {
                    locals.entry(name.clone()).or_insert(LocalDecl {
                        line: statement.line,
                        parameter: false,
                    });
                }
            }
            StmtKind::For { name, body, .. } => {
                if !globals.contains(name) {
                    locals.entry(name.clone()).or_insert(LocalDecl {
                        line: statement.line,
                        parameter: false,
                    });
                }
                collect_local_declarations(body, globals, locals);
            }
            StmtKind::If {
                branches,
                else_body,
            } => {
                for (_, branch) in branches {
                    collect_local_declarations(branch, globals, locals);
                }
                if let Some(body) = else_body {
                    collect_local_declarations(body, globals, locals);
                }
            }
            StmtKind::While { body, .. } | StmtKind::SuppressBlock(body) => {
                collect_local_declarations(body, globals, locals);
            }
            StmtKind::Match { cases, .. } => {
                for case in cases {
                    collect_local_declarations(&case.body, globals, locals);
                }
            }
            StmtKind::TryCatch {
                try_body,
                catch_name,
                catch_body,
            } => {
                collect_local_declarations(try_body, globals, locals);
                locals.entry(catch_name.clone()).or_insert(LocalDecl {
                    line: statement.line,
                    parameter: false,
                });
                collect_local_declarations(catch_body, globals, locals);
            }
            StmtKind::Export { declaration } => {
                if let StmtKind::Func { body, .. } = &declaration.kind {
                    collect_local_declarations(body, globals, locals);
                }
            }
            StmtKind::Return(_) | StmtKind::Expr(_) | StmtKind::Func { .. } => {}
            StmtKind::Global(_)
            | StmtKind::Import { .. }
            | StmtKind::RecordDecl { .. }
            | StmtKind::EnumDecl { .. }
            | StmtKind::IndexSet { .. }
            | StmtKind::FieldSet { .. }
            | StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Pass
            | StmtKind::Stop => {}
        }
    }
}

#[derive(Default)]
struct FunctionUses {
    names: HashSet<String>,
    global_targets: HashSet<String>,
    symbol_refs: HashSet<String>,
}

fn collect_function_uses(body: &[Stmt], globals: &HashSet<String>, uses: &mut FunctionUses) {
    for statement in body {
        match &statement.kind {
            StmtKind::Let { name, op, value } => {
                if globals.contains(name) {
                    uses.global_targets.insert(name.clone());
                }
                if *op != AssignOp::Plain {
                    uses.names.insert(name.clone());
                }
                collect_expr_names(value, &mut uses.names);
            }
            StmtKind::PathDecl { name, value }
            | StmtKind::Const { name, value }
            | StmtKind::ConstPath { name, value } => {
                if globals.contains(name) {
                    uses.global_targets.insert(name.clone());
                }
                collect_expr_names(value, &mut uses.names);
            }
            StmtKind::DictDecl { name, items } | StmtKind::ListDecl { name, items } => {
                if globals.contains(name) {
                    uses.global_targets.insert(name.clone());
                }
                for item in items {
                    collect_expr_names(item, &mut uses.names);
                }
            }
            StmtKind::KeyedDictDecl { name, entries } => {
                if globals.contains(name) {
                    uses.global_targets.insert(name.clone());
                }
                for (key, value) in entries {
                    collect_expr_names(key, &mut uses.names);
                    collect_expr_names(value, &mut uses.names);
                }
            }
            StmtKind::IndexSet { base, index, value } => {
                collect_expr_names(base, &mut uses.names);
                collect_expr_names(index, &mut uses.names);
                collect_expr_names(value, &mut uses.names);
            }
            StmtKind::FieldSet {
                receiver, value, ..
            } => {
                collect_expr_names(receiver, &mut uses.names);
                collect_expr_names(value, &mut uses.names);
            }
            StmtKind::If {
                branches,
                else_body,
            } => {
                for (condition, branch) in branches {
                    collect_expr_names(condition, &mut uses.names);
                    collect_function_uses(branch, globals, uses);
                }
                if let Some(body) = else_body {
                    collect_function_uses(body, globals, uses);
                }
            }
            StmtKind::While { condition, body } => {
                collect_expr_names(condition, &mut uses.names);
                collect_function_uses(body, globals, uses);
            }
            StmtKind::For {
                name,
                iterable,
                body,
            } => {
                if globals.contains(name) {
                    uses.global_targets.insert(name.clone());
                }
                collect_expr_names(iterable, &mut uses.names);
                collect_function_uses(body, globals, uses);
            }
            StmtKind::Match { subject, cases } => {
                collect_expr_names(subject, &mut uses.names);
                for case in cases {
                    collect_symbol_pattern_refs(&case.patterns, &mut uses.symbol_refs);
                    collect_function_uses(&case.body, globals, uses);
                }
            }
            StmtKind::Return(value) => {
                if let Some(value) = value {
                    collect_expr_names(value, &mut uses.names);
                }
            }
            StmtKind::SuppressBlock(body) => collect_function_uses(body, globals, uses),
            StmtKind::TryCatch {
                try_body,
                catch_body,
                ..
            } => {
                collect_function_uses(try_body, globals, uses);
                collect_function_uses(catch_body, globals, uses);
            }
            StmtKind::Expr(expr) => collect_expr_names(expr, &mut uses.names),
            StmtKind::Export { declaration } => {
                if let StmtKind::Func { body, .. } = &declaration.kind {
                    collect_function_uses(body, globals, uses);
                }
            }
            StmtKind::Global(_)
            | StmtKind::Import { .. }
            | StmtKind::RecordDecl { .. }
            | StmtKind::EnumDecl { .. }
            | StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Pass
            | StmtKind::Stop
            | StmtKind::Func { .. } => {}
        }
    }
}

fn analyze_function(
    line: u32,
    params: &[Param],
    body: &[Stmt],
    top_refs: &mut HashSet<String>,
    symbol_refs: &mut HashSet<String>,
    diagnostics: &mut Vec<LintDiagnostic>,
) {
    let mut global_lines = HashMap::new();
    collect_global_names(body, &mut global_lines);
    let globals: HashSet<String> = global_lines.keys().cloned().collect();
    let mut locals: HashMap<String, LocalDecl> = HashMap::new();
    for param in params {
        locals.insert(
            param.name.clone(),
            LocalDecl {
                line,
                parameter: true,
            },
        );
    }
    collect_local_declarations(body, &globals, &mut locals);
    let mut default_names = HashSet::new();
    for param in params {
        if let Some(default) = &param.default {
            collect_expr_names(default, &mut default_names);
        }
    }
    let mut uses = FunctionUses::default();
    collect_function_uses(body, &globals, &mut uses);
    symbol_refs.extend(uses.symbol_refs.iter().cloned());
    let mut local_reads = HashSet::new();
    let mut global_uses = uses.global_targets.clone();
    for name in &uses.names {
        if locals.contains_key(name) {
            local_reads.insert(name.clone());
        } else {
            top_refs.insert(name.clone());
            symbol_refs.insert(name.clone());
            if globals.contains(name) {
                global_uses.insert(name.clone());
            }
        }
    }
    for name in &default_names {
        top_refs.insert(name.clone());
        symbol_refs.insert(name.clone());
        if globals.contains(name) {
            global_uses.insert(name.clone());
        }
    }
    for name in &uses.global_targets {
        top_refs.insert(name.clone());
    }
    for (name, declaration) in &locals {
        if ignored_name(name) || local_reads.contains(name) {
            continue;
        }
        if declaration.parameter {
            diagnostics.push(LintDiagnostic::warning(
                declaration.line,
                "unused-parameter",
                format!("The parameter `{name}` is never used."),
            ));
        } else {
            diagnostics.push(LintDiagnostic::warning(
                declaration.line,
                "unused-variable",
                format!("`{name}` is declared in this function but never used."),
            ));
        }
    }
    for (name, global_line) in &global_lines {
        if ignored_name(name) || global_uses.contains(name) {
            continue;
        }
        diagnostics.push(LintDiagnostic::warning(
            *global_line,
            "unused-global",
            format!("`{name}` is declared `global` but never used in this function."),
        ));
    }
}

fn check_statement(statement: &Stmt, diagnostics: &mut Vec<LintDiagnostic>) {
    match &statement.kind {
        StmtKind::Func { body, .. } => check_block(body, diagnostics),
        StmtKind::Export { declaration } => match &declaration.kind {
            StmtKind::Func { body, .. } => check_block(body, diagnostics),
            _ => check_statement(declaration, diagnostics),
        },
        StmtKind::Let { name, op, value } => {
            if *op == AssignOp::Plain {
                if let ExprKind::Var(value_name) = &value.kind {
                    if value_name == name && !ignored_name(name) {
                        diagnostics.push(LintDiagnostic::warning(
                            statement.line,
                            "self-assignment",
                            format!("`let {name} = {name};` assigns `{name}` to itself."),
                        ));
                    }
                }
            }
        }
        StmtKind::If {
            branches,
            else_body,
        } => {
            for (_, body) in branches {
                check_block(body, diagnostics);
            }
            if let Some(body) = else_body {
                check_block(body, diagnostics);
            }
        }
        StmtKind::While { body, .. } | StmtKind::For { body, .. } => {
            check_block(body, diagnostics);
        }
        StmtKind::Match { cases, .. } => {
            for case in cases {
                check_block(&case.body, diagnostics);
            }
        }
        StmtKind::SuppressBlock(body) => check_block(body, diagnostics),
        StmtKind::TryCatch {
            try_body,
            catch_body,
            ..
        } => {
            check_block(try_body, diagnostics);
            check_block(catch_body, diagnostics);
        }
        StmtKind::Global(_)
        | StmtKind::PathDecl { .. }
        | StmtKind::DictDecl { .. }
        | StmtKind::ListDecl { .. }
        | StmtKind::KeyedDictDecl { .. }
        | StmtKind::Const { .. }
        | StmtKind::ConstPath { .. }
        | StmtKind::IndexSet { .. }
        | StmtKind::FieldSet { .. }
        | StmtKind::Return(_)
        | StmtKind::Break
        | StmtKind::Continue
        | StmtKind::Pass
        | StmtKind::Stop
        | StmtKind::Import { .. }
        | StmtKind::RecordDecl { .. }
        | StmtKind::EnumDecl { .. }
        | StmtKind::Expr(_) => {}
    }
}

fn check_block(body: &[Stmt], diagnostics: &mut Vec<LintDiagnostic>) {
    if body.len() == 1 && matches!(body[0].kind, StmtKind::Pass) {
        diagnostics.push(LintDiagnostic::warning(
            body[0].line,
            "empty-block",
            "This block only contains `pass` and does nothing.",
        ));
    }
    let mut terminator: Option<u32> = None;
    for statement in body {
        if let Some(line) = terminator {
            diagnostics.push(LintDiagnostic::warning(
                statement.line,
                "unreachable-code",
                format!(
                    "This statement can never run because the statement on line {line} already leaves this block."
                ),
            ));
            break;
        }
        if matches!(
            statement.kind,
            StmtKind::Return(_) | StmtKind::Break | StmtKind::Continue | StmtKind::Stop
        ) {
            terminator = Some(statement.line);
        }
        check_statement(statement, diagnostics);
    }
}

fn check_import(
    file: &Path,
    import_path: &str,
    line: u32,
    symbol_refs: &HashSet<String>,
    source: &str,
    diagnostics: &mut Vec<LintDiagnostic>,
) {
    let base = file.parent().unwrap_or_else(|| Path::new("."));
    let module_path = base.join(import_path);
    let Ok(module_source) = fs::read_to_string(&module_path) else {
        return;
    };
    let normalized = normalize_source(&module_source);
    let Ok(statements) = lex(&normalized).and_then(parse) else {
        return;
    };
    let mut exported = Vec::new();
    for statement in &statements {
        if let StmtKind::Export { declaration } = &statement.kind {
            if let StmtKind::Func { name, .. } = &declaration.kind {
                exported.push(name.clone());
            }
        }
    }
    if exported.iter().any(|name| symbol_refs.contains(name)) {
        return;
    }
    let message = if exported.is_empty() {
        format!("`import \"{import_path}\";` imports a module that exports no functions.")
    } else {
        format!(
            "`import \"{import_path}\";` imports {} but this file never uses {}.",
            exported.join(", "),
            if exported.len() == 1 { "it" } else { "them" }
        )
    };
    let mut diagnostic = LintDiagnostic::warning(line, "unused-import", message);
    if let Some(fix) = remove_line_fix(source, line) {
        diagnostic = diagnostic.with_fix(fix);
    }
    diagnostics.push(diagnostic);
}

fn remove_line_fix(source: &str, line: u32) -> Option<Fix> {
    if line == 0 || source.lines().count() < line as usize {
        return None;
    }
    Some(Fix {
        line_start: line,
        line_end: line,
        replacement: String::new(),
    })
}

fn apply_fixes(source: &str, diagnostics: &[LintDiagnostic]) -> (String, usize) {
    let mut fixes: Vec<&Fix> = diagnostics
        .iter()
        .filter_map(|diagnostic| diagnostic.fix.as_ref())
        .collect();
    fixes.sort_by_key(|fix| std::cmp::Reverse(fix.line_start));
    let mut lines: Vec<String> = source.split_inclusive('\n').map(str::to_string).collect();
    let mut applied = 0usize;
    let mut last_start = u32::MAX;
    for fix in fixes {
        if fix.line_end >= last_start {
            continue;
        }
        if fix.line_start == 0 || fix.line_end < fix.line_start {
            continue;
        }
        let start = fix.line_start as usize - 1;
        if start >= lines.len() {
            continue;
        }
        let end = (fix.line_end as usize).min(lines.len());
        let replacement: Vec<String> = if fix.replacement.is_empty() {
            Vec::new()
        } else {
            fix.replacement
                .split_inclusive('\n')
                .map(str::to_string)
                .collect()
        };
        lines.splice(start..end, replacement);
        applied += 1;
        last_start = fix.line_start;
    }
    (lines.concat(), applied)
}

pub fn collect_files(targets: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for target in targets {
        if target.is_dir() {
            collect_trtl(target, &mut files)?;
        } else {
            files.push(target.clone());
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

fn collect_trtl(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(directory).map_err(|error| {
        format!(
            "Oops! I couldn't read the folder `{}`: {error}",
            directory.display()
        )
    })?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!(
                "Oops! I couldn't read the folder `{}`: {error}",
                directory.display()
            )
        })?;
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("Oops! I couldn't inspect `{}`: {error}", path.display()))?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            if name.starts_with('.') || name == "target" {
                continue;
            }
            collect_trtl(&path, files)?;
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("trtl") {
            let hidden = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with('.'));
            if !hidden {
                files.push(path);
            }
        }
    }
    Ok(())
}

pub fn lint_command(args: &[String]) -> Result<i32, String> {
    let mut json = false;
    let mut fix = false;
    let mut targets = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--fix" => fix = true,
            value if value.starts_with('-') => {
                return Err(format!(
                    "Oops! I don't know the lint option `{value}`.\nUse `turtly lint [--json] [--fix] <file.trtl|folder>...`."
                ))
            }
            value => targets.push(PathBuf::from(value)),
        }
    }
    if targets.is_empty() {
        return Err(
            "Oops! Which file or folder should I lint?\nTry `turtly lint main.trtl`.".to_string(),
        );
    }
    let mut files = Vec::new();
    for target in &targets {
        if target.is_dir() {
            files.extend(collect_files(std::slice::from_ref(target))?);
        } else {
            let source = fs::read_to_string(target).map_err(|error| {
                format!("Oops! I couldn't read `{}`: {error}", target.display())
            })?;
            if target.extension().and_then(|extension| extension.to_str()) != Some("trtl") {
                return Err(format!(
                    "Oops! Turtly programs must end in `.trtl`, but `{}` does not.",
                    target.display()
                ));
            }
            let _ = source;
            files.push(target.clone());
        }
    }
    files.sort();
    files.dedup();
    if files.is_empty() {
        return Err("Oops! I couldn't find any `.trtl` files to lint.".to_string());
    }

    let mut results: Vec<(PathBuf, Vec<LintDiagnostic>)> = Vec::new();
    let mut total_fixed = 0usize;
    let mut total_warnings = 0usize;
    let mut total_errors = 0usize;
    let mut clean_files = 0usize;

    for file in &files {
        let source = fs::read_to_string(file)
            .map_err(|error| format!("Oops! I couldn't read `{}`: {error}", file.display()))?;
        let mut diagnostics = lint_source(file, &source);
        if fix {
            let (updated, applied) = apply_fixes(&source, &diagnostics);
            if applied > 0 {
                fs::write(file, &updated).map_err(|error| {
                    format!("Oops! I couldn't write `{}`: {error}", file.display())
                })?;
                total_fixed += applied;
                diagnostics = lint_source(file, &updated);
            }
        }
        for diagnostic in &diagnostics {
            match diagnostic.severity {
                Severity::Warning => total_warnings += 1,
                Severity::Error => total_errors += 1,
            }
        }
        if diagnostics.is_empty() {
            clean_files += 1;
        }
        if !json {
            for diagnostic in &diagnostics {
                let fixable = if diagnostic.fix.is_some() {
                    " (fixable with --fix)"
                } else {
                    ""
                };
                match diagnostic.column {
                    Some(column) => println!(
                        "{}[{}] {}:{}:{}: {}{}",
                        diagnostic.severity.name(),
                        diagnostic.rule,
                        file.display(),
                        diagnostic.line,
                        column,
                        diagnostic.message,
                        fixable
                    ),
                    None => println!(
                        "{}[{}] {}:{}: {}{}",
                        diagnostic.severity.name(),
                        diagnostic.rule,
                        file.display(),
                        diagnostic.line,
                        diagnostic.message,
                        fixable
                    ),
                }
            }
        }
        results.push((file.clone(), diagnostics));
    }

    let ok = total_warnings == 0 && total_errors == 0;
    if json {
        let mut files_json = Vec::new();
        for (file, diagnostics) in &results {
            let diagnostics_json = diagnostics
                .iter()
                .map(|diagnostic| {
                    Json::object(vec![
                        ("rule", Json::string(diagnostic.rule)),
                        ("severity", Json::string(diagnostic.severity.name())),
                        ("line", Json::Int(diagnostic.line as i64)),
                        (
                            "column",
                            diagnostic
                                .column
                                .map(|column| Json::Int(column as i64))
                                .unwrap_or(Json::Null),
                        ),
                        ("message", Json::string(&diagnostic.message)),
                        ("fixable", Json::Bool(diagnostic.fix.is_some())),
                    ])
                })
                .collect();
            files_json.push(Json::object(vec![
                ("file", Json::string(file.to_string_lossy().to_string())),
                ("diagnostics", Json::Array(diagnostics_json)),
            ]));
        }
        let output = Json::object(vec![
            ("ok", Json::Bool(ok)),
            ("fixed", Json::Int(total_fixed as i64)),
            ("warnings", Json::Int(total_warnings as i64)),
            ("errors", Json::Int(total_errors as i64)),
            ("files", Json::Array(files_json)),
        ]);
        println!("{}", output.render());
    } else {
        if total_fixed > 0 {
            println!(
                "Fixed {total_fixed} issue{}.",
                if total_fixed == 1 { "" } else { "s" }
            );
        }
        if ok {
            println!(
                "lint: clean in {} file{}.",
                files.len(),
                if files.len() == 1 { "" } else { "s" }
            );
        } else {
            println!(
                "lint: {} warning{}, {} error{} in {} file{} ({} clean).",
                total_warnings,
                if total_warnings == 1 { "" } else { "s" },
                total_errors,
                if total_errors == 1 { "" } else { "s" },
                files.len(),
                if files.len() == 1 { "" } else { "s" },
                clean_files
            );
        }
    }
    if ok {
        Ok(0)
    } else {
        Ok(1)
    }
}
