use document_layout::{Area, Canvas, ElementId, Placement, Weight};

use crate::page::Page;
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
pub(crate) enum Width {
    Fixed(u16),
    Fill,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Column {
    pub(crate) key: &'static str,
    pub(crate) width: Width,
    pub(crate) heading: &'static str,
    pub(crate) alignment: Alignment,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedColumn {
    pub(crate) column: Column,
    first_column: u16,
    columns: u16,
}

impl PlacedColumn {
    #[cfg(test)]
    pub(crate) const fn columns(self) -> u16 {
        self.columns
    }

    pub(crate) const fn placement(self) -> Placement {
        match self.column.alignment {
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

pub(crate) fn place_columns(columns: &[Column], page_columns: u16) -> Vec<PlacedColumn> {
    let fixed_columns = columns
        .iter()
        .filter_map(|column| match column.width {
            Width::Fixed(width) => Some(width),
            Width::Fill => None,
        })
        .fold(0_u16, u16::saturating_add);
    let fill_count = columns
        .iter()
        .filter(|column| matches!(column.width, Width::Fill))
        .count();
    let fill_columns = u16::try_from(fill_count)
        .ok()
        .and_then(|count| {
            page_columns
                .saturating_sub(fixed_columns)
                .checked_div(count)
        })
        .unwrap_or(0);
    let mut first_column = 0_u16;
    columns
        .iter()
        .map(|&column| {
            let width = match column.width {
                Width::Fixed(width) => width,
                Width::Fill => fill_columns,
            };
            let placed = PlacedColumn {
                column,
                first_column,
                columns: width,
            };
            first_column = first_column.saturating_add(width);
            placed
        })
        .collect()
}

pub(crate) trait TableLine {
    const COLUMNS: &'static [Column];

    fn steps(&self) -> u16;

    fn draw(
        &self,
        canvas: &mut Canvas,
        row_id: &ElementId,
        columns: &[PlacedColumn],
        first_step: u16,
        steps: u16,
    );
}

pub(crate) struct ColumnHeading<'content> {
    pub(crate) key: &'static str,
    pub(crate) text: &'content str,
}

pub(crate) fn uniform_row_steps<Line: TableLine>(lines: &[Line]) -> u16 {
    lines
        .iter()
        .map(TableLine::steps)
        .max()
        .unwrap_or(ROW_STEPS)
}

pub(crate) fn draw_table<Line: TableLine>(
    canvas: &mut Canvas,
    page: Page,
    plan: &PagePlan,
    first_line_position: usize,
    lines: &[Line],
    row_steps: u16,
    headings: &[ColumnHeading<'_>],
) {
    let items_id = ElementId::root("items");
    let header_id = items_id.child("header");
    let header_baseline_step = plan.table_step.saturating_add(BASELINE_OFFSET_STEPS);
    let columns = place_columns(Line::COLUMNS, page.columns);
    for placed in &columns {
        let column_id = header_id.child(placed.column.key);
        draw_cell(
            canvas,
            column_id.child("cell"),
            placed.area(plan.table_step, ROW_STEPS),
            CellKind::Label,
        );
        draw_text(
            canvas,
            column_id.child("text"),
            headings
                .iter()
                .find(|heading| heading.key == placed.column.key)
                .map_or(placed.column.heading, |heading| heading.text),
            placed.placement(),
            header_baseline_step,
            Weight::Bold,
        );
    }
    let mut row_step = plan.first_row_step();
    for (offset, line) in lines.iter().enumerate() {
        let row_id = items_id
            .child("row")
            .index(first_line_position.saturating_add(offset));
        line.draw(canvas, &row_id, &columns, row_step, row_steps);
        row_step = row_step.saturating_add(row_steps);
    }
}
