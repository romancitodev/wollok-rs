use std::{io, process::ExitCode};
use tracing_subscriber::EnvFilter;

fn main() -> io::Result<ExitCode> {
  tracing_subscriber::fmt()
    .with_env_filter(EnvFilter::from_default_env())
    .with_target(true)
    .with_thread_ids(false)
    .with_file(false)
    .with_line_number(true)
    .init();
  wollok_rs::run_cli()
}
