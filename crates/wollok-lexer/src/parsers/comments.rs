use winnow::{
  Parser,
  combinator::{alt, delimited, preceded},
  token::{take_until, take_while},
};

use crate::{
  error::{Result, Src},
  parsers::TokenParser,
  token::{Span, SpannedToken, Token},
};

pub struct CommentParser;

impl TokenParser for CommentParser {
  fn parse<'t>(input: &mut Src<'t>) -> Result<'t, Option<SpannedToken>> {
    let (content, span) = alt((
      preceded("//", take_while(0.., |c: char| c != '\n' && c != '\r')),
      delimited("/*", take_until(0.., "*/"), "*/"),
    ))
    .with_span()
    .parse_next(input)?;

    Ok(Some(SpannedToken::new(
      Span::from(span),
      Token::Comment(content.to_string()),
    )))
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{cmt, error::Src};

  #[test]
  fn test_block_comment() {
    let mut input = Src::new("/* hola\nmundo */ resto");
    let result = CommentParser::parse(&mut input).unwrap();

    assert!(result.is_some());
    let token = result.unwrap();

    assert_eq!(token, cmt!(" hola\nmundo "));
  }
}
