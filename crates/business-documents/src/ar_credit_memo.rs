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

const TITLE: &str = "CREDIT MEMO";
const ORIENTATION: Orientation = Orientation::Landscape;
const REFERENCE_ROWS: usize = 4;

#[derive(Clone, Debug)]
pub struct ArCreditMemoRecord {
    pub credit_memo_number: String,
    pub customer_number: String,
    pub credit_memo_date: NaiveDate,
    pub purchase_order_number: Option<String>,
    pub salesperson: Option<String>,
    pub payment_terms: Option<String>,
    pub invoice_number: Option<String>,
    pub extra_details: Vec<DetailFieldRecord>,
    pub bill_to: PartyRecord,
    pub ship_to: Option<PartyRecord>,
    pub items: PricedItemsRecord,
    pub comments: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub source_reference: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ArCreditMemo {
    shared: PricedDocument,
    credit_memo_number: DetailValue,
    customer_number: DetailValue,
    credit_memo_date: DetailValue,
    purchase_order_number: Option<WrappedDetailValue>,
    salesperson: Option<WrappedDetailValue>,
    payment_terms: Option<WrappedDetailValue>,
    invoice_number: Option<WrappedDetailValue>,
}

impl ArCreditMemo {
    pub fn parse(
        record: &ArCreditMemoRecord,
        letterhead: Letterhead,
    ) -> Result<Self, DocumentProblem> {
        Self::parse_in(record, letterhead, ORIENTATION)
    }

    pub(crate) fn parse_in(
        record: &ArCreditMemoRecord,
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
            credit_memo_number: document.text("credit_memo_number", &record.credit_memo_number)?,
            customer_number: document.text("customer_number", &record.customer_number)?,
            credit_memo_date: document.date("credit_memo_date", record.credit_memo_date)?,
            purchase_order_number: references.optional_wrapped_text(
                "purchase_order_number",
                record.purchase_order_number.as_deref(),
            )?,
            salesperson: references
                .optional_wrapped_text("salesperson", record.salesperson.as_deref())?,
            payment_terms: references
                .optional_wrapped_text("payment_terms", record.payment_terms.as_deref())?,
            invoice_number: references
                .optional_wrapped_text("invoice_number", record.invoice_number.as_deref())?,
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
            number: self.credit_memo_number.as_str(),
            references: [
                DetailRow::optional(
                    "purchase_order_number",
                    "PO NO.",
                    self.purchase_order_number.as_ref(),
                ),
                DetailRow::optional("salesperson", "SALES REP", self.salesperson.as_ref()),
                DetailRow::optional("payment_terms", "TERMS", self.payment_terms.as_ref()),
                DetailRow::optional("invoice_number", "INVOICE", self.invoice_number.as_ref()),
            ],
            document: vec![
                DetailRow::given("customer_number", "CUSTOMER", &self.customer_number),
                DetailRow::given("credit_memo_date", "DATE", &self.credit_memo_date),
                DetailRow {
                    key: RowKey::Named("currency"),
                    label: "CURRENCY",
                    value: vec![self.shared.currency()],
                },
            ],
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use chrono::{DateTime, NaiveDate, Utc};

    use super::{ArCreditMemo, ArCreditMemoRecord, ORIENTATION, REFERENCE_ROWS};
    use crate::letterhead::tests::letterhead_on;
    use crate::page::Page;
    use crate::priced_items::{PricedItemsRecord, tallest_row_steps};
    use crate::sales_quotation::tests::{EVERY_PAPER, extras, items, party};

    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    pub(crate) fn sample(
        items: PricedItemsRecord,
        comments: Option<String>,
        generated_at: DateTime<Utc>,
    ) -> ArCreditMemoRecord {
        ArCreditMemoRecord {
            credit_memo_number: "500133".to_string(),
            customer_number: "C00123".to_string(),
            credit_memo_date: date(7),
            purchase_order_number: Some("PO-55821".to_string()),
            salesperson: Some("ALEX MORGAN".to_string()),
            payment_terms: Some("NET 30".to_string()),
            invoice_number: Some("400871".to_string()),
            extra_details: Vec::new(),
            bill_to: party(),
            ship_to: Some(party()),
            items,
            comments,
            generated_at,
            source_reference: None,
        }
    }

    fn generated_at() -> DateTime<Utc> {
        date(22).and_hms_opt(14, 5, 0).unwrap().and_utc()
    }

    #[test]
    fn renders_on_every_paper() {
        for paper in EVERY_PAPER {
            let record = sample(items(), Some("COMMENTS".to_string()), generated_at());
            ArCreditMemo::parse(&record, letterhead_on(paper))
                .unwrap()
                .render()
                .unwrap();
        }
    }

    #[test]
    fn the_tallest_row_fits_the_last_page_of_the_fullest_document_on_every_paper() {
        for paper in EVERY_PAPER {
            let page = Page::new(paper, ORIENTATION);
            let mut fullest = sample(items(), Some("COMMENTS".to_string()), generated_at());
            fullest.extra_details =
                extras(usize::from(page.maximum_detail_rows).saturating_sub(REFERENCE_ROWS));
            let document =
                ArCreditMemo::parse_in(&fullest, letterhead_on(paper), ORIENTATION).unwrap();
            assert!(
                document.description().plan().last_page_row_steps() >= tallest_row_steps(),
                "{paper:?}"
            );
        }
    }
}
