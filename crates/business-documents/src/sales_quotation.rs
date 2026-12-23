use chrono::NaiveDate;
use document_layout::{DocumentBuilder, Grid, LayoutProblem, LineText};
use rust_decimal::Decimal;
use standard_values::CurrencyCode;

use crate::formatting::format_date;
use crate::letterhead::Letterhead;
use crate::page_plan::PagePlan;
use crate::priced_lines::{PricedLine, PricedLineRecord, draw_table, paginate, parse_lines};
use crate::problem::{
    DocumentProblem, Reason, parse_line, parse_optional_line, parse_optional_paragraph,
};
use crate::sections::{
    COMMENTS_STEPS, Comments, DetailField, DetailFieldRecord, DetailRow, DetailValue, Figure,
    Party, PartyRecord, TotalRow, draw_comments, draw_details, draw_page_number, draw_party,
    draw_totals, parse_extra_details, parse_figure, rows_steps,
};
use crate::style::RIGHT_HALF_FIRST_COLUMN;

const TITLE: &str = "SALES QUOTATION";
const REFERENCE_ROWS: usize = 4;

#[derive(Clone, Debug)]
pub struct SalesQuotationRecord {
    pub quotation_number: String,
    pub customer_number: String,
    pub quotation_date: NaiveDate,
    pub valid_until: NaiveDate,
    pub currency: String,
    pub buyer: Option<String>,
    pub purchase_order_number: Option<String>,
    pub date_requested: Option<NaiveDate>,
    pub salesperson: Option<String>,
    pub payment_terms: Option<String>,
    pub extra_details: Vec<DetailFieldRecord>,
    pub bill_to: PartyRecord,
    pub ship_to: Option<PartyRecord>,
    pub lines: Vec<PricedLineRecord>,
    pub subtotal: Decimal,
    pub discount_total: Decimal,
    pub freight_total: Decimal,
    pub tax_total: Decimal,
    pub grand_total: Decimal,
    pub comments: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SalesQuotation {
    quotation_number: DetailValue,
    customer_number: DetailValue,
    quotation_date: DetailValue,
    valid_until: DetailValue,
    currency: CurrencyCode,
    buyer: Option<DetailValue>,
    purchase_order_number: Option<DetailValue>,
    date_requested: Option<DetailValue>,
    salesperson: Option<DetailValue>,
    payment_terms: Option<DetailValue>,
    extra_details: Vec<DetailField>,
    bill_to: Party,
    ship_to: Option<Party>,
    lines: Vec<PricedLine>,
    subtotal: Figure,
    discount_total: Figure,
    freight_total: Figure,
    tax_total: Figure,
    grand_total: Figure,
    comments: Option<Comments>,
}

impl TryFrom<SalesQuotationRecord> for SalesQuotation {
    type Error = DocumentProblem;

