use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::bytecode::Program;
use crate::compiler::{compile_file, compile_with_options, CompileOptions};
use crate::host::{Host, InMemoryHost};
use crate::json::Json;
use crate::value::{DictEntries, Value};
use crate::vm::{DebugAction, DebugOutcome, DebugStopReason, RunConfig, Vm};

pub fn dap_command(args: &[String]) -> Result<i32, String> {
    for arg in args {
        match arg.as_str() {
            "--stdio" => {}
            other => {
                return Err(format!(
                    "Oops! I don't know the dap option `{other}`.\nUse `turtly dap --stdio`."
                ))
            }
        }
    }
    let connection = Rc::new(RefCell::new(DapConnection::new()));
    let mut session = DapSession::new(connection);
    session.serve()
}

struct DapConnection {
    reader: BufReader<io::Stdin>,
    writer: io::Stdout,
    next_seq: i64,
}

impl DapConnection {
    fn new() -> Self {
        Self {
            reader: BufReader::new(io::stdin()),
            writer: io::stdout(),
            next_seq: 1,
        }
    }

    fn read_message(&mut self) -> Result<Option<Json>, String> {
        let mut content_length: Option<usize> = None;
        loop {
            let mut line = String::new();
            let read = self.reader.read_line(&mut line).map_err(|error| {
                format!("Oops! I couldn't read a debug protocol message: {error}")
            })?;
            if read == 0 {
                if content_length.is_none() {
                    return Ok(None);
                }
                return Err("Oops! The debug protocol message ended in its headers.".to_string());
            }
            let header = line.trim_end_matches(['\r', '\n']);
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                if name.trim().eq_ignore_ascii_case("content-length") {
                    let length = value.trim().parse::<usize>().map_err(|_| {
                        "Oops! The debug protocol Content-Length isn't a number.".to_string()
                    })?;
                    content_length = Some(length);
                }
            }
        }
        let length = content_length.ok_or_else(|| {
            "Oops! The debug protocol message is missing Content-Length.".to_string()
        })?;
        let mut body = vec![0u8; length];
        self.reader
            .read_exact(&mut body)
            .map_err(|error| format!("Oops! I couldn't read a debug protocol body: {error}"))?;
        let text = String::from_utf8(body)
            .map_err(|_| "Oops! A debug protocol body isn't valid UTF-8.".to_string())?;
        let message = Json::parse(&text)
            .map_err(|error| format!("Oops! A debug protocol body isn't valid JSON: {error}"))?;
        Ok(Some(message))
    }

    fn send(&mut self, mut fields: Vec<(&str, Json)>) -> Result<i64, String> {
        let seq = self.next_seq;
        self.next_seq += 1;
        fields.insert(0, ("seq", Json::Int(seq)));
        let message = Json::object(fields);
        let body = message.render();
        let frame = format!("Content-Length: {}\r\n\r\n{}", body.len(), body);
        self.writer
            .write_all(frame.as_bytes())
            .and_then(|()| self.writer.flush())
            .map_err(|error| format!("Oops! I couldn't write a debug protocol message: {error}"))?;
        Ok(seq)
    }

    fn response(
        &mut self,
        request_seq: i64,
        command: &str,
        success: bool,
        body: Option<Json>,
        message: Option<String>,
    ) -> Result<(), String> {
        let mut fields = vec![
            ("type", Json::string("response")),
            ("request_seq", Json::Int(request_seq)),
            ("success", Json::Bool(success)),
            ("command", Json::string(command)),
        ];
        if let Some(body) = body {
            fields.push(("body", body));
        }
        if let Some(message) = message {
            fields.push(("message", Json::string(message)));
        }
        self.send(fields)?;
        Ok(())
    }

    fn event(&mut self, event: &str, body: Json) -> Result<(), String> {
        self.send(vec![
            ("type", Json::string("event")),
            ("event", Json::string(event)),
            ("body", body),
        ])?;
        Ok(())
    }
}

struct DapHost {
    connection: Rc<RefCell<DapConnection>>,
}

impl DapHost {
    fn new(connection: Rc<RefCell<DapConnection>>) -> Self {
        Self { connection }
    }

