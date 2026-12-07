use chrono::NaiveDate;
use document_layout::{DocumentBuilder, Grid, LayoutProblem, LineText};
use rust_decimal::Decimal;
use standard_values::CurrencyCode;

use crate::formatting::format_date;
use crate::letterhead::Letterhead;
use crate::priced_lines::{PricedLine, PricedLineRecord, draw_table, paginate, parse_lines};
use crate::problem::{
    DocumentProblem, Reason, parse_line, parse_optional_line, parse_optional_paragraph,
};
use crate::sections::{
    Comments, DetailRow, DetailValue, Figure, Party, PartyRecord, TotalRow, draw_comments,
    draw_details, draw_page_number, draw_party, draw_totals, parse_figure,
};
use crate::style::RIGHT_HALF_FIRST_COLUMN;

const TITLE: &str = "SALES QUOTATION";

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
        let pages = paginate(&self.lines);
        let page_count = pages.len();
        for (page_index, page_lines) in pages.into_iter().enumerate() {
            let mut canvas = builder.blank_page();
            letterhead.draw(&mut canvas, &logo, TITLE);
            draw_details(&mut canvas, 0, &self.reference_rows());
            draw_details(&mut canvas, RIGHT_HALF_FIRST_COLUMN, &self.quotation_rows());
            draw_party(&mut canvas, 0, "BILL TO", Some(&self.bill_to));
            draw_party(
                &mut canvas,
                RIGHT_HALF_FIRST_COLUMN,
                "SHIP TO",
                self.ship_to.as_ref(),
            );
            draw_table(&mut canvas, page_lines);
            let page_number = page_index.saturating_add(1);
            if page_number == page_count {
                self.draw_closing(&mut canvas);
            }
            draw_page_number(&mut canvas, page_number, page_count);
            builder.push_page(canvas);
        }
        builder.finish()
    }

    fn reference_rows(&self) -> [DetailRow<'_>; 4] {
        [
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
        ]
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

    fn draw_closing(&self, canvas: &mut document_layout::Canvas) {
        if let Some(comments) = &self.comments {
            draw_comments(canvas, comments);
        }
        let grand_total_label = format!("TOTAL {}", self.currency.as_str());
        draw_totals(
            canvas,
            &[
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
                    label: &grand_total_label,
                    value: &self.grand_total,
                    emphasised: true,
                },
            ],
        );
    }
}
