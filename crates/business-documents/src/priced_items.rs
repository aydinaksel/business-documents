use document_layout::{Canvas, ElementId, FittedParagraph, LineText, Weight};
use rust_decimal::Decimal;
use standard_values::CurrencyCode;

use crate::formatting::QUANTITY_DECIMAL_PLACES;
use crate::page::Page;
use crate::problem::{DocumentProblem, Reason, parse_line};
use crate::sections::{FIGURE_CHARACTERS, FIGURE_COLUMNS, Figure, TotalRow, parse_figure};
use crate::style::{CellKind, cell_characters, draw_cell, draw_text, uppercase};
use crate::table::{Alignment, Column, PlacedColumn, TableLine, Width};

pub(crate) const MINIMUM_ROW_STEPS: u16 = 5;
const DESCRIPTION_LINE_STEPS: u16 = 2;
pub(crate) const TOTAL_ROWS: usize = 5;

const ITEM_CODE_COLUMNS: u16 = 13;
const QUANTITY_COLUMNS: u16 = 14;
const UNIT_COLUMNS: u16 = 8;
const FIXED_COLUMNS: u16 = ITEM_CODE_COLUMNS
    .saturating_add(QUANTITY_COLUMNS)
    .saturating_add(UNIT_COLUMNS)
    .saturating_add(FIGURE_COLUMNS)
    .saturating_add(FIGURE_COLUMNS);

const ITEM_CODE_CHARACTERS: usize = cell_characters(ITEM_CODE_COLUMNS);
const QUANTITY_CHARACTERS: usize = cell_characters(QUANTITY_COLUMNS);
const MAXIMUM_DESCRIPTION_LINES: usize = 5;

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
    alignment: Alignment::Centered,
};
const QUANTITY: Column = Column {
    key: "quantity",
    width: Width::Fixed(QUANTITY_COLUMNS),
    heading: "QUANTITY",
    alignment: Alignment::End,
};
const UNIT: Column = Column {
    key: "unit_of_measure",
    width: Width::Fixed(UNIT_COLUMNS),
    heading: "UNIT",
    alignment: Alignment::Centered,
};
const UNIT_PRICE: Column = Column {
    key: "unit_price",
    width: Width::Fixed(FIGURE_COLUMNS),
    heading: "UNIT PRICE",
    alignment: Alignment::End,
};
const LINE_TOTAL: Column = Column {
    key: "line_total",
    width: Width::Fixed(FIGURE_COLUMNS),
    heading: "TOTAL",
    alignment: Alignment::End,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitOfMeasure {
    Each,
    SquareFeet,
    SquareMetres,
    LinearFeet,
    LinearMetres,
}

impl UnitOfMeasure {
    const fn code(self) -> &'static str {
        match self {
            Self::Each => "EA",
            Self::SquareFeet => "SQFT",
            Self::SquareMetres => "SQM",
            Self::LinearFeet => "LF",
            Self::LinearMetres => "LM",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PricedLineRecord {
    pub item_code: String,
    pub description: String,
    pub quantity: Decimal,
    pub unit_of_measure: Option<UnitOfMeasure>,
    pub unit_price: Decimal,
    pub line_total: Decimal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PricedLine {
    item_code: LineText<ITEM_CODE_CHARACTERS>,
    description: FittedParagraph,
    quantity: LineText<QUANTITY_CHARACTERS>,
    unit_of_measure: Option<UnitOfMeasure>,
    unit_price: Figure,
    line_total: Figure,
}

fn price_decimal_places(price: Decimal, currency_decimal_places: u8) -> u8 {
    u8::try_from(price.normalize().scale())
        .unwrap_or(u8::MAX)
        .max(currency_decimal_places)
}

impl PricedLine {
    fn parse(
        field: &str,
        record: &PricedLineRecord,
        currency_decimal_places: u8,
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
            quantity: parse_figure(
                format!("{field}.quantity"),
                record.quantity,
                QUANTITY_DECIMAL_PLACES,
            )?,
            unit_of_measure: record.unit_of_measure,
            unit_price: parse_figure::<FIGURE_CHARACTERS>(
                format!("{field}.unit_price"),
                record.unit_price,
                price_decimal_places(record.unit_price, currency_decimal_places),
            )?,
            line_total: parse_figure::<FIGURE_CHARACTERS>(
                format!("{field}.line_total"),
                record.line_total,
                currency_decimal_places,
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

    fn draw(
        &self,
        canvas: &mut Canvas,
        row_id: &ElementId,
        columns: &[PlacedColumn],
        first_step: u16,
    ) {
        let [
            item_code,
            description,
            quantity,
            unit,
            unit_price,
            line_total,
        ] = columns
        else {
            return;
        };
        let steps = self.steps();
        for placed in columns {
            draw_cell(
                canvas,
                row_id.child(placed.column.key).child("cell"),
                placed.area(first_step, steps),
                CellKind::Value,
            );
        }
        let middle_baseline_step = first_step.saturating_add(steps.saturating_add(1) / 2);
        let single_line_cells = [
            (item_code, Some(self.item_code.as_str())),
            (quantity, Some(self.quantity.as_str())),
            (unit, self.unit_of_measure.map(UnitOfMeasure::code)),
            (unit_price, Some(self.unit_price.as_str())),
            (line_total, Some(self.line_total.as_str())),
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
        let extra_description_steps = u16::try_from(self.description.line_count())
            .unwrap_or(u16::MAX)
            .saturating_sub(1);
        let mut baseline_step = middle_baseline_step.saturating_sub(extra_description_steps);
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
    pub(crate) fn parse(
        field: &str,
        record: &PricedItemsRecord,
        page: Page,
    ) -> Result<Self, DocumentProblem> {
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
        let wrap_characters = description_characters(page);
        let lines = record
            .lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                PricedLine::parse(
                    &format!("{lines_field}[{index}]"),
                    line,
                    decimal_places,
                    wrap_characters,
                )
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

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;

    use super::{PricedLine, description_characters, price_decimal_places};
    use crate::page::EVERY_PAGE;
    use crate::style::cell_characters;
    use crate::table::{TableLine, place_columns};

    #[test]
    fn priced_columns_span_every_page_and_the_description_wraps_at_its_column() {
        for page in EVERY_PAGE {
            let columns = place_columns(PricedLine::COLUMNS, page.columns);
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

    #[test]
    fn unit_prices_keep_their_own_decimals_but_never_fewer_than_the_currency() {
        assert_eq!(price_decimal_places(Decimal::new(10_685, 3), 2), 3);
        assert_eq!(price_decimal_places(Decimal::new(105, 1), 2), 2);
        assert_eq!(price_decimal_places(Decimal::new(106_850, 4), 2), 3);
        assert_eq!(price_decimal_places(Decimal::new(42, 0), 2), 2);
    }
}