    fn output_event(&self, category: &str, text: &str) -> Result<(), String> {
        let body = Json::object(vec![
            ("category", Json::string(category)),
            ("output", Json::string(text)),
        ]);
        self.connection.borrow_mut().event("output", body)
    }
}

impl Host for DapHost {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.output_event("stdout", text)
    }

    fn write_stderr(&mut self, text: &str) -> Result<(), String> {
        self.output_event("stderr", text)
    }

    fn read_line(&mut self, prompt: &str) -> Result<Option<String>, String> {
        if !prompt.is_empty() {
            self.write(prompt)?;
        }
        Ok(None)
    }

    fn file_create(
        &mut self,
        directory: &str,
        name: &str,
        contents: Option<&str>,
    ) -> Result<(), String> {
        crate::filesystem::file_create(directory, name, contents)
    }

    fn file_trash(&mut self, directory: &str, name: &str) -> Result<(), String> {
        crate::filesystem::file_trash(directory, name)
    }

    fn dir_list(&mut self, directory: &str) -> Result<Vec<String>, String> {
        crate::filesystem::dir_list(directory)
    }

    fn file_read(&mut self, file: &str) -> Result<String, String> {
        crate::filesystem::file_read(file)
    }

    fn file_write(&mut self, file: &str, contents: &str) -> Result<(), String> {
        crate::filesystem::file_write(file, contents)
    }
}

#[derive(Clone)]
enum VarContainer {
    Locals(usize),
    Globals,
    Value(Value),
}

enum PauseExit {
    Resume(DebugAction),
    Disconnect,
    Terminated,
}

struct DapSession {
    connection: Rc<RefCell<DapConnection>>,
    program_path: Option<PathBuf>,
    program: Option<Program>,
    stop_on_entry: bool,
    breakpoints: BTreeMap<PathBuf, Vec<u32>>,
    launched: bool,
    started: bool,
    terminated_sent: bool,
    exit_requested: bool,
    containers: HashMap<i64, VarContainer>,
    next_var_ref: i64,
}

impl DapSession {
    fn new(connection: Rc<RefCell<DapConnection>>) -> Self {
        Self {
            connection,
            program_path: None,
            program: None,
            stop_on_entry: false,
            breakpoints: BTreeMap::new(),
            launched: false,
            started: false,
            terminated_sent: false,
            exit_requested: false,
            containers: HashMap::new(),
            next_var_ref: 1,
        }
    }

    fn respond(
        &mut self,
        request_seq: i64,
        command: &str,
        success: bool,
        body: Option<Json>,
        message: Option<String>,
    ) -> Result<(), String> {
        self.connection
            .borrow_mut()
            .response(request_seq, command, success, body, message)
    }

    fn event(&mut self, event: &str, body: Json) -> Result<(), String> {
        self.connection.borrow_mut().event(event, body)
    }

    fn fail(
        &mut self,
        request_seq: i64,
        command: &str,
        message: impl Into<String>,
    ) -> Result<(), String> {
        self.respond(request_seq, command, false, None, Some(message.into()))
    }

    fn capabilities() -> Json {
        Json::object(vec![
            ("supportsConfigurationDoneRequest", Json::Bool(true)),
            ("supportsTerminateRequest", Json::Bool(true)),
            ("supportsEvaluateForHovers", Json::Bool(false)),
            ("supportsSetVariable", Json::Bool(false)),
            ("supportsConditionalBreakpoints", Json::Bool(false)),
            ("supportsHitConditionalBreakpoints", Json::Bool(false)),
            ("supportsRestartRequest", Json::Bool(false)),
            ("supportsStepBack", Json::Bool(false)),
            ("exceptionBreakpointFilters", Json::Array(Vec::new())),
        ])
    }

