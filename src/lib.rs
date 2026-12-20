use std::{
  env,
  fs::read_to_string,
  io::{self, Error},
  process::ExitCode,
};

use tracing::debug;
use wollok_ast::ast::Scope;
use wollok_lexer::lexer::TokenStream;
use wollok_vm::value::Value;
use wollok_vm::vm::Vm;

/// Runs the Wollok file given on the command line.
///
/// # Errors
/// Returns an error if the argument count is wrong or the file cannot be read.
pub fn run_cli() -> io::Result<ExitCode> {
  let args: Vec<_> = env::args_os().collect();
  let [_, ref file] = args[..] else {
    return Err(Error::new(io::ErrorKind::InvalidInput, "File input needed"));
  };
  let source = read_to_string(file)?;

  let tokens = TokenStream::new(&source);
  let scope = match Scope::from_tokens(&source, tokens) {
    Ok(scope) => scope,
    Err(err) => {
      eprintln!("{err}");
      return Ok(ExitCode::FAILURE);
    }
  };

  debug!("AST Scope: {:#?}", scope);

  let mut vm = Vm::new();
  wollok_std::install(&mut vm);
  match wollok_compiler::compile(&scope, &vm.builtin_sources, &vm.natives) {
    Ok(compiled) => {
      vm.load(&compiled.program);
      let result = vm.run_method(&compiled.program, compiled.main, Value::Null, vec![]);
      match result.as_str_idx() {
        Some(idx) => println!("=> {:?}", vm.strings.get(idx)),
        None => println!("=> {result:?}"),
      }
    }
    Err(err) => {
      eprintln!("{err}");
      return Ok(ExitCode::FAILURE);
    }
  }

  Ok(ExitCode::SUCCESS)
}
