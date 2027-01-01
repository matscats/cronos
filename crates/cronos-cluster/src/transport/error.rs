use std::error::Error;
use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum InvalidEnvelope {
    MissingField(&'static str),
    InvalidCommand(String),
}

impl fmt::Display for InvalidEnvelope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField(name) => write!(f, "the field {name} is missing"),
            Self::InvalidCommand(message) => write!(f, "invalid command: {message}"),
        }
    }
}

impl Error for InvalidEnvelope {}
