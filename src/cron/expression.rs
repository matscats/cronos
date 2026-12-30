use std::str::FromStr;

use chrono::{DateTime, Datelike, NaiveDate, Utc};

use super::field::Field;
use super::{FieldKind, ParseError};

const MAX_SEARCH_DAYS: usize = 8 * 366;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronExpression {
    minute: Field,
    hour: Field,
    day_of_month: Field,
    month: Field,
    day_of_week: Field,
}

impl CronExpression {
    pub fn next_after(&self, after: DateTime<Utc>) -> Option<DateTime<Utc>> {
        after
            .date_naive()
            .iter_days()
            .take(MAX_SEARCH_DAYS)
            .filter(|date| self.matches_date(*date))
            .flat_map(|date| self.runs_on(date))
            .find(|run| *run > after)
    }

    fn matches_date(&self, date: NaiveDate) -> bool {
        self.month.contains(date.month()) && self.matches_day(date)
    }

    fn matches_day(&self, date: NaiveDate) -> bool {
        let day_of_month = self.day_of_month.contains(date.day());
        let day_of_week = self
            .day_of_week
            .contains(date.weekday().num_days_from_sunday());

        if self.restricts_both_days() {
            return day_of_month || day_of_week;
        }

        day_of_month && day_of_week
    }

    fn restricts_both_days(&self) -> bool {
        self.day_of_month.is_restricted(FieldKind::DayOfMonth)
            && self.day_of_week.is_restricted(FieldKind::DayOfWeek)
    }

    fn runs_on(&self, date: NaiveDate) -> impl Iterator<Item = DateTime<Utc>> {
        self.hour
            .iter()
            .flat_map(|hour| self.minute.iter().map(move |minute| (hour, minute)))
            .filter_map(move |(hour, minute)| date.and_hms_opt(hour, minute, 0))
            .map(|run| run.and_utc())
    }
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

    fn assert_next(expression: &str, after: &str, expected: &str) {
        let next = parse(expression).unwrap().next_after(time(after));
        assert_eq!(next, Some(time(expected)), "{expression} after {after}");
    }

    fn time(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[test]
    fn next_run_is_strictly_after_the_given_time() {
        assert_next("* * * * *", "2027-01-01T10:00:00Z", "2027-01-01T10:01:00Z");
        assert_next("* * * * *", "2027-01-01T10:00:30Z", "2027-01-01T10:01:00Z");
        assert_next("0 10 * * *", "2027-01-01T09:59:59Z", "2027-01-01T10:00:00Z");
        assert_next("0 10 * * *", "2027-01-01T10:00:00Z", "2027-01-02T10:00:00Z");
    }

    #[test]
    fn next_run_crosses_calendar_boundaries() {
        assert_next("* * * * *", "2026-12-31T23:59:30Z", "2027-01-01T00:00:00Z");
        assert_next("0 0 31 * *", "2027-01-31T00:00:00Z", "2027-03-31T00:00:00Z");
        assert_next("0 0 29 2 *", "2027-01-01T00:00:00Z", "2028-02-29T00:00:00Z");
        assert_next("0 0 29 2 *", "2096-02-29T00:00:00Z", "2104-02-29T00:00:00Z");
    }

    #[test]
    fn next_run_respects_days() {
        assert_next(
            "0 9 * * 1-5",
            "2027-01-01T09:00:00Z",
            "2027-01-04T09:00:00Z",
        );
        assert_next("0 0 * * 7", "2027-01-01T00:00:00Z", "2027-01-03T00:00:00Z");
        assert_next("0 0 13 * *", "2027-01-01T00:00:00Z", "2027-01-13T00:00:00Z");
    }

    #[test]
    fn restricted_day_fields_match_either() {
        assert_next("0 0 13 * 5", "2027-01-01T00:00:00Z", "2027-01-08T00:00:00Z");
        assert_next("0 0 13 * 5", "2027-01-08T00:00:00Z", "2027-01-13T00:00:00Z");
    }

    #[test]
    fn impossible_date_never_runs() {
        let expression = parse("0 0 31 2 *").unwrap();
        assert_eq!(expression.next_after(time("2027-01-01T00:00:00Z")), None);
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
