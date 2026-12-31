use chrono::{DateTime, NaiveDate, Utc};
use document_layout::LayoutProblem;

use crate::letterhead::Letterhead;
use crate::page::Orientation;
use crate::priced_document::{DocumentRows, PricedDocument, SHIP_TO, SharedRecord, VENDOR};
use crate::priced_items::{PricedItemsRecord, PricedLine};
use crate::problem::DocumentProblem;
use crate::renderer::Description;
use crate::sections::{
    DetailFieldRecord, DetailRow, DetailValue, PartyRecord, RowKey, WrappedDetailValue,
};

const TITLE: &str = "A/P INVOICE";
const ORIENTATION: Orientation = Orientation::Landscape;
const REFERENCE_ROWS: usize = 4;

#[derive(Clone, Debug)]
pub struct ApInvoiceRecord {
    pub invoice_number: String,
    pub vendor_number: String,
    pub invoice_date: NaiveDate,
    pub due_date: NaiveDate,
    pub vendor_contact: Option<String>,
    pub payment_terms: Option<String>,
    pub vendor_reference: Option<String>,
    pub extra_details: Vec<DetailFieldRecord>,
    pub vendor: PartyRecord,
    pub ship_to: Option<PartyRecord>,
    pub items: PricedItemsRecord,
    pub comments: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub source_reference: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ApInvoice {
    shared: PricedDocument,
    invoice_number: DetailValue,
    vendor_number: DetailValue,
    invoice_date: DetailValue,
    due_date: DetailValue,
    vendor_contact: Option<WrappedDetailValue>,
    payment_terms: Option<WrappedDetailValue>,
    vendor_reference: Option<WrappedDetailValue>,
}

impl ApInvoice {
    pub fn parse(
        record: &ApInvoiceRecord,
        letterhead: Letterhead,
    ) -> Result<Self, DocumentProblem> {
        Self::parse_in(record, letterhead, ORIENTATION)
    }

    pub(crate) fn parse_in(
        record: &ApInvoiceRecord,
        letterhead: Letterhead,
        orientation: Orientation,
    ) -> Result<Self, DocumentProblem> {
        let shared = PricedDocument::parse::<REFERENCE_ROWS>(
            SharedRecord {
                generated_at: record.generated_at,
                source_reference: record.source_reference.as_deref(),
                extra_details: &record.extra_details,
                parties: vec![
                    (VENDOR, Some(&record.vendor)),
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
            invoice_number: document.text("invoice_number", &record.invoice_number)?,
            vendor_number: references.text("vendor_number", &record.vendor_number)?,
            invoice_date: document.date("invoice_date", record.invoice_date)?,
            due_date: document.date("due_date", record.due_date)?,
            vendor_contact: references
                .optional_wrapped_text("vendor_contact", record.vendor_contact.as_deref())?,
            payment_terms: references
                .optional_wrapped_text("payment_terms", record.payment_terms.as_deref())?,
            vendor_reference: references
                .optional_wrapped_text("vendor_reference", record.vendor_reference.as_deref())?,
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
            number: self.invoice_number.as_str(),
            references: [
                DetailRow::given("vendor_number", "VENDOR", &self.vendor_number),
                DetailRow::optional("vendor_contact", "CONTACT", self.vendor_contact.as_ref()),
                DetailRow::optional("payment_terms", "TERMS", self.payment_terms.as_ref()),
                DetailRow::optional(
                    "vendor_reference",
                    "REFERENCE",
                    self.vendor_reference.as_ref(),
                ),
            ],
            document: vec![
                DetailRow::given("invoice_date", "DATE", &self.invoice_date),
                DetailRow::given("due_date", "DUE DATE", &self.due_date),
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

    use super::{ApInvoice, ApInvoiceRecord, ORIENTATION, REFERENCE_ROWS};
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
    ) -> ApInvoiceRecord {
        ApInvoiceRecord {
            invoice_number: "400871".to_string(),
            vendor_number: "V00042".to_string(),
            invoice_date: date(7),
            due_date: date(7),
            vendor_contact: Some("MEHMET KAYA".to_string()),
            payment_terms: Some("NET 30".to_string()),
            vendor_reference: Some("INV-88213".to_string()),
            extra_details: Vec::new(),
            vendor: party(),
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
            ApInvoice::parse(&record, letterhead_on(paper))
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
                ApInvoice::parse_in(&fullest, letterhead_on(paper), ORIENTATION).unwrap();
            assert!(
                document.description().plan().last_page_row_steps() >= tallest_row_steps(),
                "{paper:?}"
            );
        }
    }
}
