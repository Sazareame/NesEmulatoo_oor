use std::error::Error;
use std::fmt::Display;

#[derive(Debug)]
pub enum RomErrorType {
  InvalidFile,
  CouldNotRead,
  OutOfMemory,
}

#[derive(Debug)]
pub struct RomError {
  kind: RomErrorType,
}

impl std::convert::From<RomErrorType> for RomError {
  fn from(value: RomErrorType) -> Self {
    Self { kind: value }
  }
}

impl Display for RomError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "RomError: {:?}", self.kind)
  }
}

impl Error for RomError {}