    fn serve(&mut self) -> Result<i32, String> {
        loop {
            let message = {
                let mut connection = self.connection.borrow_mut();
                connection.read_message()?
            };
            let Some(message) = message else {
                return Ok(0);
            };
            if message.get("type").and_then(Json::as_str) != Some("request") {
                continue;
            }
            let request_seq = message.get("seq").and_then(Json::as_i64).unwrap_or(0);
            let Some(command) = message.get("command").and_then(Json::as_str) else {
                continue;
            };
            let command = command.to_string();
            match command.as_str() {
                "initialize" => {
                    self.respond(
                        request_seq,
                        &command,
                        true,
                        Some(Self::capabilities()),
                        None,
                    )?;
                    self.event("initialized", Json::object(Vec::new()))?;
                }
                "launch" => self.handle_launch(request_seq, &message)?,
                "attach" => self.fail(
                    request_seq,
                    &command,
                    "Attaching to a running program isn't supported.",
                )?,
                "setBreakpoints" => {
                    self.handle_set_breakpoints(request_seq, &message, None)?;
                }
                "setExceptionBreakpoints" => {
                    self.respond(
                        request_seq,
                        &command,
                        true,
                        Some(Json::object(vec![("breakpoints", Json::Array(Vec::new()))])),
                        None,
                    )?;
                }
                "configurationDone" => {
                    if self.started {
                        self.respond(request_seq, &command, true, None, None)?;
                    } else if !self.launched || self.program.is_none() {
                        self.fail(request_seq, &command, "No program has been launched.")?;
                    } else {
                        self.respond(request_seq, &command, true, None, None)?;
                        self.started = true;
                        self.run_program()?;
                        if self.exit_requested {
                            return Ok(0);
                        }
                    }
                }
                "threads" => {
                    self.respond(
                        request_seq,
                        &command,
                        true,
                        Some(Self::threads_body()),
                        None,
                    )?;
                }
                "disconnect" => {
                    self.respond(request_seq, &command, true, None, None)?;
                    return Ok(0);
                }
                "terminate" => {
                    self.respond(request_seq, &command, true, None, None)?;
                    if !self.terminated_sent {
                        self.event("terminated", Json::object(Vec::new()))?;
                        self.terminated_sent = true;
                    }
                }
                "pause" => {
                    self.respond(request_seq, &command, true, None, None)?;
                }
                "source" => self.handle_source(request_seq, &message)?,
                "stackTrace" | "scopes" | "variables" | "evaluate" => {
                    self.fail(request_seq, &command, "The program isn't stopped.")?;
                }
                _ => self.fail(
                    request_seq,
                    &command,
                    format!("Unsupported debug request `{command}`."),
                )?,
            }
        }
    }

    fn threads_body() -> Json {
        Json::object(vec![(
            "threads",
            Json::Array(vec![Json::object(vec![
                ("id", Json::Int(1)),
                ("name", Json::string("main")),
            ])]),
        )])
    }

    fn handle_launch(&mut self, request_seq: i64, message: &Json) -> Result<(), String> {
        if self.launched {
            return self.fail(
                request_seq,
                "launch",
                "A program has already been launched.",
            );
        }
        let Some(arguments) = message.get("arguments") else {
            return self.fail(request_seq, "launch", "The launch request needs arguments.");
        };
        let Some(program) = arguments.get("program").and_then(Json::as_str) else {
            return self.fail(
                request_seq,
                "launch",
                "The launch request needs a `program` path.",
            );
        };
        let mut path = PathBuf::from(program);
        if path.is_relative() {
            if let Some(cwd) = arguments.get("cwd").and_then(Json::as_str) {
                path = PathBuf::from(cwd).join(path);
            }
        }
        let program = match compile_file(&path) {
            Ok(program) => program,
            Err(error) => {
                return self.fail(
                    request_seq,
                    "launch",
                    format!("line {}: {}", error.line, error.message),
                );
            }
        };
        self.stop_on_entry = arguments
            .get("stopOnEntry")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        self.program_path = Some(path);
        self.program = Some(program);
        self.launched = true;
        self.respond(request_seq, "launch", true, None, None)
    }

    fn normalized_key(path: &Path) -> PathBuf {
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    }

