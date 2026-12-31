use chrono::{DateTime, Utc};
use document_layout::{Canvas, ElementId, LineText, Placement, Weight};

use crate::page::Page;
use crate::problem::{DocumentProblem, parse_line};
use crate::style::{PADDING_COLUMNS, draw_text, uppercase};

const SOURCE_CHARACTERS: usize = 30;
const PROVENANCE_CHARACTERS: usize = 72;
const GENERATED_FORMAT: &str = "%Y-%m-%d %H:%M";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Provenance {
    line: LineText<PROVENANCE_CHARACTERS>,
}

impl Provenance {
    pub(crate) fn parse(
        generated_at: DateTime<Utc>,
        source_reference: Option<&str>,
    ) -> Result<Self, DocumentProblem> {
        let generated = format!("GENERATED {} UTC", generated_at.format(GENERATED_FORMAT));
        let line = match source_reference.map(str::trim) {
            None | Some("") => generated,
            Some(present) => {
                let source: LineText<SOURCE_CHARACTERS> =
                    parse_line("source_reference", &uppercase(present))?;
                format!("{generated} · SOURCE {}", source.as_str())
            }
        };
        Ok(Self {
            line: parse_line("generated_at", &line)?,
        })
    }

    pub(crate) fn draw(&self, canvas: &mut Canvas, page: Page) {
        draw_text(
            canvas,
            ElementId::root("footer").child("provenance"),
            self.line.as_str(),
            Placement::StartAt {
                column: PADDING_COLUMNS,
            },
            page.footer_step,
            Weight::Regular,
        );
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::Provenance;
    use crate::problem::Reason;

    fn generated_at() -> chrono::DateTime<chrono::Utc> {
        NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(14, 5, 0)
            .unwrap()
            .and_utc()
    }

    #[test]
    fn the_footer_names_the_time_in_utc_and_the_source_when_given() {
        let with_source = Provenance::parse(generated_at(), Some("sap 48213")).unwrap();
        assert_eq!(
            with_source.line.as_str(),
            "GENERATED 2026-12-22 14:05 UTC · SOURCE SAP 48213"
        );
        let without_source = Provenance::parse(generated_at(), None).unwrap();
        assert_eq!(
            without_source.line.as_str(),
            "GENERATED 2026-12-22 14:05 UTC"
        );
    }

    #[test]
    fn a_source_too_long_for_the_footer_is_refused() {
        let long = "A SOURCE REFERENCE FAR TOO LONG TO PRINT";
        let problem = Provenance::parse(generated_at(), Some(long)).unwrap_err();
        assert_eq!(problem.field, "source_reference");
        assert!(matches!(problem.reason, Reason::Text(_)));
    }
}
