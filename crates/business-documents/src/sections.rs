use document_layout::{Area, Canvas, ElementId, LineText, Placement, Weight, WrappedText};
use rust_decimal::Decimal;

use crate::formatting::format_figure;
use crate::page::{PANEL_COLUMNS, Page};
use crate::problem::{DocumentProblem, Reason, parse_line};
use crate::style::{
    BASELINE_OFFSET_STEPS, CellKind, MUTED_BODY, PADDING_COLUMNS, ROW_STEPS, cell_characters,
    draw_cell, draw_text, widened,
};

const DETAIL_LABEL_COLUMNS: u16 = 24;
const DETAIL_VALUE_COLUMNS: u16 = PANEL_COLUMNS.saturating_sub(DETAIL_LABEL_COLUMNS);
pub(crate) const DETAIL_LABEL_CHARACTERS: usize = cell_characters(DETAIL_LABEL_COLUMNS);
pub(crate) const DETAIL_VALUE_CHARACTERS: usize = cell_characters(DETAIL_VALUE_COLUMNS);
pub(crate) const MAXIMUM_DETAIL_ROWS: u16 = 10;

const PARTY_BODY_ROWS: u16 = 3;
const PARTY_BODY_STEPS: u16 = ROW_STEPS.saturating_mul(PARTY_BODY_ROWS);
pub(crate) const PARTY_BAND_STEPS: u16 = ROW_STEPS.saturating_add(PARTY_BODY_STEPS);
const PARTY_LINE_CHARACTERS: usize = cell_characters(PANEL_COLUMNS);
const MAXIMUM_PARTY_LINES: usize = widened(PARTY_BODY_ROWS);

const TOTAL_LABEL_COLUMNS: u16 = 13;
pub(crate) const FIGURE_COLUMNS: u16 = 16;
pub(crate) const FIGURE_CHARACTERS: usize = cell_characters(FIGURE_COLUMNS);

const COMMENTS_TOTALS_GAP_COLUMNS: u16 = 4;
pub(crate) const COMMENTS_STEPS: u16 = 15;
const COMMENT_LINE_STEPS: u16 = 2;
pub(crate) const MAXIMUM_COMMENT_LINES: usize = 6;

type DetailLabel = LineText<DETAIL_LABEL_CHARACTERS>;
pub(crate) type DetailValue = LineText<DETAIL_VALUE_CHARACTERS>;
pub(crate) type Figure = LineText<FIGURE_CHARACTERS>;
pub(crate) type Comments<const LINE_CHARACTERS: usize> =
    WrappedText<LINE_CHARACTERS, MAXIMUM_COMMENT_LINES>;
pub(crate) type PortraitComments =
    Comments<{ cell_characters(comment_columns(Page::A4_PORTRAIT.columns)) }>;

pub(crate) const fn comment_columns(page_columns: u16) -> u16 {
    page_columns
        .saturating_sub(FIGURE_COLUMNS)
        .saturating_sub(TOTAL_LABEL_COLUMNS)
        .saturating_sub(COMMENTS_TOTALS_GAP_COLUMNS)
}

pub(crate) fn parse_figure<const MAXIMUM_CHARACTERS: usize>(
    field: impl Into<String>,
    value: Decimal,
    decimal_places: u8,
) -> Result<LineText<MAXIMUM_CHARACTERS>, DocumentProblem> {
    parse_line(field, &format_figure(value, decimal_places))
}

pub(crate) fn rows_steps(rows: usize) -> u16 {
    u16::try_from(rows).map_or(u16::MAX, |rows| rows.saturating_mul(ROW_STEPS))
}

#[derive(Clone, Debug)]
pub struct DetailFieldRecord {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DetailField {
    label: DetailLabel,
    value: DetailValue,
}

impl DetailField {
    fn row(&self, position: usize) -> DetailRow<'_> {
        DetailRow {
            key: RowKey::Extra(position),
            label: self.label.as_str(),
            value: Some(self.value.as_str()),
        }
    }
}

