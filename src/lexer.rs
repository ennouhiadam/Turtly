use crate::error::{Error, ErrorKind};
use crate::value::Number;

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Number(Number),
    Text(String),
    Ident(String),
    Bool(bool),

    Let,
    Path,
    Dict,
    List,
    Const,
    If,
    Elif,
    Else,
    While,
    For,
    In,
    Func,
    Return,
    Break,
    Continue,
    Pass,
    Stop,
    Suppress,
    Try,
    Catch,
    Export,
    Import,
    Record,
    Enum,
    And,
    Or,
    Not,
    Null,

    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Dot,
    Semi,
    Newline,
    Indent,
    Dedent,
    Eof,

    Plus,
    Minus,
    Star,
    Slash,
    FloorDiv,
    Percent,
    DoubleStar,
    Assign,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    FloorDivEq,
    PercentEq,
    DoubleStarEq,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: u32,
}

impl Token {
    pub fn new(kind: TokenKind, line: u32) -> Self {
        Self { kind, line }
    }

    pub fn describe(&self) -> String {
        match &self.kind {
            TokenKind::Number(n) => format!("number `{}`", n.text()),
            TokenKind::Text(_) => "text".to_string(),
            TokenKind::Ident(s) => format!("`{s}`"),
            TokenKind::Bool(b) => format!("`{b}`"),
            TokenKind::Newline => "end of line".to_string(),
            TokenKind::Indent => "an indented block".to_string(),
            TokenKind::Dedent => "the end of a block".to_string(),
            TokenKind::Eof => "the end of the file".to_string(),
            other => format!("`{}`", other.spelling()),
        }
    }
}

impl TokenKind {
    pub fn spelling(&self) -> &'static str {
        match self {
            TokenKind::Let => "let",
            TokenKind::Path => "path",
            TokenKind::Dict => "dict",
            TokenKind::List => "list",
            TokenKind::Const => "const",
            TokenKind::If => "if",
            TokenKind::Elif => "elif",
            TokenKind::Else => "else",
            TokenKind::While => "while",
            TokenKind::For => "for",
            TokenKind::In => "in",
            TokenKind::Func => "func",
            TokenKind::Return => "return",
            TokenKind::Break => "break",
            TokenKind::Continue => "continue",
            TokenKind::Pass => "pass",
            TokenKind::Stop => "stop",
            TokenKind::Suppress => "suppress",
            TokenKind::Try => "try",
            TokenKind::Catch => "catch",
            TokenKind::Export => "export",
            TokenKind::Import => "import",
            TokenKind::Record => "record",
            TokenKind::Enum => "enum",
            TokenKind::And => "and",
            TokenKind::Or => "or",
            TokenKind::Not => "not",
            TokenKind::Null => "null",
            TokenKind::LParen => "(",
            TokenKind::RParen => ")",
            TokenKind::LBracket => "[",
            TokenKind::RBracket => "]",
            TokenKind::LBrace => "{",
            TokenKind::RBrace => "}",
            TokenKind::Comma => ",",
            TokenKind::Colon => ":",
            TokenKind::Dot => ".",
            TokenKind::Semi => ";",
            TokenKind::Newline => "newline",
            TokenKind::Indent => "indent",
            TokenKind::Dedent => "dedent",
            TokenKind::Eof => "end of file",
            TokenKind::Plus => "+",
            TokenKind::Minus => "-",
            TokenKind::Star => "*",
            TokenKind::Slash => "/",
            TokenKind::FloorDiv => "~/",
            TokenKind::Percent => "%",
            TokenKind::DoubleStar => "**",
            TokenKind::Assign => "=",
            TokenKind::EqEq => "==",
            TokenKind::NotEq => "!=",
            TokenKind::Lt => "<",
            TokenKind::Le => "<=",
            TokenKind::Gt => ">",
            TokenKind::Ge => ">=",
            TokenKind::PlusEq => "+=",
            TokenKind::MinusEq => "-=",
            TokenKind::StarEq => "*=",
            TokenKind::SlashEq => "/=",
            TokenKind::FloorDivEq => "~/=",
            TokenKind::PercentEq => "%=",
            TokenKind::DoubleStarEq => "**=",
            _ => "token",
        }
    }
}

pub fn normalize_source(source: &str) -> String {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    source.replace("\r\n", "\n").replace('\r', "\n")
}

fn source_line(source: &str, line: u32) -> Option<String> {
    source
        .lines()
        .nth(line.saturating_sub(1) as usize)
        .map(|s| s.to_string())
}

