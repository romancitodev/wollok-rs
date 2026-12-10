use {
  crate::token::Span,
  ariadne::{Label, Report, ReportKind, Source},
  std::{backtrace::Backtrace, fmt},
};

pub type Result<'err, T = ()> = std::result::Result<T, LexerErr<'err>>;

#[derive(Debug)]
pub struct LexerErr<'e> {
  pub base: &'e str,
  pub span: Span,
  pub labels: Vec<(Span, String)>,
  pub backtrace: Backtrace,
}
impl fmt::Display for LexerErr<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    _ = Report::build(ReportKind::Error, self.span)
      .with_labels(
        self
          .labels
          .iter()
          .map(|(span, msg)| Label::new(*span).with_message(msg)),
      )
      .finish()
      .eprint(Source::from(self.base));

    let backtrace = self.backtrace.to_string();

    let mut backtrace = backtrace.split('\n');

    writeln!(f, "Backtrace:")?;

    while let Some(line) = backtrace.next() {
      let Some(colon_idx) = line.find(':') else {
        break;
      };

      let module = &line[colon_idx + 2..];
      let Some(file_line) = backtrace.next() else {
        break;
      };

      if module.starts_with("std") || module.starts_with("core") {
        continue;
      }

      let Some(at_idx) = file_line.find("at ") else {
        break;
      };

      let file = &file_line[at_idx + 3..];

      if !file.starts_with('.') {
        continue;
      }

      writeln!(f, "  \x1b[31mat \x1b[33m{file} \x1b[31m({module})\x1b[0m")?;
    }

    Ok(())
  }
}