pub(crate) fn parse_extra_details(
    field: &str,
    records: &[DetailFieldRecord],
    fixed_rows: usize,
) -> Result<Vec<DetailField>, DocumentProblem> {
    let rows = fixed_rows.saturating_add(records.len());
    let maximum = usize::from(MAXIMUM_DETAIL_ROWS);
    if rows > maximum {
        return Err(DocumentProblem::new(
            field,
            Reason::TooManyRows { rows, maximum },
        ));
    }
    records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            Ok(DetailField {
                label: parse_line(format!("{field}[{index}].label"), &record.label)?,
                value: parse_line(format!("{field}[{index}].value"), &record.value)?,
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

pub(crate) struct DetailRow<'value> {
    pub(crate) key: RowKey,
    pub(crate) label: &'value str,
    pub(crate) value: Option<&'value str>,
}

impl<'value> DetailRow<'value> {
    pub(crate) fn given(key: &'static str, label: &'value str, value: &'value DetailValue) -> Self {
        Self {
            key: RowKey::Named(key),
            label,
            value: Some(value.as_str()),
        }
    }

    pub(crate) fn optional(
        key: &'static str,
        label: &'value str,
        value: Option<&'value DetailValue>,
    ) -> Self {
        Self {
            key: RowKey::Named(key),
            label,
            value: value.map(LineText::as_str),
        }
    }
}

pub(crate) struct DetailBox<'value> {
    pub(crate) key: &'static str,
    pub(crate) rows: Vec<DetailRow<'value>>,
}

pub(crate) fn draw_details(
    canvas: &mut Canvas,
    first_column: u16,
    first_step: u16,
    detail_box: &DetailBox<'_>,
) {
    let box_id = ElementId::root("details").child(detail_box.key);
    let value_first_column = first_column.saturating_add(DETAIL_LABEL_COLUMNS);
    let value_columns = DETAIL_VALUE_COLUMNS;
    let mut row_step = first_step;
    for row in &detail_box.rows {
        let row_id = row.key.id(&box_id);
        let label_id = row_id.child("label");
        let value_id = row_id.child("value");
        let baseline_step = row_step.saturating_add(BASELINE_OFFSET_STEPS);
        draw_cell(
            canvas,
            label_id.child("cell"),
            Area::new(first_column, DETAIL_LABEL_COLUMNS, row_step, ROW_STEPS),
            CellKind::Label,
        );
        draw_cell(
            canvas,
            value_id.child("cell"),
            Area::new(value_first_column, value_columns, row_step, ROW_STEPS),
            CellKind::Value,
        );
        let label_placement = Placement::StartAt {
            column: first_column.saturating_add(PADDING_COLUMNS),
        };
        draw_text(
            canvas,
            label_id.child("text"),
            row.label,
            label_placement,
            baseline_step,
            Weight::Bold,
        );
        if let Some(value) = row.value {
            let value_placement = Placement::EndAt {
                column: first_column
                    .saturating_add(PANEL_COLUMNS)
                    .saturating_sub(PADDING_COLUMNS),
            };
            draw_text(
                canvas,
                value_id.child("text"),
                value,
                value_placement,
                baseline_step,
                Weight::Regular,
            );
        }
        row_step = row_step.saturating_add(ROW_STEPS);
    }
}

#[derive(Clone, Debug)]
pub struct PartyRecord {
    pub name: String,
    pub address_lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Party {
    lines: Vec<LineText<PARTY_LINE_CHARACTERS>>,
}

impl Party {
    pub(crate) fn parse(field: &str, record: &PartyRecord) -> Result<Self, DocumentProblem> {
        let address_lines: Vec<&str> = record
            .address_lines
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect();
        let line_count = address_lines.len().saturating_add(1);
        if line_count > MAXIMUM_PARTY_LINES {
            return Err(DocumentProblem::new(
                format!("{field}.address_lines"),
                Reason::TooManyLines {
                    lines: line_count,
                    maximum: MAXIMUM_PARTY_LINES,
                },
            ));
        }
        let mut lines = vec![parse_line(format!("{field}.name"), &record.name)?];
        for (index, line) in address_lines.into_iter().enumerate() {
            lines.push(parse_line(format!("{field}.address_lines[{index}]"), line)?);
        }
        Ok(Self { lines })
    }
}

pub(crate) fn draw_party(
    canvas: &mut Canvas,
    first_column: u16,
    first_step: u16,
    key: &'static str,
    heading: &str,
    party: Option<&Party>,
) {
    let party_id = ElementId::root("parties").child(key);
    let heading_id = party_id.child("heading");
    let body_step = first_step.saturating_add(ROW_STEPS);
    let centered = Placement::CenteredIn {
        first_column,
        columns: PANEL_COLUMNS,
    };
    draw_cell(
        canvas,
        heading_id.child("cell"),
        Area::new(first_column, PANEL_COLUMNS, first_step, ROW_STEPS),
        CellKind::Label,
    );
    draw_text(
        canvas,
        heading_id.child("text"),
        heading,
        centered,
        first_step.saturating_add(BASELINE_OFFSET_STEPS),
        Weight::Bold,
    );
    draw_cell(
        canvas,
        party_id.child("body").child("cell"),
        Area::new(first_column, PANEL_COLUMNS, body_step, PARTY_BODY_STEPS),
        CellKind::Frame,
    );
    let lines = party.map_or(&[][..], |present| present.lines.as_slice());
    let mut baseline_step = body_step.saturating_add(BASELINE_OFFSET_STEPS);
    for (position, line) in lines.iter().enumerate() {
        draw_text(
            canvas,
            party_id.child("body").child("line").index(position),
            line.as_str(),
            centered,
            baseline_step,
            Weight::Regular,
        );
        baseline_step = baseline_step.saturating_add(ROW_STEPS);
    }
}

pub(crate) struct TotalRow<'value> {
    pub(crate) key: &'static str,
    pub(crate) label: &'value str,
    pub(crate) value: &'value Figure,
    pub(crate) emphasised: bool,
}

fn total_value_first_column(page: Page) -> u16 {
    page.columns.saturating_sub(FIGURE_COLUMNS)
}

fn total_label_first_column(page: Page) -> u16 {
    total_value_first_column(page).saturating_sub(TOTAL_LABEL_COLUMNS)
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
            Area::new(label_first_column, TOTAL_LABEL_COLUMNS, row_step, ROW_STEPS),
            label_kind,
        );
        draw_cell(
            canvas,
            value_id.child("cell"),
            Area::new(value_first_column, FIGURE_COLUMNS, row_step, ROW_STEPS),
            value_kind,
        );
        let label_placement = Placement::EndAt {
            column: value_first_column.saturating_sub(PADDING_COLUMNS),
        };
        let value_placement = Placement::EndAt {
            column: page.columns.saturating_sub(PADDING_COLUMNS),
        };
        draw_text(
            canvas,
            label_id.child("text"),
            row.label,
            label_placement,
            baseline_step,
            Weight::Bold,
        );
        draw_text(
            canvas,
            value_id.child("text"),
            row.value.as_str(),
            value_placement,
            baseline_step,
            value_weight,
        );
        row_step = row_step.saturating_add(ROW_STEPS);
    }
}

pub(crate) fn draw_comments(canvas: &mut Canvas, page: Page, first_step: u16, comments: &[String]) {
    let columns = comment_columns(page.columns);
    let area = Area::new(0, columns, first_step, COMMENTS_STEPS);
    let comments_id = ElementId::root("comments");
    draw_cell(canvas, comments_id.child("cell"), area, CellKind::Frame);
    let placement = Placement::StartAt {
        column: area.first_column.saturating_add(PADDING_COLUMNS),
    };
    let mut baseline_step = area.first_step.saturating_add(1);
    for (position, line) in comments.iter().enumerate() {
        baseline_step = baseline_step.saturating_add(COMMENT_LINE_STEPS);
        draw_text(
            canvas,
            comments_id.child("line").index(position),
            line,
            placement,
            baseline_step,
            Weight::Regular,
        );
    }
}

pub(crate) fn draw_page_number(
    canvas: &mut Canvas,
    page: Page,
    page_number: usize,
    page_count: usize,
) {
    canvas.text(
        ElementId::root("footer").child("page_number"),
        &format!("PAGE {page_number} OF {page_count}"),
        Placement::CenteredIn {
            first_column: 0,
            columns: page.columns,
        },
        page.footer_step,
        MUTED_BODY,
    );
}
