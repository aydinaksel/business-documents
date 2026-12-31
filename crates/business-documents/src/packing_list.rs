use chrono::{DateTime, NaiveDate, Utc};
use document_layout::{FittedParagraph, LayoutProblem};

use crate::letterhead::Letterhead;
use crate::packed_items::{PackedItems, PackedLine, PackedLineRecord, WEIGHT_KEY, WeightUnit};
use crate::page::{Orientation, Page};
use crate::priced_document::{
    BILL_TO, NamedParty, SHIP_TO, parse_parties, party_panels, standard_header,
};
use crate::problem::DocumentProblem;
use crate::provenance::Provenance;
use crate::renderer::{Closing, ClosingBlock, Description, Panel};
use crate::sections::{
    DetailBox, DetailField, DetailFieldRecord, DetailRow, DetailValue, DetailValues, PartyRecord,
    SIGNATURE_SLOTS, WrappedDetailValue, parse_comments, parse_extra_details, rows_with_extras,
};
use crate::table::ColumnHeading;

const TITLE: &str = "PACKING LIST";
const ORIENTATION: Orientation = Orientation::Landscape;
const REFERENCE_ROWS: usize = 4;

#[derive(Clone, Debug)]
pub struct PackingListRecord {
    pub packing_list_number: String,
    pub customer_number: String,
    pub document_date: NaiveDate,
    pub ship_date: NaiveDate,
    pub warehouse: String,
    pub purchase_order_number: Option<String>,
    pub salesperson: Option<String>,
    pub weight_unit: WeightUnit,
    pub extra_details: Vec<DetailFieldRecord>,
    pub bill_to: PartyRecord,
    pub ship_to: Option<PartyRecord>,
    pub lines: Vec<PackedLineRecord>,
    pub comments: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub source_reference: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PackingList {
    letterhead: Letterhead,
    provenance: Provenance,
    orientation: Orientation,
    page: Page,
    packing_list_number: DetailValue,
    customer_number: DetailValue,
    document_date: DetailValue,
    ship_date: DetailValue,
    warehouse: WrappedDetailValue,
    purchase_order_number: Option<WrappedDetailValue>,
    salesperson: Option<WrappedDetailValue>,
    total_crates: DetailValue,
    total_pieces: DetailValue,
    total_weight: DetailValue,
    weight_heading: String,
    extra_details: Vec<DetailField>,
    parties: Vec<NamedParty>,
    items: PackedItems,
    comments: Option<FittedParagraph>,
}

impl PackingList {
    pub fn parse(
        record: &PackingListRecord,
        letterhead: Letterhead,
    ) -> Result<Self, DocumentProblem> {
        Self::parse_in(record, letterhead, ORIENTATION)
    }

    pub(crate) fn parse_in(
        record: &PackingListRecord,
        letterhead: Letterhead,
        orientation: Orientation,
    ) -> Result<Self, DocumentProblem> {
        let page = Page::new(letterhead.paper(), orientation);
        let references = DetailValues::for_reference_panel(page);
        let document = DetailValues::for_document_panel(page);
        let items = PackedItems::parse("items", &record.lines, record.weight_unit, page)?;
        let [total_crates, total_pieces, total_weight] = items.totals();
        let parsed = Self {
            provenance: Provenance::parse(record.generated_at, record.source_reference.as_deref())?,
            packing_list_number: document
                .text("packing_list_number", &record.packing_list_number)?,
            customer_number: document.text("customer_number", &record.customer_number)?,
            document_date: document.date("document_date", record.document_date)?,
            ship_date: references.date("ship_date", record.ship_date)?,
            warehouse: references.wrapped_text("warehouse", &record.warehouse)?,
            purchase_order_number: references.optional_wrapped_text(
                "purchase_order_number",
                record.purchase_order_number.as_deref(),
            )?,
            salesperson: references
                .optional_wrapped_text("salesperson", record.salesperson.as_deref())?,
            total_crates: document.text("items.total_crates", total_crates)?,
            total_pieces: document.text("items.total_pieces", total_pieces)?,
            total_weight: document.text("items.total_weight", total_weight)?,
            weight_heading: format!("WEIGHT ({})", record.weight_unit.code()),
            extra_details: parse_extra_details(
                "extra_details",
                &record.extra_details,
                REFERENCE_ROWS,
                page,
            )?,
            parties: parse_parties(
                &[
                    (BILL_TO, Some(&record.bill_to)),
                    (SHIP_TO, record.ship_to.as_ref()),
                ],
                page,
            )?,
            comments: parse_comments(
                "comments",
                record.comments.as_deref(),
                page,
                SIGNATURE_SLOTS,
            )?,
            items,
            letterhead,
            orientation,
            page,
        };
        parsed.description().refuse_overfull_boxes()?;
        Ok(parsed)
    }

    pub fn render(&self) -> Result<Vec<u8>, LayoutProblem> {
        self.description().render()
    }

