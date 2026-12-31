use chrono::{DateTime, Utc};
use document_layout::FittedParagraph;

use crate::letterhead::Letterhead;
use crate::page::{Orientation, Page};
use crate::priced_items::{PricedItems, PricedItemsRecord, PricedLine};
use crate::problem::DocumentProblem;
use crate::provenance::Provenance;
use crate::renderer::{Closing, ClosingBlock, Description, Panel, PartyBox};
use crate::sections::{
    DetailBox, DetailField, DetailFieldRecord, DetailRow, DetailValues, Party, PartyRecord,
    parse_comments, parse_extra_details, rows_with_extras,
};

const TOTALS_SLOTS: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PartyRole {
    pub(crate) key: &'static str,
    pub(crate) heading: &'static str,
}

pub(crate) const BILL_TO: PartyRole = PartyRole {
    key: "bill_to",
    heading: "BILL TO",
};
pub(crate) const SHIP_TO: PartyRole = PartyRole {
    key: "ship_to",
    heading: "SHIP TO",
};
pub(crate) const VENDOR: PartyRole = PartyRole {
    key: "vendor",
    heading: "VENDOR",
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NamedParty {
    role: PartyRole,
    party: Option<Party>,
}

pub(crate) fn parse_parties(
    entries: &[(PartyRole, Option<&PartyRecord>)],
    page: Page,
) -> Result<Vec<NamedParty>, DocumentProblem> {
    entries
        .iter()
        .map(|&(role, record)| {
            Ok(NamedParty {
                role,
                party: record
                    .map(|present| Party::parse(role.key, present, page))
                    .transpose()?,
            })
        })
        .collect()
}

pub(crate) fn party_panels(parties: &[NamedParty]) -> Vec<Panel<'_>> {
    parties
        .iter()
        .map(|named| {
            Panel::Party(PartyBox {
                key: named.role.key,
                heading: named.role.heading,
                party: named.party.as_ref(),
            })
        })
        .collect()
}

pub(crate) fn standard_header<'content>(
    orientation: Orientation,
    [references, document]: [Panel<'content>; 2],
    parties: Vec<Panel<'content>>,
) -> Vec<Vec<Panel<'content>>> {
    match orientation {
        Orientation::Portrait => vec![vec![references, document], parties],
        Orientation::Landscape => {
            let mut row = vec![references, document];
            row.extend(parties);
            vec![row]
        }
    }
}

pub(crate) struct SharedRecord<'record> {
    pub(crate) generated_at: DateTime<Utc>,
    pub(crate) source_reference: Option<&'record str>,
    pub(crate) extra_details: &'record [DetailFieldRecord],
    pub(crate) parties: Vec<(PartyRole, Option<&'record PartyRecord>)>,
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
    parties: Vec<NamedParty>,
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
            parties: parse_parties(&record.parties, page)?,
            items: PricedItems::parse("items", record.items, page)?,
            comments: parse_comments("comments", record.comments, page, TOTALS_SLOTS)?,
            letterhead,
            orientation,
            page,
        })
    }

    pub(crate) fn reference_values(&self) -> DetailValues {
        DetailValues::for_reference_panel(self.page)
    }

    pub(crate) fn document_values(&self) -> DetailValues {
        DetailValues::for_document_panel(self.page)
    }

    pub(crate) fn currency(&self) -> &str {
        self.items.currency()
    }

    pub(crate) fn description<'content, const REFERENCE_ROWS: usize>(
        &'content self,
        rows: DocumentRows<'content, REFERENCE_ROWS>,
    ) -> Description<'content, PricedLine> {
        let details = [
            Panel::Details(DetailBox {
                key: "references",
                rows: rows_with_extras(rows.references, &self.extra_details),
            }),
            Panel::Details(DetailBox {
                key: "document",
                rows: rows.document,
            }),
        ];
        Description {
            page: self.page,
            letterhead: &self.letterhead,
            provenance: &self.provenance,
            title: rows.title,
            number: rows.number,
            header: standard_header(self.orientation, details, party_panels(&self.parties)),
            lines: self.items.lines(),
            column_headings: Vec::new(),
            closing: Closing {
                comments: self.comments.as_ref().map(FittedParagraph::lines),
                block: ClosingBlock::Totals(self.items.total_rows().into()),
            },
        }
    }
}
