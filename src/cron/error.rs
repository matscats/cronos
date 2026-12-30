use std::error::Error;
use std::fmt;

use super::FieldKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    WrongFieldCount {
        found: usize,
    },
    InvalidField {
        field: FieldKind,
        reason: FieldError,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldError {
    InvalidNumber(String),
    OutOfRange { value: u32, min: u32, max: u32 },
    ReversedRange { start: u32, end: u32 },
    ZeroStep,
    StepWithoutRange,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongFieldCount { found } => write!(f, "expected 5 fields, found {found}"),
            Self::InvalidField { field, reason } => write!(f, "invalid {field}: {reason}"),
        }
    }
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNumber(text) => write!(f, "'{text}' is not a valid number"),
            Self::OutOfRange { value, min, max } => {
                write!(f, "{value} is not between {min} and {max}")
            }
            Self::ReversedRange { start, end } => {
                write!(f, "range {start}-{end} is reversed")
            }
            Self::ZeroStep => write!(f, "step must be greater than zero"),
            Self::StepWithoutRange => write!(f, "a step needs '*' or a range before it"),
        }
    }
}

impl Error for ParseError {}
impl Error for FieldError {}
