use document_layout::{Area, Canvas, LineText, Placement, Weight, WrappedText};
use rust_decimal::Decimal;

use crate::formatting::QUANTITY_DECIMAL_PLACES;
use crate::page_plan::PagePlan;
use crate::problem::{DocumentProblem, Reason, parse_line, parse_optional_line};
use crate::sections::{FIGURE_CHARACTERS, Figure, parse_figure};
use crate::style::{
    BASELINE_OFFSET_STEPS, CellKind, PADDING_COLUMNS, ROW_STEPS, draw_cell, draw_text,
};

const MINIMUM_ROW_STEPS: u16 = 5;
const DESCRIPTION_LINE_STEPS: u16 = 2;

const ITEM_CODE_CHARACTERS: usize = 9;
const DESCRIPTION_LINE_CHARACTERS: usize = 37;
const MAXIMUM_DESCRIPTION_LINES: usize = 8;
const QUANTITY_CHARACTERS: usize = 10;
const UNIT_CHARACTERS: usize = 5;

#[derive(Clone, Copy)]
enum Alignment {
    Start,
    End,
    Centered,
}

#[derive(Clone, Copy)]
struct Column {
    first_column: u16,
    columns: u16,
    heading: &'static str,
    alignment: Alignment,
}

impl Column {
    const fn placement(self) -> Placement {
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

    const fn area(self, first_step: u16, steps: u16) -> Area {
        Area::new(self.first_column, self.columns, first_step, steps)
    }
}

const ITEM_CODE: Column = Column {
    first_column: 0,
    columns: 11,
    heading: "SKU",
    alignment: Alignment::Centered,
};
const DESCRIPTION: Column = Column {
    first_column: 11,
    columns: 41,
    heading: "DESCRIPTION",
    alignment: Alignment::Start,
};
const QUANTITY: Column = Column {
    first_column: 52,
    columns: 12,
    heading: "QUANTITY",
    alignment: Alignment::End,
};
const UNIT: Column = Column {
    first_column: 64,
    columns: 8,
    heading: "UNIT",
    alignment: Alignment::Start,
};
const UNIT_PRICE: Column = Column {
    first_column: 72,
    columns: 14,
    heading: "UNIT PRICE",
    alignment: Alignment::End,
};
const LINE_TOTAL: Column = Column {
    first_column: 86,
    columns: 14,
    heading: "TOTAL",
    alignment: Alignment::End,
};
const COLUMNS: [Column; 6] = [
    ITEM_CODE,
    DESCRIPTION,
    QUANTITY,
    UNIT,
    UNIT_PRICE,
    LINE_TOTAL,
];

#[derive(Clone, Debug)]
pub struct PricedLineRecord {
    pub item_code: String,
    pub description: String,
    pub quantity: Decimal,
    pub unit_of_measure: Option<String>,
    pub unit_price: Decimal,
    pub line_total: Decimal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PricedLine {
    item_code: LineText<ITEM_CODE_CHARACTERS>,
    description: WrappedText<DESCRIPTION_LINE_CHARACTERS, MAXIMUM_DESCRIPTION_LINES>,
    quantity: LineText<QUANTITY_CHARACTERS>,
    unit_of_measure: Option<LineText<UNIT_CHARACTERS>>,
    unit_price: Figure,
    line_total: Figure,
}

impl PricedLine {
    pub(crate) fn parse(
        field: &str,
        record: &PricedLineRecord,
        money_decimal_places: u8,
    ) -> Result<Self, DocumentProblem> {
        let description =
            WrappedText::try_from(record.description.as_str()).map_err(|problem| {
                DocumentProblem::new(format!("{field}.description"), Reason::Text(problem))
            })?;
        Ok(Self {
            item_code: parse_line(format!("{field}.item_code"), &record.item_code)?,
            description,
            quantity: parse_figure(
                format!("{field}.quantity"),
                record.quantity,
                QUANTITY_DECIMAL_PLACES,
            )?,
            unit_of_measure: parse_optional_line(
                format!("{field}.unit_of_measure"),
                record.unit_of_measure.as_deref(),
            )?,
            unit_price: parse_figure::<FIGURE_CHARACTERS>(
                format!("{field}.unit_price"),
                record.unit_price,
                money_decimal_places,
            )?,
            line_total: parse_figure::<FIGURE_CHARACTERS>(
                format!("{field}.line_total"),
                record.line_total,
                money_decimal_places,
            )?,
        })
    }

    fn steps(&self) -> u16 {
        row_steps(self.description.line_count())
    }

    fn draw(&self, canvas: &mut Canvas, first_step: u16) {
        let steps = self.steps();
        for column in COLUMNS {
            draw_cell(canvas, column.area(first_step, steps), CellKind::Value);
        }
        let middle_baseline_step = first_step.saturating_add(steps.saturating_add(1) / 2);
        let single_line_cells = [
            (ITEM_CODE, Some(self.item_code.as_str())),
            (QUANTITY, Some(self.quantity.as_str())),
            (UNIT, self.unit_of_measure.as_ref().map(LineText::as_str)),
            (UNIT_PRICE, Some(self.unit_price.as_str())),
            (LINE_TOTAL, Some(self.line_total.as_str())),
        ];
        for (column, text) in single_line_cells {
            let Some(text) = text else { continue };
            draw_text(
                canvas,
                text,
                column.placement(),
                middle_baseline_step,
                Weight::Regular,
            );
        }
        let extra_description_steps = u16::try_from(self.description.line_count())
            .unwrap_or(u16::MAX)
            .saturating_sub(1);
        let mut baseline_step = middle_baseline_step.saturating_sub(extra_description_steps);
        for line in self.description.lines() {
            draw_text(
                canvas,
                line,
                DESCRIPTION.placement(),
                baseline_step,
                Weight::Regular,
            );
            baseline_step = baseline_step.saturating_add(DESCRIPTION_LINE_STEPS);
        }
    }
}

pub(crate) fn parse_lines(
    field: &str,
    records: &[PricedLineRecord],
    money_decimal_places: u8,
) -> Result<Vec<PricedLine>, DocumentProblem> {
    if records.is_empty() {
        return Err(DocumentProblem::new(field, Reason::NoLines));
    }
    records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            PricedLine::parse(&format!("{field}[{index}]"), record, money_decimal_places)
        })
        .collect()
}

