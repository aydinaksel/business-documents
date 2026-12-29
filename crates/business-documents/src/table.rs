use document_layout::{Area, Canvas, ElementId, Placement, Weight};

use crate::page_plan::PagePlan;
use crate::style::{
    BASELINE_OFFSET_STEPS, CellKind, PADDING_COLUMNS, ROW_STEPS, draw_cell, draw_text,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Alignment {
    Start,
    End,
    Centered,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Column {
    pub(crate) key: &'static str,
    pub(crate) first_column: u16,
    pub(crate) columns: u16,
    pub(crate) heading: &'static str,
    pub(crate) alignment: Alignment,
}

impl Column {
    pub(crate) const fn placement(self) -> Placement {
        match self.alignment {
            Alignment::Start => Placement::StartAt {
                column: self.first_column.saturating_add(PADDING_COLUMNS),
            },
            Alignment::End => Placement::EndAt {
                column: self
                    .first_column
                    .saturating_add(self.columns)
                    .saturating_sub(PADDING_COLUMNS),
            },
            Alignment::Centered => Placement::CenteredIn {
                first_column: self.first_column,
                columns: self.columns,
            },
        }
    }

    pub(crate) const fn area(self, first_step: u16, steps: u16) -> Area {
        Area::new(self.first_column, self.columns, first_step, steps)
    }
}

pub(crate) trait TableLine {
    const COLUMNS: &'static [Column];

    fn steps(&self) -> u16;

    fn draw(&self, canvas: &mut Canvas, row_id: &ElementId, first_step: u16);
}

pub(crate) fn draw_table<Line: TableLine>(
    canvas: &mut Canvas,
    plan: &PagePlan,
    first_line_position: usize,
    lines: &[Line],
) {
    let items_id = ElementId::root("items");
    let header_id = items_id.child("header");
    let header_baseline_step = plan.table_step.saturating_add(BASELINE_OFFSET_STEPS);
    for column in Line::COLUMNS {
        let column_id = header_id.child(column.key);
        draw_cell(
            canvas,
            column_id.child("cell"),
            column.area(plan.table_step, ROW_STEPS),
            CellKind::Label,
        );
        draw_text(
            canvas,
            column_id.child("text"),
            column.heading,
            column.placement(),
            header_baseline_step,
            Weight::Bold,
        );
    }
    let mut row_step = plan.first_row_step();
    for (offset, line) in lines.iter().enumerate() {
        let row_id = items_id
            .child("row")
            .index(first_line_position.saturating_add(offset));
        line.draw(canvas, &row_id, row_step);
        row_step = row_step.saturating_add(line.steps());
    }
}
