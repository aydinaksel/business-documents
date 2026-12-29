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
}

#[derive(Clone, Debug)]
pub struct SalesOrder {
    letterhead: Letterhead,
    orientation: Orientation,
    page: Page,
    order_number: DetailValue,
    customer_number: DetailValue,
    order_date: DetailValue,
    delivery_date: DetailValue,
    buyer: Option<DetailValue>,
    purchase_order_number: Option<DetailValue>,
    salesperson: Option<DetailValue>,
    payment_terms: Option<DetailValue>,
    extra_details: Vec<DetailField>,
    bill_to: Party,
    ship_to: Option<Party>,
    items: PricedItems,
    comments: Option<FittedParagraph>,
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
        let page = Page::new(letterhead.paper(), orientation);
        let values = DetailValues::for_page(page);
        Ok(Self {
            order_number: values.text("order_number", &record.order_number)?,
            customer_number: values.text("customer_number", &record.customer_number)?,
            order_date: values.date("order_date", record.order_date)?,
            delivery_date: values.date("delivery_date", record.delivery_date)?,
            buyer: values.optional_text("buyer", record.buyer.as_deref())?,
            purchase_order_number: values.optional_text(
                "purchase_order_number",
                record.purchase_order_number.as_deref(),
            )?,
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
                DetailRow::given("order_number", "SALES ORDER NO.", &self.order_number),
                DetailRow::given("customer_number", "CUSTOMER NO.", &self.customer_number),
                DetailRow::given("order_date", "ORDER DATE", &self.order_date),
                DetailRow::given("delivery_date", "DELIVERY DATE", &self.delivery_date),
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
            number: self.order_number.as_str(),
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
