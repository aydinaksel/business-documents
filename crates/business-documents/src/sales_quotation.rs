use chrono::NaiveDate;
use document_layout::LayoutProblem;

use crate::letterhead::Letterhead;
use crate::page::Page;
use crate::priced_items::{PortraitPricedItems, PortraitPricedLine, PricedItemsRecord};
use crate::problem::{
    DocumentProblem, parse_date, parse_line, parse_optional_date, parse_optional_line,
    parse_optional_paragraph,
};
use crate::renderer::{Closing, Description, Panel, PartyBox};
use crate::sections::{
    DetailBox, DetailField, DetailFieldRecord, DetailRow, DetailValue, Party, PartyRecord,
    PortraitComments, RowKey, parse_extra_details, rows_with_extras,
};

const TITLE: &str = "SALES QUOTATION";
const REFERENCE_ROWS: usize = 4;

#[derive(Clone, Debug)]
pub struct SalesQuotationRecord {
    pub quotation_number: String,
    pub customer_number: String,
    pub quotation_date: NaiveDate,
    pub valid_until: NaiveDate,
    pub buyer: Option<String>,
    pub purchase_order_number: Option<String>,
    pub date_requested: Option<NaiveDate>,
    pub salesperson: Option<String>,
    pub payment_terms: Option<String>,
    pub extra_details: Vec<DetailFieldRecord>,
    pub bill_to: PartyRecord,
    pub ship_to: Option<PartyRecord>,
    pub items: PricedItemsRecord,
    pub comments: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SalesQuotation {
    quotation_number: DetailValue,
    customer_number: DetailValue,
    quotation_date: DetailValue,
    valid_until: DetailValue,
    buyer: Option<DetailValue>,
    purchase_order_number: Option<DetailValue>,
    date_requested: Option<DetailValue>,
    salesperson: Option<DetailValue>,
    payment_terms: Option<DetailValue>,
    extra_details: Vec<DetailField>,
    bill_to: Party,
    ship_to: Option<Party>,
    items: PortraitPricedItems,
    comments: Option<PortraitComments>,
}

impl TryFrom<SalesQuotationRecord> for SalesQuotation {
    type Error = DocumentProblem;

    fn try_from(record: SalesQuotationRecord) -> Result<Self, Self::Error> {
        Ok(Self {
            quotation_number: parse_line("quotation_number", &record.quotation_number)?,
            customer_number: parse_line("customer_number", &record.customer_number)?,
            quotation_date: parse_date("quotation_date", record.quotation_date)?,
            valid_until: parse_date("valid_until", record.valid_until)?,
            buyer: parse_optional_line("buyer", record.buyer.as_deref())?,
            purchase_order_number: parse_optional_line(
                "purchase_order_number",
                record.purchase_order_number.as_deref(),
            )?,
            date_requested: parse_optional_date("date_requested", record.date_requested)?,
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
            items: PortraitPricedItems::parse("items", &record.items)?,
            comments: parse_optional_paragraph("comments", record.comments.as_deref())?,
        })
    }
}

impl SalesQuotation {
    pub fn render(&self, letterhead: &Letterhead) -> Result<Vec<u8>, LayoutProblem> {
        self.description().render(letterhead)
    }

