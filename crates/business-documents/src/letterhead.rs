use document_layout::{Area, Canvas, ElementId, Image, LineText, Placement, RawImage, Weight};

use crate::page::{Page, Paper};
use crate::problem::{DocumentProblem, Reason, parse_line};
use crate::style::{CellKind, LINE_STEPS, TITLE, draw_cell, draw_text, uppercase};

pub(crate) const LETTERHEAD_STEPS: u16 = 12;
const LETTERHEAD_SLOTS: u16 = 4;
const LOGO_SLOT: u16 = 0;
const COMPANY_SLOT: u16 = 1;
const IDENTIFIER_SLOT: u16 = 2;
const LOGO_STEPS: u16 = 10;
const FIRST_BASELINE_STEP: u16 = 2;
const TITLE_BASELINE_STEP: u16 = 3;
pub(crate) const LETTERHEAD_LINE_CHARACTERS: usize = 32;
const MAXIMUM_ADDRESS_LINES: usize = 4;
const MAXIMUM_IDENTIFIER_LINES: usize = 5;

type LetterheadLine = LineText<LETTERHEAD_LINE_CHARACTERS>;

#[derive(Clone, Debug)]
pub struct LetterheadRecord {
    pub paper: Paper,
    pub logo_png: Vec<u8>,
    pub company_name: String,
    pub address_lines: Vec<String>,
    pub identifier_lines: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Letterhead {
    paper: Paper,
    logo: RawImage,
    company_name: LetterheadLine,
    address_lines: Vec<LetterheadLine>,
    identifier_lines: Vec<LetterheadLine>,
}

fn parse_lines(
    field: &str,
    lines: &[String],
    maximum: usize,
) -> Result<Vec<LetterheadLine>, DocumentProblem> {
    if lines.len() > maximum {
        return Err(DocumentProblem::new(
            field,
            Reason::TooManyLines {
                lines: lines.len(),
                maximum,
            },
        ));
    }
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| parse_line(format!("{field}[{index}]"), &uppercase(line)))
        .collect()
}

impl TryFrom<LetterheadRecord> for Letterhead {
    type Error = DocumentProblem;

    fn try_from(record: LetterheadRecord) -> Result<Self, Self::Error> {
        let logo =
            RawImage::decode_from_bytes(&record.logo_png, &mut Vec::new()).map_err(|detail| {
                DocumentProblem::new("letterhead.logo", Reason::LogoUnreadable(detail))
            })?;
        Ok(Self {
            paper: record.paper,
            logo,
            company_name: parse_line("letterhead.company_name", &uppercase(&record.company_name))?,
            address_lines: parse_lines(
                "letterhead.address_lines",
                &record.address_lines,
                MAXIMUM_ADDRESS_LINES,
            )?,
            identifier_lines: parse_lines(
                "letterhead.identifier_lines",
                &record.identifier_lines,
                MAXIMUM_IDENTIFIER_LINES,
            )?,
        })
    }
}

fn slot_first_column(page: Page, slot: u16) -> u16 {
    let slots = page.panels_across.min(LETTERHEAD_SLOTS);
    page.panel_first_column(slot.min(slots.saturating_sub(1)), slots)
}

fn draw_block<'line>(
    canvas: &mut Canvas,
    id: &ElementId,
    first_column: u16,
    lines: impl Iterator<Item = (Weight, &'line str)>,
) {
    let placement = Placement::StartAt {
        column: first_column,
    };
    let mut baseline_step = FIRST_BASELINE_STEP;
    for (position, (weight, line)) in lines.enumerate() {
        draw_text(
            canvas,
            id.index(position),
            line,
            placement,
            baseline_step,
            weight,
        );
        baseline_step = baseline_step.saturating_add(LINE_STEPS);
    }
}

impl Letterhead {
    pub(crate) const fn paper(&self) -> Paper {
        self.paper
    }

    pub(crate) fn logo(&self) -> &RawImage {
        &self.logo
    }

    pub(crate) fn draw(
        &self,
        canvas: &mut Canvas,
        page: Page,
        logo: &Image,
        title: &str,
        with_rule: bool,
    ) {
        let letterhead_id = ElementId::root("letterhead");
        canvas.image(
            letterhead_id.child("logo"),
            logo,
            Area::new(
                slot_first_column(page, LOGO_SLOT),
                page.panel_columns,
                0,
                LOGO_STEPS,
            ),
        );
        let company_lines = std::iter::once((Weight::Bold, self.company_name.as_str())).chain(
            self.address_lines
                .iter()
                .map(|line| (Weight::Regular, line.as_str())),
        );
        draw_block(
            canvas,
            &letterhead_id.child("company").child("line"),
            slot_first_column(page, COMPANY_SLOT),
            company_lines,
        );
        draw_block(
            canvas,
            &letterhead_id.child("identifiers").child("line"),
            slot_first_column(page, IDENTIFIER_SLOT),
            self.identifier_lines
                .iter()
                .map(|line| (Weight::Regular, line.as_str())),
        );
        canvas.text(
            ElementId::root("document").child("title"),
            title,
            Placement::EndAt {
                column: page.columns,
            },
            TITLE_BASELINE_STEP,
            TITLE,
        );
        if with_rule {
            draw_cell(
                canvas,
                letterhead_id.child("rule"),
                Area::new(0, page.columns, LETTERHEAD_STEPS, 0),
                CellKind::Frame,
            );
        }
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
            address_lines: Vec::new(),
            identifier_lines: Vec::new(),
        })
        .unwrap()
    }
}
