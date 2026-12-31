use std::collections::BTreeSet;
use std::fmt;

use super::FieldError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Minute,
    Hour,
    DayOfMonth,
    Month,
    DayOfWeek,
}

impl FieldKind {
    fn bounds(self) -> (u32, u32) {
        match self {
            Self::Minute => (0, 59),
            Self::Hour => (0, 23),
            Self::DayOfMonth => (1, 31),
            Self::Month => (1, 12),
            Self::DayOfWeek => (0, 7),
        }
    }

    fn normalize(self, value: u32) -> u32 {
        match (self, value) {
            (Self::DayOfWeek, 7) => 0,
            _ => value,
        }
    }
}

impl fmt::Display for FieldKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Minute => "minute",
            Self::Hour => "hour",
            Self::DayOfMonth => "day of month",
            Self::Month => "month",
            Self::DayOfWeek => "day of week",
        };
        write!(f, "{name}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Field {
    kind: FieldKind,
    values: BTreeSet<u32>,
}

impl Field {
    pub(super) fn parse(text: &str, kind: FieldKind) -> Result<Self, FieldError> {
        let items: Vec<Vec<u32>> = text
            .split(',')
            .map(|item| parse_item(item, kind))
            .collect::<Result<_, _>>()?;

        let values = items
            .into_iter()
            .flatten()
            .map(|value| kind.normalize(value))
            .collect();

        Ok(Self { kind, values })
    }

    pub(super) fn contains(&self, value: u32) -> bool {
        self.values.contains(&value)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = u32> {
        self.values.iter().copied()
    }

    pub(super) fn is_restricted(&self) -> bool {
        let (min, max) = self.kind.bounds();
        (min..=max).any(|value| !self.contains(self.kind.normalize(value)))
    }
}

fn parse_item(item: &str, kind: FieldKind) -> Result<Vec<u32>, FieldError> {
    let Some((base, step)) = item.split_once('/') else {
        let (start, end) = parse_range(item, kind)?;
        return Ok((start..=end).collect());
    };

    if base != "*" && !base.contains('-') {
        return Err(FieldError::StepWithoutRange);
    }

    let (start, end) = parse_range(base, kind)?;
    let step = parse_number(step)?;

    if step == 0 {
        return Err(FieldError::ZeroStep);
    }

    Ok((start..=end).step_by(step as usize).collect())
}

fn parse_range(text: &str, kind: FieldKind) -> Result<(u32, u32), FieldError> {
    if text == "*" {
        return Ok(kind.bounds());
    }

    let Some((start, end)) = text.split_once('-') else {
        let value = parse_value(text, kind)?;
        return Ok((value, value));
    };

    let start = parse_value(start, kind)?;
    let end = parse_value(end, kind)?;

    if start > end {
        return Err(FieldError::ReversedRange { start, end });
    }

    Ok((start, end))
}

fn parse_value(text: &str, kind: FieldKind) -> Result<u32, FieldError> {
    let value = parse_number(text)?;
    let (min, max) = kind.bounds();

    if (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(FieldError::OutOfRange { value, min, max })
    }
}

fn parse_number(text: &str) -> Result<u32, FieldError> {
    let invalid = || FieldError::InvalidNumber(text.to_string());

    if text.starts_with('+') {
        return Err(invalid());
    }
    text.parse().map_err(|_| invalid())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(text: &str, kind: FieldKind) -> Vec<u32> {
        Field::parse(text, kind)
            .unwrap()
            .values
            .into_iter()
            .collect()
    }

    fn error(text: &str) -> FieldError {
        Field::parse(text, FieldKind::Minute).unwrap_err()
    }

    #[test]
    fn parses_every_syntax() {
        assert_eq!(values("*", FieldKind::Month), (1..=12).collect::<Vec<_>>());
        assert_eq!(values("5", FieldKind::Minute), [5]);
        assert_eq!(values("9-12", FieldKind::Hour), [9, 10, 11, 12]);
        assert_eq!(values("*/15", FieldKind::Minute), [0, 15, 30, 45]);
        assert_eq!(values("10-30/5", FieldKind::Minute), [10, 15, 20, 25, 30]);
        assert_eq!(values("30,1-3,2", FieldKind::Minute), [1, 2, 3, 30]);
    }

    #[test]
    fn treats_seven_as_sunday() {
        assert_eq!(values("7", FieldKind::DayOfWeek), [0]);
        assert_eq!(values("5-7", FieldKind::DayOfWeek), [0, 5, 6]);
        assert_eq!(values("*", FieldKind::DayOfWeek), [0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn rejects_invalid_fields() {
        for text in ["", "abc", "-5", "+5", "1,,2", "1-", "*/", "1-2-3"] {
            assert!(
                matches!(error(text), FieldError::InvalidNumber(_)),
                "unexpected error for '{text}'"
            );
        }
        assert_eq!(
            error("60"),
            FieldError::OutOfRange {
                value: 60,
                min: 0,
                max: 59
            }
        );
        assert_eq!(error("5-1"), FieldError::ReversedRange { start: 5, end: 1 });
        assert_eq!(error("*/0"), FieldError::ZeroStep);
        assert_eq!(error("5/10"), FieldError::StepWithoutRange);
    }
}