    fn try_from(record: SalesQuotationRecord) -> Result<Self, Self::Error> {
        let currency = CurrencyCode::parse(&record.currency)
            .map_err(|problem| DocumentProblem::new("currency", Reason::Currency(problem)))?;
        let money_decimal_places = currency
            .minor_units()
            .ok_or_else(|| DocumentProblem::new("currency", Reason::CurrencyWithoutMinorUnits))?;
        Ok(Self {
            quotation_number: parse_line("quotation_number", &record.quotation_number)?,
            customer_number: parse_line("customer_number", &record.customer_number)?,
            quotation_date: parse_line("quotation_date", &format_date(record.quotation_date))?,
            valid_until: parse_line("valid_until", &format_date(record.valid_until))?,
            currency,
            buyer: parse_optional_line("buyer", record.buyer.as_deref())?,
            purchase_order_number: parse_optional_line(
                "purchase_order_number",
                record.purchase_order_number.as_deref(),
            )?,
            date_requested: parse_optional_line(
                "date_requested",
                record.date_requested.map(format_date).as_deref(),
            )?,
            salesperson: parse_optional_line("salesperson", record.salesperson.as_deref())?,
            payment_terms: parse_optional_line("payment_terms", record.payment_terms.as_deref())?,
            extra_details: parse_extra_details(
                "extra_details",
                &record.extra_details,
                REFERENCE_ROWS,
            )?,
            bill_to: Party::parse("bill_to", &record.bill_to)?,
            ship_to: record
                .ship_to
                .as_ref()
                .map(|ship_to| Party::parse("ship_to", ship_to))
                .transpose()?,
            lines: parse_lines("lines", &record.lines, money_decimal_places)?,
            subtotal: parse_figure("subtotal", record.subtotal, money_decimal_places)?,
            discount_total: parse_figure(
                "discount_total",
                record.discount_total,
                money_decimal_places,
            )?,
            freight_total: parse_figure(
                "freight_total",
                record.freight_total,
                money_decimal_places,
            )?,
            tax_total: parse_figure("tax_total", record.tax_total, money_decimal_places)?,
            grand_total: parse_figure("grand_total", record.grand_total, money_decimal_places)?,
            comments: parse_optional_paragraph("comments", record.comments.as_deref())?,
        })
    }
}

impl SalesQuotation {
    pub fn render(&self, letterhead: &Letterhead) -> Result<Vec<u8>, LayoutProblem> {
        let mut builder = DocumentBuilder::new(
            &format!("{TITLE} {}", self.quotation_number.as_str()),
            Grid::A4_PORTRAIT,
        );
        let logo = builder.add_image(letterhead.logo())?;
        let reference_rows = self.reference_rows();
        let quotation_rows = self.quotation_rows();
        let grand_total_label = format!("TOTAL {}", self.currency.as_str());
        let total_rows = self.total_rows(&grand_total_label);
        let plan = PagePlan::new(
            rows_steps(reference_rows.len().max(quotation_rows.len())),
            self.closing_steps(total_rows.len()),
        );
        let pages = paginate(&self.lines, plan);
        let page_count = pages.len();
        for (page_index, page_lines) in pages.into_iter().enumerate() {
            let mut canvas = builder.blank_page();
            letterhead.draw(&mut canvas, &logo, TITLE);
            draw_details(&mut canvas, 0, plan.details_step, &reference_rows);
            draw_details(
                &mut canvas,
                RIGHT_HALF_FIRST_COLUMN,
                plan.details_step,
                &quotation_rows,
            );
            draw_party(
                &mut canvas,
                0,
                plan.parties_step,
                "BILL TO",
                Some(&self.bill_to),
            );
            draw_party(
                &mut canvas,
                RIGHT_HALF_FIRST_COLUMN,
                plan.parties_step,
                "SHIP TO",
                self.ship_to.as_ref(),
            );
            draw_table(&mut canvas, plan, page_lines);
            let page_number = page_index.saturating_add(1);
            if page_number == page_count {
                if let Some(comments) = &self.comments {
                    draw_comments(&mut canvas, plan.closing_step, comments);
                }
                draw_totals(&mut canvas, plan.closing_step, &total_rows);
            }
            draw_page_number(&mut canvas, page_number, page_count);
            builder.push_page(canvas);
        }
        builder.finish()
    }

    fn reference_rows(&self) -> Vec<DetailRow<'_>> {
        let fixed: [DetailRow<'_>; REFERENCE_ROWS] = [
            DetailRow {
                label: "PURCHASE ORDER NO.",
                value: self.purchase_order_number.as_ref().map(LineText::as_str),
            },
            DetailRow {
                label: "DATE REQUESTED",
                value: self.date_requested.as_ref().map(LineText::as_str),
            },
            DetailRow {
                label: "SALESPERSON",
                value: self.salesperson.as_ref().map(LineText::as_str),
            },
            DetailRow {
                label: "PAYMENT TERMS",
                value: self.payment_terms.as_ref().map(LineText::as_str),
            },
        ];
        fixed
            .into_iter()
            .chain(self.extra_details.iter().map(DetailField::row))
            .collect()
    }

    fn quotation_rows(&self) -> [DetailRow<'_>; 6] {
        [
            DetailRow {
                label: "QUOTATION NO.",
                value: Some(self.quotation_number.as_str()),
            },
            DetailRow {
                label: "CUSTOMER NO.",
                value: Some(self.customer_number.as_str()),
            },
            DetailRow {
                label: "QUOTATION DATE",
                value: Some(self.quotation_date.as_str()),
            },
            DetailRow {
                label: "VALID UNTIL",
                value: Some(self.valid_until.as_str()),
            },
            DetailRow {
                label: "CURRENCY",
                value: Some(self.currency.as_str()),
            },
            DetailRow {
                label: "BUYER",
                value: self.buyer.as_ref().map(LineText::as_str),
            },
        ]
    }

    fn closing_steps(&self, total_rows: usize) -> u16 {
        let comments_steps = self.comments.as_ref().map_or(0, |_| COMMENTS_STEPS);
        rows_steps(total_rows).max(comments_steps)
    }