    fn handle_set_breakpoints(
        &mut self,
        request_seq: i64,
        message: &Json,
        vm: Option<&mut Vm>,
    ) -> Result<(), String> {
        let Some(arguments) = message.get("arguments") else {
            return self.fail(
                request_seq,
                "setBreakpoints",
                "The setBreakpoints request needs arguments.",
            );
        };
        let Some(source_path) = arguments
            .get("source")
            .and_then(|source| source.get("path"))
            .and_then(Json::as_str)
        else {
            return self.fail(
                request_seq,
                "setBreakpoints",
                "The setBreakpoints request needs a source path.",
            );
        };
        let source_path = PathBuf::from(source_path);
        let mut lines = Vec::new();
        if let Some(requested) = arguments.get("breakpoints").and_then(Json::as_array) {
            for breakpoint in requested {
                if let Some(line) = breakpoint.get("line").and_then(Json::as_i64) {
                    if line >= 1 && !lines.contains(&(line as u32)) {
                        lines.push(line as u32);
                    }
                }
            }
        }
        let mut verified = Vec::new();
        for line in &lines {
            verified.push(Json::object(vec![
                ("verified", Json::Bool(true)),
                ("line", Json::Int(i64::from(*line))),
            ]));
        }
        let key = Self::normalized_key(&source_path);
        self.breakpoints.insert(key.clone(), lines);
        if let Some(vm) = vm {
            if let Some(program_path) = &self.program_path {
                if Self::normalized_key(program_path) == key {
                    vm.set_debug_breakpoints(
                        self.breakpoints.get(&key).cloned().unwrap_or_default(),
                    );
                }
            }
        }
        self.respond(
            request_seq,
            "setBreakpoints",
            true,
            Some(Json::object(vec![("breakpoints", Json::Array(verified))])),
            None,
        )
    }

    fn handle_source(&mut self, request_seq: i64, message: &Json) -> Result<(), String> {
        let Some(path) = message
            .get("arguments")
            .and_then(|arguments| arguments.get("source"))
            .and_then(|source| source.get("path"))
            .and_then(Json::as_str)
        else {
            return self.fail(request_seq, "source", "The source request needs a path.");
        };
        let path = PathBuf::from(path);
        match std::fs::read_to_string(&path) {
            Ok(content) => self.respond(
                request_seq,
                "source",
                true,
                Some(Json::object(vec![("content", Json::string(content))])),
                None,
            ),
            Err(error) => self.fail(
                request_seq,
                "source",
                format!("I couldn't read `{}`: {error}", path.display()),
            ),
        }
    }

    fn stopped_event(reason: DebugStopReason, line: u32) -> Json {
        let reason = match reason {
            DebugStopReason::Entry => "entry",
            DebugStopReason::Breakpoint => "breakpoint",
            DebugStopReason::Step => "step",
        };
        Json::object(vec![
            ("reason", Json::string(reason)),
            ("threadId", Json::Int(1)),
            ("allThreadsStopped", Json::Bool(true)),
            (
                "description",
                Json::string(format!("Stopped at line {line}.")),
            ),
        ])
    }

    fn send_exited(&mut self, exit_code: i64) -> Result<(), String> {
        self.event(
            "exited",
            Json::object(vec![("exitCode", Json::Int(exit_code))]),
        )
    }

    fn send_terminated(&mut self) -> Result<(), String> {
        if self.terminated_sent {
            return Ok(());
        }
        self.terminated_sent = true;
        self.event("terminated", Json::object(Vec::new()))
    }

    fn run_program(&mut self) -> Result<(), String> {
        let Some(program) = self.program.take() else {
            return Ok(());
        };
        let Some(program_path) = self.program_path.clone() else {
            return Ok(());
        };
        let mut host = DapHost::new(Rc::clone(&self.connection));
        let mut vm = Vm::new(program, &mut host, RunConfig::default());
        vm.enable_debug(self.stop_on_entry);
        let breakpoints = self
            .breakpoints
            .get(&Self::normalized_key(&program_path))
            .cloned()
            .unwrap_or_default();
        vm.set_debug_breakpoints(breakpoints);
        loop {
            let outcome = vm.run_debug();
            match outcome {
                Ok(DebugOutcome::Finished) => {
                    self.send_exited(0)?;
                    self.send_terminated()?;
                    return Ok(());
                }
                Err(error) => {
                    let text = format!("{error}");
                    let body = Json::object(vec![
                        ("category", Json::string("stderr")),
                        ("output", Json::string(text)),
                    ]);
                    self.event("output", body)?;
                    self.send_exited(1)?;
                    self.send_terminated()?;
                    return Ok(());
                }
                Ok(DebugOutcome::Paused { reason, line }) => {
                    self.containers.clear();
                    self.next_var_ref = 1;
                    let body = Self::stopped_event(reason, line);
                    self.event("stopped", body)?;
                    match self.handle_paused(&mut vm, &program_path)? {
                        PauseExit::Resume(action) => vm.debug_resume(action),
                        PauseExit::Disconnect => {
                            self.exit_requested = true;
                            return Ok(());
                        }
                        PauseExit::Terminated => return Ok(()),
                    }
                }
            }
        }
    }

