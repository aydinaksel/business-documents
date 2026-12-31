use chrono::{DateTime, Utc};
use document_layout::FittedParagraph;

use crate::letterhead::Letterhead;
use crate::page::{Orientation, Page};
use crate::priced_items::{PricedItems, PricedItemsRecord, PricedLine};
use crate::problem::DocumentProblem;
use crate::provenance::Provenance;
use crate::renderer::{Closing, ClosingBlock, Description, Panel, PartyBox};

const TOTALS_SLOTS: u16 = 1;
use crate::sections::{
    DetailBox, DetailField, DetailFieldRecord, DetailRow, DetailValues, Party, PartyRecord,
    parse_comments, parse_extra_details, rows_with_extras,
};

pub(crate) struct HeaderPanels<'content> {
    pub(crate) references: Panel<'content>,
    pub(crate) document: Panel<'content>,
    pub(crate) bill_to: Panel<'content>,
    pub(crate) ship_to: Panel<'content>,
}

pub(crate) fn standard_header(
    orientation: Orientation,
    panels: HeaderPanels<'_>,
) -> Vec<Vec<Panel<'_>>> {
    let HeaderPanels {
        references,
        document,
        bill_to,
        ship_to,
    } = panels;
    match orientation {
        Orientation::Portrait => vec![vec![references, document], vec![bill_to, ship_to]],
        Orientation::Landscape => vec![vec![references, document, bill_to, ship_to]],
    }
}

pub(crate) fn party_panels<'content>(
    bill_to: &'content Party,
    ship_to: Option<&'content Party>,
) -> (Panel<'content>, Panel<'content>) {
    (
        Panel::Party(PartyBox {
            key: "bill_to",
            heading: "BILL TO",
            party: Some(bill_to),
        }),
        Panel::Party(PartyBox {
            key: "ship_to",
            heading: "SHIP TO",
            party: ship_to,
        }),
    )
}

pub(crate) struct SharedRecord<'record> {
    pub(crate) generated_at: DateTime<Utc>,
    pub(crate) source_reference: Option<&'record str>,
    pub(crate) extra_details: &'record [DetailFieldRecord],
    pub(crate) bill_to: &'record PartyRecord,
    pub(crate) ship_to: Option<&'record PartyRecord>,
    pub(crate) items: &'record PricedItemsRecord,
    pub(crate) comments: Option<&'record str>,
}

#[derive(Clone, Debug)]
pub(crate) struct PricedDocument {
    letterhead: Letterhead,
    provenance: Provenance,
    orientation: Orientation,
    page: Page,
    extra_details: Vec<DetailField>,
    bill_to: Party,
    ship_to: Option<Party>,
    items: PricedItems,
    comments: Option<FittedParagraph>,
}

pub(crate) struct DocumentRows<'content, const REFERENCE_ROWS: usize> {
    pub(crate) title: &'static str,
    pub(crate) number: &'content str,
    pub(crate) references: [DetailRow<'content>; REFERENCE_ROWS],
    pub(crate) document: Vec<DetailRow<'content>>,
}

impl PricedDocument {
    pub(crate) fn parse<const REFERENCE_ROWS: usize>(
        record: SharedRecord<'_>,
        letterhead: Letterhead,
        orientation: Orientation,
    ) -> Result<Self, DocumentProblem> {
        let page = Page::new(letterhead.paper(), orientation);
        Ok(Self {
            provenance: Provenance::parse(record.generated_at, record.source_reference)?,
            extra_details: parse_extra_details(
                "extra_details",
                record.extra_details,
                REFERENCE_ROWS,
                page,
            )?,
            bill_to: Party::parse("bill_to", record.bill_to, page)?,
            ship_to: record
                .ship_to
                .map(|ship_to| Party::parse("ship_to", ship_to, page))
                .transpose()?,
            items: PricedItems::parse("items", record.items, page)?,
            comments: parse_comments("comments", record.comments, page, TOTALS_SLOTS)?,
            letterhead,
            orientation,
            page,
        })
    }

    pub(crate) fn values(&self) -> DetailValues {
        DetailValues::for_page(self.page)
    }

    pub(crate) fn currency(&self) -> &str {
        self.items.currency()
    }

    pub(crate) fn description<'content, const REFERENCE_ROWS: usize>(
        &'content self,
        rows: DocumentRows<'content, REFERENCE_ROWS>,
    ) -> Description<'content, PricedLine> {
        let (bill_to, ship_to) = party_panels(&self.bill_to, self.ship_to.as_ref());
        let panels = HeaderPanels {
            references: Panel::Details(DetailBox {
                key: "references",
                rows: rows_with_extras(rows.references, &self.extra_details),
            }),
            document: Panel::Details(DetailBox {
                key: "document",
                rows: rows.document,
            }),
            bill_to,
            ship_to,
        };
        Description {
            page: self.page,
            letterhead: &self.letterhead,
            provenance: &self.provenance,
            title: rows.title,
            number: rows.number,
            header: standard_header(self.orientation, panels),
            lines: self.items.lines(),
            column_headings: Vec::new(),
            closing: Closing {
                comments: self.comments.as_ref().map(FittedParagraph::lines),
                block: ClosingBlock::Totals(self.items.total_rows().into()),
            },
        }
    }
}
