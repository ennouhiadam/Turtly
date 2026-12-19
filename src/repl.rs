use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::PathBuf;

use crate::ast::StmtKind;
use crate::compiler::{compile_statements, CompileOptions};
use crate::error::{Error, ErrorKind};
use crate::lexer::{lex, normalize_source};
use crate::parser::parse;
use crate::value::Value;
use crate::vm::{RunConfig, Vm};

const HISTORY_DIR: &str = "turtly";
const HISTORY_FILE: &str = "repl_history";

pub fn repl() -> Result<i32, String> {
    let history = history_path();
    let mut history_lines = read_history(&history);
    let mut session = Session::new();

    let terminal = io::stdin().is_terminal();
    if terminal {
        banner();
    }

    let mut stdin = io::stdin().lock();
    loop {
        let prompt = if session.pending.is_empty() {
            "turtly> "
        } else {
            "   ...> "
        };
        if terminal {
            print!("{prompt}");
            io::stdout()
                .flush()
                .map_err(|error| format!("Oops! I couldn't flush the prompt: {error}"))?;
        }

        let mut input = String::new();
        let read = stdin
            .read_line(&mut input)
            .map_err(|error| format!("Oops! I couldn't read the line: {error}"))?;
        if read == 0 {
            break;
        }
        while input.ends_with('\n') || input.ends_with('\r') {
            input.pop();
        }

        if session.pending.is_empty() {
            match input.trim() {
                "" => continue,
                ":exit" | ":quit" | ":q" => break,
                ":help" | ":h" => {
                    help_text();
                    continue;
                }
                _ => {}
            }
        }
        session.pending.push_str(&input);
        session.pending.push('\n');

        match session.step() {
            Ok(StepResult::Value(value)) => {
                println!("{}", value.display());
                record_history(&mut history_lines, &input);
            }
            Ok(StepResult::Done) => {
                record_history(&mut history_lines, &input);
            }
            Ok(StepResult::Incomplete) => continue,
            Ok(StepResult::Empty) => {}
            Err(error) => {
                eprint!("{error}");
                session.clear_pending();
            }
        }
    }

    if !history_lines.is_empty() {
        write_history(&history, &history_lines)?;
    }
    Ok(0)
}

struct Session {
    source: String,
    line_count: u32,
    pending: String,
    globals: HashMap<String, Value>,
    accumulated: Vec<crate::ast::Stmt>,
}

enum StepResult {
    Value(Value),
    Done,
    Incomplete,
    Empty,
}

impl Session {
    fn new() -> Self {
        Self {
            source: String::new(),
            line_count: 0,
            pending: String::new(),
            globals: HashMap::new(),
            accumulated: Vec::new(),
        }
    }

    fn clear_pending(&mut self) {
        self.pending.clear();
    }

    fn step(&mut self) -> Result<StepResult, Error> {
        let text = normalize_source(&self.pending);
        if text.trim().is_empty() {
            self.pending.clear();
            return Ok(StepResult::Empty);
        }

        let tokens = lex(&text)?;
        let statements = match parse(tokens) {
            Ok(statements) => statements,
            Err(error) if is_incomplete(&error) => return Ok(StepResult::Incomplete),
            Err(error) => return Err(error),
        };

        let bare_expression =
            statements.len() == 1 && matches!(statements[0].kind, StmtKind::Expr(_));
        self.pending.clear();

        let mut statements = statements;
        if bare_expression {
            let expr = match &statements[0].kind {
                StmtKind::Expr(expr) => expr.clone(),
                _ => unreachable!("checked expression"),
            };
            let line = statements[0].line;
            statements.clear();
            statements.push(crate::ast::Stmt::new(
                StmtKind::Let {
                    name: "_".to_string(),
                    op: crate::ast::AssignOp::Plain,
                    value: expr,
                },
                line,
            ));
        }

        let start = self.line_count + 1;
        for stmt in &mut statements {
            stmt.line += self.line_count;
        }
        self.accumulated.append(&mut statements);

        self.source.push_str(&text);
        if !self.source.ends_with('\n') {
            self.source.push('\n');
        }
        self.line_count += text.matches('\n').count() as u32;

        let program = compile_statements(
            &self.source,
            self.accumulated.clone(),
            CompileOptions {
                source_path: None,
                start_line: Some(start),
            },
        )?;

        let mut repl_host = ReplHost::new();
        let show_suppressed = env::var("TURTLY_SHOW_SUPPRESSED").as_deref() == Ok("1");
        let mut vm = Vm::new(program, &mut repl_host, RunConfig { show_suppressed });
        let mut seeded = Vec::new();
        for name in &vm.program().global_names {
            let value = self.globals.get(name).cloned().unwrap_or(Value::Uninit);
            seeded.push(value);
        }
        vm.set_globals(seeded);
        vm.run()?;
        let names = vm.program().global_names.clone();
        for (index, name) in names.iter().enumerate() {
            if let Some(value) = vm.globals().get(index) {
                if !matches!(value, Value::Uninit) {
                    self.globals.insert(name.clone(), value.clone());
                }
            }
        }

        if bare_expression {
            let value = vm
                .global_value("_")
                .filter(|value| !matches!(value, Value::Uninit))
                .unwrap_or(Value::Null);
            return Ok(StepResult::Value(value));
        }
        Ok(StepResult::Done)
    }
}