    fn total_rows<'value>(&'value self, grand_total_label: &'value str) -> [TotalRow<'value>; 5] {
        [
            TotalRow {
                label: "SUBTOTAL",
                value: &self.subtotal,
                emphasised: false,
            },
            TotalRow {
                label: "DISCOUNT",
                value: &self.discount_total,
                emphasised: false,
            },
            TotalRow {
                label: "FREIGHT",
                value: &self.freight_total,
                emphasised: false,
            },
            TotalRow {
                label: "TAX",
                value: &self.tax_total,
                emphasised: false,
            },
            TotalRow {
                label: grand_total_label,
                value: &self.grand_total,
                emphasised: true,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use rust_decimal::Decimal;

    use super::{REFERENCE_ROWS, SalesQuotation, SalesQuotationRecord};
    use crate::page_plan::PagePlan;
    use crate::priced_lines::{PricedLineRecord, tallest_row_steps};
    use crate::problem::Reason;
    use crate::sections::{
        COMMENTS_STEPS, DetailFieldRecord, MAXIMUM_DETAIL_ROWS, PartyRecord, rows_steps,
    };

    const TOTAL_ROWS: usize = 5;

    fn record(extra_details: Vec<DetailFieldRecord>) -> SalesQuotationRecord {
        let date = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        SalesQuotationRecord {
            quotation_number: "100245".to_string(),
            customer_number: "C00123".to_string(),
            quotation_date: date,
            valid_until: date,
            currency: "GBP".to_string(),
            buyer: None,
            purchase_order_number: None,
            date_requested: None,
            salesperson: None,
            payment_terms: None,
            extra_details,
            bill_to: PartyRecord {
                name: "EXAMPLE CUSTOMER".to_string(),
                address_lines: Vec::new(),
            },
            ship_to: None,
            lines: vec![PricedLineRecord {
                item_code: "TILE-1".to_string(),
                description: "MARBLE TILE".to_string(),
                quantity: Decimal::ONE,
                unit_of_measure: None,
                unit_price: Decimal::ONE,
                line_total: Decimal::ONE,
            }],
            subtotal: Decimal::ONE,
            discount_total: Decimal::ZERO,
            freight_total: Decimal::ZERO,
            tax_total: Decimal::ZERO,
            grand_total: Decimal::ONE,
            comments: None,
        }
    }

    fn extras(count: usize) -> Vec<DetailFieldRecord> {
        (0..count)
            .map(|index| DetailFieldRecord {
                label: format!("EXTRA {index}"),
                value: "VALUE".to_string(),
            })
            .collect()
    }

    #[test]
    fn the_tallest_row_fits_the_last_page_of_the_fullest_quotation() {
        let fullest = PagePlan::new(
            rows_steps(usize::from(MAXIMUM_DETAIL_ROWS)),
            rows_steps(TOTAL_ROWS).max(COMMENTS_STEPS),
        );
        assert!(fullest.last_page_row_steps() >= tallest_row_steps());
    }

    #[test]
    fn extra_details_fill_the_reference_box_up_to_its_capacity() {
        let capacity = usize::from(MAXIMUM_DETAIL_ROWS) - REFERENCE_ROWS;
        let quotation = SalesQuotation::try_from(record(extras(capacity))).unwrap();
        quotation
            .render(&crate::letterhead::tests::letterhead())
            .unwrap();
    }

    #[test]
    fn extra_details_beyond_capacity_are_refused() {
        let capacity = usize::from(MAXIMUM_DETAIL_ROWS) - REFERENCE_ROWS;
        let problem = SalesQuotation::try_from(record(extras(capacity + 1))).unwrap_err();
        assert_eq!(problem.field, "extra_details");
        assert_eq!(
            problem.reason,
            Reason::TooManyRows {
                rows: usize::from(MAXIMUM_DETAIL_ROWS) + 1,
                maximum: usize::from(MAXIMUM_DETAIL_ROWS),
            }
        );
    }

    #[test]
    fn an_extra_detail_label_too_wide_for_its_cell_is_refused() {
        let wide = vec![DetailFieldRecord {
            label: "A LABEL FAR TOO WIDE FOR THE CELL".to_string(),
            value: "VALUE".to_string(),
        }];
        let problem = SalesQuotation::try_from(record(wide)).unwrap_err();
        assert_eq!(problem.field, "extra_details[0].label");
    }
}