fn row_steps(description_lines: usize) -> u16 {
    u16::try_from(description_lines)
        .unwrap_or(u16::MAX)
        .saturating_mul(DESCRIPTION_LINE_STEPS)
        .saturating_add(1)
        .max(MINIMUM_ROW_STEPS)
}

#[cfg(test)]
pub(crate) fn tallest_row_steps() -> u16 {
    row_steps(MAXIMUM_DESCRIPTION_LINES)
}

pub(crate) fn draw_table(canvas: &mut Canvas, plan: PagePlan, lines: &[PricedLine]) {
    let header_baseline_step = plan.table_step.saturating_add(BASELINE_OFFSET_STEPS);
    for column in COLUMNS {
        draw_cell(
            canvas,
            column.area(plan.table_step, ROW_STEPS),
            CellKind::Label,
        );
        draw_text(
            canvas,
            column.heading,
            column.placement(),
            header_baseline_step,
            Weight::Bold,
        );
    }
    let mut row_step = plan.first_row_step();
    for line in lines {
        line.draw(canvas, row_step);
        row_step = row_step.saturating_add(line.steps());
    }
}

pub(crate) fn paginate(lines: &[PricedLine], plan: PagePlan) -> Vec<&[PricedLine]> {
    let heights: Vec<u16> = lines.iter().map(PricedLine::steps).collect();
    split_into_pages(
        &heights,
        plan.continued_page_row_steps(),
        plan.last_page_row_steps(),
    )
    .into_iter()
    .filter_map(|range| lines.get(range))
    .collect()
}

fn split_into_pages(
    heights: &[u16],
    continued_page_steps: u16,
    last_page_steps: u16,
) -> Vec<std::ops::Range<usize>> {
    let mut pages = Vec::new();
    let mut page_start = 0;
    let mut used_steps: u16 = 0;
    for (index, &height) in heights.iter().enumerate() {
        if used_steps.saturating_add(height) > continued_page_steps {
            pages.push(page_start..index);
            page_start = index;
            used_steps = 0;
        }
        used_steps = used_steps.saturating_add(height);
    }
    let last_page_end = heights.len();
    loop {
        let remaining = heights.get(page_start..last_page_end).unwrap_or_default();
        let fitting_rows = rows_fitting(remaining, last_page_steps);
        if fitting_rows == 0 || fitting_rows >= remaining.len() {
            break;
        }
        let split = page_start.saturating_add(fitting_rows);
        pages.push(page_start..split);
        page_start = split;
    }
    pages.push(page_start..last_page_end);
    pages
}

fn rows_fitting(heights: &[u16], available_steps: u16) -> usize {
    let mut used_steps: u16 = 0;
    heights
        .iter()
        .take_while(|&&height| {
            used_steps = used_steps.saturating_add(height);
            used_steps <= available_steps
        })
        .count()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::{prop_assert, prop_assert_eq, proptest};

    use super::{MINIMUM_ROW_STEPS, split_into_pages, tallest_row_steps};

    const CONTINUED_PAGE_STEPS: u16 = 70;
    const LAST_PAGE_STEPS: u16 = 50;

    fn pages_for(heights: &[u16]) -> Vec<std::ops::Range<usize>> {
        split_into_pages(heights, CONTINUED_PAGE_STEPS, LAST_PAGE_STEPS)
    }

    #[test]
    fn ten_standard_rows_fit_one_page() {
        assert_eq!(pages_for(&[5; 10]), vec![0..10]);
    }

    #[test]
    fn eleven_standard_rows_leave_room_for_totals_on_a_second_page() {
        assert_eq!(pages_for(&[5; 11]), vec![0..10, 10..11]);
    }

    #[test]
    fn continued_pages_hold_fourteen_standard_rows() {
        assert_eq!(pages_for(&[5; 20]), vec![0..14, 14..20]);
    }

    proptest! {
        #[test]
        fn every_row_lands_on_exactly_one_page_that_it_fits(
            heights in proptest::collection::vec(MINIMUM_ROW_STEPS..=tallest_row_steps(), 1..80),
            last_page_steps in tallest_row_steps()..=LAST_PAGE_STEPS,
        ) {
            let pages = split_into_pages(&heights, CONTINUED_PAGE_STEPS, last_page_steps);
            let mut next_row = 0;
            for (page_index, page) in pages.iter().enumerate() {
                prop_assert_eq!(page.start, next_row);
                prop_assert!(!page.is_empty(), "page {page_index} is empty");
                next_row = page.end;
                let used: u16 = heights[page.clone()].iter().sum();
                let is_last = page_index == pages.len().saturating_sub(1);
                let capacity = if is_last { last_page_steps } else { CONTINUED_PAGE_STEPS };
                prop_assert!(used <= capacity, "page {page_index} uses {used} of {capacity}");
            }
            prop_assert_eq!(next_row, heights.len());
        }
    }
}
