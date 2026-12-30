use document_layout::{Area, Canvas, CellStyle, ElementId, Placement, Shade, TextStyle, Weight};

pub(crate) const BODY_SIZE_MM: f32 = 3.0;
pub(crate) const TITLE_SIZE_MM: f32 = 6.0;
pub(crate) const DOCUMENT_NUMBER_SIZE_MM: f32 = 4.5;
pub(crate) const PADDING_COLUMNS: u16 = 2;

#[expect(
    clippy::as_conversions,
    reason = "From cannot be called in a const, and every u16 fits in a usize"
)]
pub(crate) const fn widened(count: u16) -> usize {
    count as usize
}

pub(crate) const fn cell_characters(columns: u16) -> usize {
    widened(columns.saturating_sub(PADDING_COLUMNS.saturating_mul(2)))
}
pub(crate) const ROW_STEPS: u16 = 3;
pub(crate) const BASELINE_OFFSET_STEPS: u16 = 2;

const LABEL_FILL: Shade = Shade(243);
const EMPHASIS_FILL: Shade = Shade(220);
const BORDER: Shade = Shade(170);
const BORDER_WIDTH_MM: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CellKind {
    Label,
    Value,
    Emphasis,
    Frame,
}

pub(crate) fn draw_cell(canvas: &mut Canvas, id: ElementId, area: Area, kind: CellKind) {
    let fill = match kind {
        CellKind::Label => Some(LABEL_FILL),
        CellKind::Value => Some(Shade::WHITE),
        CellKind::Emphasis => Some(EMPHASIS_FILL),
        CellKind::Frame => None,
    };
    canvas.cell(
        id,
        area,
        CellStyle {
            fill,
            border: BORDER,
            border_width_mm: BORDER_WIDTH_MM,
        },
    );
}

pub(crate) const fn body(weight: Weight) -> TextStyle {
    TextStyle {
        weight,
        size_mm: BODY_SIZE_MM,
        shade: Shade::BLACK,
    }
}

pub(crate) const TITLE: TextStyle = TextStyle {
    weight: Weight::Bold,
    size_mm: TITLE_SIZE_MM,
    shade: Shade::BLACK,
};

pub(crate) const DOCUMENT_NUMBER: TextStyle = TextStyle {
    weight: Weight::Bold,
    size_mm: DOCUMENT_NUMBER_SIZE_MM,
    shade: Shade::BLACK,
};

pub(crate) fn draw_text(
    canvas: &mut Canvas,
    id: ElementId,
    text: &str,
    placement: Placement,
    baseline_step: u16,
    weight: Weight,
) {
    canvas.text(id, text, placement, baseline_step, body(weight));
}

pub(crate) const GAP_STEPS: u16 = ROW_STEPS;
pub(crate) const GAP_COLUMNS: u16 = 4;

pub(crate) fn uppercase(text: &str) -> String {
    text.to_uppercase()
}

pub(crate) const LINE_STEPS: u16 = 2;

pub(crate) fn text_block_steps(line_count: usize) -> u16 {
    u16::try_from(line_count)
        .unwrap_or(u16::MAX)
        .saturating_mul(LINE_STEPS)
        .saturating_add(1)
}

pub(crate) fn centred_first_baseline(first_step: u16, steps: u16, line_count: usize) -> u16 {
    let middle_baseline_step = first_step.saturating_add(steps.saturating_add(1) / 2);
    let lines_above_middle = u16::try_from(line_count)
        .unwrap_or(u16::MAX)
        .saturating_sub(1);
    middle_baseline_step.saturating_sub(lines_above_middle)
}
