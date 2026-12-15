use wollok_lexer::{
  error::LexerErr,
  lexer::TokenStream,
  macros::T,
  token::{Span, Spanned, SpannedToken, Token},
};

use ariadne::{Color, Label, Report, ReportBuilder, ReportKind, Source};
use std::fmt;

/// The text of a token. Tokens carry no text, it is cut from the source by
/// the token's span.
#[must_use]
pub fn token_text<'a>(base: &'a str, token: &SpannedToken) -> &'a str {
  &base[token.span.from..token.span.to]
}

/// The text of a string token, without its quotes.
#[must_use]
pub fn string_text<'a>(base: &'a str, token: &SpannedToken) -> &'a str {
  let text = token_text(base, token);
  &text[1..text.len() - 1]
}

/// The text of `token`, only when it is an identifier.
#[must_use]
pub fn ident_text(base: &str, token: &SpannedToken) -> Option<String> {
  (token.token == Token::Ident).then(|| token_text(base, token).to_owned())
}

#[derive(Debug)]
pub struct Ast<'a> {
  pub base: &'a str,
  pub last_offset: usize,
  tokens: Vec<SpannedToken>,
  pos: usize,
}

#[derive(Debug)]
pub struct PeekedToken<'a, 's> {
  pub src: &'s mut Ast<'a>,
  pub token: SpannedToken,
  pub last_offset: usize,
}