fn strip_comments(source: &str) -> Result<String, Error> {
    let bytes = source.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    let mut line = 1u32;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            let start_line = line;
            out.push(b' ');
            out.push(b' ');
            i += 2;
            let mut closed = false;
            while i < bytes.len() {
                let c = bytes[i];
                if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    out.extend_from_slice(b"  ");
                    i += 2;
                    closed = true;
                    break;
                }
                if c == b'\n' {
                    out.push(b'\n');
                    line += 1;
                } else {
                    out.push(b' ');
                }
                i += 1;
            }
            if !closed {
                return Err(Error::new(
                    ErrorKind::Lex,
                    start_line,
                    "This comment never closes. Add the closing `//`.",
                )
                .with_source(source_line(source, start_line).unwrap_or_default()));
            }
            continue;
        }
        if b == b'\'' || b == b'"' {
            let quote = b;
            out.push(b);
            i += 1;
            while i < bytes.len() {
                let c = bytes[i];
                out.push(c);
                i += 1;
                if c == b'\\' {
                    if i < bytes.len() && (bytes[i] == quote || bytes[i] == b'\\') {
                        out.push(bytes[i]);
                        i += 1;
                    }
                } else if c == quote {
                    break;
                } else if c == b'\n' {
                    line += 1;
                }
            }
            continue;
        }
        if b == b'\n' {
            line += 1;
        }
        out.push(b);
        i += 1;
    }

    String::from_utf8(out).map_err(|_| {
        Error::new(
            ErrorKind::Lex,
            1,
            "The source could not be read as UTF-8 text.",
        )
    })
}

fn make_error(source: &str, line: u32, message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Lex, line, message)
        .with_source(source_line(source, line).unwrap_or_default())
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

pub fn lex(source: &str) -> Result<Vec<Token>, Error> {
    let normalized = normalize_source(source);
    let stripped = strip_comments(&normalized)?;
    lex_without_comments(&stripped, source)
}

