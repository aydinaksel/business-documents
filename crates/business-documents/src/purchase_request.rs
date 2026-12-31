use chrono::{DateTime, NaiveDate, Utc};
use document_layout::LayoutProblem;

use crate::letterhead::Letterhead;
use crate::page::Orientation;
use crate::priced_document::{DocumentRows, PricedDocument, SHIP_TO, SharedRecord};
use crate::priced_items::{PricedItemsRecord, PricedLine};
use crate::problem::DocumentProblem;
use crate::renderer::Description;
use crate::sections::{
    DetailFieldRecord, DetailRow, DetailValue, PartyRecord, RowKey, WrappedDetailValue,
};

const TITLE: &str = "PURCHASE REQUEST";
const ORIENTATION: Orientation = Orientation::Landscape;
const REFERENCE_ROWS: usize = 2;

#[derive(Clone, Debug)]
pub struct PurchaseRequestRecord {
    pub request_number: String,
    pub requester: String,
    pub department: Option<String>,
    pub request_date: NaiveDate,
    pub required_date: NaiveDate,
    pub valid_until: Option<NaiveDate>,
    pub extra_details: Vec<DetailFieldRecord>,
    pub ship_to: Option<PartyRecord>,
    pub items: PricedItemsRecord,
    pub comments: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub source_reference: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PurchaseRequest {
    shared: PricedDocument,
    request_number: DetailValue,
    requester: WrappedDetailValue,
    department: Option<WrappedDetailValue>,
    request_date: DetailValue,
    required_date: DetailValue,
    valid_until: Option<DetailValue>,
}

impl PurchaseRequest {
    pub fn parse(
        record: &PurchaseRequestRecord,
        letterhead: Letterhead,
    ) -> Result<Self, DocumentProblem> {
        Self::parse_in(record, letterhead, ORIENTATION)
    }

    pub(crate) fn parse_in(
        record: &PurchaseRequestRecord,
        letterhead: Letterhead,
        orientation: Orientation,
    ) -> Result<Self, DocumentProblem> {
        let shared = PricedDocument::parse::<REFERENCE_ROWS>(
            SharedRecord {
                generated_at: record.generated_at,
                source_reference: record.source_reference.as_deref(),
                extra_details: &record.extra_details,
                parties: vec![(SHIP_TO, record.ship_to.as_ref())],
                items: &record.items,
                comments: record.comments.as_deref(),
            },
            letterhead,
            orientation,
        )?;
        let references = shared.reference_values();
        let document = shared.document_values();
        let parsed = Self {
            request_number: document.text("request_number", &record.request_number)?,
            requester: references.wrapped_text("requester", &record.requester)?,
            department: references
                .optional_wrapped_text("department", record.department.as_deref())?,
            request_date: document.date("request_date", record.request_date)?,
            required_date: document.date("required_date", record.required_date)?,
            valid_until: document.optional_date("valid_until", record.valid_until)?,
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
            number: self.request_number.as_str(),
            references: [
                DetailRow::given("requester", "REQUESTER", &self.requester),
                DetailRow::optional("department", "DEPT.", self.department.as_ref()),
            ],
            document: vec![
                DetailRow::given("request_date", "DATE", &self.request_date),
                DetailRow::given("required_date", "REQUIRED", &self.required_date),
                DetailRow::optional("valid_until", "VALID TO", self.valid_until.as_ref()),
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

    use super::{ORIENTATION, PurchaseRequest, PurchaseRequestRecord, REFERENCE_ROWS};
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
    ) -> PurchaseRequestRecord {
        PurchaseRequestRecord {
            request_number: "600204".to_string(),
            requester: "SAM PATEL".to_string(),
            department: Some("WAREHOUSE".to_string()),
            request_date: date(7),
            required_date: date(7),
            valid_until: Some(date(31)),
            extra_details: Vec::new(),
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
            PurchaseRequest::parse(&record, letterhead_on(paper))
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
                PurchaseRequest::parse_in(&fullest, letterhead_on(paper), ORIENTATION).unwrap();
            assert!(
                document.description().plan().last_page_row_steps() >= tallest_row_steps(),
                "{paper:?}"
            );
        }
    }
}
