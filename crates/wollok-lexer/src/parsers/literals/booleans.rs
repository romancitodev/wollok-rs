use winnow::{Parser, combinator::alt};

use crate::{
  error::{Result, Src},
  parsers::TokenParser,
  token::{Literal, Span, SpannedToken, Token},
};

pub struct BooleanParser;

impl TokenParser for BooleanParser {
  fn parse<'t>(input: &mut Src<'t>) -> Result<'t, Option<SpannedToken>> {
    alt(("true".value(true), "false".value(false)))
      .with_span()
      .map(|(bool_val, span)| {
        Some(SpannedToken::new(
          Span::from(span),
          Token::Literal(Literal::Boolean(bool_val)),
        ))
      })
      .parse_next(input)
  }
}
