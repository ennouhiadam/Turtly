use crate::ast::*;
use crate::error::{Error, ErrorKind};
use crate::lexer::{Token, TokenKind};
use crate::limits::MAX_PARSE_DEPTH;
use crate::value::Number;

const SOFT_RESERVED: &[&str] = &[
    "class", "id", "page", "window", "icon", "set", "enable", "disable", "tab", "name", "button",
    "dropdown", "image", "upload", "video", "yield",
];

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            depth: 0,
        }
    }

    fn current(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len().saturating_sub(1))]
    }

    fn kind(&self) -> &TokenKind {
        &self.current().kind
    }

    fn line(&self) -> u32 {
        self.current().line
    }

    fn peek_kind(&self, offset: usize) -> &TokenKind {
        let idx = (self.pos + offset).min(self.tokens.len().saturating_sub(1));
        &self.tokens[idx].kind
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        token
    }

    fn check(&self, kind: &TokenKind) -> bool {
        self.kind() == kind
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn error(&self, message: impl Into<String>) -> Error {
        Error::new(ErrorKind::Parse, self.line(), message)
    }

    fn error_at(&self, line: u32, message: impl Into<String>) -> Error {
        Error::new(ErrorKind::Parse, line, message)
    }

    fn expect(&mut self, kind: TokenKind, what: &str) -> Result<Token, Error> {
        if self.check(&kind) {
            Ok(self.advance())
        } else {
            Err(self.error(format!(
                "I expected {what} here, but found {}.",
                self.current().describe()
            )))
        }
    }

    fn enter(&mut self) -> Result<(), Error> {
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            return Err(self.error(
                "This code is nested too deeply. Break it into smaller pieces with `let`.",
            ));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    pub fn parse_program(&mut self) -> Result<Vec<Stmt>, Error> {
        let mut statements = Vec::new();
        self.skip_separators();
        while !matches!(self.kind(), TokenKind::Eof) {
            if matches!(self.kind(), TokenKind::Indent) {
                return Err(self.error(
                    "This line is indented, but there is no `if`, `while`, `for`, `func`, `match`, or `suppress` above it.",
                ));
            }
            if matches!(self.kind(), TokenKind::Dedent) {
                return Err(self.error("I found an unexpected dedent (the end of a block)."));
            }
            let stmt = self.parse_statement(true)?;
            statements.push(stmt);
            self.skip_separators();
        }
        Ok(statements)
    }

    fn skip_separators(&mut self) {
        while matches!(self.kind(), TokenKind::Semi | TokenKind::Newline) {
            self.advance();
        }
    }

    fn parse_statement(&mut self, allow_compound: bool) -> Result<Stmt, Error> {
        if let TokenKind::Ident(word) = self.kind() {
            if word == "match" && self.looks_like_match() {
                self.require_compound(allow_compound)?;
                return self.parse_match();
            }
            if word == "global" {
                return self.parse_global();
            }
            if word == "case" {
                return Err(self.error(
                    "`case` can only be used inside a `match` block. Start the block with `match value:` first.",
                ));
            }
            if SOFT_RESERVED.contains(&word.as_str()) {
                let line = self.line();
                return Err(self.error_at(
                    line,
                    format!(
                        "`{word}` isn't available yet. It is reserved for a future Turtly feature and can't start a line yet. You can still use it as a variable name, for example `let {word} = 1;`."
                    ),
                ));
            }
        }

        match self.kind() {
            TokenKind::If => {
                self.require_compound(allow_compound)?;
                self.parse_if()
            }
            TokenKind::While => {
                self.require_compound(allow_compound)?;
                self.parse_while()
            }
            TokenKind::For => {
                self.require_compound(allow_compound)?;
                self.parse_for()
            }
            TokenKind::Func => {
                self.require_compound(allow_compound)?;
                self.parse_func()
            }
            TokenKind::Try => {
                self.require_compound(allow_compound)?;
                self.parse_try_catch()
            }
            TokenKind::Catch => Err(self.error("`catch` must follow a `try:` block.")),
            TokenKind::Import => self.parse_import(),
            TokenKind::Export => self.parse_export(allow_compound),
            TokenKind::Record => {
                self.require_compound(allow_compound)?;
                self.parse_record()
            }
            TokenKind::Enum => {
                self.require_compound(allow_compound)?;
                self.parse_enum()
            }
            TokenKind::Suppress => self.parse_suppress(allow_compound),
            _ => self.parse_simple_statement(),
        }
    }

    fn require_compound(&self, allowed: bool) -> Result<(), Error> {
        if allowed {
            Ok(())
        } else {
            Err(self.error(
                "A one-line body can contain only simple statements. Move this block onto the next indented line.",
            ))
        }
    }

    fn expect_name(&mut self, what: &str) -> Result<String, Error> {
        if let TokenKind::Ident(name) = self.kind() {
            let name = name.clone();
            self.advance();
            return Ok(name);
        }
        if let TokenKind::Bool(_) = self.kind() {
            return Err(self.error(format!(
                "`true` and `false` are keywords and can't be used as {what}. Pick another name."
            )));
        }
        if let TokenKind::Null = self.kind() {
            return Err(self.error(format!(
                "`null` is a keyword and can't be used as {what}. Pick another name."
            )));
        }
        let spelling = self.kind().spelling();
        if spelling != "token" && spelling != "newline" {
            return Err(self.error(format!(
                "`{spelling}` is a keyword and can't be used as {what}. Pick another name."
            )));
        }
        Err(self.error(format!(
            "I expected a name for {what}, but found {}.",
            self.current().describe()
        )))
    }

    fn reject_assign(&self, where_name: &str) -> Result<(), Error> {
        if self.check(&TokenKind::Assign) {
            return Err(self.error(format!(
                "Use `==` to compare in {where_name}. `=` is only for `let` and for named arguments."
            )));
        }
        Ok(())
    }

    fn parse_try_catch(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let try_body = self.parse_suite()?;
        if !self.eat(&TokenKind::Catch) {
            return Err(self.error("Every `try:` block needs a following `catch name:` block."));
        }
        let catch_name = self.expect_name("the catch error name")?;
        let catch_body = self.parse_suite()?;
        Ok(Stmt::new(
            StmtKind::TryCatch {
                try_body,
                catch_name,
                catch_body,
            },
            line,
        ))
    }

    fn parse_import(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let path = match &self.kind() {
            TokenKind::Text(value) => value.clone(),
            _ => return Err(self.error(
                "After `import` I expected a text path, for example `import \"lib/math.trtl\";`.",
            )),
        };
        self.advance();
        self.finish_simple()?;
        Ok(Stmt::new(StmtKind::Import { path, line }, line))
    }

    fn parse_export(&mut self, allow_compound: bool) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        if !matches!(self.kind(), TokenKind::Func) {
            return Err(self.error(
                "In this milestone `export` can only export a top-level `func` declaration.",
            ));
        }
        let declaration = self.parse_func_statement(allow_compound)?;
        Ok(Stmt::new(
            StmtKind::Export {
                declaration: Box::new(declaration),
            },
            line,
        ))
    }

    fn parse_func_statement(&mut self, allow_compound: bool) -> Result<Stmt, Error> {
        self.require_compound(allow_compound)?;
        self.parse_func()
    }

    fn parse_record(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let name = self.expect_name("a record name")?;
        self.expect(TokenKind::Colon, "`:` after the record name")?;
        self.expect(
            TokenKind::Newline,
            "a new line after the record declaration",
        )?;
        self.expect(TokenKind::Indent, "an indented field block")?;
        let mut fields = Vec::new();
        loop {
            self.skip_separators();
            if self.eat(&TokenKind::Dedent) {
                break;
            }
            let field = self.expect_name("a record field")?;
            self.finish_simple()?;
            if fields.contains(&field) {
                return Err(self.error(format!(
                    "The record field `{field}` appears more than once."
                )));
            }
            fields.push(field);
        }
        if fields.is_empty() {
            return Err(self.error("A record needs at least one field."));
        }
        Ok(Stmt::new(StmtKind::RecordDecl { name, fields }, line))
    }

    fn parse_enum(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let name = self.expect_name("an enum name")?;
        self.expect(TokenKind::Colon, "`:` after the enum name")?;
        self.expect(TokenKind::Newline, "a new line after the enum declaration")?;
        self.expect(TokenKind::Indent, "an indented case block")?;
        let mut cases = Vec::new();
        loop {
            self.skip_separators();
            if self.eat(&TokenKind::Dedent) {
                break;
            }
            let case = self.expect_name("an enum case")?;
            self.finish_simple()?;
            if cases.contains(&case) {
                return Err(self.error(format!("The enum case `{case}` appears more than once.")));
            }
            cases.push(case);
        }
        if cases.is_empty() {
            return Err(self.error("An enum needs at least one case."));
        }
        Ok(Stmt::new(StmtKind::EnumDecl { name, cases }, line))
    }

    fn parse_simple_statement(&mut self) -> Result<Stmt, Error> {
        if matches!(self.kind(), TokenKind::Ident(_))
            && matches!(
                self.peek_kind(1),
                TokenKind::PlusEq
                    | TokenKind::MinusEq
                    | TokenKind::StarEq
                    | TokenKind::SlashEq
                    | TokenKind::FloorDivEq
                    | TokenKind::PercentEq
                    | TokenKind::DoubleStarEq
            )
        {
            let line = self.line();
            let name = match self.kind().clone() {
                TokenKind::Ident(name) => name,
                _ => unreachable!("checked ident"),
            };
            self.advance();
            let op = match self.kind() {
                TokenKind::PlusEq => AssignOp::Add,
                TokenKind::MinusEq => AssignOp::Sub,
                TokenKind::StarEq => AssignOp::Mul,
                TokenKind::SlashEq => AssignOp::Div,
                TokenKind::FloorDivEq => AssignOp::FloorDiv,
                TokenKind::PercentEq => AssignOp::Mod,
                TokenKind::DoubleStarEq => AssignOp::Pow,
                _ => unreachable!("checked shortcut"),
            };
            self.advance();
            let value = self.parse_expression()?;
            self.finish_simple()?;
            return Ok(Stmt::new(StmtKind::Let { name, op, value }, line));
        }
        match self.kind() {
            TokenKind::Let => self.parse_let(),
            TokenKind::Path => self.parse_path(),
            TokenKind::Const => self.parse_const(),

            TokenKind::Dict if matches!(self.peek_kind(1), TokenKind::Ident(_)) => {
                self.parse_dict()
            }
            TokenKind::List if matches!(self.peek_kind(1), TokenKind::Ident(_)) => {
                self.parse_list()
            }
            TokenKind::Return => self.parse_return(),
            TokenKind::Break => {
                let line = self.line();
                self.advance();
                self.finish_simple()?;
                Ok(Stmt::new(StmtKind::Break, line))
            }
            TokenKind::Continue => {
                let line = self.line();
                self.advance();
                self.finish_simple()?;
                Ok(Stmt::new(StmtKind::Continue, line))
            }
            TokenKind::Pass => {
                let line = self.line();
                self.advance();
                self.finish_simple()?;
                Ok(Stmt::new(StmtKind::Pass, line))
            }
            TokenKind::Stop => {
                let line = self.line();
                self.advance();
                self.finish_simple()?;
                Ok(Stmt::new(StmtKind::Stop, line))
            }
            TokenKind::Suppress => self.parse_suppress(false),
            _ => self.parse_expression_statement(),
        }
    }

    fn finish_simple(&self) -> Result<(), Error> {
        if matches!(
            self.kind(),
            TokenKind::Semi | TokenKind::Newline | TokenKind::Dedent | TokenKind::Eof
        ) {
            Ok(())
        } else {
            Err(self.error(format!(
                "I expected the end of the statement here, but found {}. Put each statement on its own line, or use `;`.",
                self.current().describe()
            )))
        }
    }

    fn parse_let(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let name = self.expect_name("a variable")?;
        let op = match self.kind() {
            TokenKind::Assign => AssignOp::Plain,
            TokenKind::PlusEq => AssignOp::Add,
            TokenKind::MinusEq => AssignOp::Sub,
            TokenKind::StarEq => AssignOp::Mul,
            TokenKind::SlashEq => AssignOp::Div,
            TokenKind::FloorDivEq => AssignOp::FloorDiv,
            TokenKind::PercentEq => AssignOp::Mod,
            TokenKind::DoubleStarEq => AssignOp::Pow,
            _ => {
                return Err(
                    self.error("After `let name` I expected `=`, or a shortcut such as `+=`.")
                )
            }
        };
        self.advance();
        let value = self.parse_expression()?;
        self.finish_simple()?;
        Ok(Stmt::new(StmtKind::Let { name, op, value }, line))
    }

    fn parse_path(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let name = self.expect_name("a path")?;
        self.expect(TokenKind::Assign, "`=` after the path name")?;
        let value = self.parse_expression()?;
        self.finish_simple()?;
        Ok(Stmt::new(StmtKind::PathDecl { name, value }, line))
    }

    fn parse_dict(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let name = self.expect_name("a dictionary")?;
        self.expect(TokenKind::Assign, "`=` after the dictionary name")?;
        if !matches!(self.kind(), TokenKind::LBracket) {
            return Err(self.error(format!(
                "A dictionary's right side must be a `[ ]` literal, but I found {}. For example: `dict fruits = [\"apple\", \"grape\"];`.",
                self.current().describe()
            )));
        }
        let literal = self.parse_dict_literal()?;
        match literal.kind {
            ExprKind::List(items) => Ok(Stmt::new(StmtKind::DictDecl { name, items }, line)),
            ExprKind::KeyedList(entries) => {
                Ok(Stmt::new(StmtKind::KeyedDictDecl { name, entries }, line))
            }
            _ => Err(self.error("A dictionary's right side must be a `[ ]` literal.")),
        }
    }

    fn parse_list(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let name = self.expect_name("a list")?;
        self.expect(TokenKind::Assign, "`=` after the list name")?;
        if !matches!(self.kind(), TokenKind::LBracket) {
            return Err(self.error(format!(
                "A list's right side must be a `[ ]` literal, but I found {}.",
                self.current().describe()
            )));
        }
        let literal = self.parse_dict_literal()?;
        match literal.kind {
            ExprKind::List(items) => Ok(Stmt::new(StmtKind::ListDecl { name, items }, line)),
            ExprKind::KeyedList(_) => {
                Err(self.error("A list must contain positional values, not `key: value` pairs."))
            }
            _ => Err(self.error("A list's right side must be a `[ ]` literal.")),
        }
    }

    fn parse_const(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let is_dict = self.eat(&TokenKind::Dict);
        let is_path = !is_dict && self.eat(&TokenKind::Path);
        let name = self.expect_name(if is_dict {
            "a constant dictionary"
        } else if is_path {
            "a constant path"
        } else {
            "a constant"
        })?;
        self.expect(TokenKind::Assign, "`=` after the constant name")?;
        let value = if is_dict {
            if !matches!(self.kind(), TokenKind::LBracket) {
                return Err(self.error(format!(
                    "A constant dictionary's right side must be a `[ ]` literal, but I found {}. For example: `const dict settings = [\"debug\": true];`.",
                    self.current().describe()
                )));
            }
            self.parse_dict_literal()?
        } else {
            self.parse_expression()?
        };
        self.finish_simple()?;
        if is_path {
            Ok(Stmt::new(StmtKind::ConstPath { name, value }, line))
        } else {
            Ok(Stmt::new(StmtKind::Const { name, value }, line))
        }
    }

    fn parse_global(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let mut names = Vec::new();
        loop {
            names.push(self.expect_name("a global variable")?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.finish_simple()?;
        Ok(Stmt::new(StmtKind::Global(names), line))
    }

    fn parse_return(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        if matches!(
            self.kind(),
            TokenKind::Semi | TokenKind::Newline | TokenKind::Dedent | TokenKind::Eof
        ) {
            return Ok(Stmt::new(StmtKind::Return(None), line));
        }
        let value = self.parse_expression()?;
        self.finish_simple()?;
        Ok(Stmt::new(StmtKind::Return(Some(value)), line))
    }

    fn parse_suppress(&mut self, allow_compound: bool) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let mut parens = false;
        if self.eat(&TokenKind::LParen) {
            parens = true;
            self.expect(TokenKind::RParen, "`)` — suppress() takes no values")?;
        }
        if self.check(&TokenKind::Colon) {
            self.require_compound(allow_compound)?;
            let body = self.parse_suite()?;
            return Ok(Stmt::new(StmtKind::SuppressBlock(body), line));
        }
        if !parens {
            return Err(self.error(
                "Use `suppress:` followed by an indented block, or `suppress();` inside a function.",
            ));
        }
        self.finish_simple()?;
        Ok(Stmt::new(
            StmtKind::Expr(Expr::new(
                ExprKind::Call {
                    name: "suppress".to_string(),
                    args: Vec::new(),
                },
                line,
            )),
            line,
        ))
    }

    fn parse_if(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let condition = self.parse_expression()?;
        self.reject_assign("an `if` condition")?;
        let body = self.parse_suite()?;
        let mut branches = vec![(condition, body)];
        while self.eat(&TokenKind::Elif) {
            let condition = self.parse_expression()?;
            self.reject_assign("an `elif` condition")?;
            let body = self.parse_suite()?;
            branches.push((condition, body));
        }
        let else_body = if self.eat(&TokenKind::Else) {
            Some(self.parse_suite()?)
        } else {
            None
        };
        Ok(Stmt::new(
            StmtKind::If {
                branches,
                else_body,
            },
            line,
        ))
    }

    fn parse_while(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let condition = self.parse_expression()?;
        self.reject_assign("a `while` condition")?;
        let body = self.parse_suite()?;
        Ok(Stmt::new(StmtKind::While { condition, body }, line))
    }

    fn parse_for(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let name = self.expect_name("the loop variable")?;
        self.expect(TokenKind::In, "`in` after the loop variable")?;
        let iterable = self.parse_expression()?;
        let body = self.parse_suite()?;
        Ok(Stmt::new(
            StmtKind::For {
                name,
                iterable,
                body,
            },
            line,
        ))
    }

    fn parse_func(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let name = self.expect_name("the function")?;
        self.expect(TokenKind::LParen, "`(` after the function name")?;
        let mut params = Vec::new();
        let mut seen_default = false;
        if !self.check(&TokenKind::RParen) {
            loop {
                let param_line = self.line();
                let param_name = self.expect_name("a parameter")?;
                let default = if self.eat(&TokenKind::Assign) {
                    seen_default = true;
                    Some(self.parse_expression()?)
                } else {
                    if seen_default {
                        return Err(self.error_at(
                            param_line,
                            "A parameter without a default can't come after one with a default. Move it before the defaults.",
                        ));
                    }
                    None
                };
                params.push(Param {
                    name: param_name,
                    default,
                });
                if self.eat(&TokenKind::Comma) {
                    if self.check(&TokenKind::RParen) {
                        break;
                    }
                    continue;
                }
                break;
            }
        }
        self.expect(TokenKind::RParen, "`)` after the parameters")?;
        let body = self.parse_suite()?;
        Ok(Stmt::new(StmtKind::Func { name, params, body }, line))
    }

    fn looks_like_match(&self) -> bool {
        let mut depth = 0usize;
        let mut offset = 1usize;
        loop {
            match self.peek_kind(offset) {
                TokenKind::Eof => return false,
                TokenKind::Newline | TokenKind::Semi if depth == 0 => return false,
                TokenKind::Colon if depth == 0 => return true,
                TokenKind::LParen | TokenKind::LBracket => depth += 1,
                TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
                _ => {}
            }
            offset += 1;
            if offset > 10_000 {
                return false;
            }
        }
    }

    fn parse_match(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        self.advance();
        let subject = self.parse_expression()?;
        self.reject_assign("a `match` value")?;
        self.expect(TokenKind::Colon, "`:` after the matched value")?;
        self.expect(TokenKind::Newline, "a new line after `match ...:`")?;
        self.expect(
            TokenKind::Indent,
            "an indented `case` block after `match ...:`",
        )?;
        let mut cases = Vec::new();
        loop {
            self.skip_separators();
            if self.eat(&TokenKind::Dedent) {
                break;
            }
            if matches!(self.kind(), TokenKind::Eof) {
                return Err(self.error(
                    "This `match` block hasn't closed properly. Add a `case` or check the indentation.",
                ));
            }
            let case_line = self.line();
            let is_case = matches!(self.kind(), TokenKind::Ident(word) if word == "case");
            if !is_case {
                return Err(self.error(format!(
                    "A `match` block needs `case` lines, but I found {}. Write `case value:` or `case _:`.",
                    self.current().describe()
                )));
            }
            self.advance();
            let patterns = self.parse_patterns()?;
            let body = self.parse_suite()?;
            cases.push(MatchCase {
                patterns,
                body,
                line: case_line,
            });
        }
        if cases.is_empty() {
            return Err(self.error(
                "This `match` block has no cases. Add `case value:` or `case _:` with an indented body.",
            ));
        }
        Ok(Stmt::new(StmtKind::Match { subject, cases }, line))
    }

    fn parse_patterns(&mut self) -> Result<Vec<Pattern>, Error> {
        let mut patterns = Vec::new();
        loop {
            patterns.push(self.parse_pattern()?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
            if self.check(&TokenKind::Colon) {
                return Err(self.error("A `case` needs a value after the comma."));
            }
        }
        if patterns.len() > 1 && patterns.iter().any(|p| matches!(p, Pattern::Wildcard)) {
            return Err(
                self.error("`_` matches every value, so it must be the only value in its `case`.")
            );
        }
        Ok(patterns)
    }

    fn parse_pattern(&mut self) -> Result<Pattern, Error> {
        let negative = self.eat(&TokenKind::Minus);
        if negative && !matches!(self.kind(), TokenKind::Number(_)) {
            return Err(self.error("After `-` I expected a number in this `case`."));
        }
        self.eat(&TokenKind::Plus);
        match self.kind().clone() {
            TokenKind::Number(n) => {
                self.advance();
                let n = if negative { n.checked_neg() } else { Some(n) };
                let Some(n) = n else {
                    return Err(self.error("That number is too large to use in a `case`."));
                };
                Ok(Pattern::Number(n))
            }
            TokenKind::Text(s) => {
                self.advance();
                Ok(Pattern::Text(s))
            }
            TokenKind::Bool(b) => {
                self.advance();
                Ok(Pattern::Bool(b))
            }
            TokenKind::Null => {
                self.advance();
                Ok(Pattern::Null)
            }
            TokenKind::Ident(name) if name == "_" => {
                self.advance();
                Ok(Pattern::Wildcard)
            }
            TokenKind::Ident(name) => {
                self.advance();
                if self.eat(&TokenKind::Dot) {
                    let case = self.expect_name("an enum case")?;
                    return Ok(Pattern::Enum { name, case });
                }
                Err(self.error(format!("A `case` value must be a number, text, boolean, enum case, or `_`, but I found `{name}`.")))
            }
            other => Err(self.error(format!(
                "A `case` value must be a number, text, `true`, `false`, `null`, or `_`, but I found {}.",
                Token::new(other, self.line()).describe()
            ))),
        }
    }

    fn parse_suite(&mut self) -> Result<Vec<Stmt>, Error> {
        self.expect(TokenKind::Colon, "`:` before the block")?;
        let mut body = Vec::new();
        if self.eat(&TokenKind::Newline) {
            if !self.eat(&TokenKind::Indent) {
                return Err(self.error(
                    "This block is empty. Put an indented statement underneath, or use `pass` if you want it to do nothing.",
                ));
            }
            loop {
                self.skip_separators();
                if self.check(&TokenKind::Dedent) {
                    self.advance();
                    break;
                }
                if matches!(self.kind(), TokenKind::Eof) {
                    return Err(self.error(
                        "This block hasn't closed properly. Check the indentation of the next lines.",
                    ));
                }
                if matches!(self.kind(), TokenKind::Indent) {
                    return Err(self.error(
                        "This line is indented too far. Use one consistent indentation for this block.",
                    ));
                }
                let compound = self.statement_starts_compound();
                let stmt = self.parse_statement(true)?;
                body.push(stmt);
                if !compound
                    && !matches!(
                        self.kind(),
                        TokenKind::Semi | TokenKind::Newline | TokenKind::Dedent | TokenKind::Eof
                    )
                {
                    return Err(self.error(format!(
                        "I expected the end of the statement here, but found {}.",
                        self.current().describe()
                    )));
                }
            }
        } else {
            loop {
                if matches!(
                    self.kind(),
                    TokenKind::Newline | TokenKind::Dedent | TokenKind::Eof
                ) {
                    break;
                }
                if self.eat(&TokenKind::Semi) {
                    continue;
                }
                if body.is_empty() && matches!(self.kind(), TokenKind::Colon) {
                    return Err(self.error("This one-line block has no statement."));
                }
                let stmt = self.parse_statement(false)?;
                body.push(stmt);
                if self.check(&TokenKind::Semi) {
                    self.advance();
                    continue;
                }
                if matches!(
                    self.kind(),
                    TokenKind::Newline | TokenKind::Dedent | TokenKind::Eof
                ) {
                    break;
                }
                return Err(self.error(format!(
                    "I expected `;` or the end of the line here, but found {}.",
                    self.current().describe()
                )));
            }
            self.eat(&TokenKind::Newline);
        }
        if body.is_empty() {
            return Err(self.error("This block is empty. Use `pass` if you want it to do nothing."));
        }
        Ok(body)
    }

    fn statement_starts_compound(&self) -> bool {
        matches!(
            self.kind(),
            TokenKind::If | TokenKind::While | TokenKind::For | TokenKind::Func
        ) || (matches!(self.kind(), TokenKind::Ident(word) if word == "match")
            && self.looks_like_match())
            || (matches!(self.kind(), TokenKind::Suppress)
                && (matches!(self.peek_kind(1), TokenKind::Colon)
                    || (matches!(self.peek_kind(1), TokenKind::LParen)
                        && matches!(self.peek_kind(2), TokenKind::RParen)
                        && matches!(self.peek_kind(3), TokenKind::Colon))))
    }

    fn parse_dict_literal(&mut self) -> Result<Expr, Error> {
        let line = self.line();
        self.expect(TokenKind::LBracket, "`[`")?;
        if self.eat(&TokenKind::RBracket) {
            return Ok(Expr::new(ExprKind::List(Vec::new()), line));
        }
        let first = self.parse_expression()?;
        if self.eat(&TokenKind::Colon) {
            let first_value = self.parse_expression()?;
            let mut entries = vec![(first, first_value)];
            loop {
                if self.eat(&TokenKind::Comma) {
                    if self.check(&TokenKind::RBracket) {
                        self.advance();
                        break;
                    }
                    let key = self.parse_expression()?;
                    self.expect(TokenKind::Colon, "`:` after a key in the dictionary")?;
                    let value = self.parse_expression()?;
                    entries.push((key, value));
                    continue;
                }
                self.expect(TokenKind::RBracket, "`,` or `]` in the dictionary")?;
                break;
            }
            return Ok(Expr::new(ExprKind::KeyedList(entries), line));
        }
        let mut items = vec![first];
        loop {
            if self.eat(&TokenKind::Comma) {
                if self.check(&TokenKind::RBracket) {
                    self.advance();
                    break;
                }
                let item = self.parse_expression()?;
                if self.check(&TokenKind::Colon) {
                    return Err(self.error(
                        "A dictionary literal must use either values or `key: value` pairs, not both.",
                    ));
                }
                items.push(item);
                continue;
            }
            self.expect(TokenKind::RBracket, "`,` or `]` in the dictionary")?;
            break;
        }
        Ok(Expr::new(ExprKind::List(items), line))
    }

    fn parse_expression_statement(&mut self) -> Result<Stmt, Error> {
        let line = self.line();
        let expr = self.parse_expression()?;
        if self.check(&TokenKind::Assign) {
            self.advance();
            match expr.kind {
                ExprKind::Index { base, index } => {
                    let value = self.parse_expression()?;
                    self.finish_simple()?;
                    return Ok(Stmt::new(
                        StmtKind::IndexSet {
                            base: *base,
                            index: *index,
                            value,
                        },
                        line,
                    ));
                }
                ExprKind::FieldGet { receiver, field } => {
                    let value = self.parse_expression()?;
                    self.finish_simple()?;
                    return Ok(Stmt::new(
                        StmtKind::FieldSet {
                            receiver: *receiver,
                            field,
                            value,
                        },
                        line,
                    ));
                }
                ExprKind::Var(name) => {
                    return Err(self.error(format!(
                        "`{name} = ...` isn't how a variable is changed. Use `let {name} = ...;`, and use `==` when you want to compare."
                    )));
                }
                _ => {
                    return Err(self.error(
                        "Only a list or dictionary item or a record field can be changed with `=`, for example `fruits[1] = \"melon\";` or `user.name = \"Ada\";`. To change a variable, use `let name = value;`.",
                    ));
                }
            }
        }
        self.finish_simple()?;
        Ok(Stmt::new(StmtKind::Expr(expr), line))
    }

    fn parse_expression(&mut self) -> Result<Expr, Error> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, Error> {
        let mut left = self.parse_and()?;
        while self.eat(&TokenKind::Or) {
            let line = left.line;
            let right = self.parse_and()?;
            left = Expr::new(
                ExprKind::Binary {
                    op: BinaryOp::Or,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
            );
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, Error> {
        let mut left = self.parse_not()?;
        while self.eat(&TokenKind::And) {
            let line = left.line;
            let right = self.parse_not()?;
            left = Expr::new(
                ExprKind::Binary {
                    op: BinaryOp::And,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
            );
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> Result<Expr, Error> {
        if self.check(&TokenKind::Not) && !matches!(self.peek_kind(1), TokenKind::In) {
            let line = self.line();
            self.advance();
            let value = self.parse_not()?;
            return Ok(Expr::new(
                ExprKind::Unary {
                    op: UnaryOp::Not,
                    value: Box::new(value),
                },
                line,
            ));
        }
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Result<Expr, Error> {
        let mut left = self.parse_additive()?;
        let mut seen = false;
        loop {
            if matches!(self.kind(), TokenKind::Ident(word) if word == "contains") {
                return Err(self.error(
                    "The `contains` operator was removed. Use `text.contains(part)` or `value in dictionary` instead.",
                ));
            }
            let op = match self.kind() {
                TokenKind::EqEq => BinaryOp::Eq,
                TokenKind::NotEq => BinaryOp::Ne,
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::Le => BinaryOp::Le,
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::Ge => BinaryOp::Ge,
                TokenKind::In => BinaryOp::In,
                TokenKind::Not if matches!(self.peek_kind(1), TokenKind::In) => BinaryOp::NotIn,
                _ => break,
            };
            if seen {
                return Err(self.error(
                    "Turtly doesn't allow chained comparisons like `a < b < c`. Write `a < b and b < c` instead.",
                ));
            }
            seen = true;
            if op == BinaryOp::NotIn {
                self.advance();
                self.advance();
            } else {
                self.advance();
            }
            let line = left.line;
            let right = self.parse_additive()?;
            left = Expr::new(
                ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
            );
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, Error> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = match self.kind() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _ => break,
            };
            self.advance();
            let line = left.line;
            let right = self.parse_multiplicative()?;
            left = Expr::new(
                ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
            );
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, Error> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.kind() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::FloorDiv => BinaryOp::FloorDiv,
                TokenKind::Percent => BinaryOp::Mod,
                _ => break,
            };
            self.advance();
            let line = left.line;
            let right = self.parse_unary()?;
            left = Expr::new(
                ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
            );
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, Error> {
        self.enter()?;
        let result = (|| {
            let op = match self.kind() {
                TokenKind::Minus => Some(UnaryOp::Neg),
                TokenKind::Plus => Some(UnaryOp::Pos),
                _ => None,
            };
            if let Some(op) = op {
                let line = self.line();
                self.advance();
                let value = self.parse_unary()?;
                return Ok(Expr::new(
                    ExprKind::Unary {
                        op,
                        value: Box::new(value),
                    },
                    line,
                ));
            }
            self.parse_power()
        })();
        self.leave();
        result
    }

    fn parse_power(&mut self) -> Result<Expr, Error> {
        let left = self.parse_postfix()?;
        if self.eat(&TokenKind::DoubleStar) {
            let line = left.line;
            let right = self.parse_unary()?;
            return Ok(Expr::new(
                ExprKind::Binary {
                    op: BinaryOp::Pow,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
            ));
        }
        Ok(left)
    }

    fn parse_postfix(&mut self) -> Result<Expr, Error> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.kind() {
                TokenKind::LParen => match &expr.kind {
                    ExprKind::Var(name) => {
                        expr = self.parse_call(name.clone(), expr.line)?;
                    }
                    _ => {
                        let line = expr.line;
                        self.expect(TokenKind::LParen, "`(` after the callable value")?;
                        let args = self.parse_call_args()?;
                        expr = Expr::new(
                            ExprKind::CallValue {
                                value: Box::new(expr),
                                args,
                            },
                            line,
                        );
                    }
                },
                TokenKind::LBracket => {
                    if matches!(self.peek_kind(1), TokenKind::Ident(word) if word == "near" || word == "cut")
                        && matches!(self.peek_kind(2), TokenKind::Colon)
                    {
                        break;
                    }
                    let line = expr.line;
                    self.advance();
                    let index = self.parse_expression()?;
                    self.expect(TokenKind::RBracket, "`]` after the dictionary position")?;
                    expr = Expr::new(
                        ExprKind::Index {
                            base: Box::new(expr),
                            index: Box::new(index),
                        },
                        line,
                    );
                }
                TokenKind::Dot => {
                    let line = self.line();
                    self.advance();
                    let member = if matches!(self.kind(), TokenKind::List) {
                        self.advance();
                        "list".to_string()
                    } else {
                        self.expect_name("a dotted name")?
                    };
                    let method = if member == "file" && self.check(&TokenKind::Dot) {
                        self.advance();
                        let action = self.expect_name("`create` or `trash` after `.file`")?;
                        if action != "create" && action != "trash" {
                            return Err(self.error_at(
                                line,
                                "A path's `file` group only has `create(...)` and `trash(...)`.",
                            ));
                        }
                        format!("file.{action}")
                    } else {
                        member.clone()
                    };
                    match expr.kind {
                        ExprKind::Var(ref name) if name == "call" => {
                            expr = self.parse_call(member, line)?;
                        }
                        ExprKind::Var(ref name) if name == "output" => {
                            if member != "nl" {
                                return Err(self.error_at(
                                    line,
                                    "`output` only has one dotted form: `output.nl(...)`.",
                                ));
                            }
                            expr = self.parse_call("output.nl".to_string(), line)?;
                        }
                        _ => {
                            if !self.check(&TokenKind::LParen) {
                                expr = Expr::new(
                                    ExprKind::FieldGet {
                                        receiver: Box::new(expr),
                                        field: method,
                                    },
                                    line,
                                );
                                continue;
                            }
                            self.expect(TokenKind::LParen, "`(` after the method name")?;
                            let args = self.parse_call_args()?;
                            if args.iter().any(|arg| arg.name.is_some()) {
                                return Err(self.error_at(
                                    line,
                                    "Methods take positional values only, without `name = value`.",
                                ));
                            }
                            expr = Expr::new(
                                ExprKind::MethodCall {
                                    receiver: Box::new(expr),
                                    method,
                                    args: args.into_iter().map(|arg| arg.value).collect(),
                                },
                                line,
                            );
                        }
                    }
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_call(&mut self, name: String, line: u32) -> Result<Expr, Error> {
        self.expect(TokenKind::LParen, "`(`")?;
        if name == "round" {
            if self.eat(&TokenKind::RParen) {
                return Ok(Expr::new(
                    ExprKind::Call {
                        name,
                        args: Vec::new(),
                    },
                    line,
                ));
            }
            let value = self.parse_expression()?;
            if self.check(&TokenKind::LBracket)
                && matches!(self.peek_kind(1), TokenKind::Ident(w) if w == "near" || w == "cut")
                && matches!(self.peek_kind(2), TokenKind::Colon)
            {
                self.advance();
                let is_near = matches!(self.peek_kind(0), TokenKind::Ident(w) if w == "near");
                self.advance();
                self.advance();
                let n = match self.kind().clone() {
                    TokenKind::Number(Number::Int(n)) if n >= 0 => {
                        if n > 1000 {
                            return Err(self.error(
                                "The number of decimal places in round(...) is too large. Use 1000 or fewer.",
                            ));
                        }
                        self.advance();
                        n as u32
                    }
                    TokenKind::Number(Number::Float(n)) if n >= 0.0 && n.fract() == 0.0 => {
                        if n > 1000.0 {
                            return Err(self.error(
                                "The number of decimal places in round(...) is too large. Use 1000 or fewer.",
                            ));
                        }
                        self.advance();
                        n as u32
                    }
                    _ => {
                        return Err(self.error(
                            "The number of decimal places after `near:` or `cut:` must be a whole number and at least 0.",
                        ))
                    }
                };
                self.expect(TokenKind::RBracket, "`]` after the round mode")?;
                self.expect(TokenKind::RParen, "`)` after the round value")?;
                return Ok(Expr::new(
                    ExprKind::Round {
                        value: Box::new(value),
                        mode: if is_near {
                            RoundMode::Near(n)
                        } else {
                            RoundMode::Cut(n)
                        },
                    },
                    line,
                ));
            }
            if self.check(&TokenKind::LBracket) {
                return Err(self.error(
                    "Inside round(...), use `[near:2]` to round to the nearest 2 decimals or `[cut:2]` to drop digits after the second decimal.",
                ));
            }
            if self.eat(&TokenKind::Comma) {
                return Err(self.error("round(...) takes one value."));
            }
            self.expect(TokenKind::RParen, "`)` after the value")?;
            return Ok(Expr::new(
                ExprKind::Call {
                    name,
                    args: vec![CallArg { name: None, value }],
                },
                line,
            ));
        }
        let args = self.parse_call_args()?;
        Ok(Expr::new(ExprKind::Call { name, args }, line))
    }

    fn parse_call_args(&mut self) -> Result<Vec<CallArg>, Error> {
        let mut args = Vec::new();
        if self.eat(&TokenKind::RParen) {
            return Ok(args);
        }
        let mut seen_named = false;
        loop {
            let arg_line = self.line();
            let arg = if let TokenKind::Ident(name) = self.kind().clone() {
                if matches!(self.peek_kind(1), TokenKind::Assign) {
                    self.advance();
                    self.advance();
                    seen_named = true;
                    CallArg {
                        name: Some(name),
                        value: self.parse_expression()?,
                    }
                } else {
                    CallArg {
                        name: None,
                        value: self.parse_expression()?,
                    }
                }
            } else {
                CallArg {
                    name: None,
                    value: self.parse_expression()?,
                }
            };
            if arg.name.is_none() && seen_named {
                return Err(self.error_at(
                    arg_line,
                    "Put positional values before named values in a function call.",
                ));
            }
            args.push(arg);
            if self.eat(&TokenKind::Comma) {
                if self.check(&TokenKind::RParen) {
                    self.advance();
                    break;
                }
                continue;
            }
            self.expect(TokenKind::RParen, "`,` or `)` after the value")?;
            break;
        }
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expr, Error> {
        self.enter()?;
        let result = self.parse_primary_inner();
        self.leave();
        result
    }

    fn parse_primary_inner(&mut self) -> Result<Expr, Error> {
        let line = self.line();
        match self.kind().clone() {
            TokenKind::Number(n) => {
                self.advance();
                Ok(Expr::new(ExprKind::Number(n), line))
            }
            TokenKind::Text(s) => {
                self.advance();
                Ok(Expr::new(ExprKind::Text(s), line))
            }
            TokenKind::Bool(b) => {
                self.advance();
                Ok(Expr::new(ExprKind::Bool(b), line))
            }
            TokenKind::Null => {
                self.advance();
                Ok(Expr::new(ExprKind::Null, line))
            }
            TokenKind::Ident(name) => {
                self.advance();
                Ok(Expr::new(ExprKind::Var(name), line))
            }
            TokenKind::Dict => Err(self.error(
                "Dictionary names are plain now. Use the name by itself, for example `fruits` instead of `dict.fruits`.",
            )),
            TokenKind::LBracket => {
                let literal = self.parse_dict_literal()?;
                Ok(literal)
            }
            TokenKind::LParen => {
                self.advance();
                if self.eat(&TokenKind::RParen) {
                    return Err(self.error(
                        "Empty parentheses can't be used as a value. Parentheses are only for grouping math or calling functions.",
                    ));
                }
                let expr = self.parse_expression()?;
                if self.eat(&TokenKind::Comma) {
                    return Err(self.error(
                        "Turtly has no tuples. Use `[ ]` for the one collection type, a dictionary.",
                    ));
                }
                self.expect(TokenKind::RParen, "`)`")?;
                Ok(expr)
            }
            TokenKind::LBrace => Err(self.error(
                "Turtly doesn't use `{ }` for collections. Use `[ ]` to make a dictionary, for example `dict fruits = [\"apple\", \"grape\"];`.",
            )),
            TokenKind::Suppress => Err(self.error(
                "`suppress` is a statement. Use `suppress:` with a block, or `suppress();` on its own line.",
            )),
            TokenKind::Eof => Err(self.error("I expected a value here, but the file ended.")),
            _ => Err(self.error(format!(
                "I expected a value here, but found {}.",
                self.current().describe()
            ))),
        }
    }
}

pub fn parse(tokens: Vec<Token>) -> Result<Vec<Stmt>, Error> {
    Parser::new(tokens).parse_program()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    fn parse_src(src: &str) -> Result<Vec<Stmt>, Error> {
        parse(lex(src)?)
    }

    #[test]
    fn parses_one_line_loop_body_with_two_statements() {
        let p = parse_src("let x=0;\nwhile x<5: let x+=1; output.nl(x);\n").unwrap();
        let StmtKind::While { body, .. } = &p[1].kind else {
            panic!()
        };
        assert_eq!(body.len(), 2);
    }

    #[test]
    fn tuple_error_points_to_dictionary() {
        let e = parse_src("let x = (1, 2);\n").unwrap_err();
        assert!(e.message.contains("tuple") || e.message.contains("tuples"));
        assert!(e.message.contains("[ ]"));
    }

    #[test]
    fn curly_error_points_to_dictionary() {
        let e = parse_src("dict x = {1, 2};\n").unwrap_err();
        assert!(e.message.contains("[ ]"));
    }

    #[test]
    fn chained_comparison_suggests_and() {
        let e = parse_src("output(1 < 2 < 3);\n").unwrap_err();
        assert!(e.message.contains("a < b and b < c"));
    }

    #[test]
    fn dictionary_decl_requires_literal() {
        let e = parse_src("dict a = [1];\ndict b = a;\n").unwrap_err();
        assert!(e.message.contains("[ ]"));
    }

    #[test]
    fn multiline_dict_and_call() {
        parse_src("dict x = [\n  1,\n  \"two\",\n];\noutput(\n  x,\n  3\n);\n").unwrap();
    }

    #[test]
    fn soft_keywords_error_only_at_statement_start() {
        parse_src("let name = \"Ana\";\noutput(name);\n").unwrap();
        let e = parse_src("name = 1;\n").unwrap_err();
        assert!(e.message.contains("isn't available yet"));
    }

    #[test]
    fn round_mode() {
        parse_src("output(round(52.1396[near:2]));\n").unwrap();
        parse_src("output(round(52.1396[cut:2]));\n").unwrap();
    }

    #[test]
    fn dotted_calls_parse() {
        parse_src("func greet(a): return a;\ncall.greet(1);\noutput.nl(1);\n").unwrap();
    }

    #[test]
    fn plain_dictionary_assignment_and_methods_parse() {
        parse_src("dict x = [1, 2];\nx[1] = \"melon\";\nx.add(3);\nx.remove(1);\n").unwrap();
    }

    #[test]
    fn dictionary_access_can_start_a_line() {
        parse_src("dict x = [1];\nx[1] = 2;\noutput(x);\n").unwrap();
    }

    #[test]
    fn reserved_soft_words_work_inside_expressions() {
        parse_src("let name = 4;\nlet window = name + 1;\noutput(window);\n").unwrap();
    }

    #[test]
    fn named_and_default_arguments_parse() {
        parse_src("func f(a, b=2): return a + b;\noutput(f(1, b=3));\n").unwrap();
    }

    #[test]
    fn match_and_case_parse() {
        let p = parse_src(
            "let x = 2;\nmatch x:\n    case 1:\n        output(\"one\");\n    case 2, 3:\n        output(\"two\");\n    case _:\n        output(\"other\");\n",
        )
        .unwrap();
        assert!(matches!(p[1].kind, StmtKind::Match { .. }));
    }

    #[test]
    fn match_case_can_be_variable_names() {
        parse_src("let match = 2;\nlet case = 3;\noutput(match + case);\n").unwrap();
    }

    #[test]
    fn global_statement_parses() {
        parse_src("let x = 1;\nfunc f():\n    global x\n    let x = 2;\n").unwrap();
    }

    #[test]
    fn equality_in_condition_gets_advice() {
        let e = parse_src("if x = 1:\n    pass\n").unwrap_err();
        assert!(e.message.contains("=="));
    }
}
