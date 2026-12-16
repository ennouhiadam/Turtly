pub mod ast;
pub mod bytecode;
pub mod cli;
pub mod compiler;
pub mod error;
pub mod filesystem;
pub mod host;
pub mod lexer;
pub mod limits;
pub mod packaging;
pub mod parser;
pub mod update;
pub mod value;
pub mod vm;

pub use compiler::{compile, compile_file, CompileOptions};
pub use error::{Error, ErrorKind};
pub use host::{Host, InMemoryHost};
pub use value::Value;
pub use vm::{RunConfig, Vm};

pub fn run_source(source: &str, host: &mut dyn Host, config: RunConfig) -> Result<(), Error> {
    let program = compile(source)?;
    let mut vm = Vm::new(program, host, config);
    vm.run()
}
