use document_layout::{Canvas, ElementId, FittedParagraph, LineText, Weight};
use rust_decimal::Decimal;

use crate::formatting::{QUANTITY_DECIMAL_PLACES, format_figure};
use crate::page::Page;
use crate::priced_items::UnitOfMeasure;
use crate::problem::{DocumentProblem, Reason, parse_line};
use crate::sections::{FIGURE_CHARACTERS, FIGURE_COLUMNS, Figure, parse_figure};
use crate::style::{
    CellKind, LINE_STEPS, ROW_STEPS, cell_characters, centred_first_baseline, draw_cell, draw_text,
    text_block_steps, uppercase,
};
use crate::table::{Alignment, Column, PlacedColumn, TableLine, Width};

const ITEM_CODE_COLUMNS: u16 = 13;
const QUANTITY_COLUMNS: u16 = 14;
const UNIT_COLUMNS: u16 = 8;
const COUNT_COLUMNS: u16 = 10;
const FIXED_COLUMNS: u16 = ITEM_CODE_COLUMNS
    .saturating_add(QUANTITY_COLUMNS.saturating_mul(2))
    .saturating_add(UNIT_COLUMNS)
    .saturating_add(COUNT_COLUMNS.saturating_mul(2))
    .saturating_add(FIGURE_COLUMNS);

const ITEM_CODE_CHARACTERS: usize = cell_characters(ITEM_CODE_COLUMNS);
const QUANTITY_CHARACTERS: usize = cell_characters(QUANTITY_COLUMNS);
const COUNT_CHARACTERS: usize = cell_characters(COUNT_COLUMNS);
const MAXIMUM_DESCRIPTION_LINES: usize = 5;
const WEIGHT_DECIMAL_PLACES: u8 = 2;
const COUNT_DECIMAL_PLACES: u8 = 0;

pub(crate) fn description_characters(page: Page) -> usize {
    cell_characters(page.columns.saturating_sub(FIXED_COLUMNS))
}