fn is_incomplete(error: &Error) -> bool {
    error.kind == ErrorKind::Parse
        && (error.message.contains("the end of the file")
            || error.message.contains("This block is empty")
            || error.message.contains("hasn't closed properly")
            || error.message.contains("I expected a new line"))
}

fn record_history(lines: &mut Vec<String>, input: &str) {
    let trimmed = input.trim();
    if !trimmed.is_empty() && !trimmed.starts_with(':') {
        lines.push(trimmed.to_string());
    }
}

fn history_path() -> PathBuf {
    let mut dir = env::var_os("TURTLY_REPL_HISTORY")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let base = env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share")
                });
            base.join(HISTORY_DIR)
        });
    dir.push(HISTORY_FILE);
    dir
}

fn read_history(path: &PathBuf) -> Vec<String> {
    fs::read_to_string(path)
        .map(|text| {
            text.lines()
                .map(|line| line.trim_end_matches('\r').to_string())
                .filter(|line| !line.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn write_history(path: &PathBuf, lines: &[String]) -> Result<(), String> {
    let mut seen = HashSet::new();
    let mut ordered: Vec<&str> = Vec::new();
    for line in lines.iter().rev() {
        if seen.insert(line.as_str()) {
            ordered.push(line.as_str());
        }
        if seen.len() >= 1000 {
            break;
        }
    }
    ordered.reverse();
    let text = ordered.join("\n");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("I couldn't create `{}`: {error}", parent.display()))?;
    }
    fs::write(path, format!("{text}\n")).map_err(|error| {
        format!(
            "I couldn't write the REPL history to `{}`: {error}",
            path.display()
        )
    })
}

fn banner() {
    println!(
        "Turtly {} — friendly programs for desktop apps and 2D games",
        crate::cli::VERSION
    );
    println!("Type :help for help, :exit to leave.");
}

fn help_text() {
    println!("Type a Turtly statement or expression and press Enter to run it.");
    println!("Expressions print their value. `_` holds the last expression's value.");
    println!("Commands: :exit  leave the REPL   :help  show this help");
    println!("A block that needs more lines continues with `...>` until the block is complete.");
    println!("History is saved between sessions in `~/.local/share/turtly/repl_history`.");
}

struct ReplHost;

impl ReplHost {
    fn new() -> Self {
        Self
    }
}

impl crate::host::Host for ReplHost {
    fn write(&mut self, text: &str) -> Result<(), String> {
        let mut out = io::stdout().lock();
        out.write_all(text.as_bytes())
            .map_err(|error| error.to_string())?;
        out.flush().map_err(|error| error.to_string())
    }

    fn read_line(&mut self, _prompt: &str) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn write_stderr(&mut self, text: &str) -> Result<(), String> {
        let mut err = io::stderr().lock();
        err.write_all(text.as_bytes())
            .map_err(|error| error.to_string())?;
        err.flush().map_err(|error| error.to_string())
    }
}