    pub(crate) fn description(&self) -> Description<'_, PackedLine> {
        let details = [
            Panel::Details(DetailBox {
                key: "references",
                rows: rows_with_extras(
                    [
                        DetailRow::optional(
                            "purchase_order_number",
                            "PO NO.",
                            self.purchase_order_number.as_ref(),
                        ),
                        DetailRow::optional("salesperson", "SALES REP", self.salesperson.as_ref()),
                        DetailRow::given("ship_date", "SHIP DATE", &self.ship_date),
                        DetailRow::given("warehouse", "WAREHOUSE", &self.warehouse),
                    ],
                    &self.extra_details,
                ),
            }),
            Panel::Details(DetailBox {
                key: "document",
                rows: vec![
                    DetailRow::given("customer_number", "CUSTOMER", &self.customer_number),
                    DetailRow::given("document_date", "DATE", &self.document_date),
                    DetailRow::given("total_crates", "CRATES", &self.total_crates),
                    DetailRow::given("total_pieces", "PIECES", &self.total_pieces),
                    DetailRow::given("total_weight", "WEIGHT", &self.total_weight),
                ],
            }),
        ];
        Description {
            page: self.page,
            letterhead: &self.letterhead,
            provenance: &self.provenance,
            title: TITLE,
            number: self.packing_list_number.as_str(),
            header: standard_header(self.orientation, details, party_panels(&self.parties)),
            lines: self.items.lines(),
            column_headings: vec![ColumnHeading {
                key: WEIGHT_KEY,
                text: &self.weight_heading,
            }],
            closing: Closing {
                comments: self.comments.as_ref().map(FittedParagraph::lines),
                block: ClosingBlock::Signatures,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use rust_decimal::Decimal;

    use super::{ORIENTATION, PackingList, PackingListRecord, REFERENCE_ROWS};
    use crate::letterhead::tests::{letterhead, letterhead_on};
    use crate::packed_items::{PackedLineRecord, WeightUnit, tallest_row_steps};
    use crate::page::Page;
    use crate::problem::Reason;
    use crate::sales_quotation::tests::{EVERY_PAPER, extras, party};

    fn line(crates: u32, weight: Decimal) -> PackedLineRecord {
        PackedLineRecord {
            item_code: "TILE-1".to_string(),
            description: "MARBLE TILE".to_string(),
            ordered: Decimal::TEN,
            shipped: Decimal::TEN,
            unit_of_measure: None,
            crates,
            pieces: 40,
            weight,
        }
    }

    fn record() -> PackingListRecord {
        let date = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        PackingListRecord {
            packing_list_number: "300512".to_string(),
            customer_number: "C00123".to_string(),
            document_date: date,
            ship_date: date,
            warehouse: "LONG BEACH".to_string(),
            purchase_order_number: None,
            salesperson: None,
            weight_unit: WeightUnit::Pounds,
            extra_details: Vec::new(),
            generated_at: NaiveDate::from_ymd_opt(2026, 12, 22)
                .unwrap()
                .and_hms_opt(14, 5, 0)
                .unwrap()
                .and_utc(),
            source_reference: None,
            bill_to: party(),
            ship_to: Some(party()),
            lines: vec![
                line(2, Decimal::new(125_050, 2)),
                line(1, Decimal::new(64_000, 2)),
            ],
            comments: Some("COMMENTS".to_string()),
        }
    }

    #[test]
    fn totals_add_up_the_lines_in_the_weight_unit_given() {
        let packing_list = PackingList::parse(&record(), letterhead()).unwrap();
        assert_eq!(packing_list.total_crates.as_str(), "3");
        assert_eq!(packing_list.total_pieces.as_str(), "80");
        assert_eq!(packing_list.total_weight.as_str(), "1,890.50 LB");
        assert_eq!(packing_list.weight_heading, "WEIGHT (LB)");
        packing_list.render().unwrap();
    }

    #[test]
    fn a_crate_count_too_wide_for_its_column_is_refused() {
        let mut overflowing = record();
        overflowing.lines = vec![line(u32::MAX, Decimal::ONE)];
        let problem = PackingList::parse(&overflowing, letterhead()).unwrap_err();
        assert_eq!(problem.field, "items.lines[0].crates");
        assert!(matches!(problem.reason, Reason::Text(_)));
    }

    #[test]
    fn the_tallest_row_fits_beside_the_signatures_on_every_paper() {
        for paper in EVERY_PAPER {
            let page = Page::new(paper, ORIENTATION);
            let mut fullest = record();
            fullest.extra_details =
                extras(usize::from(page.maximum_detail_rows).saturating_sub(REFERENCE_ROWS));
            let packing_list =
                PackingList::parse_in(&fullest, letterhead_on(paper), ORIENTATION).unwrap();
            assert!(
                packing_list.description().plan().last_page_row_steps() >= tallest_row_steps(),
                "{paper:?}"
            );
        }
    }
}
