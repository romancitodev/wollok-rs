use winnow::{
  Parser,
  combinator::peek,
  error::ParserError,
  token::{any, take_while},
};

use crate::{
  error::{LexerErr, Result, Src},
  parsers::TokenParser,
  token::{Span, SpannedToken, Token},
};

pub struct IdentifierParser;

impl TokenParser for IdentifierParser {
  fn parse<'t>(input: &mut Src<'t>) -> Result<'t, Option<SpannedToken>> {
    // Primero verificamos que el primer carácter no sea un dígito
    let (first_char, _) = peek(any).with_span().parse_next(input)?;

    if first_char.is_ascii_digit() {
      return Err(LexerErr::from_input(input));
    }

    let (ident, span) = take_while(1.., |c: char| c.is_alphanumeric() || c == '_')
      .with_span()
      .parse_next(input)?;

    if ident.is_empty() {
      return Ok(None);
    }

    Ok(Some(SpannedToken::new(
      Span::from(span),
      Token::Ident(ident.to_owned()),
    )))
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{error::Src, ident};

  #[test]
  fn identifiers_allow_underscores_and_digits() {
    for name in ["variable", "_private_var", "var123"] {
      let mut input = Src::new(name);
      let token = IdentifierParser::parse(&mut input).unwrap().unwrap();

      assert_eq!(token, ident!(@expr name.to_string()));
    }
  }
}