    fn handle_paused(&mut self, vm: &mut Vm, program_path: &Path) -> Result<PauseExit, String> {
        loop {
            let message = {
                let mut connection = self.connection.borrow_mut();
                connection.read_message()?
            };
            let Some(message) = message else {
                return Ok(PauseExit::Disconnect);
            };
            if message.get("type").and_then(Json::as_str) != Some("request") {
                continue;
            }
            let request_seq = message.get("seq").and_then(Json::as_i64).unwrap_or(0);
            let Some(command) = message.get("command").and_then(Json::as_str) else {
                continue;
            };
            let command = command.to_string();
            match command.as_str() {
                "continue" => {
                    self.respond(
                        request_seq,
                        &command,
                        true,
                        Some(Json::object(vec![(
                            "allThreadsContinued",
                            Json::Bool(true),
                        )])),
                        None,
                    )?;
                    return Ok(PauseExit::Resume(DebugAction::Continue));
                }
                "next" => {
                    self.respond(request_seq, &command, true, None, None)?;
                    return Ok(PauseExit::Resume(DebugAction::StepOver));
                }
                "stepIn" => {
                    self.respond(request_seq, &command, true, None, None)?;
                    return Ok(PauseExit::Resume(DebugAction::StepIn));
                }
                "stepOut" => {
                    self.respond(request_seq, &command, true, None, None)?;
                    return Ok(PauseExit::Resume(DebugAction::StepOut));
                }
                "disconnect" => {
                    self.respond(request_seq, &command, true, None, None)?;
                    return Ok(PauseExit::Disconnect);
                }
                "terminate" => {
                    self.respond(request_seq, &command, true, None, None)?;
                    self.send_terminated()?;
                    return Ok(PauseExit::Terminated);
                }
                "pause" => {
                    self.respond(request_seq, &command, true, None, None)?;
                }
                "setBreakpoints" => {
                    self.handle_set_breakpoints(request_seq, &message, Some(vm))?;
                }
                "setExceptionBreakpoints" => {
                    self.respond(
                        request_seq,
                        &command,
                        true,
                        Some(Json::object(vec![("breakpoints", Json::Array(Vec::new()))])),
                        None,
                    )?;
                }
                "threads" => {
                    self.respond(
                        request_seq,
                        &command,
                        true,
                        Some(Self::threads_body()),
                        None,
                    )?;
                }
                "stackTrace" => {
                    self.handle_stack_trace(request_seq, &command, vm, program_path)?;
                }
                "scopes" => self.handle_scopes(request_seq, &command, &message, vm)?,
                "variables" => self.handle_variables(request_seq, &command, &message, vm)?,
                "evaluate" => {
                    self.handle_evaluate(request_seq, &command, &message, vm, program_path)?;
                }
                "configurationDone" => {
                    self.respond(request_seq, &command, true, None, None)?;
                }
                "source" => self.handle_source(request_seq, &message)?,
                _ => self.fail(
                    request_seq,
                    &command,
                    format!("Unsupported debug request `{command}`."),
                )?,
            }
        }
    }

