use document_layout::{Area, Canvas, ElementId, Image, LineText, Placement, RawImage, Weight};

use crate::page::{Page, Paper};
use crate::problem::{DocumentProblem, Reason, parse_line};
use crate::style::{GAP_COLUMNS, TITLE, draw_text, uppercase, widened};

pub(crate) const LETTERHEAD_STEPS: u16 = 12;
const LOGO_COLUMNS: u16 = 12;
const LOGO_AREA: Area = Area::new(0, LOGO_COLUMNS, 0, 10);
const COMPANY_COLUMN: u16 = LOGO_COLUMNS.saturating_add(GAP_COLUMNS);
const COMPANY_NAME_BASELINE_STEP: u16 = 2;
const CONTACT_LINE_STEPS: u16 = 2;
const TITLE_BASELINE_STEP: u16 = 3;
const COMPANY_COLUMNS: u16 = 36;
const COMPANY_LINE_CHARACTERS: usize = widened(COMPANY_COLUMNS);
const MAXIMUM_CONTACT_LINES: usize = 4;
const REGISTRATION_COLUMN: u16 = COMPANY_COLUMN
    .saturating_add(COMPANY_COLUMNS)
    .saturating_add(GAP_COLUMNS);
const REGISTRATION_COLUMNS: u16 = 32;
#[cfg(test)]
pub(crate) const REGISTRATION_END_COLUMN: u16 =
    REGISTRATION_COLUMN.saturating_add(REGISTRATION_COLUMNS);
const REGISTRATION_LINE_CHARACTERS: usize = widened(REGISTRATION_COLUMNS);
const MAXIMUM_REGISTRATION_LINES: usize = 5;

#[derive(Clone, Debug)]
pub struct LetterheadRecord {
    pub paper: Paper,
    pub logo_png: Vec<u8>,
    pub company_name: String,
    pub contact_lines: Vec<String>,
    pub registration_lines: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Letterhead {
    paper: Paper,
    logo: RawImage,
    company_name: LineText<COMPANY_LINE_CHARACTERS>,
    contact_lines: Vec<LineText<COMPANY_LINE_CHARACTERS>>,
    registration_lines: Vec<LineText<REGISTRATION_LINE_CHARACTERS>>,
}

impl TryFrom<LetterheadRecord> for Letterhead {
    type Error = DocumentProblem;

    fn try_from(record: LetterheadRecord) -> Result<Self, Self::Error> {
        let logo =
            RawImage::decode_from_bytes(&record.logo_png, &mut Vec::new()).map_err(|detail| {
                DocumentProblem::new("letterhead.logo", Reason::LogoUnreadable(detail))
            })?;
        let company_name = parse_line("letterhead.company_name", &uppercase(&record.company_name))?;
        if record.contact_lines.len() > MAXIMUM_CONTACT_LINES {
            return Err(DocumentProblem::new(
                "letterhead.contact_lines",
                Reason::TooManyLines {
                    lines: record.contact_lines.len(),
                    maximum: MAXIMUM_CONTACT_LINES,
                },
            ));
        }
        let contact_lines = record
            .contact_lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                parse_line(
                    format!("letterhead.contact_lines[{index}]"),
                    &uppercase(line),
                )
            })
            .collect::<Result<_, _>>()?;
        if record.registration_lines.len() > MAXIMUM_REGISTRATION_LINES {
            return Err(DocumentProblem::new(
                "letterhead.registration_lines",
                Reason::TooManyLines {
                    lines: record.registration_lines.len(),
                    maximum: MAXIMUM_REGISTRATION_LINES,
                },
            ));
        }
        let registration_lines = record
            .registration_lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                parse_line(
                    format!("letterhead.registration_lines[{index}]"),
                    &uppercase(line),
                )
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            paper: record.paper,
            registration_lines,
            logo,
            company_name,
            contact_lines,
        })
    }
}

impl Letterhead {
    pub(crate) const fn paper(&self) -> Paper {
        self.paper
    }

    pub(crate) fn logo(&self) -> &RawImage {
        &self.logo
    }

    pub(crate) fn draw(&self, canvas: &mut Canvas, page: Page, logo: &Image, title: &str) {
        let letterhead_id = ElementId::root("letterhead");
        canvas.image(letterhead_id.child("logo"), logo, LOGO_AREA);
        let company = Placement::StartAt {
            column: COMPANY_COLUMN,
        };
        draw_text(
            canvas,
            letterhead_id.child("company_name"),
            self.company_name.as_str(),
            company,
            COMPANY_NAME_BASELINE_STEP,
            Weight::Bold,
        );
        let mut baseline_step = COMPANY_NAME_BASELINE_STEP;
        for (position, line) in self.contact_lines.iter().enumerate() {
            baseline_step = baseline_step.saturating_add(CONTACT_LINE_STEPS);
            draw_text(
                canvas,
                letterhead_id.child("contact").index(position),
                line.as_str(),
                company,
                baseline_step,
                Weight::Regular,
            );
        }
        let registration = Placement::StartAt {
            column: REGISTRATION_COLUMN,
        };
        let mut registration_baseline_step = COMPANY_NAME_BASELINE_STEP;
        for (position, line) in self.registration_lines.iter().enumerate() {
            draw_text(
                canvas,
                letterhead_id.child("registration").index(position),
                line.as_str(),
                registration,
                registration_baseline_step,
                Weight::Regular,
            );
            registration_baseline_step =
                registration_baseline_step.saturating_add(CONTACT_LINE_STEPS);
        }
        canvas.text(
            ElementId::root("document").child("title"),
            title,
            Placement::EndAt {
                column: page.columns,
            },
            TITLE_BASELINE_STEP,
            TITLE,
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{Letterhead, LetterheadRecord};
    use crate::page::Paper;

    const ONE_PIXEL_PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x00, 0x00, 0x00, 0x00, 0x3a,
        0x7e, 0x9b, 0x55, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x60,
        0x00, 0x00, 0x00, 0x02, 0x00, 0x01, 0x48, 0xaf, 0xa4, 0x71, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    pub(crate) fn letterhead() -> Letterhead {
        letterhead_on(Paper::A4)
    }

    pub(crate) fn letterhead_on(paper: Paper) -> Letterhead {
        Letterhead::try_from(LetterheadRecord {
            paper,
            logo_png: ONE_PIXEL_PNG.to_vec(),
            company_name: "EXAMPLE TRADING LTD".to_string(),
            contact_lines: Vec::new(),
            registration_lines: Vec::new(),
        })
        .unwrap()
    }
}
