use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use turtly::json::Json;

fn turtly() -> Command {
    Command::new(env!("CARGO_BIN_EXE_turtly"))
}

fn frame(message: &Json) -> String {
    let body = message.render();
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body)
}

fn request(id: i64, method: &str, params: Json) -> Json {
    Json::object(vec![
        ("jsonrpc", Json::string("2.0")),
        ("id", Json::Int(id)),
        ("method", Json::string(method)),
        ("params", params),
    ])
}

fn notification(method: &str, params: Json) -> Json {
    Json::object(vec![
        ("jsonrpc", Json::string("2.0")),
        ("method", Json::string(method)),
        ("params", params),
    ])
}

fn parse_frames(data: &[u8]) -> Vec<Json> {
    let mut messages = Vec::new();
    let mut index = 0usize;
    while index < data.len() {
        let headers_end = data[index..]
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("LSP frame headers should end with a blank line")
            + index;
        let headers = std::str::from_utf8(&data[index..headers_end]).unwrap();
        let length = headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                if name.eq_ignore_ascii_case("content-length") {
                    value.trim().parse::<usize>().ok()
                } else {
                    None
                }
            })
            .expect("LSP frame needs Content-Length");
        let body_start = headers_end + 4;
        let body_end = body_start + length;
        let body = std::str::from_utf8(&data[body_start..body_end]).unwrap();
        messages.push(Json::parse(body).expect("LSP frame should be valid JSON"));
        index = body_end;
    }
    messages
}

