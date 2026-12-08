use winnow::{Parser, token::take_while};

use crate::{
  error::{Result, Src},
  parsers::TokenParser,
  token::SpannedToken,
};

pub struct WhitespaceParser;

impl TokenParser for WhitespaceParser {
  fn parse<'t>(input: &mut Src<'t>) -> Result<'t, Option<SpannedToken>> {
    _ = take_while(1.., |c: char| c == ' ' || c == '\r' || c == '\t').parse_next(input)?;
    Ok(None)
  }
}
