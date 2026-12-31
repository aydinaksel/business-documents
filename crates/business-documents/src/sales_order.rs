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

const TITLE: &str = "SALES ORDER";
const ORIENTATION: Orientation = Orientation::Landscape;
const REFERENCE_ROWS: usize = 3;

#[derive(Clone, Debug)]
pub struct SalesOrderRecord {
    pub order_number: String,
    pub customer_number: String,
    pub order_date: NaiveDate,
    pub delivery_date: NaiveDate,
    pub buyer: Option<String>,
    pub purchase_order_number: Option<String>,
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
pub struct SalesOrder {
    shared: PricedDocument,
    order_number: DetailValue,
    customer_number: DetailValue,
    order_date: DetailValue,
    delivery_date: DetailValue,
    buyer: Option<WrappedDetailValue>,
    purchase_order_number: Option<WrappedDetailValue>,
    salesperson: Option<WrappedDetailValue>,
    payment_terms: Option<WrappedDetailValue>,
}

impl SalesOrder {
    pub fn parse(
        record: &SalesOrderRecord,
        letterhead: Letterhead,
    ) -> Result<Self, DocumentProblem> {
        Self::parse_in(record, letterhead, ORIENTATION)
    }

    pub(crate) fn parse_in(
        record: &SalesOrderRecord,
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
            order_number: document.text("order_number", &record.order_number)?,
            customer_number: document.text("customer_number", &record.customer_number)?,
            order_date: document.date("order_date", record.order_date)?,
            delivery_date: document.date("delivery_date", record.delivery_date)?,
            buyer: document.optional_wrapped_text("buyer", record.buyer.as_deref())?,
            purchase_order_number: references.optional_wrapped_text(
                "purchase_order_number",
                record.purchase_order_number.as_deref(),
            )?,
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
            number: self.order_number.as_str(),
            references: [
                DetailRow::optional(
                    "purchase_order_number",
                    "PO NO.",
                    self.purchase_order_number.as_ref(),
                ),
                DetailRow::optional("salesperson", "SALES REP", self.salesperson.as_ref()),
                DetailRow::optional("payment_terms", "TERMS", self.payment_terms.as_ref()),
            ],
            document: vec![
                DetailRow::given("customer_number", "CUSTOMER", &self.customer_number),
                DetailRow::given("order_date", "DATE", &self.order_date),
                DetailRow::given("delivery_date", "DELIVERY", &self.delivery_date),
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
mod tests {
    use chrono::NaiveDate;

    use super::{REFERENCE_ROWS, SalesOrder, SalesOrderRecord};
    use crate::letterhead::tests::{letterhead, letterhead_on};
    use crate::page::Page;
    use crate::priced_items::tallest_row_steps;
    use crate::sales_quotation::tests::{EVERY_ORIENTATION, EVERY_PAPER, extras, items, party};

    fn record() -> SalesOrderRecord {
        let date = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        SalesOrderRecord {
            order_number: "200318".to_string(),
            customer_number: "C00123".to_string(),
            order_date: date,
            delivery_date: date,
            buyer: None,
            purchase_order_number: None,
            salesperson: None,
            payment_terms: None,
            extra_details: Vec::new(),
            generated_at: NaiveDate::from_ymd_opt(2026, 12, 22)
                .unwrap()
                .and_hms_opt(14, 5, 0)
                .unwrap()
                .and_utc(),
            source_reference: None,
            bill_to: party(),
            ship_to: Some(party()),
            items: items(),
            comments: Some("COMMENTS".to_string()),
        }
    }

    #[test]
    fn a_sales_order_renders() {
        SalesOrder::parse(&record(), letterhead())
            .unwrap()
            .render()
            .unwrap();
    }

    #[test]
    fn the_tallest_row_fits_the_last_page_of_the_fullest_sales_order_on_every_page() {
        for paper in EVERY_PAPER {
            for orientation in EVERY_ORIENTATION {
                let page = Page::new(paper, orientation);
                let mut fullest = record();
                fullest.extra_details =
                    extras(usize::from(page.maximum_detail_rows).saturating_sub(REFERENCE_ROWS));
                let order =
                    SalesOrder::parse_in(&fullest, letterhead_on(paper), orientation).unwrap();
                assert!(
                    order.description().plan().last_page_row_steps() >= tallest_row_steps(),
                    "{orientation:?} on {paper:?}"
                );
            }
        }
    }
}
