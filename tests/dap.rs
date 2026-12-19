use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use turtly::json::Json;

fn frame(message: &Json) -> String {
    let body = message.render();
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body)
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("turtly-dap-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct DapClient {
    child: Child,
    stdin: ChildStdin,
    reader: BufReader<ChildStdout>,
    pending: VecDeque<Json>,
    seq: i64,
}

impl DapClient {
    fn start() -> Self {
        Self::start_binary(env!("CARGO_BIN_EXE_turtly"), &["dap", "--stdio"])
    }

    fn start_binary(program: &str, args: &[&str]) -> Self {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("debug adapter should start");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        Self {
            child,
            stdin,
            reader: BufReader::new(stdout),
            pending: VecDeque::new(),
            seq: 0,
        }
    }

    fn request(&mut self, command: &str, arguments: Option<Json>) -> i64 {
        self.seq += 1;
        let seq = self.seq;
        let mut fields = vec![
            ("seq", Json::Int(seq)),
            ("type", Json::string("request")),
            ("command", Json::string(command)),
        ];
        if let Some(arguments) = arguments {
            fields.push(("arguments", arguments));
        }
        let message = Json::object(fields);
        self.stdin.write_all(frame(&message).as_bytes()).unwrap();
        self.stdin.flush().unwrap();
        seq
    }

    fn read_message(&mut self) -> Json {
        let mut headers = String::new();
        let mut content_length = None;
        loop {
            let mut line = String::new();
            let read = self.reader.read_line(&mut line).unwrap();
            assert!(read > 0, "debug adapter closed stdout unexpectedly");
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            headers.push_str(trimmed);
            if let Some((name, value)) = trimmed.split_once(':') {
                if name.trim().eq_ignore_ascii_case("content-length") {
                    content_length = value.trim().parse::<usize>().ok();
                }
            }
        }
        let length =
            content_length.unwrap_or_else(|| panic!("missing Content-Length in {headers}"));
        let mut body = vec![0u8; length];
        self.reader.read_exact(&mut body).unwrap();
        Json::parse(std::str::from_utf8(&body).unwrap()).expect("DAP body should be JSON")
    }

    fn wait_for(&mut self, predicate: impl Fn(&Json) -> bool) -> Json {
        if let Some(index) = self.pending.iter().position(&predicate) {
            return self.pending.remove(index).unwrap();
        }
        loop {
            let message = self.read_message();
            if predicate(&message) {
                return message;
            }
            self.pending.push_back(message);
        }
    }

    fn wait_response(&mut self, request_seq: i64) -> Json {
        self.wait_for(|message| {
            message.get("type").and_then(Json::as_str) == Some("response")
                && message.get("request_seq").and_then(Json::as_i64) == Some(request_seq)
        })
    }

    fn wait_event(&mut self, name: &str) -> Json {
        self.wait_for(|message| {
            message.get("type").and_then(Json::as_str) == Some("event")
                && message.get("event").and_then(Json::as_str) == Some(name)
        })
    }

    fn request_ok(&mut self, command: &str, arguments: Option<Json>) -> Json {
        let seq = self.request(command, arguments);
        let response = self.wait_response(seq);
        assert_eq!(
            response.get("success").and_then(Json::as_bool),
            Some(true),
            "request `{command}` failed: {response:?}"
        );
        response
    }

    fn request_fail(&mut self, command: &str, arguments: Option<Json>) -> String {
        let seq = self.request(command, arguments);
        let response = self.wait_response(seq);
        assert_eq!(
            response.get("success").and_then(Json::as_bool),
            Some(false),
            "request `{command}` should have failed: {response:?}"
        );
        response
            .get("message")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string()
    }

