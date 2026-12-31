use chrono::NaiveDate;
use document_layout::{
    Area, Canvas, ElementId, FittedLine, FittedParagraph, LineText, Placement, Weight,
};
use rust_decimal::Decimal;

use crate::formatting::{format_date, format_figure};
use crate::page::Page;
use crate::problem::{DocumentProblem, Reason, parse_line};
use crate::style::{
    BASELINE_OFFSET_STEPS, CellKind, DOCUMENT_NUMBER, GAP_COLUMNS, LINE_STEPS, PADDING_COLUMNS,
    ROW_STEPS, cell_characters, centred_first_baseline, draw_cell, draw_text, text_block_steps,
    uppercase,
};

const PARTY_MINIMUM_BODY_ROWS: usize = 3;
const MAXIMUM_PARTY_LINES: usize = 6;

pub(crate) const FIGURE_COLUMNS: u16 = 16;
pub(crate) const FIGURE_CHARACTERS: usize = cell_characters(FIGURE_COLUMNS);

const COMMENT_ROWS: u16 = 5;
pub(crate) const COMMENTS_STEPS: u16 = ROW_STEPS.saturating_mul(COMMENT_ROWS);
const MAXIMUM_COMMENT_LINES: usize = 7;

const MAXIMUM_DETAIL_LINES: usize = 3;

pub(crate) type DetailValue = FittedLine;
pub(crate) type WrappedDetailValue = FittedParagraph;
pub(crate) type Figure = LineText<FIGURE_CHARACTERS>;

fn detail_label_columns(page: Page) -> u16 {
    page.detail_label_columns
}

fn value_columns(page: Page, panel_columns: u16) -> u16 {
    panel_columns.saturating_sub(detail_label_columns(page))
}

pub(crate) fn detail_label_characters(page: Page) -> usize {
    cell_characters(detail_label_columns(page))
}

pub(crate) fn slots_columns(page: Page, slots: u16) -> u16 {
    page.panel_columns
        .saturating_mul(slots)
        .saturating_add(GAP_COLUMNS.saturating_mul(slots.saturating_sub(1)))
}

pub(crate) fn comment_columns(page: Page, closing_slots: u16) -> u16 {
    page.columns
        .saturating_sub(slots_columns(page, closing_slots))
        .saturating_sub(GAP_COLUMNS)
}

pub(crate) fn rows_steps(rows: usize) -> u16 {
    u16::try_from(rows).map_or(u16::MAX, |rows| rows.saturating_mul(ROW_STEPS))
}

pub(crate) fn parse_figure<const MAXIMUM_CHARACTERS: usize>(
    field: impl Into<String>,
    value: Decimal,
    decimal_places: u8,
) -> Result<LineText<MAXIMUM_CHARACTERS>, DocumentProblem> {
    parse_line(field, &format_figure(value, decimal_places))
}

