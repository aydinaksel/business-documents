use chrono::NaiveDate;
use document_layout::{FittedParagraph, LayoutProblem};

use crate::letterhead::Letterhead;
use crate::page::{Orientation, Page};
use crate::priced_items::{PricedItems, PricedItemsRecord, PricedLine};
use crate::problem::DocumentProblem;
use crate::renderer::{Closing, Description, Panel, PartyBox};
use crate::sections::{
    DetailBox, DetailField, DetailFieldRecord, DetailRow, DetailValue, DetailValues, Party,
    PartyRecord, RowKey, parse_comments, parse_extra_details, rows_with_extras,
};

const TITLE: &str = "SALES QUOTATION";
const ORIENTATION: Orientation = Orientation::Portrait;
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

#[derive(Clone, Debug)]
pub struct SalesQuotation {
    letterhead: Letterhead,
    orientation: Orientation,
    page: Page,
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
    items: PricedItems,
    comments: Option<FittedParagraph>,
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
        let page = Page::new(letterhead.paper(), orientation);
        let values = DetailValues::for_page(page);
        Ok(Self {
            quotation_number: values.text("quotation_number", &record.quotation_number)?,
            customer_number: values.text("customer_number", &record.customer_number)?,
            quotation_date: values.date("quotation_date", record.quotation_date)?,
            valid_until: values.date("valid_until", record.valid_until)?,
            buyer: values.optional_text("buyer", record.buyer.as_deref())?,
            purchase_order_number: values.optional_text(
                "purchase_order_number",
                record.purchase_order_number.as_deref(),
            )?,
            date_requested: values.optional_date("date_requested", record.date_requested)?,
            salesperson: values.optional_text("salesperson", record.salesperson.as_deref())?,
            payment_terms: values
                .optional_text("payment_terms", record.payment_terms.as_deref())?,
            extra_details: parse_extra_details(
                "extra_details",
                &record.extra_details,
                REFERENCE_ROWS,
                page,
            )?,
            bill_to: Party::parse("bill_to", &record.bill_to, page)?,
            ship_to: record
                .ship_to
                .as_ref()
                .map(|ship_to| Party::parse("ship_to", ship_to, page))
                .transpose()?,
            items: PricedItems::parse("items", &record.items, page)?,
            comments: parse_comments("comments", record.comments.as_deref(), page)?,
            letterhead,
            orientation,
            page,
        })
    }

    pub fn render(&self) -> Result<Vec<u8>, LayoutProblem> {
        self.description().render()
    }

    pub(crate) fn description(&self) -> Description<'_, PricedLine> {
        let references = Panel::Details(DetailBox {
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
                    DetailRow::optional("salesperson", "SALESPERSON", self.salesperson.as_ref()),
                    DetailRow::optional(
                        "payment_terms",
                        "PAYMENT TERMS",
                        self.payment_terms.as_ref(),
                    ),
                ],
                &self.extra_details,
            ),
        });
        let document = Panel::Details(DetailBox {
            key: "document",
            rows: vec![
                DetailRow::given("quotation_number", "QUOTATION NO.", &self.quotation_number),
                DetailRow::given("customer_number", "CUSTOMER NO.", &self.customer_number),
                DetailRow::given("quotation_date", "QUOTATION DATE", &self.quotation_date),
                DetailRow::given("valid_until", "VALID UNTIL", &self.valid_until),
                DetailRow {
                    key: RowKey::Named("currency"),
                    label: "CURRENCY",
                    value: Some(self.items.currency()),
                },
                DetailRow::optional("buyer", "BUYER", self.buyer.as_ref()),
            ],
        });
        let bill_to = Panel::Party(PartyBox {
            key: "bill_to",
            heading: "BILL TO",
            party: Some(&self.bill_to),
        });
        let ship_to = Panel::Party(PartyBox {
            key: "ship_to",
            heading: "SHIP TO",
            party: self.ship_to.as_ref(),
        });
        let header = match self.orientation {
            Orientation::Portrait => vec![vec![references, document], vec![bill_to, ship_to]],
            Orientation::Landscape => {
                vec![vec![
                    references,
                    document,
                    Panel::Stack(vec![bill_to, ship_to]),
                ]]
            }
        };
        Description {
            page: self.page,
            letterhead: &self.letterhead,
            title: TITLE,
            number: self.quotation_number.as_str(),
            header,
            lines: self.items.lines(),
            closing: Closing {
                comments: self.comments.as_ref().map(FittedParagraph::lines),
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
        let full = record(extras(capacity(Paper::A4, Orientation::Portrait)));
        SalesQuotation::parse(&full, letterhead())
            .unwrap()
            .render()
            .unwrap();
    }

    #[test]
    fn extra_details_beyond_capacity_are_refused() {
        let maximum = capacity(Paper::A4, Orientation::Portrait) + REFERENCE_ROWS;
        let crowded = record(extras(capacity(Paper::A4, Orientation::Portrait) + 1));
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
    fn a_problem_in_the_items_names_its_full_path() {
        let mut bad = record(Vec::new());
        bad.items.lines[0].item_code = "AN ITEM CODE TOO LONG".to_string();
        let problem = SalesQuotation::parse(&bad, letterhead()).unwrap_err();
        assert_eq!(problem.field, "items.lines[0].item_code");
    }

    #[test]
    fn comments_with_more_lines_than_the_box_holds_are_refused() {
        let mut crowded = record(Vec::new());
        crowded.comments = Some("ONE\nTWO\nTHREE\nFOUR\nFIVE\nSIX".to_string());
        let problem = SalesQuotation::parse(&crowded, letterhead()).unwrap_err();
        assert_eq!(problem.field, "comments");
    }
}
