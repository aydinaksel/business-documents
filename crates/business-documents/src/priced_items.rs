use document_layout::{Canvas, ElementId, LineText, Weight, WrappedText};
use rust_decimal::Decimal;
use standard_values::CurrencyCode;

use crate::formatting::QUANTITY_DECIMAL_PLACES;
use crate::problem::{DocumentProblem, Reason, parse_line, parse_optional_line};
use crate::sections::{FIGURE_CHARACTERS, Figure, TotalRow, parse_figure};
use crate::style::{CellKind, draw_cell, draw_text};
use crate::table::{Alignment, Column, TableLine};

pub(crate) const MINIMUM_ROW_STEPS: u16 = 5;
const DESCRIPTION_LINE_STEPS: u16 = 2;
pub(crate) const TOTAL_ROWS: usize = 5;

const ITEM_CODE_CHARACTERS: usize = 9;
const DESCRIPTION_LINE_CHARACTERS: usize = 37;
const MAXIMUM_DESCRIPTION_LINES: usize = 8;
const QUANTITY_CHARACTERS: usize = 10;
const UNIT_CHARACTERS: usize = 5;

const ITEM_CODE: Column = Column {
    key: "item_code",
    first_column: 0,
    columns: 11,
    heading: "SKU",
    alignment: Alignment::Centered,
};
const DESCRIPTION: Column = Column {
    key: "description",
    first_column: 11,
    columns: 41,
    heading: "DESCRIPTION",
    alignment: Alignment::Start,
};
const QUANTITY: Column = Column {
    key: "quantity",
    first_column: 52,
    columns: 12,
    heading: "QUANTITY",
    alignment: Alignment::End,
};
const UNIT: Column = Column {
    key: "unit_of_measure",
    first_column: 64,
    columns: 8,
    heading: "UNIT",
    alignment: Alignment::Start,
};
const UNIT_PRICE: Column = Column {
    key: "unit_price",
    first_column: 72,
    columns: 14,
    heading: "UNIT PRICE",
    alignment: Alignment::End,
};
const LINE_TOTAL: Column = Column {
    key: "line_total",
    first_column: 86,
    columns: 14,
    heading: "TOTAL",
    alignment: Alignment::End,
};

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
    fn parse(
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
}

impl TableLine for PricedLine {
    const COLUMNS: &'static [Column] = &[
        ITEM_CODE,
        DESCRIPTION,
        QUANTITY,
        UNIT,
        UNIT_PRICE,
        LINE_TOTAL,
    ];

    fn steps(&self) -> u16 {
        row_steps(self.description.line_count())
    }

    fn draw(&self, canvas: &mut Canvas, row_id: &ElementId, first_step: u16) {
        let steps = self.steps();
        for column in Self::COLUMNS {
            draw_cell(
                canvas,
                row_id.child(column.key).child("cell"),
                column.area(first_step, steps),
                CellKind::Value,
            );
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
                row_id.child(column.key).child("text"),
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
        let description_id = row_id.child(DESCRIPTION.key).child("line");
        for (position, line) in self.description.lines().iter().enumerate() {
            draw_text(
                canvas,
                description_id.index(position),
                line,
                DESCRIPTION.placement(),
                baseline_step,
                Weight::Regular,
            );
            baseline_step = baseline_step.saturating_add(DESCRIPTION_LINE_STEPS);
        }
    }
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

#[derive(Clone, Debug)]
pub struct PricedItemsRecord {
    pub currency: String,
    pub lines: Vec<PricedLineRecord>,
    pub subtotal: Decimal,
    pub discount_total: Decimal,
    pub freight_total: Decimal,
    pub tax_total: Decimal,
    pub grand_total: Decimal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PricedItems {
    currency: CurrencyCode,
    lines: Vec<PricedLine>,
    subtotal: Figure,
    discount_total: Figure,
    freight_total: Figure,
    tax_total: Figure,
    grand_total: Figure,
    grand_total_label: String,
}

impl PricedItems {
    pub(crate) fn parse(field: &str, record: &PricedItemsRecord) -> Result<Self, DocumentProblem> {
        let currency_field = format!("{field}.currency");
        let currency = CurrencyCode::parse(&record.currency).map_err(|problem| {
            DocumentProblem::new(currency_field.clone(), Reason::Currency(problem))
        })?;
        let decimal_places = currency.minor_units().ok_or_else(|| {
            DocumentProblem::new(currency_field, Reason::CurrencyWithoutMinorUnits)
        })?;
        let lines_field = format!("{field}.lines");
        if record.lines.is_empty() {
            return Err(DocumentProblem::new(lines_field, Reason::NoLines));
        }
        let lines = record
            .lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                PricedLine::parse(&format!("{lines_field}[{index}]"), line, decimal_places)
            })
            .collect::<Result<_, _>>()?;
        let figure = |name: &str, value: Decimal| {
            parse_figure(format!("{field}.{name}"), value, decimal_places)
        };
        Ok(Self {
            lines,
            subtotal: figure("subtotal", record.subtotal)?,
            discount_total: figure("discount_total", record.discount_total)?,
            freight_total: figure("freight_total", record.freight_total)?,
            tax_total: figure("tax_total", record.tax_total)?,
            grand_total: figure("grand_total", record.grand_total)?,
            grand_total_label: format!("TOTAL {}", currency.as_str()),
            currency,
        })
    }

    pub(crate) fn currency(&self) -> &str {
        self.currency.as_str()
    }

    pub(crate) fn lines(&self) -> &[PricedLine] {
        &self.lines
    }

    pub(crate) fn total_rows(&self) -> [TotalRow<'_>; TOTAL_ROWS] {
        let row = |key, label, value| TotalRow {
            key,
            label,
            value,
            emphasised: false,
        };
        [
            row("subtotal", "SUBTOTAL", &self.subtotal),
            row("discount_total", "DISCOUNT", &self.discount_total),
            row("freight_total", "FREIGHT", &self.freight_total),
            row("tax_total", "TAX", &self.tax_total),
            TotalRow {
                key: "grand_total",
                label: &self.grand_total_label,
                value: &self.grand_total,
                emphasised: true,
            },
        ]
    }
}
