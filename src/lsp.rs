use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use crate::ast::*;
use crate::compiler::{compile_with_options, CompileOptions};
use crate::json::Json;
use crate::lexer::{lex, normalize_source};
use crate::lint::{lint_source, LintDiagnostic, Severity};
use crate::parser::parse;

const KEYWORDS: &[(&str, &str)] = &[
    ("let", "`let name = value;` declares a variable or updates an existing one. Inside a function it creates a local variable."),
    ("const", "`const NAME = value;` declares a read-only constant. Dictionaries, lists, and records reachable from it are deeply read-only."),
    ("path", "`path name = \"~/folder\";` declares a path variable. Backslashes become `/`, repeated slashes collapse, and `~` means the home folder."),
    ("dict", "`dict name = [...];` declares a positional or keyed dictionary."),
    ("list", "`list name = [...];` declares an ordered mutable list."),
    ("func", "`func name(a, b = default):` declares a function. Functions are declared at the top level and may be called before their declaration."),
    ("if", "`if condition:` runs an indented block when the condition is truthy. Add `elif` and `else` branches after it."),
    ("elif", "`elif condition:` checks another condition after an `if` or `elif` branch."),
    ("else", "`else:` runs when the earlier `if` and `elif` conditions were false."),
    ("while", "`while condition:` repeats an indented block while the condition stays truthy."),
    ("for", "`for item in collection:` loops over a range, list, dictionary, or text characters. The loop variable stays in scope after the loop."),
    ("in", "Used in `for name in collection:` and as the membership test `value in collection`. `not in` is its negation."),
    ("return", "`return value;` returns a value from a function. Bare `return;` returns `null`."),
    ("break", "`break;` leaves the nearest `while` or `for` loop. It is a compile error outside a loop."),
    ("continue", "`continue;` skips to the next iteration of the nearest loop."),
    ("pass", "`pass` does nothing and fills an otherwise empty block."),
    ("stop", "`stop;` ends the whole program immediately with exit code 0, even from inside a function."),
    ("suppress", "A `suppress:` block catches runtime and unresolved-name failures in each statement. `suppress();` protects the whole enclosing function or main program."),
    ("try", "A `try:` block catches runtime and host failures in `catch name:`."),
    ("catch", "A `catch name:` block follows `try:` and receives a keyed dictionary with `message`, `line`, `kind`, and `stack`."),
    ("import", "`import \"relative/module.trtl\";` loads one module relative to the importing file."),
    ("export", "`export func name(...):` makes a top-level function available to importing files."),
    ("record", "`record Name:` declares named fields followed by an indented field block. Construct records as `Name(value1, value2)` in field order."),
    ("enum", "`enum Name:` declares named cases followed by an indented case block. Use a case as `Name.case`."),
    ("global", "`global name` on its own line inside a function lets a shortcut assignment change an existing global."),
    ("and", "`and` short-circuits and returns one of its operands."),
    ("or", "`or` short-circuits and returns one of its operands."),
    ("not", "`not value` flips truthiness; `not in` tests that a value is absent from a collection or text."),
    ("null", "`null` is the deliberate empty value. It is falsey and displays as `null`."),
    ("true", "`true` is a boolean value. `true` and `false` are accepted in any letter case."),
    ("false", "`false` is a boolean value. `true` and `false` are accepted in any letter case."),
    ("match", "`match value:` compares a value against `case` branches using `==`. `match` is a soft keyword and can still be a variable name."),
    ("case", "`case value:` starts one branch of a `match` block. `case _:` matches every value and must come last."),
];

const SOFT_RESERVED: &[&str] = &[
    "class", "id", "page", "window", "icon", "set", "enable", "disable", "tab", "name", "button",
    "dropdown", "image", "upload", "video", "yield",
];

const BUILTINS: &[(&str, &str, &str)] = &[
    (
        "output",
        "output(...values)",
        "Writes displayed values separated by spaces without a newline. Up to 255 arguments.",
    ),
    (
        "output.nl",
        "output.nl(...values)",
        "Writes displayed values separated by spaces, then a newline. Up to 255 arguments.",
    ),
    (
        "input",
        "input(prompt?)",
        "Writes an optional prompt, reads one line from the host, and removes the line ending.",
    ),
    (
        "len",
        "len(value)",
        "Returns the character count, item count, or range size as an `int`.",
    ),
    (
        "str",
        "str(value)",
        "Returns the displayed form of a value as text.",
    ),
    (
        "int",
        "int(value)",
        "Converts a number or whole-number text to a whole number, truncating toward zero.",
    ),
    (
        "float",
        "float(value)",
        "Converts a number or decimal text to a decimal number.",
    ),
    ("flt", "flt(value)", "Alias for `float(value)`."),
    (
        "bool",
        "bool(value)",
        "Converts a value using truthiness rules.",
    ),
    ("boolean", "boolean(value)", "Alias for `bool(value)`."),
    (
        "abs",
        "abs(n)",
        "Returns the absolute value while keeping the number type.",
    ),
    (
        "floor",
        "floor(n)",
        "Returns the largest whole number at or below `n`.",
    ),
    (
        "ceil",
        "ceil(n)",
        "Returns the smallest whole number at or above `n`.",
    ),
    (
        "sqrt",
        "sqrt(n)",
        "Returns the square root as a decimal number.",
    ),
    ("min", "min(a, b)", "Returns the smaller of two numbers."),
    ("max", "max(a, b)", "Returns the larger of two numbers."),
    (
        "range",
        "range(start, stop)",
        "Returns an inclusive range for `for` loops.",
    ),
    (
        "round",
        "round(value)",
        "Rounds to a whole number, or `value[near:places]` / `value[cut:places]`.",
    ),
    (
        "random",
        "random(value, stop?)",
        "Picks a value from a dictionary/text or a number between two bounds.",
    ),
    (
        "sleep",
        "sleep(seconds)",
        "Pauses for the given number of seconds and returns `null`.",
    ),
    ("sin", "sin(n)", "Returns the sine of an angle in radians."),
    (
        "cos",
        "cos(n)",
        "Returns the cosine of an angle in radians.",
    ),
    (
        "tan",
        "tan(n)",
        "Returns the tangent of an angle in radians.",
    ),
    (
        "log",
        "log(n)",
        "Returns the natural logarithm of a positive number.",
    ),
    ("exp", "exp(n)", "Returns e raised to the given power."),
    (
        "clamp",
        "clamp(value, low, high)",
        "Keeps a value between `low` and `high`.",
    ),
    (
        "now",
        "now()",
        "Returns Unix time in seconds as a decimal number.",
    ),
    (
        "assert",
        "assert(condition, message?)",
        "Fails with a friendly runtime error when the condition is falsey.",
    ),
    (
        "assert_eq",
        "assert_eq(actual, expected)",
        "Fails with a friendly runtime error when the two values are not equal.",
    ),
];

const METHODS: &[(&str, &str, &str)] = &[
    ("len", "len()", "Returns the number of characters or items."),
    (
        "contains",
        "contains(value)",
        "Tests whether a collection or text contains a value.",
    ),
    ("cap", "cap()", "Uppercases the first character of text."),
    ("caps", "caps()", "Uppercases all characters of text."),
    ("up", "up()", "Uppercases all characters of text."),
    ("low", "low()", "Lowercases all characters of text."),
    (
        "count",
        "count(value)",
        "Counts how many times a value appears.",
    ),
    (
        "find",
        "find(value)",
        "Finds the first position of a value.",
    ),
    ("add", "add(value)", "Adds an item to a list or dictionary."),
    (
        "remove",
        "remove(value)",
        "Removes an item from a dictionary.",
    ),
    (
        "file.create",
        "file.create(folder, content)",
        "Creates or replaces a file in a folder. Needs filesystem permission.",
    ),
    (
        "file.trash",
        "file.trash()",
        "Moves a file to the system trash. Needs filesystem permission.",
    ),
    (
        "list",
        "list()",
        "Lists files and folders in a folder path.",
    ),
    ("write", "write(text)", "Writes text to a path."),
    ("read", "read()", "Reads UTF-8 text from a path."),
    (
        "insert",
        "insert(index, value)",
        "Inserts a value into a list at a 1-based position.",
    ),
    (
        "pop",
        "pop()",
        "Removes and returns the last item of a list.",
    ),
    ("sort", "sort()", "Sorts a list in place and returns it."),
    (
        "map",
        "map(function)",
        "Reserved for closures and returns a friendly runtime error.",
    ),
    (
        "filter",
        "filter(function)",
        "Reserved for closures and returns a friendly runtime error.",
    ),
    (
        "reduce",
        "reduce(function, initial)",
        "Reserved for closures and returns a friendly runtime error.",
    ),
    ("sum", "sum()", "Adds all numbers in a list."),
    ("keys", "keys()", "Returns a list of dictionary keys."),
    ("values", "values()", "Returns a list of dictionary values."),
    (
        "enumerate",
        "enumerate()",
        "Returns a list of index/value or key/value pairs.",
    ),
    ("split", "split(separator)", "Splits text into a list."),
    (
        "join",
        "join(separator)",
        "Joins a list of text values with a separator.",
    ),
    (
        "trim",
        "trim()",
        "Removes surrounding whitespace from text.",
    ),
    (
        "replace",
        "replace(old, new)",
        "Replaces occurrences of old text with new text.",
    ),
    (
        "starts_with",
        "starts_with(prefix)",
        "Tests whether text starts with a prefix.",
    ),
    (
        "ends_with",
        "ends_with(suffix)",
        "Tests whether text ends with a suffix.",
    ),
];

#[derive(Clone)]
struct Document {
    text: String,
    version: Option<i64>,
}

