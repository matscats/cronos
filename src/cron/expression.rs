use std::str::FromStr;

use super::field::Field;
use super::{FieldKind, ParseError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronExpression {
    minute: Field,
    hour: Field,
    day_of_month: Field,
    month: Field,
    day_of_week: Field,
}

impl FromStr for CronExpression {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let parts: Vec<&str> = text.split_whitespace().collect();
        let [minute, hour, day_of_month, month, day_of_week] = parts[..] else {
            return Err(ParseError::WrongFieldCount { found: parts.len() });
        };

        Ok(Self {
            minute: parse_field(minute, FieldKind::Minute)?,
            hour: parse_field(hour, FieldKind::Hour)?,
            day_of_month: parse_field(day_of_month, FieldKind::DayOfMonth)?,
            month: parse_field(month, FieldKind::Month)?,
            day_of_week: parse_field(day_of_week, FieldKind::DayOfWeek)?,
        })
    }
}

fn parse_field(text: &str, field: FieldKind) -> Result<Field, ParseError> {
    Field::parse(text, field).map_err(|reason| ParseError::InvalidField { field, reason })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<CronExpression, ParseError> {
        text.parse()
    }

    #[test]
    fn equivalent_expressions_are_equal() {
        assert_eq!(parse("*/30 0 * * 7"), parse("  0,30  0 1-31 1-12 0 "));
        assert!(parse("*/30 0 * * 7").is_ok());
    }

    #[test]
    fn requires_five_fields() {
        for (text, found) in [("", 0), ("* * * *", 4), ("* * * * * *", 6)] {
            assert_eq!(parse(text), Err(ParseError::WrongFieldCount { found }));
        }
    }

    #[test]
    fn errors_name_the_bad_field() {
        for (text, message) in [
            ("60 * * * *", "invalid minute: 60 is not between 0 and 59"),
            ("* 24 * * *", "invalid hour: 24 is not between 0 and 23"),
            (
                "* * 0 * *",
                "invalid day of month: 0 is not between 1 and 31",
            ),
            ("* * * 13 *", "invalid month: 13 is not between 1 and 12"),
            ("* * * * 8", "invalid day of week: 8 is not between 0 and 7"),
        ] {
            assert_eq!(parse(text).unwrap_err().to_string(), message);
        }
    }
}
