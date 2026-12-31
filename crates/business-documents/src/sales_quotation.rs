use chrono::{DateTime, NaiveDate, Utc};
use document_layout::LayoutProblem;

use crate::letterhead::Letterhead;
use crate::page::Orientation;
use crate::priced_document::{BILL_TO, DocumentRows, PricedDocument, SHIP_TO, SharedRecord};
use crate::priced_items::{PricedItemsRecord, PricedLine};
use crate::problem::DocumentProblem;
use crate::renderer::Description;
use crate::sections::{
    DetailFieldRecord, DetailRow, DetailValue, PartyRecord, RowKey, WrappedDetailValue,
};

const TITLE: &str = "SALES QUOTATION";
const ORIENTATION: Orientation = Orientation::Landscape;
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
    pub generated_at: DateTime<Utc>,
    pub source_reference: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SalesQuotation {
    shared: PricedDocument,
    quotation_number: DetailValue,
    customer_number: DetailValue,
    quotation_date: DetailValue,
    valid_until: DetailValue,
    buyer: Option<WrappedDetailValue>,
    purchase_order_number: Option<WrappedDetailValue>,
    date_requested: Option<DetailValue>,
    salesperson: Option<WrappedDetailValue>,
    payment_terms: Option<WrappedDetailValue>,
}

impl SalesQuotation {
    pub fn parse(
        record: &SalesQuotationRecord,
        letterhead: Letterhead,
    ) -> Result<Self, DocumentProblem> {
        Self::parse_in(record, letterhead, ORIENTATION)
    }

    pub(crate) fn parse_in(
        record: &SalesQuotationRecord,
        letterhead: Letterhead,
        orientation: Orientation,
    ) -> Result<Self, DocumentProblem> {
        let shared = PricedDocument::parse::<REFERENCE_ROWS>(
            SharedRecord {
                generated_at: record.generated_at,
                source_reference: record.source_reference.as_deref(),
                extra_details: &record.extra_details,
                parties: vec![
                    (BILL_TO, Some(&record.bill_to)),
                    (SHIP_TO, record.ship_to.as_ref()),
                ],
                items: &record.items,
                comments: record.comments.as_deref(),
            },
            letterhead,
            orientation,
        )?;
        let references = shared.reference_values();
        let document = shared.document_values();
        let parsed = Self {
            quotation_number: document.text("quotation_number", &record.quotation_number)?,
            customer_number: document.text("customer_number", &record.customer_number)?,
            quotation_date: document.date("quotation_date", record.quotation_date)?,
            valid_until: document.date("valid_until", record.valid_until)?,
            buyer: document.optional_wrapped_text("buyer", record.buyer.as_deref())?,
            purchase_order_number: references.optional_wrapped_text(
                "purchase_order_number",
                record.purchase_order_number.as_deref(),
            )?,
            date_requested: references.optional_date("date_requested", record.date_requested)?,
            salesperson: references
                .optional_wrapped_text("salesperson", record.salesperson.as_deref())?,
            payment_terms: references
                .optional_wrapped_text("payment_terms", record.payment_terms.as_deref())?,
            shared,
        };
        parsed.description().refuse_overfull_boxes()?;
        Ok(parsed)
    }

    pub fn render(&self) -> Result<Vec<u8>, LayoutProblem> {
        self.description().render()
    }

    pub(crate) fn description(&self) -> Description<'_, PricedLine> {
        self.shared.description(DocumentRows::<REFERENCE_ROWS> {
            title: TITLE,
            number: self.quotation_number.as_str(),
            references: [
                DetailRow::optional(
                    "purchase_order_number",
                    "PO NO.",
                    self.purchase_order_number.as_ref(),
                ),
                DetailRow::optional("date_requested", "REQUESTED", self.date_requested.as_ref()),
                DetailRow::optional("salesperson", "SALES REP", self.salesperson.as_ref()),
                DetailRow::optional("payment_terms", "TERMS", self.payment_terms.as_ref()),
            ],
            document: vec![
                DetailRow::given("customer_number", "CUSTOMER", &self.customer_number),
                DetailRow::given("quotation_date", "DATE", &self.quotation_date),
                DetailRow::given("valid_until", "VALID TO", &self.valid_until),
                DetailRow {
                    key: RowKey::Named("currency"),
                    label: "CURRENCY",
                    value: vec![self.shared.currency()],
                },
                DetailRow::optional("buyer", "BUYER", self.buyer.as_ref()),
            ],
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use chrono::NaiveDate;
    use rust_decimal::Decimal;

    use super::{ORIENTATION, REFERENCE_ROWS, SalesQuotation, SalesQuotationRecord};
    use crate::letterhead::tests::{letterhead, letterhead_on};
    use crate::page::{Orientation, Page, Paper};
    use crate::priced_items::{PricedItemsRecord, PricedLineRecord, tallest_row_steps};
    use crate::problem::Reason;
    use crate::sections::{DetailFieldRecord, PartyRecord};

    pub(crate) const EVERY_PAPER: [Paper; 2] = [Paper::A4, Paper::UsLetter];
    pub(crate) const EVERY_ORIENTATION: [Orientation; 2] =
        [Orientation::Portrait, Orientation::Landscape];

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
            generated_at: NaiveDate::from_ymd_opt(2026, 12, 22)
                .unwrap()
                .and_hms_opt(14, 5, 0)
                .unwrap()
                .and_utc(),
            source_reference: None,
            bill_to: party(),
            ship_to: None,
            items: items(),
            comments: None,
        }
    }

    fn capacity(paper: Paper, orientation: Orientation) -> usize {
        usize::from(Page::new(paper, orientation).maximum_detail_rows)
            .saturating_sub(REFERENCE_ROWS)
    }