fn run_lsp(messages: &[Json]) -> (Vec<Json>, std::process::ExitStatus, String) {
    let mut input = String::new();
    for message in messages {
        input.push_str(&frame(message));
    }
    let mut child = turtly()
        .arg("lsp")
        .arg("--stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("turtly lsp should start");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    (parse_frames(&output.stdout), output.status, stderr)
}

fn response(messages: &[Json], id: i64) -> &Json {
    messages
        .iter()
        .find(|message| message.get("id").and_then(Json::as_i64) == Some(id))
        .unwrap_or_else(|| panic!("missing response for request {id} in {messages:?}"))
}

fn result(messages: &[Json], id: i64) -> &Json {
    response(messages, id)
        .get("result")
        .unwrap_or_else(|| panic!("request {id} should have a result"))
}

fn diagnostics_notifications(messages: &[Json]) -> Vec<&Json> {
    messages
        .iter()
        .filter(|message| {
            message.get("method").and_then(Json::as_str) == Some("textDocument/publishDiagnostics")
        })
        .collect()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("turtly-lsp-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn uri_for(path: &Path) -> String {
    format!("file://{}", path.display())
}

fn position_at(text: &str, byte_index: usize) -> Json {
    let before = &text[..byte_index];
    let line = before.matches('\n').count() as i64;
    let character: usize = before
        .rsplit('\n')
        .next()
        .unwrap_or("")
        .chars()
        .map(char::len_utf16)
        .sum();
    Json::object(vec![
        ("line", Json::Int(line)),
        ("character", Json::Int(character as i64)),
    ])
}

fn doc_params(uri: &str, position: Json) -> Json {
    Json::object(vec![
        (
            "textDocument",
            Json::object(vec![("uri", Json::string(uri))]),
        ),
        ("position", position),
    ])
}

fn did_open(uri: &str, text: &str) -> Json {
    notification(
        "textDocument/didOpen",
        Json::object(vec![(
            "textDocument",
            Json::object(vec![
                ("uri", Json::string(uri)),
                ("languageId", Json::string("turtly")),
                ("version", Json::Int(1)),
                ("text", Json::string(text)),
            ]),
        )]),
    )
}

const MAIN_SOURCE: &str = "import \"lib/math.trtl\";\n\
record Point:\n\
\x20   x\n\
\x20   y\n\
enum Color:\n\
\x20   red\n\
\x20   green\n\
func add(a, b = 2):\n\
\x20   return a + b\n\
let origin = Point(1, 2)\n\
let color = Color.red\n\
let tripled = triple(2)\n\
let total = add(origin.x, origin.y)\n\
output.nl(total, tripled, color, origin.y)\n";

#[test]
fn lsp_initializes_and_publishes_diagnostics_on_document_changes() {
    let dir = temp_dir("lifecycle");
    let lib = dir.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(
        lib.join("math.trtl"),
        "export func triple(value):\n    return value * 3\n",
    )
    .unwrap();
    let clean = dir.join("clean.trtl");
    std::fs::write(&clean, MAIN_SOURCE).unwrap();
    let clean_uri = uri_for(&clean);
    let bad = dir.join("bad.trtl");
    let bad_uri = uri_for(&bad);

    let init = request(
        1,
        "initialize",
        Json::object(vec![("capabilities", Json::object(Vec::new()))]),
    );
    let shutdown = request(2, "shutdown", Json::Null);
    let messages = vec![
        init,
        notification("initialized", Json::object(Vec::new())),
        did_open(&clean_uri, MAIN_SOURCE),
        notification(
            "textDocument/didChange",
            Json::object(vec![
                (
                    "textDocument",
                    Json::object(vec![
                        ("uri", Json::string(&bad_uri)),
                        ("version", Json::Int(2)),
                    ]),
                ),
                (
                    "contentChanges",
                    Json::Array(vec![Json::object(vec![(
                        "text",
                        Json::string("let unused = 1\n"),
                    )])]),
                ),
            ]),
        ),
        notification(
            "textDocument/didClose",
            Json::object(vec![(
                "textDocument",
                Json::object(vec![("uri", Json::string(&bad_uri))]),
            )]),
        ),
        shutdown,
        notification("exit", Json::Null),
    ];
    let (messages, status, stderr) = run_lsp(&messages);
    assert!(status.success(), "status: {status:?} stderr: {stderr}");
    let capabilities = result(&messages, 1).get("capabilities").unwrap();
    for key in [
        "completionProvider",
        "hoverProvider",
        "signatureHelpProvider",
        "definitionProvider",
        "referencesProvider",
        "renameProvider",
        "documentSymbolProvider",
        "documentFormattingProvider",
        "codeActionProvider",
        "documentHighlightProvider",
        "foldingRangeProvider",
    ] {
        assert!(capabilities.get(key).is_some(), "missing {key}");
    }
    assert_eq!(
        result(&messages, 2),
        &Json::Null,
        "shutdown should return null"
    );
    let diagnostics = diagnostics_notifications(&messages);
    assert_eq!(diagnostics.len(), 3, "got: {diagnostics:?}");
    let clean_diags = diagnostics[0].get("params").unwrap();
    assert_eq!(
        clean_diags.get("uri").and_then(Json::as_str),
        Some(clean_uri.as_str())
    );
    assert_eq!(
        clean_diags
            .get("diagnostics")
            .and_then(Json::as_array)
            .unwrap()
            .len(),
        0
    );
    let bad_diags = diagnostics[1].get("params").unwrap();
    let items = bad_diags
        .get("diagnostics")
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(items.len(), 1, "got: {items:?}");
    assert_eq!(
        items[0].get("code").and_then(Json::as_str),
        Some("unused-variable")
    );
    assert_eq!(items[0].get("severity").and_then(Json::as_i64), Some(2));

    let messages = vec![
        request(
            1,
            "initialize",
            Json::object(vec![("capabilities", Json::object(Vec::new()))]),
        ),
        did_open(&bad_uri, "let = 5\n"),
        notification(
            "textDocument/didChange",
            Json::object(vec![
                (
                    "textDocument",
                    Json::object(vec![
                        ("uri", Json::string(&bad_uri)),
                        ("version", Json::Int(2)),
                    ]),
                ),
                (
                    "contentChanges",
                    Json::Array(vec![Json::object(vec![(
                        "text",
                        Json::string("let = 5\n"),
                    )])]),
                ),
            ]),
        ),
        request(2, "shutdown", Json::Null),
        notification("exit", Json::Null),
    ];
    let (messages, status, stderr) = run_lsp(&messages);
    assert!(status.success(), "status: {status:?} stderr: {stderr}");
    let diagnostics = diagnostics_notifications(&messages);
    assert_eq!(diagnostics.len(), 2, "got: {diagnostics:?}");
    for latest in &diagnostics {
        let latest_diags = latest
            .get("params")
            .unwrap()
            .get("diagnostics")
            .and_then(Json::as_array)
            .unwrap();
        assert_eq!(
            latest_diags[0].get("code").and_then(Json::as_str),
            Some("compile-error")
        );
        assert_eq!(
            latest_diags[0].get("severity").and_then(Json::as_i64),
            Some(1)
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn lsp_answers_completion_hover_signature_navigation_rename_and_symbols() {
    let dir = temp_dir("features");
    let lib = dir.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    let module = lib.join("math.trtl");
    std::fs::write(
        &module,
        "export func triple(value):\n    return value * 3\n",
    )
    .unwrap();
    let file = dir.join("main.trtl");
    std::fs::write(&file, MAIN_SOURCE).unwrap();
    let uri = uri_for(&file);
    let module_uri = uri_for(&module);

    let output_dot = MAIN_SOURCE.find("output.").unwrap() + "output.".len();
    let call = "add(origin.x, origin.y)";
    let call_start = MAIN_SOURCE.find(call).unwrap();
    let add_prefix = call_start + 2;
    let origin_dot = MAIN_SOURCE.find("origin.x").unwrap() + "origin.".len();
    let signature_position = call_start + call.find("origin.x, ").unwrap() + "origin.x, ".len();
    let total_use = MAIN_SOURCE.find("output.nl(total").unwrap() + "output.nl(".len();
    let triple_call = MAIN_SOURCE.find("triple(2)").unwrap();
    let origin_decl = MAIN_SOURCE.find("let origin").unwrap() + "let ".len();

    let messages = vec![
        request(
            1,
            "initialize",
            Json::object(vec![("capabilities", Json::object(Vec::new()))]),
        ),
        did_open(&uri, MAIN_SOURCE),
        request(
            2,
            "textDocument/completion",
            doc_params(&uri, position_at(MAIN_SOURCE, output_dot)),
        ),
        request(
            3,
            "textDocument/completion",
            doc_params(&uri, position_at(MAIN_SOURCE, add_prefix)),
        ),
        request(
            4,
            "textDocument/completion",
            doc_params(&uri, position_at(MAIN_SOURCE, origin_dot)),
        ),
        request(
            5,
            "textDocument/hover",
            doc_params(&uri, position_at(MAIN_SOURCE, add_prefix)),
        ),
        request(
            6,
            "textDocument/signatureHelp",
            doc_params(&uri, position_at(MAIN_SOURCE, signature_position)),
        ),
        request(
            7,
            "textDocument/definition",
            doc_params(&uri, position_at(MAIN_SOURCE, add_prefix)),
        ),
        request(
            8,
            "textDocument/definition",
            doc_params(&uri, position_at(MAIN_SOURCE, triple_call + 2)),
        ),
        request(
            9,
            "textDocument/definition",
            doc_params(&uri, position_at(MAIN_SOURCE, total_use + 2)),
        ),
        request(
            10,
            "textDocument/references",
            Json::object(vec![
                (
                    "textDocument",
                    Json::object(vec![("uri", Json::string(&uri))]),
                ),
                ("position", position_at(MAIN_SOURCE, total_use)),
                (
                    "context",
                    Json::object(vec![("includeDeclaration", Json::Bool(true))]),
                ),
            ]),
        ),
        request(
            11,
            "textDocument/prepareRename",
            doc_params(&uri, position_at(MAIN_SOURCE, origin_decl)),
        ),
        request(
            12,
            "textDocument/rename",
            Json::object(vec![
                (
                    "textDocument",
                    Json::object(vec![("uri", Json::string(&uri))]),
                ),
                ("position", position_at(MAIN_SOURCE, origin_decl)),
                ("newName", Json::string("point")),
            ]),
        ),
        request(
            13,
            "textDocument/documentSymbol",
            Json::object(vec![(
                "textDocument",
                Json::object(vec![("uri", Json::string(&uri))]),
            )]),
        ),
        request(14, "shutdown", Json::Null),
        notification("exit", Json::Null),
    ];
    let (messages, status, stderr) = run_lsp(&messages);
    assert!(status.success(), "status: {status:?} stderr: {stderr}");

    let labels = |id: i64| -> Vec<String> {
        result(&messages, id)
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item.get("label").and_then(Json::as_str))
            .map(str::to_string)
            .collect()
    };
    let output_completions = labels(2);
    assert!(
        output_completions.iter().any(|label| label == "nl"),
        "got: {output_completions:?}"
    );
    let add_completions = labels(3);
    assert!(
        add_completions.iter().any(|label| label == "add"),
        "got: {add_completions:?}"
    );
    assert!(
        !add_completions.iter().any(|label| label == "origin"),
        "got: {add_completions:?}"
    );
    let field_completions = labels(4);
    for field in ["x", "y"] {
        assert!(
            field_completions.iter().any(|label| label == field),
            "missing {field}: {field_completions:?}"
        );
    }

    let hover = result(&messages, 5);
    let hover_text = hover
        .get("contents")
        .and_then(|contents| contents.get("value"))
        .and_then(Json::as_str)
        .unwrap();
    assert!(
        hover_text.contains("func add(a, b = 2)"),
        "got: {hover_text}"
    );
    assert!(
        hover_text.contains("User-defined function `add`"),
        "got: {hover_text}"
    );

    let signature = result(&messages, 6);
    let signatures = signature
        .get("signatures")
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(
        signatures[0].get("label").and_then(Json::as_str),
        Some("func add(a, b = 2)")
    );
    assert_eq!(
        signature.get("activeParameter").and_then(Json::as_i64),
        Some(1)
    );

    let add_definition = result(&messages, 7);
    assert_eq!(
        add_definition.get("uri").and_then(Json::as_str),
        Some(uri.as_str())
    );
    let add_range = add_definition.get("range").unwrap();
    assert_eq!(
        add_range
            .get("start")
            .and_then(|start| start.get("line"))
            .and_then(Json::as_i64),
        Some(7)
    );
    assert_eq!(
        add_range
            .get("start")
            .and_then(|start| start.get("character"))
            .and_then(Json::as_i64),
        Some(5)
    );
    let module_definition = result(&messages, 8);
    assert_eq!(
        module_definition.get("uri").and_then(Json::as_str),
        Some(module_uri.as_str())
    );
    let module_range = module_definition.get("range").unwrap();
    assert_eq!(
        module_range
            .get("start")
            .and_then(|start| start.get("line"))
            .and_then(Json::as_i64),
        Some(0)
    );
    assert_eq!(
        module_range
            .get("start")
            .and_then(|start| start.get("character"))
            .and_then(Json::as_i64),
        Some(12)
    );
    let total_definition = result(&messages, 9);
    assert_eq!(
        total_definition.get("uri").and_then(Json::as_str),
        Some(uri.as_str())
    );
    assert_eq!(
        total_definition
            .get("range")
            .and_then(|range| range.get("start"))
            .and_then(|start| start.get("line"))
            .and_then(Json::as_i64),
        Some(12)
    );
    assert_eq!(
        total_definition
            .get("range")
            .and_then(|range| range.get("start"))
            .and_then(|start| start.get("character"))
            .and_then(Json::as_i64),
        Some(4)
    );

    let references = result(&messages, 10).as_array().unwrap();
    assert_eq!(references.len(), 2, "got: {references:?}");
    assert!(references
        .iter()
        .all(|location| { location.get("uri").and_then(Json::as_str) == Some(uri.as_str()) }));

    let prepare = result(&messages, 11);
    assert_eq!(
        prepare.get("placeholder").and_then(Json::as_str),
        Some("origin")
    );
    let rename = result(&messages, 12);
    let edits = rename
        .get("changes")
        .and_then(|changes| changes.get(&uri))
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(edits.len(), 4, "got: {edits:?}");
    assert!(edits
        .iter()
        .all(|edit| { edit.get("newText").and_then(Json::as_str) == Some("point") }));

    let symbols = result(&messages, 13).as_array().unwrap();
    let point = symbols
        .iter()
        .find(|symbol| symbol.get("name").and_then(Json::as_str) == Some("Point"))
        .expect("Point symbol");
    assert_eq!(point.get("kind").and_then(Json::as_i64), Some(23));
    let point_children: Vec<&str> = point
        .get("children")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|child| child.get("name").and_then(Json::as_str))
        .collect();
    assert_eq!(point_children, vec!["x", "y"]);
    let color = symbols
        .iter()
        .find(|symbol| symbol.get("name").and_then(Json::as_str) == Some("Color"))
        .expect("Color symbol");
    assert_eq!(color.get("kind").and_then(Json::as_i64), Some(10));
    let add = symbols
        .iter()
        .find(|symbol| symbol.get("name").and_then(Json::as_str) == Some("add"))
        .expect("add symbol");
    assert_eq!(add.get("kind").and_then(Json::as_i64), Some(12));
    let add_children: Vec<&str> = add
        .get("children")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|child| child.get("name").and_then(Json::as_str))
        .collect();
    assert_eq!(add_children, vec!["a", "b"]);
    let total = symbols
        .iter()
        .find(|symbol| symbol.get("name").and_then(Json::as_str) == Some("total"))
        .expect("total symbol");
    assert_eq!(total.get("kind").and_then(Json::as_i64), Some(13));
    assert_eq!(
        total
            .get("range")
            .and_then(|range| range.get("end"))
            .and_then(|end| end.get("line"))
            .and_then(Json::as_i64),
        Some(12)
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn lsp_formats_whitespace_and_offers_code_actions() {
    let dir = temp_dir("actions");
    let file = dir.join("messy.trtl");
    let messy = "import \"dep.trtl\";   \nlet x = 1\nif x = 1:\n    pass\nlet c = colour";
    std::fs::write(&file, messy).unwrap();
    let uri = uri_for(&file);
    let diagnostic = |line: i64, message: &str| {
        Json::object(vec![
            (
                "range",
                Json::object(vec![
                    (
                        "start",
                        Json::object(vec![("line", Json::Int(line)), ("character", Json::Int(0))]),
                    ),
                    (
                        "end",
                        Json::object(vec![("line", Json::Int(line)), ("character", Json::Int(1))]),
                    ),
                ]),
            ),
            ("severity", Json::Int(1)),
            ("code", Json::string("compile-error")),
            ("source", Json::string("turtly")),
            ("message", Json::string(message)),
        ])
    };
    let diagnostics = Json::Array(vec![
        Json::object(vec![
            (
                "range",
                Json::object(vec![
                    (
                        "start",
                        Json::object(vec![("line", Json::Int(0)), ("character", Json::Int(0))]),
                    ),
                    (
                        "end",
                        Json::object(vec![("line", Json::Int(0)), ("character", Json::Int(5))]),
                    ),
                ]),
            ),
            ("severity", Json::Int(2)),
            ("code", Json::string("unused-import")),
            ("source", Json::string("turtly")),
            ("message", Json::string("Unused import.")),
        ]),
        diagnostic(
            4,
            "Turtly uses the spelling `color`, not `colour`. Change `colour` to `color`.",
        ),
        diagnostic(
            2,
            "Use `==` to compare in if. `=` is only for `let` and for named arguments.",
        ),
    ]);
    let messages = vec![
        request(
            1,
            "initialize",
            Json::object(vec![("capabilities", Json::object(Vec::new()))]),
        ),
        did_open(&uri, messy),
        request(
            2,
            "textDocument/formatting",
            Json::object(vec![
                (
                    "textDocument",
                    Json::object(vec![("uri", Json::string(&uri))]),
                ),
                (
                    "options",
                    Json::object(vec![
                        ("tabSize", Json::Int(4)),
                        ("insertSpaces", Json::Bool(true)),
                    ]),
                ),
            ]),
        ),
        request(
            3,
            "textDocument/codeAction",
            Json::object(vec![
                (
                    "textDocument",
                    Json::object(vec![("uri", Json::string(&uri))]),
                ),
                (
                    "range",
                    Json::object(vec![
                        (
                            "start",
                            Json::object(vec![("line", Json::Int(0)), ("character", Json::Int(0))]),
                        ),
                        (
                            "end",
                            Json::object(vec![("line", Json::Int(4)), ("character", Json::Int(0))]),
                        ),
                    ]),
                ),
                ("context", Json::object(vec![("diagnostics", diagnostics)])),
            ]),
        ),
        request(4, "shutdown", Json::Null),
        notification("exit", Json::Null),
    ];
    let (messages, status, stderr) = run_lsp(&messages);
    assert!(status.success(), "status: {status:?} stderr: {stderr}");

    let formatting = result(&messages, 2).as_array().unwrap();
    assert_eq!(formatting.len(), 1, "got: {formatting:?}");
    let new_text = formatting[0].get("newText").and_then(Json::as_str).unwrap();
    assert_eq!(
        new_text,
        "import \"dep.trtl\";\nlet x = 1\nif x = 1:\n    pass\nlet c = colour\n"
    );
    assert_eq!(
        formatting[0]
            .get("range")
            .and_then(|range| range.get("end"))
            .and_then(|end| end.get("line"))
            .and_then(Json::as_i64),
        Some(4)
    );
    assert_eq!(
        formatting[0]
            .get("range")
            .and_then(|range| range.get("start"))
            .and_then(|start| start.get("line"))
            .and_then(Json::as_i64),
        Some(0)
    );

    let actions = result(&messages, 3).as_array().unwrap();
    let titles: Vec<&str> = actions
        .iter()
        .filter_map(|action| action.get("title").and_then(Json::as_str))
        .collect();
    for title in [
        "Remove unused import",
        "Change `colour` to `color`",
        "Use `==` for comparison",
    ] {
        assert!(titles.contains(&title), "missing {title}: {titles:?}");
    }
    let remove = actions
        .iter()
        .find(|action| action.get("title").and_then(Json::as_str) == Some("Remove unused import"))
        .unwrap();
    let edit = remove
        .get("edit")
        .and_then(|edit| edit.get("changes"))
        .and_then(|changes| changes.get(&uri))
        .and_then(Json::as_array)
        .unwrap()[0]
        .clone();
    assert_eq!(edit.get("newText").and_then(Json::as_str), Some(""));
    assert_eq!(
        edit.get("range")
            .and_then(|range| range.get("end"))
            .and_then(|end| end.get("line"))
            .and_then(Json::as_i64),
        Some(1)
    );
    let colour = actions
        .iter()
        .find(|action| {
            action.get("title").and_then(Json::as_str) == Some("Change `colour` to `color`")
        })
        .unwrap();
    let colour_new = colour
        .get("edit")
        .and_then(|edit| edit.get("changes"))
        .and_then(|changes| changes.get(&uri))
        .and_then(Json::as_array)
        .unwrap()[0]
        .get("newText")
        .and_then(Json::as_str)
        .unwrap();
    assert_eq!(colour_new, "color");
    let equals = actions
        .iter()
        .find(|action| {
            action.get("title").and_then(Json::as_str) == Some("Use `==` for comparison")
        })
        .unwrap();
    let equals_edit = &equals
        .get("edit")
        .and_then(|edit| edit.get("changes"))
        .and_then(|changes| changes.get(&uri))
        .and_then(Json::as_array)
        .unwrap()[0];
    assert_eq!(
        equals_edit.get("newText").and_then(Json::as_str),
        Some("==")
    );
    assert_eq!(
        equals_edit
            .get("range")
            .and_then(|range| range.get("start"))
            .and_then(|start| start.get("character"))
            .and_then(Json::as_i64),
        Some(5)
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn lsp_reports_protocol_errors_and_exit_codes() {
    let dir = temp_dir("errors");
    let file = dir.join("main.trtl");
    std::fs::write(&file, "let x = 1\noutput.nl(x)\n").unwrap();
    let uri = uri_for(&file);
    let messages = vec![
        request(
            1,
            "initialize",
            Json::object(vec![("capabilities", Json::object(Vec::new()))]),
        ),
        request(2, "turtly/unknown", Json::Null),
        request(
            3,
            "textDocument/hover",
            doc_params(
                &uri,
                Json::object(vec![("line", Json::Int(0)), ("character", Json::Int(0))]),
            ),
        ),
        request(4, "shutdown", Json::Null),
        notification("exit", Json::Null),
    ];
    let (messages, status, stderr) = run_lsp(&messages);
    assert!(status.success(), "status: {status:?} stderr: {stderr}");
    let unknown = response(&messages, 2).get("error").unwrap();
    assert_eq!(unknown.get("code").and_then(Json::as_i64), Some(-32601));
    let unopened = response(&messages, 3).get("error").unwrap();
    assert_eq!(unopened.get("code").and_then(Json::as_i64), Some(-32602));
    assert!(unopened
        .get("message")
        .and_then(Json::as_str)
        .unwrap()
        .contains("not open"));

    let (_, status, _) = run_lsp(&[notification("exit", Json::Null)]);
    assert_eq!(status.code(), Some(1));

    let invalid_name = vec![
        request(
            1,
            "initialize",
            Json::object(vec![("capabilities", Json::object(Vec::new()))]),
        ),
        did_open(&uri, "let x = 1\noutput.nl(x)\n"),
        request(
            2,
            "textDocument/rename",
            Json::object(vec![
                (
                    "textDocument",
                    Json::object(vec![("uri", Json::string(&uri))]),
                ),
                (
                    "position",
                    Json::object(vec![("line", Json::Int(0)), ("character", Json::Int(4))]),
                ),
                ("newName", Json::string("1bad")),
            ]),
        ),
        request(3, "shutdown", Json::Null),
        notification("exit", Json::Null),
    ];
    let (messages, status, stderr) = run_lsp(&invalid_name);
    assert!(status.success(), "status: {status:?} stderr: {stderr}");
    let error = response(&messages, 2).get("error").unwrap();
    assert_eq!(error.get("code").and_then(Json::as_i64), Some(-32602));

    let bad_arg = turtly()
        .arg("lsp")
        .arg("--bogus")
        .output()
        .expect("turtly lsp should run");
    assert_eq!(bad_arg.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_arg.stderr).contains("I don't know the lsp option"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn lsp_highlights_occurrences_and_folds_indented_blocks() {
    let dir = temp_dir("highlights");
    let file = dir.join("main.trtl");
    let source = "func greet(name):\n    if name == \"greet\":\n        return \"Hello!\"; // greet //\n    return \"Hello, \" + name;\noutput.nl(greet(\"Ada\"));\n";
    std::fs::write(&file, source).unwrap();
    let uri = uri_for(&file);
    let greet_use = source.find("greet(name)").unwrap() + 1;
    let messages = vec![
        request(
            1,
            "initialize",
            Json::object(vec![("capabilities", Json::object(Vec::new()))]),
        ),
        did_open(&uri, source),
        request(
            2,
            "textDocument/documentHighlight",
            doc_params(&uri, position_at(source, greet_use)),
        ),
        request(
            3,
            "textDocument/documentHighlight",
            doc_params(
                &uri,
                position_at(source, source.find("if name").unwrap() + 4),
            ),
        ),
        request(
            4,
            "textDocument/foldingRange",
            Json::object(vec![(
                "textDocument",
                Json::object(vec![("uri", Json::string(&uri))]),
            )]),
        ),
        request(5, "shutdown", Json::Null),
        notification("exit", Json::Null),
    ];
    let (messages, status, stderr) = run_lsp(&messages);
    assert!(status.success(), "status: {status:?} stderr: {stderr}");
    let highlights = result(&messages, 2).as_array().unwrap();
    assert_eq!(highlights.len(), 2, "got: {highlights:?}");
    let lines: Vec<i64> = highlights
        .iter()
        .map(|item| {
            item.get("range")
                .and_then(|range| range.get("start"))
                .and_then(|start| start.get("line"))
                .and_then(Json::as_i64)
                .unwrap()
        })
        .collect();
    assert_eq!(lines, vec![0, 4]);
    let reserved = result(&messages, 3).as_array().unwrap();
    assert!(reserved.is_empty(), "got: {reserved:?}");
    let ranges = result(&messages, 4).as_array().unwrap();
    let pairs: Vec<(i64, i64)> = ranges
        .iter()
        .map(|range| {
            (
                range.get("startLine").and_then(Json::as_i64).unwrap(),
                range.get("endLine").and_then(Json::as_i64).unwrap(),
            )
        })
        .collect();
    assert_eq!(pairs, vec![(0, 3), (1, 2)]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn standalone_lsp_binary_serves_the_same_protocol() {
    let messages = vec![
        request(
            1,
            "initialize",
            Json::object(vec![("capabilities", Json::object(Vec::new()))]),
        ),
        request(2, "shutdown", Json::Null),
        notification("exit", Json::Null),
    ];
    let mut input = String::new();
    for message in &messages {
        input.push_str(&frame(message));
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_turtly-lsp"))
        .arg("--stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("turtly-lsp should start");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "status: {:?} stderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let replies = parse_frames(&output.stdout);
    assert!(result(&replies, 1).get("serverInfo").is_some());
    assert_eq!(result(&replies, 2), &Json::Null);

    let bad_arg = Command::new(env!("CARGO_BIN_EXE_turtly-lsp"))
        .arg("--bogus")
        .output()
        .expect("turtly-lsp should run");
    assert_eq!(bad_arg.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_arg.stderr).contains("I don't know the lsp option"));
}