fn fit(
    field: impl Into<String>,
    text: &str,
    maximum: usize,
) -> Result<FittedLine, DocumentProblem> {
    FittedLine::fit(&uppercase(text), maximum)
        .map_err(|problem| DocumentProblem::new(field, Reason::Text(problem)))
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DetailValues {
    characters: usize,
}

impl DetailValues {
    pub(crate) fn for_reference_panel(page: Page) -> Self {
        Self {
            characters: cell_characters(value_columns(page, page.reference_panel_columns)),
        }
    }

    pub(crate) fn for_document_panel(page: Page) -> Self {
        Self {
            characters: cell_characters(value_columns(page, page.document_panel_columns)),
        }
    }

    #[cfg(test)]
    pub(crate) const fn characters(self) -> usize {
        self.characters
    }

    pub(crate) fn text(self, field: &str, text: &str) -> Result<DetailValue, DocumentProblem> {
        fit(field, text, self.characters)
    }

    pub(crate) fn wrapped_text(
        self,
        field: &str,
        text: &str,
    ) -> Result<WrappedDetailValue, DocumentProblem> {
        FittedParagraph::wrap_whole_words(&uppercase(text), self.characters, MAXIMUM_DETAIL_LINES)
            .map_err(|problem| DocumentProblem::new(field, Reason::Text(problem)))
    }

    pub(crate) fn optional_wrapped_text(
        self,
        field: &str,
        text: Option<&str>,
    ) -> Result<Option<WrappedDetailValue>, DocumentProblem> {
        match text.map(str::trim) {
            None | Some("") => Ok(None),
            Some(present) => self.wrapped_text(field, present).map(Some),
        }
    }

    pub(crate) fn date(self, field: &str, date: NaiveDate) -> Result<DetailValue, DocumentProblem> {
        self.text(field, &format_date(date))
    }

    pub(crate) fn optional_date(
        self,
        field: &str,
        date: Option<NaiveDate>,
    ) -> Result<Option<DetailValue>, DocumentProblem> {
        date.map(|date| self.date(field, date)).transpose()
    }
}

#[derive(Clone, Debug)]
pub struct DetailFieldRecord {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DetailField {
    label: FittedLine,
    value: WrappedDetailValue,
}

impl DetailField {
    fn row(&self, position: usize) -> DetailRow<'_> {
        DetailRow {
            key: RowKey::Extra(position),
            label: self.label.as_str(),
            value: self.value.printed_lines(),
        }
    }
}

pub(crate) fn parse_extra_details(
    field: &str,
    records: &[DetailFieldRecord],
    fixed_rows: usize,
    page: Page,
) -> Result<Vec<DetailField>, DocumentProblem> {
    let rows = fixed_rows.saturating_add(records.len());
    let maximum = usize::from(page.maximum_detail_rows);
    if rows > maximum {
        return Err(DocumentProblem::new(
            field,
            Reason::TooManyRows { rows, maximum },
        ));
    }
    let values = DetailValues::for_reference_panel(page);
    records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            Ok(DetailField {
                label: fit(
                    format!("{field}[{index}].label"),
                    &record.label,
                    detail_label_characters(page),
                )?,
                value: values.wrapped_text(&format!("{field}[{index}].value"), &record.value)?,
            })
        })
        .collect()
}

pub(crate) fn rows_with_extras<'value, const FIXED_ROWS: usize>(
    fixed: [DetailRow<'value>; FIXED_ROWS],
    extras: &'value [DetailField],
) -> Vec<DetailRow<'value>> {
    fixed
        .into_iter()
        .chain(
            extras
                .iter()
                .enumerate()
                .map(|(position, extra)| extra.row(position)),
        )
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RowKey {
    Named(&'static str),
    Extra(usize),
}

impl RowKey {
    fn id(self, parent: &ElementId) -> ElementId {
        match self {
            Self::Named(name) => parent.child(name),
            Self::Extra(position) => parent.child("extra").index(position),
        }
    }
}

pub(crate) trait PrintedLines {
    fn printed_lines(&self) -> Vec<&str>;
}

impl PrintedLines for DetailValue {
    fn printed_lines(&self) -> Vec<&str> {
        vec![self.as_str()]
    }
}

impl PrintedLines for WrappedDetailValue {
    fn printed_lines(&self) -> Vec<&str> {
        self.lines().iter().map(String::as_str).collect()
    }
}

pub(crate) struct DetailRow<'value> {
    pub(crate) key: RowKey,
    pub(crate) label: &'value str,
    pub(crate) value: Vec<&'value str>,
}

impl<'value> DetailRow<'value> {
    fn rows(&self) -> usize {
        usize::from(text_block_steps(self.value.len()).div_ceil(ROW_STEPS)).max(1)
    }

    pub(crate) fn given(
        key: &'static str,
        label: &'value str,
        value: &'value impl PrintedLines,
    ) -> Self {
        Self {
            key: RowKey::Named(key),
            label,
            value: value.printed_lines(),
        }
    }

    pub(crate) fn optional(
        key: &'static str,
        label: &'value str,
        value: Option<&'value impl PrintedLines>,
    ) -> Self {
        Self {
            key: RowKey::Named(key),
            label,
            value: value.map(PrintedLines::printed_lines).unwrap_or_default(),
        }
    }
}

pub(crate) struct DetailBox<'value> {
    pub(crate) key: &'static str,
    pub(crate) rows: Vec<DetailRow<'value>>,
}