impl<'i> Ast<'i> {
  /// # Errors
  /// If the lexer rejects the input.
  pub fn new(base: &'i str, tokens: TokenStream<'i>) -> Result<Self, LexerErr<'i>> {
    Ok(Ast {
      base,
      last_offset: 0,
      tokens: tokens.collect_all()?,
      pos: 0,
    })
  }

  /// Check if next token matches without consuming it
  #[must_use]
  pub fn check(&self, expected: &Token) -> bool {
    self.peek_ref().is_some_and(|t| t.token == *expected)
  }

  /// Consume token if it matches, return whether it was consumed
  pub fn consume(&mut self, expected: &Token) -> bool {
    let matches = self.check(expected);
    if matches {
      self.bump();
    }
    matches
  }

  /// Where the next token starts, or the end of what was consumed.
  #[must_use]
  pub fn next_from(&self) -> usize {
    self.peek_ref().map_or(self.last_offset, |t| t.span.from)
  }

  /// Where the last consumed token that is not a comment or a newline ends.
  /// `last_offset` can sit past trailing trivia the parser already skipped.
  #[must_use]
  pub fn last_token_end(&self) -> usize {
    self.tokens[..self.pos]
      .iter()
      .rev()
      .find(|t| !matches!(t.token, Token::Comment | T!(Newline)))
      .map_or(0, |t| t.span.to)
  }

  /// `node` spanning from `from` to the last token consumed, trivia aside.
  #[must_use]
  pub fn spanned<T>(&self, from: usize, node: T) -> Spanned<T> {
    Spanned::new(
      node,
      Span {
        from,
        to: self.last_token_end(),
      },
    )
  }

  /// Move to next token without any checks
  pub fn advance(&mut self) -> Option<SpannedToken> {
    self.next_token()
  }

  /// The next token, without consuming it and without copying it.
  #[must_use]
  pub fn peek_ref(&self) -> Option<&SpannedToken> {
    self.tokens.get(self.pos)
  }

  /// Look at next token without consuming it (simple version)
  #[must_use]
  pub fn peek_token(&self) -> Option<&Token> {
    self.peek_ref().map(|t| &t.token)
  }

  #[must_use]
  pub fn peek_nth(&self, n: usize) -> Option<&Token> {
    self.tokens.get(self.pos + n).map(|t| &t.token)
  }

  /// Moves past the next token, which the caller has already looked at.
  pub fn bump(&mut self) {
    if let Some(token) = self.tokens.get(self.pos) {
      self.last_offset = token.span.to;
      self.pos += 1;
    }
  }

  pub fn peek<'a>(&'a mut self) -> Option<PeekedToken<'i, 'a>> {
    let last_span = self.last_offset;
    self.next_token().map(|token| PeekedToken {
      token,
      last_offset: last_span,
      src: self,
    })
  }

  pub fn peek_expect<'a>(&'a mut self) -> PeekedToken<'i, 'a> {
    let last_offset = self.last_offset;
    // The implementation cannot be done with `peek` call
    // because of borrow checker :|
    let Some(token) = self.next_token() else {
      self.error_in_place("Unexpected EOF");
    };

    PeekedToken {
      token,
      last_offset,
      src: self,
    }
  }

  pub fn expect(&mut self) -> SpannedToken {
    self
      .next_token()
      .unwrap_or_else(|| self.error_in_place("Unexpected EOF"))
  }

  pub fn expect_msg(&mut self, msg: impl fmt::Display) -> SpannedToken {
    self
      .next_token()
      .unwrap_or_else(|| self.error_in_place(format!("Unexpected EOF. {msg}")))
  }

  pub fn expect_match<T>(
    &mut self,
    msg: impl fmt::Display + Clone,
    predicate: impl Fn(SpannedToken) -> Option<T>,
  ) -> T {
    // The messages are only built on failure: this runs for every name.
    let first = self
      .next_token()
      .unwrap_or_else(|| self.error_in_place(format!("Unexpected EOF. Expected {msg}")));

    let span = first.span;
    let shown = first.clone();

    if let Some(t) = predicate(first) {
      self.last_offset = span.to;
      t
    } else {
      let expected_err = format!("Expected {msg}");
      let unexpected_err = format!("Unexpected token: {shown:?}");
      self.error_build(
        span,
        |b| {
          b.with_message(unexpected_err).with_label(
            Label::new(span)
              .with_color(Color::BrightRed)
              .with_message(expected_err),
          )
        },
        msg.clone(),
      );
    }
  }

  /// Soft-failing counterpart to `expect_match`, for use inside
  /// `optional()`: returns `None` instead of panicking on a mismatch.
  pub fn try_match<T>(&mut self, predicate: impl FnOnce(SpannedToken) -> Option<T>) -> Option<T> {
    let first = self.next_token()?;
    predicate(first)
  }

  /// An identifier token, with its text cut from the source.
  pub fn expect_ident(&mut self, msg: impl fmt::Display + Clone) -> String {
    let base = self.base;
    self.expect_match(msg, |t| ident_text(base, &t))
  }

  /// Soft-failing counterpart to `expect_ident`.
  pub fn try_ident(&mut self) -> Option<String> {
    let base = self.base;
    self.try_match(|t| ident_text(base, &t))
  }

  pub fn expect_token(&mut self, token: &Token) -> SpannedToken {
    let fetched = self
      .next_token()
      .unwrap_or_else(|| self.error_in_place(format!("Unexpected EOF. Expected {token:?}")));
    if fetched == *token {
      return fetched;
    }
    self.error_at(fetched.span, format!("{token:#?} but got {fetched:#?}"))
  }

  pub fn error_in_place(&self, msg: impl fmt::Display + Clone) -> ! {
    // Nothing consumed yet (empty input) means offset 0: point at the start.
    let span = Span::char(self.last_offset.saturating_sub(1));
    self.error_build(
      span,
      |b| {
        b.with_message(msg.clone()).with_label(
          Label::new(span)
            .with_message(msg.clone())
            .with_color(ariadne::Color::BrightRed),
        )
      },
      msg.clone(),
    )
  }

  pub fn error_at(&self, span: Span, msg: impl fmt::Display + Clone) -> ! {
    let cloned_msg = msg.clone();
    self.error_build(
      span,
      |b| {
        b.with_message(&msg).with_label(
          Label::new(span)
            .with_message(msg)
            .with_color(ariadne::Color::BrightRed),
        )
      },
      cloned_msg,
    )
  }

  /// # Panics
  /// Only when it's called
  pub fn error_build(
    &self,
    span: Span,
    fun: impl FnOnce(ReportBuilder<Span>) -> ReportBuilder<Span>,
    msg: impl fmt::Display,
  ) -> ! {
    if !cfg!(test) {
      _ = fun(Report::build(ReportKind::Error, span))
        .finish()
        .eprint(Source::from(self.base));
    }

    panic!("{msg}");
  }

  fn remaining(&self) -> &[SpannedToken] {
    &self.tokens[self.pos..]
  }

  /// Try parsing with automatic rollback on failure
  pub fn optional<T>(&mut self, mut parser: impl FnMut(&mut Self) -> Option<T>) -> Option<T> {
    // Create a checkpoint by saving the current state
    let checkpoint = self.pos;
    let checkpoint_offset = self.last_offset;

    // Try to parse
    if let Some(result) = parser(self) {
      Some(result)
    } else {
      // Rollback on failure
      self.pos = checkpoint;
      self.last_offset = checkpoint_offset;
      None
    }
  }

  /// Parse a comma-separated list with generic element parser
  pub fn parse_separated_list<T>(
    &mut self,
    element_parser: impl Fn(&mut Self) -> T,
    separator: &Token,
    terminator: &Token,
  ) -> Vec<T> {
    let mut elements = Vec::new();
    self.skip_trivia();

    // Check for empty list
    if self.check(terminator) {
      self.consume(terminator);
      return elements;
    }

    // Parse first element
    elements.push(element_parser(self));
    self.skip_trivia();

    // Parse remaining elements
    while self.consume(separator) {
      self.skip_trivia();
      // Check for trailing separator
      if self.check(terminator) {
        self.consume(terminator);
        return elements;
      }
      elements.push(element_parser(self));
      self.skip_trivia();
    }

    // Consume terminator
    if !self.consume(terminator) {
      self.error_in_place(format!("Expected '{terminator}'"));
    }

    elements
  }

  fn next_token(&mut self) -> Option<SpannedToken> {
    let token = self.tokens.get(self.pos)?.clone();
    self.pos += 1;
    self.last_offset = token.span.to;
    Some(token)
  }

  /// Parse a comma-separated list of identifiers (for method parameters)
  pub fn parse_identifier_list(&mut self, terminator: &Token) -> Vec<crate::item::Ident> {
    self.parse_separated_list(
      |parser| {
        let name = parser.expect_ident("Expected identifier");
        crate::item::Ident { name }
      },
      &T!(Comma),
      terminator,
    )
  }

  /// Looks past any comments/newlines (without consuming anything) to see
  /// whether the next real token is `expected`.
  #[must_use]
  pub fn next_significant_is(&self, expected: &Token) -> bool {
    self
      .remaining()
      .iter()
      .find(|t| !matches!(t.token, Token::Comment | T!(Newline)))
      .is_some_and(|t| t.token == *expected)
  }

  /// Unified whitespace and comment handling
  pub fn skip_trivia(&mut self) {
    while self
      .peek_token()
      .is_some_and(|t| matches!(t, Token::Comment | T!(Newline)))
    {
      self.bump();
    }
  }
}

