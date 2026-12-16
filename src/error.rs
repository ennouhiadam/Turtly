use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Lex,
    Parse,
    Compile,
    Runtime,
    Io,
    Usage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackFrame {
    pub function: String,
    pub line: u32,
}

#[derive(Debug, Clone)]
pub struct Error {
    pub kind: ErrorKind,
    pub line: u32,
    pub message: String,
    pub source_line: Option<String>,
    pub column: Option<usize>,
    pub stack: Vec<StackFrame>,
    pub stack_omitted: usize,
}

impl Error {
    pub fn new(kind: ErrorKind, line: u32, message: impl Into<String>) -> Self {
        Self {
            kind,
            line,
            message: message.into(),
            source_line: None,
            column: None,
            stack: Vec::new(),
            stack_omitted: 0,
        }
    }

    pub fn with_stack(mut self, stack: Vec<StackFrame>, omitted: usize) -> Self {
        self.stack = stack;
        self.stack_omitted = omitted;
        self
    }

    pub fn with_source(mut self, source_line: impl Into<String>) -> Self {
        self.source_line = Some(source_line.into());
        self
    }

    pub fn with_column(mut self, column: usize) -> Self {
        self.column = Some(column);
        self
    }

    pub fn attach_source(mut self, source: &str) -> Self {
        if self.source_line.is_none() {
            self.source_line = source
                .lines()
                .nth(self.line.saturating_sub(1) as usize)
                .map(|s| s.trim_end_matches('\r').to_string());
        }
        self
    }

    pub fn is_suppressible(&self) -> bool {
        matches!(
            self.kind,
            ErrorKind::Runtime | ErrorKind::Compile | ErrorKind::Io
        )
    }

    pub fn headline(&self) -> String {
        format!("Oops! Line {}: {}", self.line, self.message)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Oops! Line {}: {}", self.line, self.message)?;
        if let Some(line) = &self.source_line {
            writeln!(f, "  {line}")?;
            if let Some(col) = self.column {
                let pad = line
                    .chars()
                    .take(col.saturating_sub(1))
                    .map(|c| if c == '\t' { '\t' } else { ' ' })
                    .collect::<String>();
                writeln!(f, "  {pad}^")?;
            }
        }
        if !self.stack.is_empty() {
            writeln!(f, "Turtly call stack:")?;
            for frame in &self.stack {
                writeln!(f, "  at {} (line {})", frame.function, frame.line)?;
            }
            if self.stack_omitted > 0 {
                writeln!(f, "  ... and {} more calls", self.stack_omitted)?;
            }
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Error::new(ErrorKind::Io, 0, value.to_string())
    }
}