    fn initialize_and_launch(&mut self, program: &Path, stop_on_entry: bool) {
        let initialize = self.request_ok(
            "initialize",
            Some(Json::object(vec![
                ("adapterID", Json::string("turtly")),
                ("linesStartAt1", Json::Bool(true)),
                ("columnsStartAt1", Json::Bool(true)),
            ])),
        );
        let capabilities = initialize.get("body").unwrap();
        assert_eq!(
            capabilities
                .get("supportsConfigurationDoneRequest")
                .and_then(Json::as_bool),
            Some(true)
        );
        self.wait_event("initialized");
        self.request_ok(
            "launch",
            Some(Json::object(vec![
                (
                    "program",
                    Json::string(program.to_string_lossy().to_string()),
                ),
                ("stopOnEntry", Json::Bool(stop_on_entry)),
            ])),
        );
    }

    fn stack_frames(&mut self) -> Vec<Json> {
        let response = self.request_ok(
            "stackTrace",
            Some(Json::object(vec![("threadId", Json::Int(1))])),
        );
        response
            .get("body")
            .and_then(|body| body.get("stackFrames"))
            .and_then(Json::as_array)
            .unwrap()
            .to_vec()
    }

    fn frame_names_and_lines(&mut self) -> Vec<(String, i64)> {
        self.stack_frames()
            .iter()
            .map(|frame| {
                (
                    frame
                        .get("name")
                        .and_then(Json::as_str)
                        .unwrap()
                        .to_string(),
                    frame.get("line").and_then(Json::as_i64).unwrap(),
                )
            })
            .collect()
    }

    fn scope_variables(&mut self, frame_id: i64, scope: &str) -> Vec<(String, String, i64)> {
        let scopes = self.request_ok(
            "scopes",
            Some(Json::object(vec![("frameId", Json::Int(frame_id))])),
        );
        let list = scopes
            .get("body")
            .and_then(|body| body.get("scopes"))
            .and_then(Json::as_array)
            .unwrap();
        let reference = list
            .iter()
            .find(|entry| entry.get("name").and_then(Json::as_str) == Some(scope))
            .unwrap_or_else(|| panic!("missing scope {scope}"))
            .get("variablesReference")
            .and_then(Json::as_i64)
            .unwrap();
        self.variables(reference)
    }

    fn variables(&mut self, reference: i64) -> Vec<(String, String, i64)> {
        let response = self.request_ok(
            "variables",
            Some(Json::object(vec![(
                "variablesReference",
                Json::Int(reference),
            )])),
        );
        response
            .get("body")
            .and_then(|body| body.get("variables"))
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .map(|variable| {
                (
                    variable
                        .get("name")
                        .and_then(Json::as_str)
                        .unwrap()
                        .to_string(),
                    variable
                        .get("value")
                        .and_then(Json::as_str)
                        .unwrap()
                        .to_string(),
                    variable
                        .get("variablesReference")
                        .and_then(Json::as_i64)
                        .unwrap(),
                )
            })
            .collect()
    }

    fn evaluate(&mut self, expression: &str, frame_id: i64, context: &str) -> Json {
        let seq = self.request(
            "evaluate",
            Some(Json::object(vec![
                ("expression", Json::string(expression)),
                ("frameId", Json::Int(frame_id)),
                ("context", Json::string(context)),
            ])),
        );
        self.wait_response(seq)
    }

    fn finish(mut self) -> (i32, String) {
        let seq = self.request("disconnect", Some(Json::object(Vec::new())));
        let response = self.wait_response(seq);
        assert_eq!(
            response.get("success").and_then(Json::as_bool),
            Some(true),
            "disconnect failed: {response:?}"
        );
        drop(self.stdin);
        let status = self.child.wait().expect("debug adapter should exit");
        let mut stderr = String::new();
        if let Some(mut pipe) = self.child.stderr.take() {
            pipe.read_to_string(&mut stderr).ok();
        }
        (status.code().unwrap_or(-1), stderr)
    }
}

const BREAKPOINT_PROGRAM: &str = "let g = 10\n\
record Point:\n\
\x20   x\n\
\x20   y\n\
func add(a, b):\n\
\x20   let total = a + b\n\
\x20   return total\n\
let origin = Point(2, 3)\n\
let result = add(g, origin.y)\n\
output.nl(result, origin.x)\n";