    fn handle_stack_trace(
        &mut self,
        request_seq: i64,
        command: &str,
        vm: &Vm,
        program_path: &Path,
    ) -> Result<(), String> {
        let path = program_path.to_string_lossy().to_string();
        let name = program_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("program.trtl")
            .to_string();
        let frames: Vec<Json> = vm
            .debug_stack()
            .into_iter()
            .map(|frame| {
                Json::object(vec![
                    ("id", Json::Int((frame.id + 1) as i64)),
                    ("name", Json::string(frame.name)),
                    (
                        "source",
                        Json::object(vec![
                            ("name", Json::string(&name)),
                            ("path", Json::string(&path)),
                        ]),
                    ),
                    ("line", Json::Int(i64::from(frame.line))),
                    ("column", Json::Int(1)),
                ])
            })
            .collect();
        let total = frames.len();
        self.respond(
            request_seq,
            command,
            true,
            Some(Json::object(vec![
                ("stackFrames", Json::Array(frames)),
                ("totalFrames", Json::Int(total as i64)),
            ])),
            None,
        )
    }

    fn alloc_container(&mut self, container: VarContainer) -> i64 {
        let id = self.next_var_ref;
        self.next_var_ref += 1;
        self.containers.insert(id, container);
        id
    }

    fn handle_scopes(
        &mut self,
        request_seq: i64,
        command: &str,
        message: &Json,
        vm: &Vm,
    ) -> Result<(), String> {
        let Some(frame_id) = message
            .get("arguments")
            .and_then(|arguments| arguments.get("frameId"))
            .and_then(Json::as_i64)
        else {
            return self.fail(request_seq, command, "The scopes request needs a frameId.");
        };
        let frame_index = match usize::try_from(frame_id - 1) {
            Ok(index) if vm.debug_locals(index).is_some() => index,
            _ => return self.fail(request_seq, command, "Unknown stack frame."),
        };
        let locals_ref = self.alloc_container(VarContainer::Locals(frame_index));
        let globals_ref = self.alloc_container(VarContainer::Globals);
        let body = Json::object(vec![(
            "scopes",
            Json::Array(vec![
                Json::object(vec![
                    ("name", Json::string("Locals")),
                    ("variablesReference", Json::Int(locals_ref)),
                    ("expensive", Json::Bool(false)),
                ]),
                Json::object(vec![
                    ("name", Json::string("Globals")),
                    ("variablesReference", Json::Int(globals_ref)),
                    ("expensive", Json::Bool(false)),
                ]),
            ]),
        )]);
        self.respond(request_seq, command, true, Some(body), None)
    }

    fn is_expandable(value: &Value) -> bool {
        matches!(value, Value::List(_) | Value::Dict(_) | Value::Record(_))
    }

    fn shortened(value: &Value) -> String {
        let text = value.display();
        if text.chars().count() > 200 {
            let prefix: String = text.chars().take(197).collect();
            format!("{prefix}...")
        } else {
            text
        }
    }

    fn variable_json(&mut self, name: &str, value: Value) -> Json {
        let variables_reference = if Self::is_expandable(&value) {
            self.alloc_container(VarContainer::Value(value.clone()))
        } else {
            0
        };
        Json::object(vec![
            ("name", Json::string(name)),
            ("value", Json::string(Self::shortened(&value))),
            ("type", Json::string(value.type_name())),
            ("variablesReference", Json::Int(variables_reference)),
        ])
    }

    fn expand_value(value: &Value) -> Vec<(String, Value)> {
        let mut entries = Vec::new();
        match value {
            Value::List(items) => {
                if let Ok(items) = items.items.try_borrow() {
                    for (index, item) in items.iter().enumerate() {
                        entries.push((format!("[{}]", index + 1), item.clone()));
                    }
                }
            }
            Value::Dict(dict) => {
                if let Ok(dict) = dict.try_borrow() {
                    match &dict.entries {
                        DictEntries::List(items) => {
                            for (index, item) in items.iter().enumerate() {
                                entries.push((format!("[{}]", index + 1), item.clone()));
                            }
                        }
                        DictEntries::Keyed(pairs) => {
                            for (key, item) in pairs {
                                entries.push((format!("[{}]", key.display()), item.clone()));
                            }
                        }
                    }
                }
            }
            Value::Record(record) => {
                if let Ok(fields) = record.fields.try_borrow() {
                    for (field, item) in fields.iter() {
                        entries.push((field.to_string(), item.clone()));
                    }
                }
            }
            _ => {}
        }
        entries
    }

