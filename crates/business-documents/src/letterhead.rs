use document_layout::{Area, Canvas, Image, LineText, Placement, RawImage, Weight};

use crate::problem::{DocumentProblem, Reason, parse_line};
use crate::style::{PAGE_COLUMNS, TITLE, draw_text};

const LOGO_AREA: Area = Area::new(0, 12, 0, 10);
const COMPANY_COLUMN: u16 = 14;
const COMPANY_NAME_BASELINE_STEP: u16 = 2;
const CONTACT_LINE_STEPS: u16 = 2;
const TITLE_BASELINE_STEP: u16 = 6;
const COMPANY_LINE_CHARACTERS: usize = 36;
const MAXIMUM_CONTACT_LINES: usize = 4;

#[derive(Clone, Debug)]
pub struct LetterheadRecord {
    pub logo_png: Vec<u8>,
    pub company_name: String,
    pub contact_lines: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Letterhead {
    logo: RawImage,
    company_name: LineText<COMPANY_LINE_CHARACTERS>,
    contact_lines: Vec<LineText<COMPANY_LINE_CHARACTERS>>,
}

impl TryFrom<LetterheadRecord> for Letterhead {
    type Error = DocumentProblem;

    fn try_from(record: LetterheadRecord) -> Result<Self, Self::Error> {
        let logo =
            RawImage::decode_from_bytes(&record.logo_png, &mut Vec::new()).map_err(|detail| {
                DocumentProblem::new("letterhead.logo", Reason::LogoUnreadable(detail))
            })?;
        let company_name = parse_line("letterhead.company_name", &record.company_name)?;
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
            .map(|(index, line)| parse_line(format!("letterhead.contact_lines[{index}]"), line))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            logo,
            company_name,
            contact_lines,
        })
    }
}

impl Letterhead {
    pub(crate) fn logo(&self) -> &RawImage {
        &self.logo
    }

    pub(crate) fn draw(&self, canvas: &mut Canvas, logo: &Image, title: &str) {
        canvas.image(logo, LOGO_AREA);
        let company = Placement::StartAt {
            column: COMPANY_COLUMN,
        };
        draw_text(
            canvas,
            self.company_name.as_str(),
            company,
            COMPANY_NAME_BASELINE_STEP,
            Weight::Bold,
        );
        let mut baseline_step = COMPANY_NAME_BASELINE_STEP;
        for line in &self.contact_lines {
            baseline_step = baseline_step.saturating_add(CONTACT_LINE_STEPS);
            draw_text(
                canvas,
                line.as_str(),
                company,
                baseline_step,
                Weight::Regular,
            );
        }
        canvas.text(
            title,
            Placement::EndAt {
                column: PAGE_COLUMNS,
            },
            TITLE_BASELINE_STEP,
            TITLE,
        );
    }
}