#[test]
fn dap_stops_at_breakpoints_and_reports_stack_variables_and_watches() {
    let dir = temp_dir("breakpoint");
    let program = dir.join("main.trtl");
    std::fs::write(&program, BREAKPOINT_PROGRAM).unwrap();
    let mut client = DapClient::start();
    client.initialize_and_launch(&program, false);
    let breakpoints = client.request_ok(
        "setBreakpoints",
        Some(Json::object(vec![
            (
                "source",
                Json::object(vec![(
                    "path",
                    Json::string(program.to_string_lossy().to_string()),
                )]),
            ),
            (
                "breakpoints",
                Json::Array(vec![Json::object(vec![("line", Json::Int(6))])]),
            ),
        ])),
    );
    let verified = breakpoints
        .get("body")
        .and_then(|body| body.get("breakpoints"))
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(verified.len(), 1);
    assert_eq!(
        verified[0].get("verified").and_then(Json::as_bool),
        Some(true)
    );
    client.request_ok(
        "configurationDone",
        Some(Json::object(vec![("threadId", Json::Int(1))])),
    );
    let stopped = client.wait_event("stopped");
    assert_eq!(
        stopped
            .get("body")
            .and_then(|body| body.get("reason"))
            .and_then(Json::as_str),
        Some("breakpoint")
    );
    assert_eq!(
        stopped
            .get("body")
            .and_then(|body| body.get("threadId"))
            .and_then(Json::as_i64),
        Some(1)
    );
    let threads = client.request_ok("threads", Some(Json::object(Vec::new())));
    let threads = threads
        .get("body")
        .and_then(|body| body.get("threads"))
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].get("name").and_then(Json::as_str), Some("main"));

    assert_eq!(
        client.frame_names_and_lines(),
        vec![("add".to_string(), 6), ("main".to_string(), 9),]
    );
    let frames = client.stack_frames();
    let top_frame = frames[0].get("id").and_then(Json::as_i64).unwrap();
    let main_frame = frames[1].get("id").and_then(Json::as_i64).unwrap();
    assert_eq!(frames[0].get("column").and_then(Json::as_i64), Some(1));
    assert_eq!(
        frames[0]
            .get("source")
            .and_then(|source| source.get("path"))
            .and_then(Json::as_str),
        Some(program.to_string_lossy().as_ref())
    );

    let locals = client.scope_variables(top_frame, "Locals");
    assert_eq!(
        locals
            .iter()
            .map(|(name, value, _)| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>(),
        vec![("a", "10"), ("b", "3")]
    );
    let globals = client.scope_variables(top_frame, "Globals");
    let global_names: Vec<&str> = globals.iter().map(|(name, _, _)| name.as_str()).collect();
    assert!(global_names.contains(&"g"), "got: {globals:?}");
    assert!(global_names.contains(&"origin"), "got: {globals:?}");
    let g = globals.iter().find(|(name, _, _)| name == "g").unwrap();
    assert_eq!(g.1, "10");
    let origin = globals
        .iter()
        .find(|(name, _, _)| name == "origin")
        .unwrap();
    assert_eq!(origin.1, "Point(x: 2, y: 3)");
    assert!(origin.2 > 0);
    let fields = client.variables(origin.2);
    assert_eq!(
        fields
            .iter()
            .map(|(name, value, _)| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>(),
        vec![("x", "2"), ("y", "3")]
    );

    let sum = client.evaluate("a + b", top_frame, "watch");
    assert_eq!(
        sum.get("success").and_then(Json::as_bool),
        Some(true),
        "evaluate failed: {sum:?}"
    );
    assert_eq!(
        sum.get("body")
            .and_then(|body| body.get("result"))
            .and_then(Json::as_str),
        Some("13")
    );
    let global_expression = client.evaluate("g + 1", top_frame, "watch");
    assert_eq!(
        global_expression
            .get("body")
            .and_then(|body| body.get("result"))
            .and_then(Json::as_str),
        Some("11")
    );
    let caller_expression = client.evaluate("origin.x * 2", main_frame, "evaluate");
    assert_eq!(
        caller_expression
            .get("body")
            .and_then(|body| body.get("result"))
            .and_then(Json::as_str),
        Some("4")
    );
    let function_expression = client.evaluate("add(origin.x, origin.y)", top_frame, "hover");
    assert_eq!(
        function_expression
            .get("body")
            .and_then(|body| body.get("result"))
            .and_then(Json::as_str),
        Some("5")
    );
    let bad_expression = client.evaluate("missing_name + 1", top_frame, "watch");
    assert_eq!(
        bad_expression.get("success").and_then(Json::as_bool),
        Some(false)
    );
    let empty_expression = client.evaluate("   ", top_frame, "watch");
    assert_eq!(
        empty_expression.get("success").and_then(Json::as_bool),
        Some(false)
    );
    let bad_scope = client.request_fail(
        "scopes",
        Some(Json::object(vec![("frameId", Json::Int(99))])),
    );
    assert!(bad_scope.contains("frame"), "got: {bad_scope}");
    let bad_variables = client.request_fail(
        "variables",
        Some(Json::object(vec![("variablesReference", Json::Int(9999))])),
    );
    assert!(bad_variables.contains("reference"), "got: {bad_variables}");

    client.request_ok(
        "continue",
        Some(Json::object(vec![("threadId", Json::Int(1))])),
    );
    let mut stdout = String::new();
    loop {
        let message =
            client.wait_for(|message| message.get("type").and_then(Json::as_str) == Some("event"));
        match message.get("event").and_then(Json::as_str) {
            Some("output") => {
                let body = message.get("body").unwrap();
                if body.get("category").and_then(Json::as_str) == Some("stdout") {
                    stdout.push_str(body.get("output").and_then(Json::as_str).unwrap());
                }
            }
            Some("exited") => {
                assert_eq!(
                    message
                        .get("body")
                        .and_then(|body| body.get("exitCode"))
                        .and_then(Json::as_i64),
                    Some(0)
                );
            }
            Some("terminated") => break,
            _ => {}
        }
    }
    assert_eq!(stdout, "13 2\n");
    let (code, stderr) = client.finish();
    assert_eq!(code, 0, "stderr: {stderr}");
    std::fs::remove_dir_all(&dir).ok();
}

const STEP_PROGRAM: &str = "let a = 1\n\
func bump(x):\n\
\x20   let y = x + 1\n\
\x20   return y\n\
let b = bump(a)\n\
output.nl(b)\n";

#[test]
fn dap_steps_in_over_and_out_and_can_terminate() {
    let dir = temp_dir("steps");
    let program = dir.join("main.trtl");
    std::fs::write(&program, STEP_PROGRAM).unwrap();
    let mut client = DapClient::start();
    client.initialize_and_launch(&program, true);
    client.request_ok(
        "configurationDone",
        Some(Json::object(vec![("threadId", Json::Int(1))])),
    );
    let stopped = client.wait_event("stopped");
    assert_eq!(
        stopped
            .get("body")
            .and_then(|body| body.get("reason"))
            .and_then(Json::as_str),
        Some("entry")
    );
    assert_eq!(
        client.frame_names_and_lines(),
        vec![("main".to_string(), 1)]
    );
    let top = client.stack_frames()[0]
        .get("id")
        .and_then(Json::as_i64)
        .unwrap();
    let globals = client.scope_variables(top, "Globals");
    assert!(globals.is_empty());

    client.request_ok("next", Some(Json::object(vec![("threadId", Json::Int(1))])));
    let stopped = client.wait_event("stopped");
    assert_eq!(
        stopped
            .get("body")
            .and_then(|body| body.get("reason"))
            .and_then(Json::as_str),
        Some("step")
    );
    assert_eq!(
        client.frame_names_and_lines(),
        vec![("main".to_string(), 5)]
    );
    let globals = client.scope_variables(top, "Globals");
    assert_eq!(
        globals
            .iter()
            .map(|(name, value, _)| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>(),
        vec![("a", "1")]
    );

    client.request_ok(
        "stepIn",
        Some(Json::object(vec![("threadId", Json::Int(1))])),
    );
    client.wait_event("stopped");
    assert_eq!(
        client.frame_names_and_lines(),
        vec![("bump".to_string(), 3), ("main".to_string(), 5)]
    );
    let frames = client.stack_frames();
    let bump_frame = frames[0].get("id").and_then(Json::as_i64).unwrap();
    let locals = client.scope_variables(bump_frame, "Locals");
    assert_eq!(
        locals
            .iter()
            .map(|(name, value, _)| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>(),
        vec![("x", "1")]
    );

    client.request_ok("next", Some(Json::object(vec![("threadId", Json::Int(1))])));
    client.wait_event("stopped");
    assert_eq!(
        client.frame_names_and_lines(),
        vec![("bump".to_string(), 4), ("main".to_string(), 5)]
    );
    let locals = client.scope_variables(bump_frame, "Locals");
    assert_eq!(
        locals
            .iter()
            .map(|(name, value, _)| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>(),
        vec![("x", "1"), ("y", "2")]
    );
    let watch = client.evaluate("x + y", bump_frame, "watch");
    assert_eq!(
        watch
            .get("body")
            .and_then(|body| body.get("result"))
            .and_then(Json::as_str),
        Some("3")
    );

    client.request_ok(
        "stepOut",
        Some(Json::object(vec![("threadId", Json::Int(1))])),
    );
    client.wait_event("stopped");
    assert_eq!(
        client.frame_names_and_lines(),
        vec![("main".to_string(), 5)]
    );
    client.request_ok("next", Some(Json::object(vec![("threadId", Json::Int(1))])));
    client.wait_event("stopped");
    assert_eq!(
        client.frame_names_and_lines(),
        vec![("main".to_string(), 6)]
    );

    client.request_ok("terminate", Some(Json::object(Vec::new())));
    client.wait_event("terminated");
    let (code, stderr) = client.finish();
    assert_eq!(code, 0, "stderr: {stderr}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn dap_reports_errors_and_handles_protocol_failures() {
    let dir = temp_dir("errors");
    let bad_syntax = dir.join("bad.trtl");
    std::fs::write(&bad_syntax, "let = 5\n").unwrap();
    let mut client = DapClient::start();
    let stopped = client.request_fail(
        "evaluate",
        Some(Json::object(vec![("expression", Json::string("1 + 1"))])),
    );
    assert!(stopped.contains("stopped"), "got: {stopped}");
    let unknown = client.request_fail("turtly/unknown", None);
    assert!(unknown.contains("Unsupported"), "got: {unknown}");
    let uninitialized = client.request_ok(
        "initialize",
        Some(Json::object(vec![("adapterID", Json::string("turtly"))])),
    );
    assert!(uninitialized.get("body").is_some());
    client.wait_event("initialized");
    let launch_error = client.request_fail(
        "launch",
        Some(Json::object(vec![(
            "program",
            Json::string(bad_syntax.to_string_lossy().to_string()),
        )])),
    );
    assert!(launch_error.contains("line"), "got: {launch_error}");
    let no_launch = client.request_fail("configurationDone", Some(Json::object(Vec::new())));
    assert!(no_launch.contains("launched"), "got: {no_launch}");
    let (code, stderr) = client.finish();
    assert_eq!(code, 0, "stderr: {stderr}");

    let crashing = dir.join("crash.trtl");
    std::fs::write(&crashing, "output.nl(\"before\");\noutput.nl(1 / 0);\n").unwrap();
    let mut client = DapClient::start();
    client.initialize_and_launch(&crashing, false);
    let set = client.request_ok(
        "setExceptionBreakpoints",
        Some(Json::object(vec![("filters", Json::Array(Vec::new()))])),
    );
    assert_eq!(
        set.get("body")
            .and_then(|body| body.get("breakpoints"))
            .and_then(Json::as_array)
            .map(<[Json]>::len),
        Some(0)
    );
    client.request_ok(
        "configurationDone",
        Some(Json::object(vec![("threadId", Json::Int(1))])),
    );
    let mut stdout = String::new();
    let mut stderr_output = String::new();
    let mut exit_code = None;
    loop {
        let message =
            client.wait_for(|message| message.get("type").and_then(Json::as_str) == Some("event"));
        match message.get("event").and_then(Json::as_str) {
            Some("output") => {
                let body = message.get("body").unwrap();
                let text = body.get("output").and_then(Json::as_str).unwrap();
                match body.get("category").and_then(Json::as_str) {
                    Some("stdout") => stdout.push_str(text),
                    Some("stderr") => stderr_output.push_str(text),
                    _ => {}
                }
            }
            Some("exited") => {
                exit_code = message
                    .get("body")
                    .and_then(|body| body.get("exitCode"))
                    .and_then(Json::as_i64);
            }
            Some("terminated") => break,
            _ => {}
        }
    }
    assert_eq!(stdout, "before\n");
    assert_eq!(exit_code, Some(1));
    assert!(
        stderr_output.contains("divide by zero"),
        "got stderr: {stderr_output}"
    );
    let (code, stderr) = client.finish();
    assert_eq!(code, 0, "stderr: {stderr}");

    let bad_arg = Command::new(env!("CARGO_BIN_EXE_turtly"))
        .args(["dap", "--bogus"])
        .output()
        .expect("turtly dap should run");
    assert_eq!(bad_arg.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&bad_arg.stderr).contains("I don't know the dap option"),
        "got: {}",
        String::from_utf8_lossy(&bad_arg.stderr)
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn dap_source_request_returns_the_program_and_invalid_frames_fail() {
    let dir = temp_dir("source");
    let program = dir.join("main.trtl");
    std::fs::write(&program, STEP_PROGRAM).unwrap();
    let mut client = DapClient::start();
    client.initialize_and_launch(&program, true);
    client.request_ok(
        "configurationDone",
        Some(Json::object(vec![("threadId", Json::Int(1))])),
    );
    client.wait_event("stopped");
    let response = client.request_ok(
        "source",
        Some(Json::object(vec![(
            "source",
            Json::object(vec![(
                "path",
                Json::string(program.to_string_lossy().to_string()),
            )]),
        )])),
    );
    assert_eq!(
        response
            .get("body")
            .and_then(|body| body.get("content"))
            .and_then(Json::as_str),
        Some(STEP_PROGRAM)
    );
    let bad_eval = client.evaluate("1 + 1", 42, "watch");
    assert_eq!(bad_eval.get("success").and_then(Json::as_bool), Some(false));
    let bad_set = client.request_fail("setBreakpoints", Some(Json::object(Vec::new())));
    assert!(bad_set.contains("source"), "got: {bad_set}");
    let outside = client.request_ok(
        "setBreakpoints",
        Some(Json::object(vec![
            (
                "source",
                Json::object(vec![("path", Json::string("/missing/source.trtl"))]),
            ),
            (
                "breakpoints",
                Json::Array(vec![Json::object(vec![("line", Json::Int(1))])]),
            ),
        ])),
    );
    let outside_breakpoints = outside
        .get("body")
        .and_then(|body| body.get("breakpoints"))
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(outside_breakpoints.len(), 1);
    client.request_ok("pause", Some(Json::object(Vec::new())));
    let (code, stderr) = client.finish();
    assert_eq!(code, 0, "stderr: {stderr}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn standalone_dap_binary_speaks_the_same_protocol() {
    let mut client = DapClient::start_binary(env!("CARGO_BIN_EXE_turtly-dap"), &["--stdio"]);
    client.request_ok(
        "initialize",
        Some(Json::object(vec![
            ("adapterID", Json::string("turtly")),
            ("linesStartAt1", Json::Bool(true)),
            ("columnsStartAt1", Json::Bool(true)),
        ])),
    );
    let threads = client.request_ok("threads", None);
    assert_eq!(
        threads
            .get("body")
            .and_then(|body| body.get("threads"))
            .and_then(Json::as_array)
            .map(|threads| threads.len()),
        Some(1)
    );
    let (code, stderr) = client.finish();
    assert_eq!(code, 0, "stderr: {stderr}");

    let bad_arg = Command::new(env!("CARGO_BIN_EXE_turtly-dap"))
        .arg("--bogus")
        .output()
        .expect("turtly-dap should run");
    assert_eq!(bad_arg.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_arg.stderr).contains("I don't know the dap option"));
}