#[derive(Clone, Debug)]
struct Word {
    text: String,
    line0: u32,
    start_utf16: u32,
    end_utf16: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SymKind {
    Function,
    Record,
    Enum,
    Variable,
    Constant,
    Field,
    EnumCase,
    Parameter,
    Local,
}

impl SymKind {
    fn symbol_kind(self) -> i64 {
        match self {
            SymKind::Function => 12,
            SymKind::Record => 23,
            SymKind::Enum => 10,
            SymKind::Variable | SymKind::Parameter | SymKind::Local => 13,
            SymKind::Constant => 14,
            SymKind::Field => 8,
            SymKind::EnumCase => 22,
        }
    }

    fn completion_kind(self) -> i64 {
        match self {
            SymKind::Function => 3,
            SymKind::Record => 22,
            SymKind::Enum => 13,
            SymKind::Variable | SymKind::Parameter | SymKind::Local => 6,
            SymKind::Constant => 21,
            SymKind::Field => 10,
            SymKind::EnumCase => 20,
        }
    }

    fn label(self) -> &'static str {
        match self {
            SymKind::Function => "function",
            SymKind::Record => "record",
            SymKind::Enum => "enum",
            SymKind::Variable => "variable",
            SymKind::Constant => "constant",
            SymKind::Field => "field",
            SymKind::EnumCase => "enum case",
            SymKind::Parameter => "parameter",
            SymKind::Local => "local variable",
        }
    }
}

#[derive(Clone, Debug)]
struct ParamDoc {
    name: String,
    default: Option<String>,
    line0: u32,
    start_utf16: u32,
    end_utf16: u32,
}

#[derive(Clone, Debug)]
struct SymbolDoc {
    name: String,
    kind: SymKind,
    detail: String,
    doc: String,
    line0: u32,
    start_utf16: u32,
    end_utf16: u32,
    end_line0: u32,
    container: Option<String>,
    params: Vec<ParamDoc>,
}

#[derive(Default)]
struct DocumentModel {
    symbols: Vec<SymbolDoc>,
    functions: HashMap<String, Vec<ParamDoc>>,
    records: HashMap<String, Vec<String>>,
    enums: HashMap<String, Vec<String>>,
    imports: Vec<(String, u32)>,
}