impl PeekedToken<'_, '_> {
  #[must_use]
  pub fn accept(self) -> SpannedToken {
    self.token
  }

  pub fn recover(self) {
    self.src.last_offset = self.last_offset;
    self.src.pos -= 1;
  }
}

impl std::ops::Deref for PeekedToken<'_, '_> {
  type Target = SpannedToken;

  fn deref(&self) -> &Self::Target {
    &self.token
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use wollok_lexer::token::Literal;

  fn ast_with(tokens: Vec<Token>) -> Ast<'static> {
    Ast {
      base: "",
      last_offset: 0,
      pos: 0,
      tokens: tokens
        .into_iter()
        .map(|token| SpannedToken::new(Span::ZERO, token))
        .collect(),
    }
  }

  #[test]
  fn optional_rolls_back_after_a_failed_try_match() {
    let mut ast = ast_with(vec![Token::Literal(Literal::Boolean(true))]);

    let result = ast.optional(|p| {
      p.try_match(|t| match t.token {
        Token::Literal(Literal::Integer(n)) => Some(n),
        _ => None,
      })
    });

    assert_eq!(result, None);
    assert_eq!(ast.remaining().len(), 1);
    assert_eq!(
      ast.remaining()[0].token,
      Token::Literal(Literal::Boolean(true))
    );
  }

  #[test]
  #[should_panic(expected = "but got")]
  fn expect_token_panics_on_a_different_token() {
    let mut ast = ast_with(vec![Token::Literal(Literal::Boolean(true))]);
    ast.expect_token(&T!(OpenParen));
  }

  #[test]
  #[should_panic(expected = "Unexpected EOF")]
  fn expect_token_panics_at_eof_even_on_empty_input() {
    let mut ast = ast_with(vec![]);
    ast.expect_token(&T!(OpenParen));
  }
}
