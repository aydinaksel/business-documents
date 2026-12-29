use chrono::NaiveDate;
use document_layout::LayoutProblem;

use crate::letterhead::Letterhead;
use crate::page::Page;
use crate::priced_items::{PortraitPricedItems, PortraitPricedLine, PricedItemsRecord};
use crate::problem::{
    DocumentProblem, parse_date, parse_line, parse_optional_line, parse_optional_paragraph,
};
use crate::renderer::{Closing, Description, Panel, PartyBox};
use crate::sections::{
    DetailBox, DetailField, DetailFieldRecord, DetailRow, DetailValue, Party, PartyRecord,
    PortraitComments, RowKey, parse_extra_details, rows_with_extras,
};

const TITLE: &str = "SALES ORDER";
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SalesOrder {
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
    items: PortraitPricedItems,
    comments: Option<PortraitComments>,
}

impl TryFrom<SalesOrderRecord> for SalesOrder {
    type Error = DocumentProblem;

    fn try_from(record: SalesOrderRecord) -> Result<Self, Self::Error> {
        Ok(Self {
            order_number: parse_line("order_number", &record.order_number)?,
            customer_number: parse_line("customer_number", &record.customer_number)?,
            order_date: parse_date("order_date", record.order_date)?,
            delivery_date: parse_date("delivery_date", record.delivery_date)?,
            buyer: parse_optional_line("buyer", record.buyer.as_deref())?,
            purchase_order_number: parse_optional_line(
                "purchase_order_number",
                record.purchase_order_number.as_deref(),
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
            items: PortraitPricedItems::parse("items", &record.items)?,
            comments: parse_optional_paragraph("comments", record.comments.as_deref())?,
        })
    }
}

impl SalesOrder {
    pub fn render(&self, letterhead: &Letterhead) -> Result<Vec<u8>, LayoutProblem> {
        self.description().render(letterhead)
    }

    pub(crate) fn description(&self) -> Description<'_, PortraitPricedLine> {
        Description {
            page: Page::A4_PORTRAIT,
            title: TITLE,
            number: self.order_number.as_str(),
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
                            DetailRow::given("order_number", "SALES ORDER NO.", &self.order_number),
                            DetailRow::given(
                                "customer_number",
                                "CUSTOMER NO.",
                                &self.customer_number,
                            ),
                            DetailRow::given("order_date", "ORDER DATE", &self.order_date),
                            DetailRow::given("delivery_date", "DELIVERY DATE", &self.delivery_date),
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
mod tests {
    use chrono::NaiveDate;

    use super::{REFERENCE_ROWS, SalesOrder, SalesOrderRecord};
    use crate::letterhead::tests::letterhead;
    use crate::priced_items::tallest_row_steps;
    use crate::sales_quotation::tests::{extras, items, party};
    use crate::sections::MAXIMUM_DETAIL_ROWS;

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
            ship_to: None,
            items: items(),
            comments: Some("COMMENTS".to_string()),
        }
    }

    #[test]
    fn a_sales_order_renders() {
        let order = SalesOrder::try_from(record()).unwrap();
        order.render(&letterhead()).unwrap();
    }

    #[test]
    fn the_tallest_row_fits_the_last_page_of_the_fullest_sales_order() {
        let mut fullest = record();
        fullest.extra_details = extras(usize::from(MAXIMUM_DETAIL_ROWS) - REFERENCE_ROWS);
        let order = SalesOrder::try_from(fullest).unwrap();
        assert!(order.description().plan().last_page_row_steps() >= tallest_row_steps());
    }
}