pub fn lsp_command(args: &[String]) -> Result<i32, String> {
    for arg in args {
        if arg != "--stdio" {
            return Err(format!(
                "Oops! I don't know the lsp option `{arg}`.\nThe language server speaks LSP over stdin and stdout."
            ));
        }
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = io::BufReader::new(stdin.lock());
    let mut writer = stdout.lock();
    serve(&mut reader, &mut writer)
}

fn serve<R: BufRead, W: Write>(reader: &mut R, writer: &mut W) -> Result<i32, String> {
    let mut server = Server::default();
    loop {
        let Some(message) = read_message(reader)? else {
            return Ok(if server.shutdown { 0 } else { 1 });
        };
        let method = message
            .get("method")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        let params = message.get("params").cloned().unwrap_or(Json::Null);
        let id = message.get("id").cloned();
        let mut exit_code = None;
        if method == "exit" {
            exit_code = Some(if server.shutdown { 0 } else { 1 });
        } else if let Some(id) = id {
            let response = match server.handle_request(&method, &params) {
                Ok(result) => Json::object(vec![
                    ("jsonrpc", Json::string("2.0")),
                    ("id", id),
                    ("result", result),
                ]),
                Err(error) => Json::object(vec![
                    ("jsonrpc", Json::string("2.0")),
                    ("id", id),
                    (
                        "error",
                        Json::object(vec![
                            ("code", Json::Int(error.code)),
                            ("message", Json::string(error.message)),
                        ]),
                    ),
                ]),
            };
            write_message(writer, &response)?;
        } else {
            server.handle_notification(&method, &params);
        }
        for notification in server.outbox.drain(..) {
            write_message(writer, &notification)?;
        }
        if let Some(code) = exit_code {
            return Ok(code);
        }
    }
}

struct RpcError {
    code: i64,
    message: String,
}

impl RpcError {
    fn invalid_params(message: impl Into<String>) -> Self {
        Self {
            code: -32602,
            message: message.into(),
        }
    }

    fn method_not_found(method: &str) -> Self {
        Self {
            code: -32601,
            message: format!("Unknown request method `{method}`."),
        }
    }
}

#[derive(Default)]
struct Server {
    documents: HashMap<String, Document>,
    shutdown: bool,
    outbox: Vec<Json>,
}

impl Server {
    fn handle_request(&mut self, method: &str, params: &Json) -> Result<Json, RpcError> {
        match method {
            "initialize" => Ok(initialize_result()),
            "shutdown" => {
                self.shutdown = true;
                Ok(Json::Null)
            }
            "textDocument/completion" | "completionItem/resolve" => {
                if method == "completionItem/resolve" {
                    return Ok(params.clone());
                }
                self.completion(params)
            }
            "textDocument/hover" => self.hover(params),
            "textDocument/signatureHelp" => self.signature_help(params),
            "textDocument/definition" => self.definition(params),
            "textDocument/references" => self.references(params),
            "textDocument/rename" => self.rename(params),
            "textDocument/documentSymbol" => self.document_symbols(params),
            "textDocument/formatting" => self.formatting(params),
            "textDocument/codeAction" => self.code_actions(params),
            "textDocument/documentHighlight" => self.document_highlights(params),
            "textDocument/foldingRange" => self.folding_ranges(params),
            "textDocument/prepareRename" => self.prepare_rename(params),
            _ => Err(RpcError::method_not_found(method)),
        }
    }

    fn handle_notification(&mut self, method: &str, params: &Json) {
        match method {
            "textDocument/didOpen" => {
                let Some(item) = params.get("textDocument") else {
                    return;
                };
                let Some(uri) = item.get("uri").and_then(Json::as_str) else {
                    return;
                };
                let text = item
                    .get("text")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string();
                let version = item.get("version").and_then(Json::as_i64);
                self.documents
                    .insert(uri.to_string(), Document { text, version });
                self.publish_diagnostics(uri);
            }
            "textDocument/didChange" => {
                let Some(uri) = document_uri(params) else {
                    return;
                };
                let Some(changes) = params.get("contentChanges").and_then(Json::as_array) else {
                    return;
                };
                let Some(text) = changes
                    .iter()
                    .rev()
                    .find_map(|change| change.get("text").and_then(Json::as_str))
                else {
                    return;
                };
                let version = params
                    .get("textDocument")
                    .and_then(|document| document.get("version"))
                    .and_then(Json::as_i64);
                self.documents.insert(
                    uri.to_string(),
                    Document {
                        text: text.to_string(),
                        version,
                    },
                );
                self.publish_diagnostics(uri);
            }
            "textDocument/didSave" => {
                let Some(uri) = document_uri(params) else {
                    return;
                };
                if let Some(text) = params.get("text").and_then(Json::as_str) {
                    if let Some(document) = self.documents.get_mut(uri) {
                        document.text = text.to_string();
                    }
                }
                self.publish_diagnostics(uri);
            }
            "textDocument/didClose" => {
                let Some(uri) = document_uri(params) else {
                    return;
                };
                self.documents.remove(uri);
                self.outbox.push(Json::object(vec![
                    ("jsonrpc", Json::string("2.0")),
                    ("method", Json::string("textDocument/publishDiagnostics")),
                    (
                        "params",
                        Json::object(vec![
                            ("uri", Json::string(uri)),
                            ("diagnostics", Json::Array(Vec::new())),
                        ]),
                    ),
                ]));
            }
            _ => {}
        }
    }

    fn document(&self, params: &Json) -> Result<(String, Document), RpcError> {
        let uri = document_uri(params)
            .ok_or_else(|| RpcError::invalid_params("This request needs a textDocument.uri."))?;
        let document = self.documents.get(uri).cloned().ok_or_else(|| {
            RpcError::invalid_params(format!("The document `{uri}` is not open."))
        })?;
        Ok((uri.to_string(), document))
    }

    fn position(params: &Json) -> Result<(u32, u32), RpcError> {
        let position = params
            .get("position")
            .ok_or_else(|| RpcError::invalid_params("This request needs a position."))?;
        let line = position
            .get("line")
            .and_then(Json::as_i64)
            .ok_or_else(|| RpcError::invalid_params("The position needs a line."))?;
        let character = position
            .get("character")
            .and_then(Json::as_i64)
            .ok_or_else(|| RpcError::invalid_params("The position needs a character."))?;
        Ok((line.max(0) as u32, character.max(0) as u32))
    }

    fn publish_diagnostics(&mut self, uri: &str) {
        let Some(document) = self.documents.get(uri).cloned() else {
            return;
        };
        let diagnostics = diagnostics_for(uri, &document.text);
        let mut entries = vec![
            ("uri", Json::string(uri)),
            ("diagnostics", Json::Array(diagnostics)),
        ];
        if let Some(version) = document.version {
            entries.push(("version", Json::Int(version)));
        }
        self.outbox.push(Json::object(vec![
            ("jsonrpc", Json::string("2.0")),
            ("method", Json::string("textDocument/publishDiagnostics")),
            ("params", Json::object(entries)),
        ]));
    }

    fn completion(&self, params: &Json) -> Result<Json, RpcError> {
        let (_, document) = self.document(params)?;
        let (line0, character) = Self::position(params)?;
        let text = &document.text;
        let line = line_chars(text, line0);
        let caret = utf16_to_char_index(&line, character);
        let prefix_start = word_start_char(&line, caret);
        let prefix: String = line[prefix_start..caret].iter().collect();
        let before_word = line[..prefix_start]
            .iter()
            .rev()
            .find(|ch| !ch.is_whitespace())
            .copied();
        let word_before_dot = if before_word == Some('.') {
            let before_dot = prefix_start.saturating_sub(1);
            let start = word_start_char(&line, before_dot);
            let word: String = line[start..before_dot].iter().collect();
            Some(word)
        } else {
            None
        };
        let replace_range = range_json(
            line0,
            char_col_to_utf16(&line, prefix_start),
            line0,
            character,
        );
        let model = build_model(text);
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        if let Some(receiver) = word_before_dot {
            if receiver == "output" {
                push_completion(
                    &mut items,
                    &mut seen,
                    "nl",
                    prefix.as_str(),
                    3,
                    "output.nl(...values)",
                    "Writes displayed values separated by spaces, then a newline.",
                    &replace_range,
                );
            }
            if let Some(record) = model.records.get(&receiver) {
                for field in record {
                    push_completion(
                        &mut items,
                        &mut seen,
                        field,
                        prefix.as_str(),
                        10,
                        &format!("{receiver}.{field}"),
                        &format!("Field `{field}` of record `{receiver}`."),
                        &replace_range,
                    );
                }
            }
            if let Some(cases) = model.enums.get(&receiver) {
                for case in cases {
                    push_completion(
                        &mut items,
                        &mut seen,
                        case,
                        prefix.as_str(),
                        20,
                        &format!("{receiver}.{case}"),
                        &format!("Enum case `{case}` of `{receiver}`."),
                        &replace_range,
                    );
                }
            }
            for (name, signature, doc) in METHODS {
                push_completion(
                    &mut items,
                    &mut seen,
                    name,
                    prefix.as_str(),
                    2,
                    signature,
                    doc,
                    &replace_range,
                );
            }
            for symbol in model
                .symbols
                .iter()
                .filter(|symbol| matches!(symbol.kind, SymKind::Field | SymKind::EnumCase))
            {
                push_completion(
                    &mut items,
                    &mut seen,
                    &symbol.name,
                    prefix.as_str(),
                    symbol.kind.completion_kind(),
                    &symbol.detail,
                    &symbol.doc,
                    &replace_range,
                );
            }
        } else {
            for (name, doc) in KEYWORDS {
                push_completion(
                    &mut items,
                    &mut seen,
                    name,
                    prefix.as_str(),
                    14,
                    "keyword",
                    doc,
                    &replace_range,
                );
            }
            for (name, signature, doc) in BUILTINS {
                push_completion(
                    &mut items,
                    &mut seen,
                    name,
                    prefix.as_str(),
                    3,
                    signature,
                    doc,
                    &replace_range,
                );
            }
            for symbol in symbols_in_scope(&model, line0) {
                push_completion(
                    &mut items,
                    &mut seen,
                    &symbol.name,
                    prefix.as_str(),
                    symbol.kind.completion_kind(),
                    &symbol.detail,
                    &symbol.doc,
                    &replace_range,
                );
            }
            for name in SOFT_RESERVED {
                push_completion(
                    &mut items,
                    &mut seen,
                    name,
                    prefix.as_str(),
                    20,
                    "reserved",
                    "Reserved for a future Turtly feature and cannot start a line yet.",
                    &replace_range,
                );
            }
        }
        Ok(Json::Array(items))
    }

    fn hover(&self, params: &Json) -> Result<Json, RpcError> {
        let (_, document) = self.document(params)?;
        let (line0, character) = Self::position(params)?;
        let text = &document.text;
        let Some(word) = word_at(text, line0, character) else {
            return Ok(Json::Null);
        };
        let model = build_model(text);
        let mut markdown = None;
        if let Some(symbol) = find_symbol(&model, &word.text, line0) {
            markdown = Some(symbol_markdown(symbol));
        }
        if markdown.is_none() {
            if let Some((_, doc)) = KEYWORDS.iter().find(|(name, _)| *name == word.text) {
                markdown = Some(format!("```turtly\n{}\n```\n\n{}", word.text, doc));
            }
        }
        if markdown.is_none() {
            if let Some((_, signature, doc)) =
                BUILTINS.iter().find(|(name, _, _)| *name == word.text)
            {
                markdown = Some(format!("```turtly\n{signature}\n```\n\n{doc}"));
            }
        }
        if markdown.is_none() {
            if let Some((_, signature, doc)) =
                METHODS.iter().find(|(name, _, _)| *name == word.text)
            {
                markdown = Some(format!("```turtly\n{signature}\n```\n\n{doc}"));
            }
        }
        let Some(value) = markdown else {
            return Ok(Json::Null);
        };
        Ok(Json::object(vec![
            (
                "contents",
                Json::object(vec![
                    ("kind", Json::string("markdown")),
                    ("value", Json::string(value)),
                ]),
            ),
            (
                "range",
                range_json(word.line0, word.start_utf16, word.line0, word.end_utf16),
            ),
        ]))
    }

    fn signature_help(&self, params: &Json) -> Result<Json, RpcError> {
        let (_, document) = self.document(params)?;
        let (line0, character) = Self::position(params)?;
        let text = &document.text;
        let Some(context) = call_context(text, line0, character) else {
            return Ok(Json::Null);
        };
        let model = build_model(text);
        let mut signatures = Vec::new();
        let mut active_parameter = context.active as u32;
        if let Some(params) = model.functions.get(&context.callee) {
            let label = format!(
                "func {}({})",
                context.callee,
                params
                    .iter()
                    .map(|param| param.display())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let parameter_json: Vec<Json> = params
                .iter()
                .map(|param| {
                    Json::object(vec![
                        ("label", Json::string(param.display())),
                        (
                            "documentation",
                            Json::string(format!("Parameter `{}`.", param.name)),
                        ),
                    ])
                })
                .collect();
            if !parameter_json.is_empty() {
                active_parameter = active_parameter.min(parameter_json.len() as u32 - 1);
            } else {
                active_parameter = 0;
            }
            signatures.push(Json::object(vec![
                ("label", Json::string(label)),
                (
                    "documentation",
                    Json::string(format!("User-defined function `{}`.", context.callee)),
                ),
                ("parameters", Json::Array(parameter_json)),
            ]));
        } else if let Some((_, signature, doc)) =
            BUILTINS.iter().find(|(name, _, _)| *name == context.callee)
        {
            signatures.push(builtin_signature_json(
                signature,
                doc,
                &mut active_parameter,
            ));
        } else if let Some((_, signature, doc)) =
            METHODS.iter().find(|(name, _, _)| *name == context.callee)
        {
            signatures.push(builtin_signature_json(
                signature,
                doc,
                &mut active_parameter,
            ));
        } else if let Some((_, method)) = context.callee.rsplit_once('.') {
            if let Some((_, signature, doc)) = METHODS.iter().find(|(name, _, _)| *name == method) {
                let owned = signature.to_string();
                let doc = doc.to_string();
                let display = if owned.starts_with(method) {
                    owned
                } else {
                    format!("{method}{}", &owned[method.len()..])
                };
                signatures.push(builtin_signature_json(
                    &display,
                    &doc,
                    &mut active_parameter,
                ));
            }
        }
        if signatures.is_empty() {
            return Ok(Json::Null);
        }
        Ok(Json::object(vec![
            ("signatures", Json::Array(signatures)),
            ("activeSignature", Json::Int(0)),
            ("activeParameter", Json::Int(active_parameter as i64)),
        ]))
    }

    fn definition(&self, params: &Json) -> Result<Json, RpcError> {
        let (uri, document) = self.document(params)?;
        let (line0, character) = Self::position(params)?;
        let text = &document.text;
        let Some(word) = word_at(text, line0, character) else {
            return Ok(Json::Null);
        };
        let model = build_model(text);
        if let Some(symbol) = find_symbol(&model, &word.text, line0) {
            return Ok(symbol_location(&uri, symbol));
        }
        if let Some(path) = uri_to_path(&uri) {
            if let Some(location) = imported_definition(&path, &model, &word.text) {
                return Ok(location);
            }
        }
        Ok(Json::Null)
    }

    fn references(&self, params: &Json) -> Result<Json, RpcError> {
        let (uri, document) = self.document(params)?;
        let (line0, character) = Self::position(params)?;
        let text = &document.text;
        let Some(word) = word_at(text, line0, character) else {
            return Ok(Json::Array(Vec::new()));
        };
        if is_reserved(&word.text) {
            return Ok(Json::Array(Vec::new()));
        }
        let include_declaration = params
            .get("context")
            .and_then(|context| context.get("includeDeclaration"))
            .and_then(Json::as_bool)
            .unwrap_or(true);
        let model = build_model(text);
        let declarations: HashSet<(u32, u32)> = model
            .symbols
            .iter()
            .filter(|symbol| symbol.name == word.text)
            .map(|symbol| (symbol.line0, symbol.start_utf16))
            .collect();
        let mut locations = Vec::new();
        for occurrence in scan_words(text) {
            if occurrence.text != word.text {
                continue;
            }
            if !include_declaration
                && declarations.contains(&(occurrence.line0, occurrence.start_utf16))
            {
                continue;
            }
            locations.push(Json::object(vec![
                ("uri", Json::string(&uri)),
                (
                    "range",
                    range_json(
                        occurrence.line0,
                        occurrence.start_utf16,
                        occurrence.line0,
                        occurrence.end_utf16,
                    ),
                ),
            ]));
        }
        Ok(Json::Array(locations))
    }

    fn prepare_rename(&self, params: &Json) -> Result<Json, RpcError> {
        let (_, document) = self.document(params)?;
        let (line0, character) = Self::position(params)?;
        let Some(word) = word_at(&document.text, line0, character) else {
            return Ok(Json::Null);
        };
        if is_reserved(&word.text) {
            return Ok(Json::Null);
        }
        Ok(Json::object(vec![
            (
                "range",
                range_json(word.line0, word.start_utf16, word.line0, word.end_utf16),
            ),
            ("placeholder", Json::string(&word.text)),
        ]))
    }

    fn rename(&self, params: &Json) -> Result<Json, RpcError> {
        let (uri, document) = self.document(params)?;
        let (line0, character) = Self::position(params)?;
        let new_name = params
            .get("newName")
            .and_then(Json::as_str)
            .ok_or_else(|| RpcError::invalid_params("This request needs a newName."))?;
        if !valid_name(new_name) {
            return Err(RpcError::invalid_params(format!(
                "`{new_name}` isn't a valid Turtly name. Use letters, digits, and underscores, starting with a letter or underscore, and avoid keywords."
            )));
        }
        let text = &document.text;
        let Some(word) = word_at(text, line0, character) else {
            return Err(RpcError::invalid_params(
                "Put the cursor on a variable, parameter, function, record, or enum name to rename it.",
            ));
        };
        if is_reserved(&word.text) {
            return Err(RpcError::invalid_params(format!(
                "`{}` is a keyword or reserved word and can't be renamed.",
                word.text
            )));
        }
        let mut edits = Vec::new();
        for occurrence in scan_words(text) {
            if occurrence.text != word.text {
                continue;
            }
            edits.push(Json::object(vec![
                (
                    "range",
                    range_json(
                        occurrence.line0,
                        occurrence.start_utf16,
                        occurrence.line0,
                        occurrence.end_utf16,
                    ),
                ),
                ("newText", Json::string(new_name)),
            ]));
        }
        let changes = vec![(uri, Json::Array(edits))];
        Ok(Json::object(vec![("changes", Json::Object(changes))]))
    }

    fn document_highlights(&self, params: &Json) -> Result<Json, RpcError> {
        let (_, document) = self.document(params)?;
        let (line0, character) = Self::position(params)?;
        let Some(word) = word_at(&document.text, line0, character) else {
            return Ok(Json::Array(Vec::new()));
        };
        if is_reserved(&word.text) {
            return Ok(Json::Array(Vec::new()));
        }
        let highlights = scan_words(&document.text)
            .into_iter()
            .filter(|occurrence| occurrence.text == word.text)
            .map(|occurrence| {
                Json::object(vec![
                    (
                        "range",
                        range_json(
                            occurrence.line0,
                            occurrence.start_utf16,
                            occurrence.line0,
                            occurrence.end_utf16,
                        ),
                    ),
                    ("kind", Json::Int(1)),
                ])
            })
            .collect();
        Ok(Json::Array(highlights))
    }

    fn folding_ranges(&self, params: &Json) -> Result<Json, RpcError> {
        let (_, document) = self.document(params)?;
        let lines: Vec<&str> = document
            .text
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
            .collect();
        let indent = |line: &str| -> usize {
            line.chars()
                .take_while(|ch| *ch == ' ' || *ch == '\t')
                .map(|ch| if ch == '\t' { 4 } else { 1 })
                .sum()
        };
        let mut ranges = Vec::new();
        for start in 0..lines.len() {
            if !lines[start].trim().ends_with(':') {
                continue;
            }
            let base = indent(lines[start]);
            let mut end = start;
            for (line, text) in lines.iter().enumerate().skip(start + 1) {
                if text.trim().is_empty() {
                    continue;
                }
                if indent(text) <= base {
                    break;
                }
                end = line;
            }
            if end > start {
                ranges.push(Json::object(vec![
                    ("startLine", Json::Int(start as i64)),
                    ("endLine", Json::Int(end as i64)),
                ]));
            }
        }
        Ok(Json::Array(ranges))
    }

    fn document_symbols(&self, params: &Json) -> Result<Json, RpcError> {
        let (_, document) = self.document(params)?;
        let text = &document.text;
        let model = build_model(text);
        let lines = split_lines(text);
        let mut result = Vec::new();
        for symbol in model
            .symbols
            .iter()
            .filter(|symbol| symbol.container.is_none())
        {
            result.push(document_symbol_json(symbol, &model, &lines));
        }
        Ok(Json::Array(result))
    }

    fn formatting(&self, params: &Json) -> Result<Json, RpcError> {
        let (_, document) = self.document(params)?;
        let text = &document.text;
        let formatted = format_document_text(text);
        if formatted == *text {
            return Ok(Json::Array(Vec::new()));
        }
        let (end_line, end_char) = end_position(text);
        Ok(Json::Array(vec![Json::object(vec![
            ("range", range_json(0, 0, end_line, end_char)),
            ("newText", Json::string(formatted)),
        ])]))
    }

    fn code_actions(&self, params: &Json) -> Result<Json, RpcError> {
        let (uri, document) = self.document(params)?;
        let text = &document.text;
        let lines = split_lines(text);
        let Some(diagnostics) = params
            .get("context")
            .and_then(|context| context.get("diagnostics"))
        else {
            return Ok(Json::Array(Vec::new()));
        };
        let diagnostics = diagnostics.as_array().unwrap_or(&[]);
        let mut actions = Vec::new();
        for diagnostic in diagnostics {
            let message = diagnostic
                .get("message")
                .and_then(Json::as_str)
                .unwrap_or("");
            let code = diagnostic.get("code").and_then(Json::as_str).unwrap_or("");
            let line0 = diagnostic
                .get("range")
                .and_then(|range| range.get("start"))
                .and_then(|position| position.get("line"))
                .and_then(Json::as_i64)
                .unwrap_or(0)
                .max(0) as u32;
            if code == "unused-import"
                || message.contains("is never used") && message.contains("import")
            {
                let edit = Json::object(vec![
                    ("range", delete_line_range(text, line0)),
                    ("newText", Json::string("")),
                ]);
                actions.push(code_action_json(
                    "Remove unused import",
                    &uri,
                    edit,
                    diagnostic.clone(),
                ));
            }
            if message.contains("`colour`") || message.contains("spelling `color`") {
                if let Some((start, end)) = find_substring_on_line(&lines, line0, "colour") {
                    let edit = Json::object(vec![
                        ("range", range_json(line0, start, line0, end)),
                        ("newText", Json::string("color")),
                    ]);
                    actions.push(code_action_json(
                        "Change `colour` to `color`",
                        &uri,
                        edit,
                        diagnostic.clone(),
                    ));
                }
            }
            if message.contains("Use `==` to compare") {
                if let Some(column) = standalone_equals(&lines, line0) {
                    let edit = Json::object(vec![
                        ("range", range_json(line0, column, line0, column + 1)),
                        ("newText", Json::string("==")),
                    ]);
                    actions.push(code_action_json(
                        "Use `==` for comparison",
                        &uri,
                        edit,
                        diagnostic.clone(),
                    ));
                }
            }
        }
        Ok(Json::Array(actions))
    }
}

fn initialize_result() -> Json {
    Json::object(vec![
        (
            "capabilities",
            Json::object(vec![
                (
                    "textDocumentSync",
                    Json::object(vec![
                        ("openClose", Json::Bool(true)),
                        ("change", Json::Int(1)),
                        (
                            "save",
                            Json::object(vec![("includeText", Json::Bool(true))]),
                        ),
                    ]),
                ),
                (
                    "completionProvider",
                    Json::object(vec![(
                        "triggerCharacters",
                        Json::Array(vec![Json::string(".")]),
                    )]),
                ),
                ("hoverProvider", Json::Bool(true)),
                (
                    "signatureHelpProvider",
                    Json::object(vec![(
                        "triggerCharacters",
                        Json::Array(vec![Json::string("("), Json::string(",")]),
                    )]),
                ),
                ("definitionProvider", Json::Bool(true)),
                ("referencesProvider", Json::Bool(true)),
                ("renameProvider", Json::Bool(true)),
                ("documentSymbolProvider", Json::Bool(true)),
                ("documentFormattingProvider", Json::Bool(true)),
                ("codeActionProvider", Json::Bool(true)),
                ("documentHighlightProvider", Json::Bool(true)),
                ("foldingRangeProvider", Json::Bool(true)),
                ("positionEncoding", Json::string("utf-16")),
            ]),
        ),
        (
            "serverInfo",
            Json::object(vec![
                ("name", Json::string("turtly-lsp")),
                ("version", Json::string(crate::cli::VERSION)),
            ]),
        ),
    ])
}

impl ParamDoc {
    fn display(&self) -> String {
        match &self.default {
            Some(default) => format!("{} = {default}", self.name),
            None => self.name.clone(),
        }
    }
}

fn builtin_signature_json(signature: &str, doc: &str, active_parameter: &mut u32) -> Json {
    let open = signature.find('(').unwrap_or(signature.len());
    let close = signature.rfind(')').unwrap_or(signature.len());
    let inside = if open < close && close <= signature.len() {
        &signature[open + 1..close]
    } else {
        ""
    };
    let labels: Vec<&str> = if inside.trim().is_empty() {
        Vec::new()
    } else {
        inside.split(',').map(str::trim).collect()
    };
    let parameters: Vec<Json> = labels
        .iter()
        .enumerate()
        .map(|(index, label)| {
            Json::object(vec![
                ("label", Json::string(*label)),
                (
                    "documentation",
                    Json::string(format!("Argument {}.", index + 1)),
                ),
            ])
        })
        .collect();
    if !parameters.is_empty() {
        *active_parameter = (*active_parameter).min(parameters.len() as u32 - 1);
    } else {
        *active_parameter = 0;
    }
    Json::object(vec![
        ("label", Json::string(signature)),
        ("documentation", Json::string(doc)),
        ("parameters", Json::Array(parameters)),
    ])
}

#[allow(clippy::too_many_arguments)]
fn push_completion(
    items: &mut Vec<Json>,
    seen: &mut HashSet<String>,
    label: &str,
    prefix: &str,
    kind: i64,
    detail: &str,
    documentation: &str,
    replace_range: &Json,
) {
    if !label.starts_with(prefix) {
        return;
    }
    if !seen.insert(label.to_string()) {
        return;
    }
    items.push(Json::object(vec![
        ("label", Json::string(label)),
        ("kind", Json::Int(kind)),
        ("detail", Json::string(detail)),
        (
            "documentation",
            Json::object(vec![
                ("kind", Json::string("markdown")),
                ("value", Json::string(documentation)),
            ]),
        ),
        (
            "textEdit",
            Json::object(vec![
                ("range", replace_range.clone()),
                ("newText", Json::string(label)),
            ]),
        ),
    ]));
}

fn symbol_markdown(symbol: &SymbolDoc) -> String {
    let declaration = match symbol.kind {
        SymKind::Function => {
            let params = symbol
                .params
                .iter()
                .map(ParamDoc::display)
                .collect::<Vec<_>>()
                .join(", ");
            format!("func {}({params})", symbol.name)
        }
        SymKind::Record => format!("record {}", symbol.name),
        SymKind::Enum => format!("enum {}", symbol.name),
        SymKind::Constant => format!("const {} = ...", symbol.name),
        SymKind::Variable | SymKind::Parameter | SymKind::Local => {
            format!("let {} = ...", symbol.name)
        }
        SymKind::Field => format!(
            "{} (field of {})",
            symbol.name,
            symbol.container.as_deref().unwrap_or("record")
        ),
        SymKind::EnumCase => format!(
            "{}.{}",
            symbol.container.as_deref().unwrap_or("enum"),
            symbol.name
        ),
    };
    format!("```turtly\n{declaration}\n```\n\n{}", symbol.doc)
}

fn symbol_location(uri: &str, symbol: &SymbolDoc) -> Json {
    Json::object(vec![
        ("uri", Json::string(uri)),
        (
            "range",
            range_json(
                symbol.line0,
                symbol.start_utf16,
                symbol.line0,
                symbol.end_utf16,
            ),
        ),
    ])
}

fn imported_definition(path: &Path, model: &DocumentModel, name: &str) -> Option<Json> {
    let base = path.parent()?;
    for (import_path, _) in &model.imports {
        let module_path = base.join(import_path);
        let source = fs::read_to_string(&module_path).ok()?;
        let normalized = normalize_source(&source);
        let statements = lex(&normalized).and_then(parse).ok()?;
        for statement in statements {
            if let StmtKind::Export { declaration } = statement.kind {
                if let StmtKind::Func {
                    name: function_name,
                    ..
                } = &declaration.kind
                {
                    if function_name == name {
                        let module_lines = split_lines(&normalized);
                        let line_text = module_lines
                            .get(declaration.line.saturating_sub(1) as usize)
                            .map(|chars| chars.iter().collect::<String>())
                            .unwrap_or_default();
                        let chars: Vec<char> = line_text.chars().collect();
                        let (start_char, end_char) =
                            find_word_on_line(&chars, name, 0).unwrap_or((0, name.chars().count()));
                        let start_utf16 = char_col_to_utf16(&chars, start_char);
                        let end_utf16 = char_col_to_utf16(&chars, end_char);
                        let uri = path_to_uri(
                            &fs::canonicalize(&module_path).unwrap_or(module_path.clone()),
                        );
                        return Some(Json::object(vec![
                            ("uri", Json::string(uri)),
                            (
                                "range",
                                range_json(
                                    declaration.line.saturating_sub(1),
                                    start_utf16,
                                    declaration.line.saturating_sub(1),
                                    end_utf16,
                                ),
                            ),
                        ]));
                    }
                }
            }
        }
    }
    None
}

fn document_symbol_json(symbol: &SymbolDoc, model: &DocumentModel, lines: &[Vec<char>]) -> Json {
    let end_line = symbol.end_line0.max(symbol.line0);
    let end_char = lines
        .get(end_line as usize)
        .map(|line| char_col_to_utf16(line, line.len()))
        .unwrap_or(symbol.end_utf16);
    let children: Vec<Json> = model
        .symbols
        .iter()
        .filter(|child| child.container.as_deref() == Some(symbol.name.as_str()))
        .map(|child| document_symbol_json(child, model, lines))
        .collect();
    Json::object(vec![
        ("name", Json::string(&symbol.name)),
        ("detail", Json::string(&symbol.detail)),
        ("kind", Json::Int(symbol.kind.symbol_kind())),
        (
            "range",
            range_json(symbol.line0, symbol.start_utf16, end_line, end_char),
        ),
        (
            "selectionRange",
            range_json(
                symbol.line0,
                symbol.start_utf16,
                symbol.line0,
                symbol.end_utf16,
            ),
        ),
        ("children", Json::Array(children)),
    ])
}

fn code_action_json(title: &str, uri: &str, edit: Json, diagnostic: Json) -> Json {
    let changes = vec![(uri.to_string(), Json::Array(vec![edit]))];
    Json::object(vec![
        ("title", Json::string(title)),
        ("kind", Json::string("quickfix")),
        ("isPreferred", Json::Bool(true)),
        ("diagnostics", Json::Array(vec![diagnostic])),
        (
            "edit",
            Json::object(vec![("changes", Json::Object(changes))]),
        ),
    ])
}

fn diagnostics_for(uri: &str, text: &str) -> Vec<Json> {
    let path = uri_to_path(uri);
    let normalized = normalize_source(text);
    let options = CompileOptions {
        source_path: path.clone(),
        start_line: None,
    };
    if let Err(error) = compile_with_options(text, options) {
        return vec![compile_diagnostic_json(&normalized, &error)];
    }
    let synthetic = path.unwrap_or_else(|| PathBuf::from("untitled.trtl"));
    let mut diagnostics = Vec::new();
    if let Ok(parsed) = lex(&normalized).and_then(parse) {
        let _ = parsed;
        for lint in lint_source(&synthetic, text) {
            diagnostics.push(lint_diagnostic_json(&normalized, &lint));
        }
    }
    diagnostics
}

fn compile_diagnostic_json(text: &str, error: &crate::error::Error) -> Json {
    let lines = split_lines(text);
    let line0 = error.line.saturating_sub(1);
    let chars = lines.get(line0 as usize).cloned().unwrap_or_default();
    let start = error
        .column
        .map(|column| column.saturating_sub(1))
        .unwrap_or(0)
        .min(chars.len());
    let end = if error.column.is_some() {
        (start + 1).min(chars.len())
    } else {
        chars.len()
    };
    Json::object(vec![
        (
            "range",
            range_json(
                line0,
                char_col_to_utf16(&chars, start),
                line0,
                char_col_to_utf16(&chars, end),
            ),
        ),
        ("severity", Json::Int(1)),
        ("code", Json::string("compile-error")),
        ("source", Json::string("turtly")),
        ("message", Json::string(&error.message)),
    ])
}

fn lint_diagnostic_json(text: &str, diagnostic: &LintDiagnostic) -> Json {
    let lines = split_lines(text);
    let line0 = diagnostic.line.saturating_sub(1);
    let chars = lines.get(line0 as usize).cloned().unwrap_or_default();
    let severity = match diagnostic.severity {
        Severity::Error => 1,
        Severity::Warning => 2,
    };
    Json::object(vec![
        (
            "range",
            range_json(line0, 0, line0, char_col_to_utf16(&chars, chars.len())),
        ),
        ("severity", Json::Int(severity)),
        ("code", Json::string(diagnostic.rule)),
        ("source", Json::string("turtly")),
        ("message", Json::string(&diagnostic.message)),
    ])
}

fn build_model(text: &str) -> DocumentModel {
    let mut model = DocumentModel::default();
    let normalized = normalize_source(text);
    let Ok(statements) = lex(&normalized).and_then(parse) else {
        return model;
    };
    let lines = split_lines(&normalized);
    let total_lines = lines.len().max(1) as u32;
    let top_lines: Vec<u32> = statements.iter().map(|statement| statement.line).collect();
    for (index, statement) in statements.iter().enumerate() {
        let line0 = statement.line.saturating_sub(1);
        let end_line0 = top_lines
            .get(index + 1)
            .map(|line| line.saturating_sub(2).max(line0))
            .unwrap_or(total_lines.saturating_sub(1));
        match &statement.kind {
            StmtKind::Func { name, params, body } => {
                add_function(
                    &mut model, &lines, name, params, body, line0, end_line0, false,
                );
            }
            StmtKind::Export { declaration } => {
                if let StmtKind::Func { name, params, body } = &declaration.kind {
                    add_function(
                        &mut model, &lines, name, params, body, line0, end_line0, true,
                    );
                }
            }
            StmtKind::RecordDecl { name, fields } => {
                let (start_char, end_char) =
                    find_declaration_name(&lines, line0, name, &["record"]);
                let mut field_symbols = Vec::new();
                for field in fields {
                    if let Some(field_line0) =
                        find_word_line_in_range(&lines, field, line0 + 1, end_line0)
                    {
                        let chars = &lines[field_line0 as usize];
                        if let Some((start, end)) = find_word_on_line(chars, field, 0) {
                            field_symbols.push(SymbolDoc {
                                name: field.clone(),
                                kind: SymKind::Field,
                                detail: format!("field of `{name}`"),
                                doc: format!("Field `{field}` of record `{name}`."),
                                line0: field_line0,
                                start_utf16: char_col_to_utf16(chars, start),
                                end_utf16: char_col_to_utf16(chars, end),
                                end_line0: field_line0,
                                container: Some(name.clone()),
                                params: Vec::new(),
                            });
                        }
                    }
                }
                model.records.insert(name.clone(), fields.clone());
                model.symbols.push(SymbolDoc {
                    name: name.clone(),
                    kind: SymKind::Record,
                    detail: format!("record {name}"),
                    doc: format!(
                        "Record `{name}` with fields {}.",
                        fields
                            .iter()
                            .map(|field| format!("`{field}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    line0,
                    start_utf16: char_col_to_utf16(&lines[line0 as usize], start_char),
                    end_utf16: char_col_to_utf16(&lines[line0 as usize], end_char),
                    end_line0,
                    container: None,
                    params: Vec::new(),
                });
                model.symbols.extend(field_symbols);
            }
            StmtKind::EnumDecl { name, cases } => {
                let (start_char, end_char) = find_declaration_name(&lines, line0, name, &["enum"]);
                let mut case_symbols = Vec::new();
                for case in cases {
                    if let Some(case_line0) =
                        find_word_line_in_range(&lines, case, line0 + 1, end_line0)
                    {
                        let chars = &lines[case_line0 as usize];
                        if let Some((start, end)) = find_word_on_line(chars, case, 0) {
                            case_symbols.push(SymbolDoc {
                                name: case.clone(),
                                kind: SymKind::EnumCase,
                                detail: format!("{name}.{case}"),
                                doc: format!("Enum case `{name}.{case}`."),
                                line0: case_line0,
                                start_utf16: char_col_to_utf16(chars, start),
                                end_utf16: char_col_to_utf16(chars, end),
                                end_line0: case_line0,
                                container: Some(name.clone()),
                                params: Vec::new(),
                            });
                        }
                    }
                }
                model.enums.insert(name.clone(), cases.clone());
                model.symbols.push(SymbolDoc {
                    name: name.clone(),
                    kind: SymKind::Enum,
                    detail: format!("enum {name}"),
                    doc: format!(
                        "Enum `{name}` with cases {}.",
                        cases
                            .iter()
                            .map(|case| format!("`{name}.{case}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    line0,
                    start_utf16: char_col_to_utf16(&lines[line0 as usize], start_char),
                    end_utf16: char_col_to_utf16(&lines[line0 as usize], end_char),
                    end_line0,
                    container: None,
                    params: Vec::new(),
                });
                model.symbols.extend(case_symbols);
            }
            StmtKind::Import { path, .. } => {
                model.imports.push((path.clone(), statement.line));
            }
            _ => {}
        }
    }
    collect_top_level_symbols(&statements, &lines, &mut model);
    model
}

#[allow(clippy::too_many_arguments)]
fn add_function(
    model: &mut DocumentModel,
    lines: &[Vec<char>],
    name: &str,
    params: &[Param],
    body: &[Stmt],
    line0: u32,
    end_line0: u32,
    exported: bool,
) {
    let (start_char, end_char) = find_declaration_name(lines, line0, name, &["func"]);
    let header_end = (line0 + 4).min(end_line0);
    let mut header_cursor = start_char + name.chars().count();
    let mut param_docs = Vec::new();
    for param in params {
        let mut found = None;
        for search_line in line0..=header_end {
            let Some(chars) = lines.get(search_line as usize) else {
                continue;
            };
            let from = if search_line == line0 {
                header_cursor
            } else {
                0
            };
            if let Some((start, end)) = find_word_on_line(chars, &param.name, from) {
                found = Some((search_line, start, end));
                if search_line == line0 {
                    header_cursor = end;
                }
                break;
            }
        }
        let (param_line, param_start, param_end) = found.unwrap_or((line0, start_char, end_char));
        let chars = lines.get(param_line as usize).cloned().unwrap_or_default();
        param_docs.push(ParamDoc {
            name: param.name.clone(),
            default: param.default.as_ref().map(expr_text),
            line0: param_line,
            start_utf16: char_col_to_utf16(&chars, param_start),
            end_utf16: char_col_to_utf16(&chars, param_end),
        });
    }
    let signature = format!(
        "func {name}({})",
        param_docs
            .iter()
            .map(ParamDoc::display)
            .collect::<Vec<_>>()
            .join(", ")
    );
    model.functions.insert(name.to_string(), param_docs.clone());
    model.symbols.push(SymbolDoc {
        name: name.to_string(),
        kind: SymKind::Function,
        detail: signature.clone(),
        doc: format!(
            "{} function `{name}`.\n\n```turtly\n{signature}\n```",
            if exported { "Exported" } else { "User-defined" }
        ),
        line0,
        start_utf16: char_col_to_utf16(&lines[line0 as usize], start_char),
        end_utf16: char_col_to_utf16(&lines[line0 as usize], end_char),
        end_line0,
        container: None,
        params: param_docs.clone(),
    });
    for param in &param_docs {
        model.symbols.push(SymbolDoc {
            name: param.name.clone(),
            kind: SymKind::Parameter,
            detail: param.display(),
            doc: format!("Parameter `{}` of `{name}`.", param.name),
            line0: param.line0,
            start_utf16: param.start_utf16,
            end_utf16: param.end_utf16,
            end_line0: param.line0,
            container: Some(name.to_string()),
            params: Vec::new(),
        });
    }
    let mut locals = Vec::new();
    collect_locals(body, &mut locals);
    for (local_name, local_line, kind) in locals {
        if model
            .symbols
            .iter()
            .any(|symbol| symbol.container.as_deref() == Some(name) && symbol.name == local_name)
        {
            continue;
        }
        let local_line0 = local_line.saturating_sub(1);
        let chars = lines.get(local_line0 as usize).cloned().unwrap_or_default();
        let (start, end) =
            find_word_on_line(&chars, &local_name, 0).unwrap_or((0, local_name.chars().count()));
        model.symbols.push(SymbolDoc {
            name: local_name.clone(),
            kind,
            detail: format!("{} `{local_name}`", kind.label()),
            doc: format!(
                "{} `{local_name}` in function `{name}`.",
                if kind == SymKind::Local {
                    "Local variable"
                } else {
                    "Constant"
                }
            ),
            line0: local_line0,
            start_utf16: char_col_to_utf16(&chars, start),
            end_utf16: char_col_to_utf16(&chars, end),
            end_line0: local_line0,
            container: Some(name.to_string()),
            params: Vec::new(),
        });
    }
}

fn collect_locals(body: &[Stmt], locals: &mut Vec<(String, u32, SymKind)>) {
    for statement in body {
        match &statement.kind {
            StmtKind::Let { name, op, .. } if *op == AssignOp::Plain => {
                locals.push((name.clone(), statement.line, SymKind::Local));
            }
            StmtKind::PathDecl { name, .. }
            | StmtKind::DictDecl { name, .. }
            | StmtKind::ListDecl { name, .. }
            | StmtKind::KeyedDictDecl { name, .. } => {
                locals.push((name.clone(), statement.line, SymKind::Local));
            }
            StmtKind::Const { name, .. } | StmtKind::ConstPath { name, .. } => {
                locals.push((name.clone(), statement.line, SymKind::Constant));
            }
            StmtKind::For { name, body, .. } => {
                locals.push((name.clone(), statement.line, SymKind::Local));
                collect_locals(body, locals);
            }
            StmtKind::If {
                branches,
                else_body,
            } => {
                for (_, branch) in branches {
                    collect_locals(branch, locals);
                }
                if let Some(body) = else_body {
                    collect_locals(body, locals);
                }
            }
            StmtKind::While { body, .. } | StmtKind::SuppressBlock(body) => {
                collect_locals(body, locals);
            }
            StmtKind::TryCatch {
                try_body,
                catch_name,
                catch_body,
            } => {
                collect_locals(try_body, locals);
                locals.push((catch_name.clone(), statement.line, SymKind::Local));
                collect_locals(catch_body, locals);
            }
            StmtKind::Match { cases, .. } => {
                for case in cases {
                    collect_locals(&case.body, locals);
                }
            }
            _ => {}
        }
    }
}

fn collect_top_level_symbols(statements: &[Stmt], lines: &[Vec<char>], model: &mut DocumentModel) {
    collect_top_level_block(statements, lines, model);
}

fn collect_top_level_block(statements: &[Stmt], lines: &[Vec<char>], model: &mut DocumentModel) {
    for statement in statements {
        match &statement.kind {
            StmtKind::Let { name, op, .. } if *op == AssignOp::Plain => {
                add_variable_symbol(model, lines, name, statement.line, SymKind::Variable);
            }
            StmtKind::PathDecl { name, .. }
            | StmtKind::DictDecl { name, .. }
            | StmtKind::ListDecl { name, .. }
            | StmtKind::KeyedDictDecl { name, .. } => {
                add_variable_symbol(model, lines, name, statement.line, SymKind::Variable);
            }
            StmtKind::Const { name, .. } | StmtKind::ConstPath { name, .. } => {
                add_variable_symbol(model, lines, name, statement.line, SymKind::Constant);
            }
            StmtKind::For {
                name,
                iterable,
                body,
            } => {
                let _ = iterable;
                add_variable_symbol(model, lines, name, statement.line, SymKind::Variable);
                collect_top_level_block(body, lines, model);
            }
            StmtKind::If {
                branches,
                else_body,
            } => {
                for (_, body) in branches {
                    collect_top_level_block(body, lines, model);
                }
                if let Some(body) = else_body {
                    collect_top_level_block(body, lines, model);
                }
            }
            StmtKind::While { body, .. } | StmtKind::SuppressBlock(body) => {
                collect_top_level_block(body, lines, model);
            }
            StmtKind::Match { cases, .. } => {
                for case in cases {
                    collect_top_level_block(&case.body, lines, model);
                }
            }
            StmtKind::TryCatch {
                try_body,
                catch_name,
                catch_body,
            } => {
                collect_top_level_block(try_body, lines, model);
                add_variable_symbol(model, lines, catch_name, statement.line, SymKind::Variable);
                collect_top_level_block(catch_body, lines, model);
            }
            _ => {}
        }
    }
}

fn add_variable_symbol(
    model: &mut DocumentModel,
    lines: &[Vec<char>],
    name: &str,
    line: u32,
    kind: SymKind,
) {
    if model
        .symbols
        .iter()
        .any(|symbol| symbol.container.is_none() && symbol.name == name)
    {
        return;
    }
    let line0 = line.saturating_sub(1);
    let chars = lines.get(line0 as usize).cloned().unwrap_or_default();
    let (start, end) = find_declaration_name(lines, line0, name, &[]);
    let _ = chars;
    let name_chars = lines.get(line0 as usize).cloned().unwrap_or_default();
    model.symbols.push(SymbolDoc {
        name: name.to_string(),
        kind,
        detail: format!("{} `{name}`", kind.label()),
        doc: format!("{} `{name}` declared on line {line}.", kind.label()),
        line0,
        start_utf16: char_col_to_utf16(&name_chars, start),
        end_utf16: char_col_to_utf16(&name_chars, end),
        end_line0: line0,
        container: None,
        params: Vec::new(),
    });
}

fn find_symbol<'a>(model: &'a DocumentModel, name: &str, line0: u32) -> Option<&'a SymbolDoc> {
    let container = enclosing_function(model, line0);
    if let Some(container) = container {
        if let Some(symbol) = model.symbols.iter().find(|symbol| {
            symbol.container.as_deref() == Some(container.name.as_str()) && symbol.name == name
        }) {
            return Some(symbol);
        }
    }
    if let Some(symbol) = model
        .symbols
        .iter()
        .find(|symbol| symbol.container.is_none() && symbol.name == name)
    {
        return Some(symbol);
    }
    model.symbols.iter().find(|symbol| symbol.name == name)
}

fn enclosing_function(model: &DocumentModel, line0: u32) -> Option<&SymbolDoc> {
    model
        .symbols
        .iter()
        .filter(|symbol| {
            symbol.kind == SymKind::Function
                && symbol.container.is_none()
                && line0 >= symbol.line0
                && line0 <= symbol.end_line0
        })
        .min_by_key(|symbol| symbol.end_line0.saturating_sub(symbol.line0))
}

fn symbols_in_scope(model: &DocumentModel, line0: u32) -> Vec<&SymbolDoc> {
    let mut symbols: Vec<&SymbolDoc> = Vec::new();
    let container = enclosing_function(model, line0).map(|symbol| symbol.name.clone());
    for symbol in &model.symbols {
        if symbol.container.is_none() || (container.is_some() && symbol.container == container) {
            symbols.push(symbol);
        }
    }
    symbols
}

fn expr_text(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Number(number) => number.text(),
        ExprKind::Text(text) => format!("{text:?}"),
        ExprKind::Bool(value) => value.to_string(),
        ExprKind::Null => "null".to_string(),
        ExprKind::Var(name) => name.clone(),
        ExprKind::List(items) => format!(
            "[{}]",
            items.iter().map(expr_text).collect::<Vec<_>>().join(", ")
        ),
        ExprKind::KeyedList(entries) => format!(
            "[{}]",
            entries
                .iter()
                .map(|(key, value)| format!("{}: {}", expr_text(key), expr_text(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ExprKind::Index { base, index } => {
            format!("{}[{}]", expr_text(base), expr_text(index))
        }
        ExprKind::FieldGet { receiver, field } => format!("{}.{}", expr_text(receiver), field),
        ExprKind::MethodCall {
            receiver,
            method,
            args,
        } => format!(
            "{}.{}({})",
            expr_text(receiver),
            method,
            args.iter().map(expr_text).collect::<Vec<_>>().join(", ")
        ),
        ExprKind::Call { name, args } => format!(
            "{}({})",
            name,
            args.iter()
                .map(|arg| &arg.value)
                .map(expr_text)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ExprKind::CallValue { value, args } => format!(
            "{}({})",
            expr_text(value),
            args.iter()
                .map(|arg| &arg.value)
                .map(expr_text)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ExprKind::Round { value, .. } => format!("round({})", expr_text(value)),
        ExprKind::Unary { op, value } => format!("{op:?} {}", expr_text(value)),
        ExprKind::Binary { op, left, right } => {
            format!("{} {} {}", expr_text(left), op.spelling(), expr_text(right))
        }
    }
}

fn find_declaration_name(
    lines: &[Vec<char>],
    line0: u32,
    name: &str,
    keywords: &[&str],
) -> (usize, usize) {
    let chars = lines.get(line0 as usize).cloned().unwrap_or_default();
    let mut search_from = 0usize;
    for keyword in keywords {
        let chars_text: String = chars.iter().collect();
        if let Some(byte_index) = chars_text.find(keyword) {
            let char_index = chars_text[..byte_index].chars().count() + keyword.chars().count();
            search_from = char_index;
        }
    }
    match find_word_on_line(&chars, name, search_from) {
        Some(found) => found,
        None => find_word_on_line(&chars, name, 0).unwrap_or((0, name.chars().count())),
    }
}

fn find_word_on_line(chars: &[char], word: &str, from: usize) -> Option<(usize, usize)> {
    let target: Vec<char> = word.chars().collect();
    if target.is_empty() || target.len() > chars.len() {
        return None;
    }
    let mut start = from;
    while start + target.len() <= chars.len() {
        if chars[start..start + target.len()] == target[..] {
            let before_ok = start == 0 || !is_ident_continue(chars[start - 1]);
            let after = start + target.len();
            let after_ok = after == chars.len() || !is_ident_continue(chars[after]);
            if before_ok && after_ok {
                return Some((start, after));
            }
        }
        start += 1;
    }
    None
}

fn find_word_line_in_range(
    lines: &[Vec<char>],
    word: &str,
    from_line: u32,
    to_line: u32,
) -> Option<u32> {
    let start = from_line as usize;
    let end = (to_line as usize).min(lines.len().saturating_sub(1));
    for (line0, chars) in lines.iter().enumerate().take(end + 1).skip(start) {
        if find_word_on_line(chars, word, 0).is_some() {
            return Some(line0 as u32);
        }
    }
    None
}

fn read_message<R: BufRead>(reader: &mut R) -> Result<Option<Json>, String> {
    let mut content_length: Option<usize> = None;
    let mut saw_header = false;
    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .map_err(|error| format!("I couldn't read an LSP header: {error}"))?;
        if read == 0 {
            if saw_header {
                return Err("The LSP stream ended in the middle of headers.".to_string());
            }
            return Ok(None);
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        saw_header = true;
        if let Some((name, value)) = trimmed.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = Some(
                    value
                        .trim()
                        .parse::<usize>()
                        .map_err(|_| "The LSP Content-Length is not a number.".to_string())?,
                );
            }
        }
    }
    let Some(length) = content_length else {
        return Err("The LSP message is missing a Content-Length header.".to_string());
    };
    let mut body = vec![0u8; length];
    reader
        .read_exact(&mut body)
        .map_err(|error| format!("I couldn't read the LSP message body: {error}"))?;
    let text = String::from_utf8(body)
        .map_err(|_| "The LSP message body is not valid UTF-8.".to_string())?;
    Json::parse(&text)
        .map(Some)
        .map_err(|error| format!("I couldn't read the LSP JSON: {error}"))
}

fn write_message<W: Write>(writer: &mut W, value: &Json) -> Result<(), String> {
    let text = value.render();
    write!(writer, "Content-Length: {}\r\n\r\n{}", text.len(), text)
        .map_err(|error| format!("I couldn't write an LSP message: {error}"))?;
    writer
        .flush()
        .map_err(|error| format!("I couldn't flush an LSP message: {error}"))
}

fn document_uri(params: &Json) -> Option<&str> {
    params
        .get("textDocument")
        .and_then(|document| document.get("uri"))
        .and_then(Json::as_str)
}

fn split_lines(text: &str) -> Vec<Vec<char>> {
    text.split('\n')
        .map(|line| {
            line.strip_suffix('\r')
                .unwrap_or(line)
                .chars()
                .collect::<Vec<char>>()
        })
        .collect()
}

fn line_chars(text: &str, line0: u32) -> Vec<char> {
    text.split('\n')
        .nth(line0 as usize)
        .map(|line| {
            line.strip_suffix('\r')
                .unwrap_or(line)
                .chars()
                .collect::<Vec<char>>()
        })
        .unwrap_or_default()
}

fn char_col_to_utf16(chars: &[char], index: usize) -> u32 {
    chars
        .iter()
        .take(index)
        .map(|ch| ch.len_utf16() as u32)
        .sum()
}

fn utf16_to_char_index(chars: &[char], units: u32) -> usize {
    let mut total = 0u32;
    for (index, ch) in chars.iter().enumerate() {
        if total >= units {
            return index;
        }
        total += ch.len_utf16() as u32;
    }
    chars.len()
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic()
}

fn is_ident_continue(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

fn word_start_char(chars: &[char], caret: usize) -> usize {
    let mut start = caret.min(chars.len());
    while start > 0 && is_ident_continue(chars[start - 1]) {
        start -= 1;
    }
    start
}

fn word_at(text: &str, line0: u32, character: u32) -> Option<Word> {
    let chars = line_chars(text, line0);
    if chars.is_empty() {
        return None;
    }
    let caret = utf16_to_char_index(&chars, character);
    let mut index = if caret < chars.len() && is_ident_continue(chars[caret]) {
        caret
    } else if caret > 0 && is_ident_continue(chars[caret - 1]) {
        caret - 1
    } else {
        return None;
    };
    while index > 0 && is_ident_continue(chars[index - 1]) {
        index -= 1;
    }
    if !is_ident_start(chars[index]) {
        return None;
    }
    let start = index;
    let mut end = caret.max(index + 1).min(chars.len());
    while end < chars.len() && is_ident_continue(chars[end]) {
        end += 1;
    }
    let text: String = chars[start..end].iter().collect();
    Some(Word {
        text,
        line0,
        start_utf16: char_col_to_utf16(&chars, start),
        end_utf16: char_col_to_utf16(&chars, end),
    })
}

fn scan_words(text: &str) -> Vec<Word> {
    let mut words = Vec::new();
    let mut in_string: Option<char> = None;
    let mut in_comment = false;
    for (line_index, raw_line) in text.split('\n').enumerate() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let chars: Vec<char> = line.chars().collect();
        let mut index = 0usize;
        while index < chars.len() {
            let ch = chars[index];
            if let Some(quote) = in_string {
                if ch == '\\'
                    && index + 1 < chars.len()
                    && (chars[index + 1] == quote || chars[index + 1] == '\\')
                {
                    index += 2;
                    continue;
                }
                if ch == quote {
                    in_string = None;
                }
                index += 1;
                continue;
            }
            if in_comment {
                if ch == '/' && index + 1 < chars.len() && chars[index + 1] == '/' {
                    in_comment = false;
                    index += 2;
                    continue;
                }
                index += 1;
                continue;
            }
            if ch == '/' && index + 1 < chars.len() && chars[index + 1] == '/' {
                in_comment = true;
                index += 2;
                continue;
            }
            if ch == '\'' || ch == '"' {
                in_string = Some(ch);
                index += 1;
                continue;
            }
            if is_ident_start(ch) {
                let start = index;
                index += 1;
                while index < chars.len() && is_ident_continue(chars[index]) {
                    index += 1;
                }
                let word: String = chars[start..index].iter().collect();
                words.push(Word {
                    text: word,
                    line0: line_index as u32,
                    start_utf16: char_col_to_utf16(&chars, start),
                    end_utf16: char_col_to_utf16(&chars, index),
                });
                continue;
            }
            index += 1;
        }
    }
    words
}

fn is_reserved(name: &str) -> bool {
    if KEYWORDS.iter().any(|(keyword, _)| *keyword == name) {
        return true;
    }
    if SOFT_RESERVED.contains(&name) {
        return true;
    }
    matches!(name, "match" | "case" | "global")
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !is_ident_start(first) {
        return false;
    }
    if !chars.all(is_ident_continue) {
        return false;
    }
    if name.eq_ignore_ascii_case("true") || name.eq_ignore_ascii_case("false") {
        return false;
    }
    !is_reserved(name)
}

struct CallContext {
    callee: String,
    active: usize,
}

fn call_context(text: &str, line0: u32, character: u32) -> Option<CallContext> {
    let mut prefix = String::new();
    for (index, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if index < line0 as usize {
            prefix.push_str(line);
            prefix.push('\n');
        } else if index == line0 as usize {
            let chars: Vec<char> = line.chars().collect();
            let caret = utf16_to_char_index(&chars, character);
            prefix.extend(chars.into_iter().take(caret));
            break;
        } else {
            break;
        }
    }
    let chars: Vec<char> = prefix.chars().collect();
    let mut depth = 0i32;
    let mut open = None;
    for index in (0..chars.len()).rev() {
        match chars[index] {
            ')' => depth += 1,
            '(' => {
                if depth == 0 {
                    open = Some(index);
                    break;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    let open = open?;
    let callee = callee_before(&chars, open)?;
    let mut active = 0usize;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut in_string: Option<char> = None;
    let mut index = open + 1;
    while index < chars.len() {
        let ch = chars[index];
        if let Some(quote) = in_string {
            if ch == '\\' && index + 1 < chars.len() {
                index += 2;
                continue;
            }
            if ch == quote {
                in_string = None;
            }
            index += 1;
            continue;
        }
        match ch {
            '\'' | '"' => in_string = Some(ch),
            '(' => paren += 1,
            ')' => paren -= 1,
            '[' => bracket += 1,
            ']' => bracket -= 1,
            ',' if paren == 0 && bracket == 0 => active += 1,
            _ => {}
        }
        index += 1;
    }
    Some(CallContext { callee, active })
}

fn callee_before(chars: &[char], open: usize) -> Option<String> {
    let mut end = open;
    while end > 0 && chars[end - 1].is_whitespace() {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && (is_ident_continue(chars[start - 1]) || chars[start - 1] == '.') {
        start -= 1;
    }
    if start == end {
        return None;
    }
    let name: String = chars[start..end].iter().collect();
    let name = name.trim_matches('.').to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn format_document_text(text: &str) -> String {
    let mut in_string: Option<char> = None;
    let mut in_comment = false;
    let has_final_newline = text.ends_with('\n');
    let mut raw_lines: Vec<&str> = text.split('\n').collect();
    if has_final_newline {
        raw_lines.pop();
    }
    let mut output = String::new();
    for (line_index, raw_line) in raw_lines.iter().enumerate() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let started_in_string = in_string.is_some();
        let chars: Vec<char> = line.chars().collect();
        let mut index = 0usize;
        while index < chars.len() {
            let ch = chars[index];
            if let Some(quote) = in_string {
                if ch == '\\'
                    && index + 1 < chars.len()
                    && (chars[index + 1] == quote || chars[index + 1] == '\\')
                {
                    index += 2;
                    continue;
                }
                if ch == quote {
                    in_string = None;
                }
                index += 1;
                continue;
            }
            if in_comment {
                if ch == '/' && index + 1 < chars.len() && chars[index + 1] == '/' {
                    in_comment = false;
                    index += 2;
                    continue;
                }
                index += 1;
                continue;
            }
            if ch == '/' && index + 1 < chars.len() && chars[index + 1] == '/' {
                in_comment = true;
                index += 2;
                continue;
            }
            if ch == '\'' || ch == '"' {
                in_string = Some(ch);
            }
            index += 1;
        }
        let keep = started_in_string || in_string.is_some();
        if keep {
            output.push_str(line);
        } else {
            output.push_str(line.trim_end_matches([' ', '\t']));
        }
        if line_index + 1 < raw_lines.len() || has_final_newline {
            output.push('\n');
        }
    }
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    if output.is_empty() && text.is_empty() {
        String::new()
    } else {
        output
    }
}

fn range_json(start_line: u32, start_char: u32, end_line: u32, end_char: u32) -> Json {
    Json::object(vec![
        (
            "start",
            Json::object(vec![
                ("line", Json::Int(start_line as i64)),
                ("character", Json::Int(start_char as i64)),
            ]),
        ),
        (
            "end",
            Json::object(vec![
                ("line", Json::Int(end_line as i64)),
                ("character", Json::Int(end_char as i64)),
            ]),
        ),
    ])
}

fn end_position(text: &str) -> (u32, u32) {
    let lines: Vec<&str> = text.split('\n').collect();
    let line0 = lines.len().saturating_sub(1) as u32;
    let last = lines.last().copied().unwrap_or("");
    let last = last.strip_suffix('\r').unwrap_or(last);
    let utf16 = last.encode_utf16().count() as u32;
    (line0, utf16)
}

fn delete_line_range(text: &str, line0: u32) -> Json {
    let lines: Vec<&str> = text.split('\n').collect();
    let count = lines.len();
    if (line0 as usize) + 1 < count {
        range_json(line0, 0, line0 + 1, 0)
    } else {
        let last = lines.get(line0 as usize).copied().unwrap_or("");
        let last = last.strip_suffix('\r').unwrap_or(last);
        range_json(line0, 0, line0, last.encode_utf16().count() as u32)
    }
}

fn find_substring_on_line(lines: &[Vec<char>], line0: u32, needle: &str) -> Option<(u32, u32)> {
    let chars = lines.get(line0 as usize)?;
    let text: String = chars.iter().collect();
    let byte_index = text.find(needle)?;
    let start = text[..byte_index].chars().count();
    let end = start + needle.chars().count();
    Some((
        char_col_to_utf16(chars, start),
        char_col_to_utf16(chars, end),
    ))
}

fn standalone_equals(lines: &[Vec<char>], line0: u32) -> Option<u32> {
    let chars = lines.get(line0 as usize)?;
    for (index, ch) in chars.iter().enumerate() {
        if *ch != '=' {
            continue;
        }
        let before = index
            .checked_sub(1)
            .and_then(|index| chars.get(index))
            .copied();
        let after = chars.get(index + 1).copied();
        let bad_before = matches!(
            before,
            Some('=' | '<' | '>' | '!' | '+' | '-' | '*' | '/' | '%' | '~')
        );
        let bad_after = matches!(after, Some('='));
        if !bad_before && !bad_after {
            return Some(char_col_to_utf16(chars, index));
        }
    }
    None
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = (bytes[index + 1] as char).to_digit(16);
            let low = (bytes[index + 2] as char).to_digit(16);
            if let (Some(high), Some(low)) = (high, low) {
                out.push(((high << 4) | low) as u8);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    #[allow(unused_mut)]
    let mut decoded = percent_decode(rest);
    #[cfg(windows)]
    {
        let bytes = decoded.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[2] == b':' {
            decoded.remove(0);
        }
    }
    Some(PathBuf::from(decoded))
}

fn path_to_uri(path: &Path) -> String {
    let text = path.to_string_lossy();
    let mut encoded = String::new();
    for ch in text.chars() {
        match ch {
            ' ' => encoded.push_str("%20"),
            '#' => encoded.push_str("%23"),
            '%' => encoded.push_str("%25"),
            ch => encoded.push(ch),
        }
    }
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}
