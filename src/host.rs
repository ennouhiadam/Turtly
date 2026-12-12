use std::collections::VecDeque;
use std::io::{self, BufRead, IsTerminal, Write};

pub trait Host {
    fn write(&mut self, text: &str) -> Result<(), String>;

    fn read_line(&mut self, prompt: &str) -> Result<Option<String>, String>;

    fn write_stderr(&mut self, text: &str) -> Result<(), String>;
}

#[derive(Debug, Default, Clone)]
pub struct InMemoryHost {
    stdout: String,
    stderr: String,
    prompts: String,
    inputs: VecDeque<String>,
}

impl InMemoryHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_inputs(lines: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            inputs: lines.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    pub fn stdout(&self) -> &str {
        &self.stdout
    }

    pub fn stderr(&self) -> &str {
        &self.stderr
    }

    pub fn prompts(&self) -> &str {
        &self.prompts
    }

    pub fn push_input(&mut self, line: impl Into<String>) {
        self.inputs.push_back(line.into());
    }
}

impl Host for InMemoryHost {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.stdout.push_str(text);
        Ok(())
    }

    fn read_line(&mut self, prompt: &str) -> Result<Option<String>, String> {
        self.prompts.push_str(prompt);
        Ok(self.inputs.pop_front())
    }

    fn write_stderr(&mut self, text: &str) -> Result<(), String> {
        self.stderr.push_str(text);
        Ok(())
    }
}

pub struct StdioHost {
    stdin: io::Stdin,
}

impl StdioHost {
    pub fn new() -> Self {
        Self { stdin: io::stdin() }
    }

    pub fn stdin_is_terminal(&self) -> bool {
        self.stdin.is_terminal()
    }
}

impl Default for StdioHost {
    fn default() -> Self {
        Self::new()
    }
}

impl Host for StdioHost {
    fn write(&mut self, text: &str) -> Result<(), String> {
        let mut out = io::stdout().lock();
        out.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())
    }

    fn read_line(&mut self, prompt: &str) -> Result<Option<String>, String> {
        if !prompt.is_empty() {
            let mut out = io::stdout().lock();
            out.write_all(prompt.as_bytes())
                .map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
        let mut line = String::new();
        let read = self
            .stdin
            .lock()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        if read == 0 {
            return Ok(None);
        }
        while line.ends_with('\n') || line.ends_with('\r') {
            line.pop();
        }
        Ok(Some(line))
    }

    fn write_stderr(&mut self, text: &str) -> Result<(), String> {
        let mut err = io::stderr().lock();
        err.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        err.flush().map_err(|e| e.to_string())
    }
}
