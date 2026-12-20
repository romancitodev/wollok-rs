use std::{fmt, io, process::ExitCode};
use tracing::{
  Event, Subscriber,
  field::{Field, Visit},
  span::{Attributes, Id},
};
use tracing_subscriber::{Layer, layer::Context, prelude::*, registry::LookupSpan};

#[derive(Default)]
struct TraceText(String);

impl Visit for TraceText {
  fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
    if matches!(field.name(), "name" | "message") {
      self.0 = format!("{value:?}");
    }
  }
}

struct BytecodeTrace;

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for BytecodeTrace {
  fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
    let mut name = TraceText::default();
    attrs.record(&mut name);
    ctx.span(id).unwrap().extensions_mut().insert(name);
  }

  fn on_enter(&self, id: &Id, ctx: Context<'_, S>) {
    let span = ctx.span(id).unwrap();
    let indent = 2 * (span.scope().count() - 1);
    let fields = span.extensions();
    let name = &fields.get::<TraceText>().unwrap().0;
    eprintln!("{:indent$}> {} {name}", "", span.name());
  }

  fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
    let span = ctx.span(id).unwrap();
    let indent = 2 * (span.scope().count() - 1);
    let fields = span.extensions();
    let name = &fields.get::<TraceText>().unwrap().0;
    eprintln!("{:indent$}< {name}", "");
  }

  fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
    let indent = ctx.event_scope(event).map_or(0, |scope| 2 * scope.count());
    let mut message = TraceText::default();
    event.record(&mut message);
    eprintln!("{:indent$}{}", "", message.0);
  }
}

fn main() -> io::Result<ExitCode> {
  tracing_subscriber::registry()
    .with(tracing_subscriber::EnvFilter::new(
      "wollok_vm::bytecode=trace",
    ))
    .with(BytecodeTrace)
    .init();
  wollok_rs::run_cli()
}