impl DetailBox<'_> {
    pub(crate) fn row_count(&self) -> usize {
        self.rows
            .iter()
            .map(DetailRow::rows)
            .fold(0, usize::saturating_add)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Slot {
    pub(crate) first_column: u16,
    pub(crate) columns: u16,
    pub(crate) first_step: u16,
    pub(crate) steps: u16,
}

pub(crate) fn draw_details(
    canvas: &mut Canvas,
    page: Page,
    slot: Slot,
    detail_box: &DetailBox<'_>,
) {
    let Slot {
        first_column,
        columns,
        first_step,
        steps,
    } = slot;
    let box_id = ElementId::root("details").child(detail_box.key);
    let label_columns = detail_label_columns(page);
    let value_first_column = first_column.saturating_add(label_columns);
    let value_columns = value_columns(page, columns);
    let mut row_step = first_step;
    for row in &detail_box.rows {
        let row_id = row.key.id(&box_id);
        let label_id = row_id.child("label");
        let value_id = row_id.child("value");
        let row_steps = rows_steps(row.rows());
        draw_cell(
            canvas,
            label_id.child("cell"),
            Area::new(first_column, label_columns, row_step, row_steps),
            CellKind::Label,
        );
        draw_cell(
            canvas,
            value_id.child("cell"),
            Area::new(value_first_column, value_columns, row_step, row_steps),
            CellKind::Value,
        );
        draw_text(
            canvas,
            label_id.child("text"),
            row.label,
            Placement::StartAt {
                column: first_column.saturating_add(PADDING_COLUMNS),
            },
            centred_first_baseline(row_step, row_steps, 1),
            Weight::Bold,
        );
        let mut baseline_step = centred_first_baseline(row_step, row_steps, row.value.len());
        for (position, line) in row.value.iter().enumerate() {
            let line_id = if row.value.len() == 1 {
                value_id.child("text")
            } else {
                value_id.child("line").index(position)
            };
            draw_text(
                canvas,
                line_id,
                line,
                Placement::EndAt {
                    column: value_first_column
                        .saturating_add(value_columns)
                        .saturating_sub(PADDING_COLUMNS),
                },
                baseline_step,
                Weight::Regular,
            );
            baseline_step = baseline_step.saturating_add(LINE_STEPS);
        }
        row_step = row_step.saturating_add(row_steps);
    }
    let mut blank_position = 0;
    while row_step.saturating_add(ROW_STEPS) <= first_step.saturating_add(steps) {
        let blank_id = box_id.child("blank").index(blank_position);
        draw_cell(
            canvas,
            blank_id.child("label").child("cell"),
            Area::new(first_column, label_columns, row_step, ROW_STEPS),
            CellKind::Label,
        );
        draw_cell(
            canvas,
            blank_id.child("value").child("cell"),
            Area::new(value_first_column, value_columns, row_step, ROW_STEPS),
            CellKind::Value,
        );
        row_step = row_step.saturating_add(ROW_STEPS);
        blank_position = blank_position.saturating_add(1);
    }
}

#[derive(Clone, Debug)]
pub struct PartyRecord {
    pub name: String,
    pub address_lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Party {
    lines: Vec<PartyLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PartyLine {
    text: String,
    weight: Weight,
}

impl Party {
    pub(crate) fn parse(
        field: &str,
        record: &PartyRecord,
        page: Page,
    ) -> Result<Self, DocumentProblem> {
        let line_characters = cell_characters(page.panel_columns);
        let named = std::iter::once((format!("{field}.name"), record.name.as_str(), Weight::Bold));
        let addressed = record
            .address_lines
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .enumerate()
            .map(|(index, line)| {
                (
                    format!("{field}.address_lines[{index}]"),
                    line,
                    Weight::Regular,
                )
            });
        let mut lines = Vec::new();
        for (line_field, text, weight) in named.chain(addressed) {
            let wrapped =
                FittedParagraph::wrap(&uppercase(text), line_characters, MAXIMUM_PARTY_LINES)
                    .map_err(|problem| DocumentProblem::new(line_field, Reason::Text(problem)))?;
            lines.extend(wrapped.lines().iter().map(|wrapped_line| PartyLine {
                text: wrapped_line.clone(),
                weight,
            }));
        }
        if lines.len() > MAXIMUM_PARTY_LINES {
            return Err(DocumentProblem::new(
                field,
                Reason::TooManyLines {
                    lines: lines.len(),
                    maximum: MAXIMUM_PARTY_LINES,
                },
            ));
        }
        Ok(Self { lines })
    }
}

fn party_body_rows(party: Option<&Party>) -> usize {
    let line_count = party.map_or(0, |present| present.lines.len());
    usize::from(text_block_steps(line_count).div_ceil(ROW_STEPS)).max(PARTY_MINIMUM_BODY_ROWS)
}

pub(crate) fn party_steps(party: Option<&Party>) -> u16 {
    rows_steps(party_body_rows(party).saturating_add(1))
}

pub(crate) fn draw_party(
    canvas: &mut Canvas,
    slot: Slot,
    key: &'static str,
    heading: &str,
    party: Option<&Party>,
) {
    let Slot {
        first_column,
        columns,
        first_step,
        steps,
    } = slot;
    let party_id = ElementId::root("parties").child(key);
    let heading_id = party_id.child("heading");
    let body_step = first_step.saturating_add(ROW_STEPS);
    let left_aligned = Placement::StartAt {
        column: first_column.saturating_add(PADDING_COLUMNS),
    };
    let body_steps = steps
        .saturating_sub(ROW_STEPS)
        .max(rows_steps(party_body_rows(party)));
    draw_cell(
        canvas,
        heading_id.child("cell"),
        Area::new(first_column, columns, first_step, ROW_STEPS),
        CellKind::Label,
    );
    draw_text(
        canvas,
        heading_id.child("text"),
        heading,
        left_aligned,
        first_step.saturating_add(BASELINE_OFFSET_STEPS),
        Weight::Bold,
    );
    draw_cell(
        canvas,
        party_id.child("body").child("cell"),
        Area::new(first_column, columns, body_step, body_steps),
        CellKind::Frame,
    );
    let lines = party.map_or(&[][..], |present| present.lines.as_slice());
    let mut baseline_step = centred_first_baseline(body_step, body_steps, lines.len());
    for (position, line) in lines.iter().enumerate() {
        draw_text(
            canvas,
            party_id.child("body").child("line").index(position),
            &line.text,
            left_aligned,
            baseline_step,
            line.weight,
        );
        baseline_step = baseline_step.saturating_add(LINE_STEPS);
    }
}

pub(crate) struct TotalRow<'value> {
    pub(crate) key: &'static str,
    pub(crate) label: &'value str,
    pub(crate) value: &'value Figure,
    pub(crate) emphasised: bool,
}

fn total_value_first_column(page: Page) -> u16 {
    total_label_first_column(page).saturating_add(page.detail_label_columns)
}

fn total_label_first_column(page: Page) -> u16 {
    page.columns.saturating_sub(page.panel_columns)
}

pub(crate) fn draw_totals(canvas: &mut Canvas, page: Page, first_step: u16, rows: &[TotalRow<'_>]) {
    let label_first_column = total_label_first_column(page);
    let value_first_column = total_value_first_column(page);
    let mut row_step = first_step;
    for row in rows {
        let (label_kind, value_kind, value_weight) = if row.emphasised {
            (CellKind::Emphasis, CellKind::Emphasis, Weight::Bold)
        } else {
            (CellKind::Label, CellKind::Value, Weight::Regular)
        };
        let row_id = ElementId::root("totals").child(row.key);
        let label_id = row_id.child("label");
        let value_id = row_id.child("value");
        let baseline_step = row_step.saturating_add(BASELINE_OFFSET_STEPS);
        draw_cell(
            canvas,
            label_id.child("cell"),
            Area::new(
                label_first_column,
                page.detail_label_columns,
                row_step,
                ROW_STEPS,
            ),
            label_kind,
        );
        draw_cell(
            canvas,
            value_id.child("cell"),
            Area::new(
                value_first_column,
                value_columns(page, page.panel_columns),
                row_step,
                ROW_STEPS,
            ),
            value_kind,
        );
        draw_text(
            canvas,
            label_id.child("text"),
            row.label,
            Placement::EndAt {
                column: value_first_column.saturating_sub(PADDING_COLUMNS),
            },
            baseline_step,
            Weight::Bold,
        );
        draw_text(
            canvas,
            value_id.child("text"),
            row.value.as_str(),
            Placement::EndAt {
                column: page.columns.saturating_sub(PADDING_COLUMNS),
            },
            baseline_step,
            value_weight,
        );
        row_step = row_step.saturating_add(ROW_STEPS);
    }
}

pub(crate) fn parse_comments(
    field: &str,
    text: Option<&str>,
    page: Page,
    closing_slots: u16,
) -> Result<Option<FittedParagraph>, DocumentProblem> {
    match text.map(str::trim) {
        None | Some("") => Ok(None),
        Some(present) => FittedParagraph::wrap(
            &uppercase(present),
            cell_characters(comment_columns(page, closing_slots)),
            MAXIMUM_COMMENT_LINES,
        )
        .map(Some)
        .map_err(|problem| DocumentProblem::new(field, Reason::Text(problem))),
    }
}

pub(crate) fn draw_comments(canvas: &mut Canvas, slot: Slot, comments: &[String]) {
    let first_step = slot.first_step;
    let area = Area::new(slot.first_column, slot.columns, first_step, slot.steps);
    let comments_id = ElementId::root("comments");
    draw_cell(canvas, comments_id.child("cell"), area, CellKind::Frame);
    let placement = Placement::StartAt {
        column: area.first_column.saturating_add(PADDING_COLUMNS),
    };
    let mut baseline_step = first_step.saturating_add(BASELINE_OFFSET_STEPS);
    for (position, line) in comments.iter().enumerate() {
        draw_text(
            canvas,
            comments_id.child("line").index(position),
            line,
            placement,
            baseline_step,
            Weight::Regular,
        );
        baseline_step = baseline_step.saturating_add(LINE_STEPS);
    }
}

const DOCUMENT_NUMBER_BASELINE_STEP: u16 = 6;
const PAGE_INDICATOR_BASELINE_STEP: u16 = 10;

pub(crate) fn draw_document_number(canvas: &mut Canvas, page: Page, number: &str) {
    canvas.text(
        ElementId::root("document").child("number"),
        number,
        Placement::EndAt {
            column: page.columns.saturating_sub(PADDING_COLUMNS),
        },
        DOCUMENT_NUMBER_BASELINE_STEP,
        DOCUMENT_NUMBER,
    );
}

pub(crate) fn draw_page_indicator(
    canvas: &mut Canvas,
    page: Page,
    page_number: usize,
    page_count: usize,
) {
    draw_text(
        canvas,
        ElementId::root("document").child("page"),
        &format!("PAGE {page_number} OF {page_count}"),
        Placement::EndAt {
            column: page.columns.saturating_sub(PADDING_COLUMNS),
        },
        PAGE_INDICATOR_BASELINE_STEP,
        Weight::Bold,
    );
}

pub(crate) fn draw_continuation(canvas: &mut Canvas, page: Page, next_page_number: usize) {
    draw_text(
        canvas,
        ElementId::root("footer").child("continued"),
        &format!("CONTINUED ON PAGE {next_page_number}"),
        Placement::EndAt {
            column: page.columns.saturating_sub(PADDING_COLUMNS),
        },
        page.footer_step,
        Weight::Bold,
    );
}

const SIGNATURE_ENTRY_ROWS: u16 = 2;
const SIGNATURE_FIELD_STEPS: u16 = ROW_STEPS.saturating_mul(SIGNATURE_ENTRY_ROWS.saturating_add(1));
pub(crate) const SIGNATURE_SLOTS: u16 = 2;
pub(crate) const SIGNATURE_STEPS: u16 = SIGNATURE_FIELD_STEPS.saturating_mul(2);
const SIGNATURE_FIELDS: [[(&str, &str); 2]; 2] = [
    [("received_by", "RECEIVED BY"), ("signature", "SIGNATURE")],
    [("date_received", "DATE"), ("time_received", "TIME")],
];

pub(crate) fn draw_signatures(canvas: &mut Canvas, page: Page, first_step: u16) {
    let signatures_id = ElementId::root("signatures");
    let first_slot = page.panels_across.saturating_sub(SIGNATURE_SLOTS);
    for (offset, fields) in (0..).zip(SIGNATURE_FIELDS) {
        let first_column = page.panel_first_column(first_slot.saturating_add(offset));
        let mut field_step = first_step;
        for (key, label) in fields {
            let field_id = signatures_id.child(key);
            draw_cell(
                canvas,
                field_id.child("label").child("cell"),
                Area::new(first_column, page.panel_columns, field_step, ROW_STEPS),
                CellKind::Label,
            );
            draw_text(
                canvas,
                field_id.child("label").child("text"),
                label,
                Placement::StartAt {
                    column: first_column.saturating_add(PADDING_COLUMNS),
                },
                field_step.saturating_add(BASELINE_OFFSET_STEPS),
                Weight::Bold,
            );
            draw_cell(
                canvas,
                field_id.child("entry").child("cell"),
                Area::new(
                    first_column,
                    page.panel_columns,
                    field_step.saturating_add(ROW_STEPS),
                    ROW_STEPS.saturating_mul(SIGNATURE_ENTRY_ROWS),
                ),
                CellKind::Value,
            );
            field_step = field_step.saturating_add(SIGNATURE_FIELD_STEPS);
        }
    }
}