    pub(crate) fn description(&self) -> Description<'_, PortraitPricedLine> {
        Description {
            page: Page::A4_PORTRAIT,
            title: TITLE,
            number: self.quotation_number.as_str(),
            header: vec![
                vec![
                    Panel::Details(DetailBox {
                        key: "references",
                        rows: rows_with_extras::<REFERENCE_ROWS>(
                            [
                                DetailRow::optional(
                                    "purchase_order_number",
                                    "PURCHASE ORDER NO.",
                                    self.purchase_order_number.as_ref(),
                                ),
                                DetailRow::optional(
                                    "date_requested",
                                    "DATE REQUESTED",
                                    self.date_requested.as_ref(),
                                ),
                                DetailRow::optional(
                                    "salesperson",
                                    "SALESPERSON",
                                    self.salesperson.as_ref(),
                                ),
                                DetailRow::optional(
                                    "payment_terms",
                                    "PAYMENT TERMS",
                                    self.payment_terms.as_ref(),
                                ),
                            ],
                            &self.extra_details,
                        ),
                    }),
                    Panel::Details(DetailBox {
                        key: "document",
                        rows: vec![
                            DetailRow::given(
                                "quotation_number",
                                "QUOTATION NO.",
                                &self.quotation_number,
                            ),
                            DetailRow::given(
                                "customer_number",
                                "CUSTOMER NO.",
                                &self.customer_number,
                            ),
                            DetailRow::given(
                                "quotation_date",
                                "QUOTATION DATE",
                                &self.quotation_date,
                            ),
                            DetailRow::given("valid_until", "VALID UNTIL", &self.valid_until),
                            DetailRow {
                                key: RowKey::Named("currency"),
                                label: "CURRENCY",
                                value: Some(self.items.currency()),
                            },
                            DetailRow::optional("buyer", "BUYER", self.buyer.as_ref()),
                        ],
                    }),
                ],
                vec![
                    Panel::Party(PartyBox {
                        key: "bill_to",
                        heading: "BILL TO",
                        party: Some(&self.bill_to),
                    }),
                    Panel::Party(PartyBox {
                        key: "ship_to",
                        heading: "SHIP TO",
                        party: self.ship_to.as_ref(),
                    }),
                ],
            ],
            lines: self.items.lines(),
            closing: Closing {
                comments: self.comments.as_ref().map(|comments| comments.lines()),
                totals: self.items.total_rows().into(),
            },
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use chrono::NaiveDate;
    use rust_decimal::Decimal;

    use super::{REFERENCE_ROWS, SalesQuotation, SalesQuotationRecord};
    use crate::letterhead::tests::letterhead;
    use crate::priced_items::{PricedItemsRecord, PricedLineRecord, tallest_row_steps};
    use crate::problem::Reason;
    use crate::sections::{DetailFieldRecord, MAXIMUM_DETAIL_ROWS, PartyRecord};

    pub(crate) fn items() -> PricedItemsRecord {
        PricedItemsRecord {
            currency: "GBP".to_string(),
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
        }
    }

    pub(crate) fn party() -> PartyRecord {
        PartyRecord {
            name: "EXAMPLE CUSTOMER".to_string(),
            address_lines: Vec::new(),
        }
    }

    pub(crate) fn extras(count: usize) -> Vec<DetailFieldRecord> {
        (0..count)
            .map(|index| DetailFieldRecord {
                label: format!("EXTRA {index}"),
                value: "VALUE".to_string(),
            })
            .collect()
    }

    fn record(extra_details: Vec<DetailFieldRecord>) -> SalesQuotationRecord {
        let date = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        SalesQuotationRecord {
            quotation_number: "100245".to_string(),
            customer_number: "C00123".to_string(),
            quotation_date: date,
            valid_until: date,
            buyer: None,
            purchase_order_number: None,
            date_requested: None,
            salesperson: None,
            payment_terms: None,
            extra_details,
            bill_to: party(),
            ship_to: None,
            items: items(),
            comments: None,
        }
    }

    fn capacity() -> usize {
        usize::from(MAXIMUM_DETAIL_ROWS).saturating_sub(REFERENCE_ROWS)
    }

    #[test]
    fn the_tallest_row_fits_the_last_page_of_the_fullest_quotation() {
        let mut fullest = record(extras(capacity()));
        fullest.comments = Some("COMMENTS".to_string());
        let quotation = SalesQuotation::try_from(fullest).unwrap();
        assert!(quotation.description().plan().last_page_row_steps() >= tallest_row_steps());
    }

    #[test]
    fn extra_details_fill_the_reference_box_up_to_its_capacity() {
        let quotation = SalesQuotation::try_from(record(extras(capacity()))).unwrap();
        quotation.render(&letterhead()).unwrap();
    }

    #[test]
    fn extra_details_beyond_capacity_are_refused() {
        let problem = SalesQuotation::try_from(record(extras(capacity() + 1))).unwrap_err();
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

    #[test]
    fn a_problem_in_the_items_names_its_full_path() {
        let mut bad = record(Vec::new());
        bad.items.lines[0].item_code = "AN ITEM CODE TOO LONG".to_string();
        let problem = SalesQuotation::try_from(bad).unwrap_err();
        assert_eq!(problem.field, "items.lines[0].item_code");
    }
}
