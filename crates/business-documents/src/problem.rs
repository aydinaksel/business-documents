use chrono::NaiveDate;
use std::fmt;

use document_layout::{LayoutProblem, LineText, TextProblem, WrappedText};
use standard_values::{CurrencyCodeProblem, Problem};

use crate::formatting::format_date;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    Text(TextProblem),
    Currency(CurrencyCodeProblem),
    CurrencyWithoutMinorUnits,
    TooManyLines { lines: usize, maximum: usize },
    TooManyRows { rows: usize, maximum: usize },
    NoLines,
    LogoUnreadable(String),
    Layout(LayoutProblem),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentProblem {
    pub field: String,
    pub reason: Reason,
}

impl DocumentProblem {
    pub(crate) fn new(field: impl Into<String>, reason: Reason) -> Self {
        Self {
            field: field.into(),
            reason,
        }
    }
}

impl fmt::Display for DocumentProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let field = &self.field;
        match &self.reason {
            Reason::Text(problem) => write!(formatter, "{field} {problem}"),
            Reason::Currency(problem) => write!(formatter, "{field}: {}", problem.message()),
            Reason::TooManyLines { lines, maximum } => write!(
                formatter,
                "{field} has {lines} lines, more than the {maximum} that fit"
            ),
            Reason::TooManyRows { rows, maximum } => write!(
                formatter,
                "{field} brings its box to {rows} rows, more than the {maximum} that fit"
            ),
            Reason::CurrencyWithoutMinorUnits => {
                write!(formatter, "{field} has no minor unit to price in")
            }
            Reason::NoLines => write!(formatter, "{field} has no lines"),
            Reason::LogoUnreadable(detail) => {
                write!(formatter, "{field} is not a readable image: {detail}")
            }
            Reason::Layout(problem) => write!(formatter, "{field}: {problem}"),
        }
    }
}

impl std::error::Error for DocumentProblem {}

pub(crate) fn parse_line<const MAXIMUM_CHARACTERS: usize>(
    field: impl Into<String>,
    text: &str,
) -> Result<LineText<MAXIMUM_CHARACTERS>, DocumentProblem> {
    LineText::try_from(text).map_err(|problem| DocumentProblem::new(field, Reason::Text(problem)))
}

pub(crate) fn parse_optional_line<const MAXIMUM_CHARACTERS: usize>(
    field: impl Into<String>,
    text: Option<&str>,
) -> Result<Option<LineText<MAXIMUM_CHARACTERS>>, DocumentProblem> {
    match text.map(str::trim) {
        None | Some("") => Ok(None),
        Some(present) => parse_line(field, present).map(Some),
    }
}

pub(crate) fn parse_optional_paragraph<const LINE_CHARACTERS: usize, const MAXIMUM_LINES: usize>(
    field: impl Into<String>,
    text: Option<&str>,
) -> Result<Option<WrappedText<LINE_CHARACTERS, MAXIMUM_LINES>>, DocumentProblem> {
    match text.map(str::trim) {
        None | Some("") => Ok(None),
        Some(present) => WrappedText::try_from(present)
            .map(Some)
            .map_err(|problem| DocumentProblem::new(field, Reason::Text(problem))),
    }
}

pub(crate) fn parse_date<const MAXIMUM_CHARACTERS: usize>(
    field: impl Into<String>,
    date: NaiveDate,
) -> Result<LineText<MAXIMUM_CHARACTERS>, DocumentProblem> {
    parse_line(field, &format_date(date))
}

pub(crate) fn parse_optional_date<const MAXIMUM_CHARACTERS: usize>(
    field: impl Into<String>,
    date: Option<NaiveDate>,
) -> Result<Option<LineText<MAXIMUM_CHARACTERS>>, DocumentProblem> {
    date.map(|date| parse_date(field, date)).transpose()
}