const ITEM_CODE: Column = Column {
    key: "item_code",
    width: Width::Fixed(ITEM_CODE_COLUMNS),
    heading: "SKU",
    alignment: Alignment::Centered,
};
const DESCRIPTION: Column = Column {
    key: "description",
    width: Width::Fill,
    heading: "DESCRIPTION",
    alignment: Alignment::Start,
};
const ORDERED: Column = Column {
    key: "ordered",
    width: Width::Fixed(QUANTITY_COLUMNS),
    heading: "ORDERED",
    alignment: Alignment::End,
};
const SHIPPED: Column = Column {
    key: "shipped",
    width: Width::Fixed(QUANTITY_COLUMNS),
    heading: "SHIPPED",
    alignment: Alignment::End,
};
const UNIT: Column = Column {
    key: "unit_of_measure",
    width: Width::Fixed(UNIT_COLUMNS),
    heading: "UNIT",
    alignment: Alignment::Centered,
};
const CRATES: Column = Column {
    key: "crates",
    width: Width::Fixed(COUNT_COLUMNS),
    heading: "CRATES",
    alignment: Alignment::End,
};
const PIECES: Column = Column {
    key: "pieces",
    width: Width::Fixed(COUNT_COLUMNS),
    heading: "PIECES",
    alignment: Alignment::End,
};
pub(crate) const WEIGHT_KEY: &str = "weight";
const WEIGHT: Column = Column {
    key: WEIGHT_KEY,
    width: Width::Fixed(FIGURE_COLUMNS),
    heading: "WEIGHT",
    alignment: Alignment::End,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeightUnit {
    Pounds,
    Kilograms,
}

impl WeightUnit {
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::Pounds => "LB",
            Self::Kilograms => "KG",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PackedLineRecord {
    pub item_code: String,
    pub description: String,
    pub ordered: Decimal,
    pub shipped: Decimal,
    pub unit_of_measure: Option<UnitOfMeasure>,
    pub crates: u32,
    pub pieces: u32,
    pub weight: Decimal,
}

type Count = LineText<COUNT_CHARACTERS>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackedLine {
    item_code: LineText<ITEM_CODE_CHARACTERS>,
    description: FittedParagraph,
    ordered: LineText<QUANTITY_CHARACTERS>,
    shipped: LineText<QUANTITY_CHARACTERS>,
    unit_of_measure: Option<UnitOfMeasure>,
    crates: Count,
    pieces: Count,
    weight: Figure,
}

fn parse_count(field: String, count: u32) -> Result<Count, DocumentProblem> {
    parse_figure(field, Decimal::from(count), COUNT_DECIMAL_PLACES)
}

impl PackedLine {
    fn parse(
        field: &str,
        record: &PackedLineRecord,
        description_characters: usize,
    ) -> Result<Self, DocumentProblem> {
        let description = FittedParagraph::wrap(
            &uppercase(&record.description),
            description_characters,
            MAXIMUM_DESCRIPTION_LINES,
        )
        .map_err(|problem| {
            DocumentProblem::new(format!("{field}.description"), Reason::Text(problem))
        })?;
        Ok(Self {
            item_code: parse_line(format!("{field}.item_code"), &uppercase(&record.item_code))?,
            description,
            ordered: parse_figure(
                format!("{field}.ordered"),
                record.ordered,
                QUANTITY_DECIMAL_PLACES,
            )?,
            shipped: parse_figure(
                format!("{field}.shipped"),
                record.shipped,
                QUANTITY_DECIMAL_PLACES,
            )?,
            unit_of_measure: record.unit_of_measure,
            crates: parse_count(format!("{field}.crates"), record.crates)?,
            pieces: parse_count(format!("{field}.pieces"), record.pieces)?,
            weight: parse_figure::<FIGURE_CHARACTERS>(
                format!("{field}.weight"),
                record.weight,
                WEIGHT_DECIMAL_PLACES,
            )?,
        })
    }
}

impl TableLine for PackedLine {
    const COLUMNS: &'static [Column] = &[
        ITEM_CODE,
        DESCRIPTION,
        ORDERED,
        SHIPPED,
        UNIT,
        CRATES,
        PIECES,
        WEIGHT,
    ];

    fn steps(&self) -> u16 {
        text_block_steps(self.description.line_count()).max(ROW_STEPS)
    }

    fn draw(
        &self,
        canvas: &mut Canvas,
        row_id: &ElementId,
        columns: &[PlacedColumn],
        first_step: u16,
        steps: u16,
    ) {
        let [
            item_code,
            description,
            ordered,
            shipped,
            unit,
            crates,
            pieces,
            weight,
        ] = columns
        else {
            return;
        };
        for placed in columns {
            draw_cell(
                canvas,
                row_id.child(placed.column.key).child("cell"),
                placed.area(first_step, steps),
                CellKind::Value,
            );
        }
        let middle_baseline_step = centred_first_baseline(first_step, steps, 1);
        let single_line_cells = [
            (item_code, Some(self.item_code.as_str())),
            (ordered, Some(self.ordered.as_str())),
            (shipped, Some(self.shipped.as_str())),
            (unit, self.unit_of_measure.map(UnitOfMeasure::code)),
            (crates, Some(self.crates.as_str())),
            (pieces, Some(self.pieces.as_str())),
            (weight, Some(self.weight.as_str())),
        ];
        for (placed, text) in single_line_cells {
            let Some(text) = text else { continue };
            draw_text(
                canvas,
                row_id.child(placed.column.key).child("text"),
                text,
                placed.placement(),
                middle_baseline_step,
                Weight::Regular,
            );
        }
        let mut baseline_step =
            centred_first_baseline(first_step, steps, self.description.line_count());
        let description_id = row_id.child(description.column.key).child("line");
        for (position, line) in self.description.lines().iter().enumerate() {
            draw_text(
                canvas,
                description_id.index(position),
                line,
                description.placement(),
                baseline_step,
                Weight::Regular,
            );
            baseline_step = baseline_step.saturating_add(LINE_STEPS);
        }
    }
}

#[cfg(test)]
pub(crate) fn tallest_row_steps() -> u16 {
    text_block_steps(MAXIMUM_DESCRIPTION_LINES)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackedItems {
    lines: Vec<PackedLine>,
    total_crates: String,
    total_pieces: String,
    total_weight: String,
}

fn total_problem(field: &str) -> DocumentProblem {
    DocumentProblem::new(field, Reason::TotalTooLarge)
}

impl PackedItems {
    pub(crate) fn parse(
        field: &str,
        records: &[PackedLineRecord],
        weight_unit: WeightUnit,
        page: Page,
    ) -> Result<Self, DocumentProblem> {
        let lines_field = format!("{field}.lines");
        if records.is_empty() {
            return Err(DocumentProblem::new(lines_field, Reason::NoLines));
        }
        let wrap_characters = description_characters(page);
        let lines = records
            .iter()
            .enumerate()
            .map(|(index, record)| {
                PackedLine::parse(&format!("{lines_field}[{index}]"), record, wrap_characters)
            })
            .collect::<Result<_, _>>()?;
        let crates = records
            .iter()
            .try_fold(0_u32, |total, record| total.checked_add(record.crates))
            .ok_or_else(|| total_problem(&format!("{field}.total_crates")))?;
        let pieces = records
            .iter()
            .try_fold(0_u32, |total, record| total.checked_add(record.pieces))
            .ok_or_else(|| total_problem(&format!("{field}.total_pieces")))?;
        let weight = records
            .iter()
            .try_fold(Decimal::ZERO, |total, record| {
                total.checked_add(record.weight)
            })
            .ok_or_else(|| total_problem(&format!("{field}.total_weight")))?;
        Ok(Self {
            lines,
            total_crates: format_figure(Decimal::from(crates), COUNT_DECIMAL_PLACES),
            total_pieces: format_figure(Decimal::from(pieces), COUNT_DECIMAL_PLACES),
            total_weight: format!(
                "{} {}",
                format_figure(weight, WEIGHT_DECIMAL_PLACES),
                weight_unit.code()
            ),
        })
    }

    pub(crate) fn lines(&self) -> &[PackedLine] {
        &self.lines
    }

    pub(crate) fn totals(&self) -> [&str; 3] {
        [&self.total_crates, &self.total_pieces, &self.total_weight]
    }
}

#[cfg(test)]
mod tests {
    use super::{PackedLine, description_characters};
    use crate::page::EVERY_PAGE;
    use crate::style::cell_characters;
    use crate::table::{TableLine, place_columns};

    #[test]
    fn packed_columns_span_every_page_and_the_description_wraps_at_its_column() {
        for page in EVERY_PAGE {
            let columns = place_columns(PackedLine::COLUMNS, page.columns);
            let spanned: u16 = columns.iter().map(|placed| placed.columns()).sum();
            assert_eq!(spanned, page.columns);
            let description = columns
                .iter()
                .find(|placed| placed.column.key == "description")
                .unwrap();
            assert_eq!(
                cell_characters(description.columns()),
                description_characters(page)
            );
        }
    }
}