    #[test]
    fn the_tallest_row_fits_the_last_page_of_the_fullest_quotation_on_every_page() {
        for paper in EVERY_PAPER {
            for orientation in EVERY_ORIENTATION {
                let mut fullest = record(extras(capacity(paper, orientation)));
                fullest.comments = Some("COMMENTS".to_string());
                fullest.ship_to = Some(party());
                let quotation =
                    SalesQuotation::parse_in(&fullest, letterhead_on(paper), orientation).unwrap();
                let plan = quotation.description().plan();
                assert!(
                    plan.last_page_row_steps() >= tallest_row_steps(),
                    "{orientation:?} on {paper:?} leaves {} steps",
                    plan.last_page_row_steps()
                );
            }
        }
    }

    #[test]
    fn extra_details_fill_the_reference_box_up_to_its_capacity() {
        let full = record(extras(capacity(Paper::A4, ORIENTATION)));
        SalesQuotation::parse(&full, letterhead())
            .unwrap()
            .render()
            .unwrap();
    }

    #[test]
    fn extra_details_beyond_capacity_are_refused() {
        let maximum = capacity(Paper::A4, ORIENTATION) + REFERENCE_ROWS;
        let crowded = record(extras(capacity(Paper::A4, ORIENTATION) + 1));
        let problem = SalesQuotation::parse(&crowded, letterhead()).unwrap_err();
        assert_eq!(problem.field, "extra_details");
        assert_eq!(
            problem.reason,
            Reason::TooManyRows {
                rows: maximum + 1,
                maximum,
            }
        );
    }

    #[test]
    fn an_extra_detail_label_too_wide_for_its_cell_is_refused() {
        let wide = vec![DetailFieldRecord {
            label: "A LABEL FAR TOO WIDE FOR THE CELL".to_string(),
            value: "VALUE".to_string(),
        }];
        let problem = SalesQuotation::parse(&record(wide), letterhead()).unwrap_err();
        assert_eq!(problem.field, "extra_details[0].label");
    }

    #[test]
    fn a_reference_box_value_of_twenty_characters_stays_on_one_line() {
        for paper in EVERY_PAPER {
            let mut long = record(Vec::new());
            long.purchase_order_number = Some("ABB20260000000101234".to_string());
            let quotation = SalesQuotation::parse(&long, letterhead_on(paper)).unwrap();
            let number = quotation.purchase_order_number.unwrap();
            assert_eq!(number.lines(), ["ABB20260000000101234"], "{paper:?}");
        }
    }

    #[test]
    fn several_purchase_orders_wrap_between_numbers() {
        let mut several = record(Vec::new());
        several.purchase_order_number = Some("47396; 48012; 48013; 48032.".to_string());
        let quotation = SalesQuotation::parse(&several, letterhead()).unwrap();
        let numbers = quotation.purchase_order_number.unwrap();
        assert_eq!(numbers.lines(), ["47396; 48012; 48013;", "48032."]);
    }

    #[test]
    fn a_number_too_long_for_one_line_is_refused_not_split() {
        let mut unbroken = record(Vec::new());
        unbroken.purchase_order_number = Some("ABB202600000001012345".to_string());
        let problem = SalesQuotation::parse(&unbroken, letterhead()).unwrap_err();
        assert_eq!(problem.field, "purchase_order_number");
    }

    fn wrapped_to_three_lines() -> Option<String> {
        Some("TWELVE LETTERS TWELVE LETTERS TWELVE LETTERS".to_string())
    }

    #[test]
    fn a_reference_box_filled_by_wrapped_values_leaves_room_for_the_tallest_row() {
        for paper in EVERY_PAPER {
            let mut full = record(Vec::new());
            full.purchase_order_number = wrapped_to_three_lines();
            full.salesperson = wrapped_to_three_lines();
            full.buyer = Some("MARIA FERNANDA GONZALEZ".to_string());
            full.comments = Some("COMMENTS".to_string());
            let quotation = SalesQuotation::parse(&full, letterhead_on(paper)).unwrap();
            let plan = quotation.description().plan();
            assert!(
                plan.last_page_row_steps() >= tallest_row_steps(),
                "{paper:?}"
            );
            quotation.render().unwrap();
        }
    }

    #[test]
    fn wrapped_values_that_overfill_the_reference_box_are_refused() {
        let mut overfull = record(Vec::new());
        overfull.purchase_order_number = wrapped_to_three_lines();
        overfull.salesperson = wrapped_to_three_lines();
        overfull.payment_terms = wrapped_to_three_lines();
        let problem = SalesQuotation::parse(&overfull, letterhead()).unwrap_err();
        assert_eq!(problem.field, "references");
        assert_eq!(
            problem.reason,
            Reason::TooManyRows {
                rows: 10,
                maximum: 8
            }
        );
    }

    #[test]
    fn a_problem_in_the_items_names_its_full_path() {
        let mut bad = record(Vec::new());
        bad.items.lines[0].item_code = "AN ITEM CODE TOO LONG".to_string();
        let problem = SalesQuotation::parse(&bad, letterhead()).unwrap_err();
        assert_eq!(problem.field, "items.lines[0].item_code");
    }

    #[test]
    fn comments_with_more_lines_than_the_box_holds_are_refused() {
        let mut crowded = record(Vec::new());
        crowded.comments = Some("ONE\nTWO\nTHREE\nFOUR\nFIVE\nSIX\nSEVEN\nEIGHT".to_string());
        let problem = SalesQuotation::parse(&crowded, letterhead()).unwrap_err();
        assert_eq!(problem.field, "comments");
    }
}