    fn handle_variables(
        &mut self,
        request_seq: i64,
        command: &str,
        message: &Json,
        vm: &Vm,
    ) -> Result<(), String> {
        let Some(reference) = message
            .get("arguments")
            .and_then(|arguments| arguments.get("variablesReference"))
            .and_then(Json::as_i64)
        else {
            return self.fail(
                request_seq,
                command,
                "The variables request needs a variablesReference.",
            );
        };
        let Some(container) = self.containers.get(&reference).cloned() else {
            return self.fail(request_seq, command, "Unknown variables reference.");
        };
        let entries = match container {
            VarContainer::Locals(frame_index) => vm.debug_locals(frame_index).unwrap_or_default(),
            VarContainer::Globals => vm.debug_globals(),
            VarContainer::Value(value) => Self::expand_value(&value),
        };
        let mut variables = Vec::with_capacity(entries.len());
        for (name, value) in entries {
            variables.push(self.variable_json(&name, value));
        }
        self.respond(
            request_seq,
            command,
            true,
            Some(Json::object(vec![("variables", Json::Array(variables))])),
            None,
        )
    }

    fn handle_evaluate(
        &mut self,
        request_seq: i64,
        command: &str,
        message: &Json,
        vm: &Vm,
        program_path: &Path,
    ) -> Result<(), String> {
        let arguments = message.get("arguments");
        let Some(expression) = arguments
            .and_then(|arguments| arguments.get("expression"))
            .and_then(Json::as_str)
        else {
            return self.fail(
                request_seq,
                command,
                "The evaluate request needs an expression.",
            );
        };
        let frame_index = match arguments
            .and_then(|arguments| arguments.get("frameId"))
            .and_then(Json::as_i64)
        {
            Some(frame_id) => match usize::try_from(frame_id - 1) {
                Ok(index) if vm.debug_locals(index).is_some() => index,
                _ => return self.fail(request_seq, command, "Unknown stack frame."),
            },
            None => vm.debug_stack().first().map(|frame| frame.id).unwrap_or(0),
        };
        match evaluate_expression(vm, program_path, expression, frame_index) {
            Ok(value) => {
                let variables_reference = if Self::is_expandable(&value) {
                    self.alloc_container(VarContainer::Value(value.clone()))
                } else {
                    0
                };
                let body = Json::object(vec![
                    ("result", Json::string(Self::shortened(&value))),
                    ("type", Json::string(value.type_name())),
                    ("variablesReference", Json::Int(variables_reference)),
                ]);
                self.respond(request_seq, command, true, Some(body), None)
            }
            Err(error) => self.fail(request_seq, command, error),
        }
    }
}

fn evaluate_expression(
    vm: &Vm,
    program_path: &Path,
    expression: &str,
    frame_index: usize,
) -> Result<Value, String> {
    let expression = expression.trim();
    if expression.is_empty() {
        return Err("The expression is empty.".to_string());
    }
    let expression: String = expression
        .chars()
        .map(|ch| if ch == '\n' || ch == '\r' { ' ' } else { ch })
        .collect();
    let mut scope = vm.debug_locals(frame_index).unwrap_or_default();
    for (name, value) in vm.debug_globals() {
        if !scope.iter().any(|(existing, _)| existing == &name) {
            scope.push((name, value));
        }
    }
    let names: Vec<String> = scope.iter().map(|(name, _)| name.clone()).collect();
    let args: Vec<Value> = scope.iter().map(|(_, value)| value.clone()).collect();
    let mut source = vm.program().source.clone();
    if !source.ends_with('\n') {
        source.push('\n');
    }
    source.push_str("func __turtly_debug_eval__(");
    source.push_str(&names.join(", "));
    source.push_str("):\n    return ");
    source.push_str(&expression);
    source.push_str(";\n");
    let program = compile_with_options(
        &source,
        CompileOptions {
            source_path: Some(program_path.to_path_buf()),
            start_line: None,
        },
    )
    .map_err(|error| format!("line {}: {}", error.line, error.message))?;
    let mut host = InMemoryHost::new();
    let mut eval_vm = Vm::new(program, &mut host, RunConfig::default());
    eval_vm
        .run_function_with_args("__turtly_debug_eval__", args)
        .map_err(|error| format!("line {}: {}", error.line, error.message))
}