fn lex_without_comments(stripped: &str, original_source: &str) -> Result<Vec<Token>, Error> {
    let bytes = stripped.as_bytes();
    let mut tokens: Vec<Token> = Vec::new();
    let mut indents: Vec<usize> = vec![0];
    let mut pos = 0usize;
    let mut line = 1u32;
    let mut line_start = true;
    let mut bracket_depth: usize = 0;

    let err = |line: u32, msg: String| {
        Err::<Vec<Token>, Error>(
            Error::new(ErrorKind::Lex, line, msg)
                .with_source(source_line(original_source, line).unwrap_or_default()),
        )
    };

    while pos < bytes.len() {
        if line_start {
            if bracket_depth == 0 {
                let mut width = 0usize;
                let mut p = pos;
                while p < bytes.len() {
                    match bytes[p] {
                        b' ' => {
                            width += 1;
                            p += 1;
                        }
                        b'\t' => {
                            width += 4;
                            p += 1;
                        }
                        _ => break,
                    }
                }
                if p >= bytes.len() {
                    break;
                }
                if bytes[p] == b'\n' {
                    pos = p + 1;
                    line += 1;

                    continue;
                }
                pos = p;
                let current = *indents.last().unwrap_or(&0);
                if width > current {
                    indents.push(width);
                    tokens.push(Token::new(TokenKind::Indent, line));
                } else if width < current {
                    while width < *indents.last().unwrap_or(&0) {
                        indents.pop();
                        tokens.push(Token::new(TokenKind::Dedent, line));
                    }
                    if width != *indents.last().unwrap_or(&0) {
                        return Err(make_error(
                            original_source,
                            line,
                            "This line's indentation doesn't match any earlier block. Use the same number of spaces (a tab counts as 4).",
                        ));
                    }
                }
            } else {
                while pos < bytes.len() && (bytes[pos] == b' ' || bytes[pos] == b'\t') {
                    pos += 1;
                }
            }
            line_start = false;
            continue;
        }

        if pos >= bytes.len() {
            break;
        }
        let b = bytes[pos];

        if b == b' ' || b == b'\t' {
            pos += 1;
            continue;
        }

        if b == b'\n' {
            if bracket_depth == 0
                && !matches!(
                    tokens.last().map(|t| &t.kind),
                    Some(TokenKind::Newline) | Some(TokenKind::Indent) | None
                )
            {
                tokens.push(Token::new(TokenKind::Newline, line));
            }
            line += 1;
            pos += 1;
            line_start = true;
            continue;
        }

        if b == b'\'' || b == b'"' {
            let quote = b;
            let start_line = line;
            pos += 1;
            let content_start = pos;
            let mut content = Vec::new();
            let mut closed = false;
            while pos < bytes.len() {
                let c = bytes[pos];
                if c == b'\\' {
                    if pos + 1 < bytes.len() && (bytes[pos + 1] == quote || bytes[pos + 1] == b'\\')
                    {
                        content.push(bytes[pos + 1]);
                        if bytes[pos + 1] == b'\n' {
                            line += 1;
                        }
                        pos += 2;
                    } else {
                        content.push(b'\\');
                        pos += 1;
                    }
                    continue;
                }
                if c == quote {
                    pos += 1;
                    closed = true;
                    break;
                }
                if c == b'\n' {
                    line += 1;
                }
                content.push(c);
                pos += 1;
            }
            let _ = content_start;
            if !closed {
                return Err(make_error(
                    original_source,
                    start_line,
                    "This text never ends. Add the matching quote.",
                ));
            }
            let text = String::from_utf8(content).map_err(|_| {
                make_error(
                    original_source,
                    start_line,
                    "That text contains bytes that aren't valid UTF-8.",
                )
            })?;
            tokens.push(Token::new(TokenKind::Text(text), start_line));
            continue;
        }

        if b.is_ascii_digit() {
            let start = pos;
            while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                pos += 1;
            }
            let mut is_float = false;
            if pos + 1 < bytes.len() && bytes[pos] == b'.' && bytes[pos + 1].is_ascii_digit() {
                is_float = true;
                pos += 1;
                while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                    pos += 1;
                }
            }
            if pos < bytes.len() && (bytes[pos] == b'e' || bytes[pos] == b'E') {
                let mut p = pos + 1;
                if p < bytes.len() && (bytes[p] == b'+' || bytes[p] == b'-') {
                    p += 1;
                }
                let exp_start = p;
                while p < bytes.len() && bytes[p].is_ascii_digit() {
                    p += 1;
                }
                if p > exp_start {
                    is_float = true;
                    pos = p;
                }
            }
            let raw = &stripped[start..pos];
            if pos < bytes.len() {
                if let Some(next) = stripped[pos..].chars().next() {
                    if is_ident_start(next) {
                        return Err(make_error(
                            original_source,
                            line,
                            format!(
                                "`{raw}{next}` isn't a valid number. Put a space or an operator between the number and the name."
                            ),
                        ));
                    }
                }
            }
            let value = if is_float {
                let parsed: f64 = raw.parse().map_err(|_| {
                    make_error(
                        original_source,
                        line,
                        format!("I can't read `{raw}` as a number."),
                    )
                })?;
                if !parsed.is_finite() {
                    return Err(make_error(
                        original_source,
                        line,
                        format!("The number `{raw}` is too large for Turtly."),
                    ));
                }
                Number::Float(parsed)
            } else {
                let parsed: i64 = raw.parse().map_err(|_| {
                    make_error(
                        original_source,
                        line,
                        format!(
                            "The whole number `{raw}` is too large for Turtly. Add `.0` to make it a decimal number, or use a smaller whole number."
                        ),
                    )
                })?;
                Number::Int(parsed)
            };
            tokens.push(Token::new(TokenKind::Number(value), line));
            continue;
        }

        if let Some(ch) = stripped[pos..].chars().next() {
            if is_ident_start(ch) {
                let start = pos;
                pos += ch.len_utf8();
                while pos < bytes.len() {
                    let Some(c) = stripped[pos..].chars().next() else {
                        break;
                    };
                    if !is_ident_continue(c) {
                        break;
                    }
                    pos += c.len_utf8();
                }
                let word = &stripped[start..pos];
                if word.eq_ignore_ascii_case("colour") {
                    return Err(make_error(
                        original_source,
                        line,
                        "Turtly uses the spelling `color`, not `colour`. Change `colour` to `color`.",
                    ));
                }
                let kind = match word.to_ascii_lowercase().as_str() {
                    "true" if word.eq_ignore_ascii_case("true") => TokenKind::Bool(true),
                    "false" if word.eq_ignore_ascii_case("false") => TokenKind::Bool(false),
                    _ => match word {
                        "let" => TokenKind::Let,
                        "path" => TokenKind::Path,
                        "dict" => TokenKind::Dict,
                        "list" => TokenKind::List,
                        "const" => TokenKind::Const,
                        "if" => TokenKind::If,
                        "elif" => TokenKind::Elif,
                        "else" => TokenKind::Else,
                        "while" => TokenKind::While,
                        "for" => TokenKind::For,
                        "in" => TokenKind::In,
                        "func" => TokenKind::Func,
                        "return" => TokenKind::Return,
                        "break" => TokenKind::Break,
                        "continue" => TokenKind::Continue,
                        "pass" => TokenKind::Pass,
                        "stop" => TokenKind::Stop,
                        "suppress" => TokenKind::Suppress,
                        "try" => TokenKind::Try,
                        "catch" => TokenKind::Catch,
                        "export" => TokenKind::Export,
                        "import" => TokenKind::Import,
                        "record" => TokenKind::Record,
                        "enum" => TokenKind::Enum,
                        "and" => TokenKind::And,
                        "or" => TokenKind::Or,
                        "not" => TokenKind::Not,
                        "null" => TokenKind::Null,
                        _ => TokenKind::Ident(word.to_string()),
                    },
                };
                tokens.push(Token::new(kind, line));
                continue;
            }
        }

        let two = if pos + 1 < bytes.len() {
            Some((bytes[pos], bytes[pos + 1]))
        } else {
            None
        };
        let (kind, width) = match (b, two) {
            (b'*', Some((b'*', b'*'))) => {
                if pos + 2 < bytes.len() && bytes[pos + 2] == b'=' {
                    (TokenKind::DoubleStarEq, 3)
                } else {
                    (TokenKind::DoubleStar, 2)
                }
            }
            (b'/', Some((b'/', b'/'))) => {
                return Err(make_error(
                    original_source,
                    line,
                    "I found an unexpected `//`. Use `~/` for whole-number division.",
                ));
            }
            (b'/', Some((b'/', b'='))) => (TokenKind::SlashEq, 2),
            (b'~', Some((b'~', b'/'))) => {
                if pos + 2 < bytes.len() && bytes[pos + 2] == b'=' {
                    (TokenKind::FloorDivEq, 3)
                } else {
                    (TokenKind::FloorDiv, 2)
                }
            }
            (b'+', Some((b'+', b'='))) => (TokenKind::PlusEq, 2),
            (b'-', Some((b'-', b'='))) => (TokenKind::MinusEq, 2),
            (b'*', Some((b'*', b'='))) => (TokenKind::StarEq, 2),
            (b'%', Some((b'%', b'='))) => (TokenKind::PercentEq, 2),
            (b'=', Some((b'=', b'='))) => (TokenKind::EqEq, 2),
            (b'!', Some((b'!', b'='))) => (TokenKind::NotEq, 2),
            (b'<', Some((b'<', b'='))) => (TokenKind::Le, 2),
            (b'>', Some((b'>', b'='))) => (TokenKind::Ge, 2),
            (b'+', _) => (TokenKind::Plus, 1),
            (b'-', _) => (TokenKind::Minus, 1),
            (b'*', _) => (TokenKind::Star, 1),
            (b'/', _) => (TokenKind::Slash, 1),
            (b'%', _) => (TokenKind::Percent, 1),
            (b'=', _) => (TokenKind::Assign, 1),
            (b'<', _) => (TokenKind::Lt, 1),
            (b'>', _) => (TokenKind::Gt, 1),
            (b'(', _) => (TokenKind::LParen, 1),
            (b')', _) => (TokenKind::RParen, 1),
            (b'[', _) => (TokenKind::LBracket, 1),
            (b']', _) => (TokenKind::RBracket, 1),
            (b'{', _) => (TokenKind::LBrace, 1),
            (b'}', _) => (TokenKind::RBrace, 1),
            (b',', _) => (TokenKind::Comma, 1),
            (b':', _) => (TokenKind::Colon, 1),
            (b'.', _) => (TokenKind::Dot, 1),
            (b';', _) => (TokenKind::Semi, 1),
            _ => {
                let ch = stripped[pos..].chars().next().unwrap_or('?');
                return err(
                    line,
                    format!("I don't understand the character `{ch}` here."),
                );
            }
        };
        if kind == TokenKind::LParen || kind == TokenKind::LBracket {
            bracket_depth += 1;
        } else if kind == TokenKind::RParen || kind == TokenKind::RBracket {
            if bracket_depth == 0 {
                return err(
                    line,
                    format!(
                        "I found a closing `{}` without an opening one.",
                        kind.spelling()
                    ),
                );
            }
            bracket_depth -= 1;
        }
        tokens.push(Token::new(kind, line));
        pos += width;
    }

    if bracket_depth > 0 {
        return Err(make_error(
            original_source,
            line,
            "A bracket is still open at the end of the file. Add the closing `)` or `]`.",
        ));
    }

    if !matches!(
        tokens.last().map(|t| &t.kind),
        Some(TokenKind::Newline) | None
    ) {
        tokens.push(Token::new(TokenKind::Newline, line));
    }
    while indents.len() > 1 {
        indents.pop();
        tokens.push(Token::new(TokenKind::Dedent, line));
    }
    tokens.push(Token::new(TokenKind::Eof, line));
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        lex(src).unwrap().into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn comments_are_multiline() {
        let k = kinds("output(1); // hidden\n still hidden // output(2);\noutput(3);\n");
        assert!(k
            .iter()
            .any(|x| matches!(x, TokenKind::Number(Number::Int(3)))));

        assert!(k
            .iter()
            .any(|x| matches!(x, TokenKind::Number(Number::Int(2)))));
    }

    #[test]
    fn comment_marker_inside_text_is_text() {
        let k = kinds("output(\"a // b\");\n");
        assert!(k
            .iter()
            .any(|x| matches!(x, TokenKind::Text(s) if s == "a // b")));
    }

    #[test]
    fn unclosed_comment_is_friendly() {
        let e = lex("output(1);\n// hello\nworld\n").unwrap_err();
        assert_eq!(
            e.message,
            "This comment never closes. Add the closing `//`."
        );
        assert_eq!(e.line, 2);
    }

    #[test]
    fn strings_span_lines_and_keep_backslashes() {
        let k = kinds("output(\"C:\\user\\n\nnext\");\r\n");
        assert!(k
            .iter()
            .any(|x| matches!(x, TokenKind::Text(s) if s == "C:\\user\\n\nnext")));
    }

    #[test]
    fn quoted_other_kind_needs_no_escape() {
        let k = kinds("output(\"hello, 'friends'!\");\n");
        assert!(k
            .iter()
            .any(|x| matches!(x, TokenKind::Text(s) if s == "hello, 'friends'!")));
    }

    #[test]
    fn escape_only_quote_or_backslash() {
        let k = kinds(r#"output("a\"b\\c\q");"#);
        assert!(k
            .iter()
            .any(|x| matches!(x, TokenKind::Text(s) if s == "a\"b\\c\\q")));
    }

    #[test]
    fn booleans_are_case_insensitive() {
        assert_eq!(
            kinds("true false TrUe FALSe\n"),
            vec![
                TokenKind::Bool(true),
                TokenKind::Bool(false),
                TokenKind::Bool(true),
                TokenKind::Bool(false),
                TokenKind::Newline,
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn number_followed_by_name_is_bad() {
        let e = lex("let x = 51c;\n").unwrap_err();
        assert!(e.message.contains("isn't a valid number"));
        assert_eq!(e.line, 1);
    }

    #[test]
    fn indentation_and_blank_lines() {
        let k = kinds("if true:\n\n    output(1);\n    output(2);\noutput(3);\n");
        let indents = k.iter().filter(|x| matches!(x, TokenKind::Indent)).count();
        let dedents = k.iter().filter(|x| matches!(x, TokenKind::Dedent)).count();
        assert_eq!(indents, 1);
        assert_eq!(dedents, 1);
    }

    #[test]
    fn tabs_count_as_four() {
        let e = lex("if true:\n\toutput(1);\n  output(2);\n").unwrap_err();
        assert!(e.message.contains("indentation"));
    }

    #[test]
    fn brackets_allow_line_breaks() {
        let k = kinds("output(\n  1,\n  2\n);\noutput(3);\n");
        assert_eq!(
            k.iter()
                .filter(|x| matches!(x, TokenKind::Number(_)))
                .count(),
            3
        );
        assert_eq!(
            k.iter().filter(|x| matches!(x, TokenKind::Newline)).count(),
            2
        );
    }

    #[test]
    fn crlf_and_emoji() {
        let k = kinds("let x = \"hi ✌️\";\r\noutput(x);\r\n");
        assert!(k
            .iter()
            .any(|x| matches!(x, TokenKind::Text(s) if s == "hi ✌️")));
    }

    #[test]
    fn all_operators() {
        let k = kinds("+ - * / ** % ~/ = == != < <= > >= += -= *= /= ~/= %= **=\n");
        assert!(matches!(k[0], TokenKind::Plus));
        assert!(matches!(k[20], TokenKind::DoubleStarEq));
    }
}
