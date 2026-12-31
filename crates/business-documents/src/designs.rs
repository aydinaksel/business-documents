use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use chrono::NaiveDate;
use rust_decimal::Decimal;

use crate::letterhead::{Letterhead, LetterheadRecord};
use crate::packed_items::{PackedLineRecord, WeightUnit};
use crate::packing_list::{PackingList, PackingListRecord};
use crate::page::{Orientation, Page, Paper};
use crate::priced_items::{PricedItemsRecord, PricedLineRecord, UnitOfMeasure};
use crate::renderer::Description;
use crate::sales_order::{SalesOrder, SalesOrderRecord};
use crate::sales_quotation::tests::EVERY_PAPER;
use crate::sales_quotation::{SalesQuotation, SalesQuotationRecord};
use crate::sections::{DetailFieldRecord, PartyRecord};
use crate::style::PADDING_COLUMNS;
use crate::table::TableLine;

const UPDATE_VARIABLE: &str = "UPDATE_DESIGNS";
const SAMPLE_DIRECTORY_VARIABLE: &str = "SAMPLE_DIRECTORY";
const DESIGN_PAPER: Paper = Paper::UsLetter;
const DESIGN_LINE_COUNT: usize = 4;
const MANY_LINES: usize = 40;
const SAMPLE_LINE_COUNT: usize = 8;
const CHARACTER_WIDTH_MM: f64 = 1.8;
const MEASUREMENT_TOLERANCE_MM: f64 = 0.001;
const ONE_PIXEL_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x00, 0x00, 0x00, 0x00, 0x3a, 0x7e, 0x9b,
    0x55, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x60, 0x00, 0x00, 0x00,
    0x02, 0x00, 0x01, 0x48, 0xaf, 0xa4, 0x71, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

struct Rendered {
    pages: Vec<String>,
    widest_header_row: usize,
    panels_across: u16,
}

fn rendered<Line: TableLine>(description: &Description<'_, Line>) -> Rendered {
    Rendered {
        pages: description.render_svg().unwrap(),
        widest_header_row: description.widest_header_row(),
        panels_across: description.page.panels_across,
    }
}

type Render = fn(Paper, Orientation, usize) -> Rendered;

fn render_sales_quotation(paper: Paper, orientation: Orientation, line_count: usize) -> Rendered {
    rendered(&sample_sales_quotation(paper, orientation, line_count).description())
}

fn render_sales_order(paper: Paper, orientation: Orientation, line_count: usize) -> Rendered {
    rendered(&sample_sales_order(paper, orientation, line_count).description())
}

fn render_packing_list(paper: Paper, orientation: Orientation, line_count: usize) -> Rendered {
    rendered(&sample_packing_list(paper, orientation, line_count).description())
}

const BOTH_ORIENTATIONS: &[Orientation] = &[Orientation::Portrait, Orientation::Landscape];
const LANDSCAPE_ONLY: &[Orientation] = &[Orientation::Landscape];

const BUILT_DOCUMENTS: [(&str, Orientation, &[Orientation], Render); 9] = [
    (
        "sales_quotation",
        Orientation::Landscape,
        BOTH_ORIENTATIONS,
        render_sales_quotation,
    ),
    (
        "sales_order",
        Orientation::Landscape,
        BOTH_ORIENTATIONS,
        render_sales_order,
    ),
    (
        "packing_list",
        Orientation::Landscape,
        LANDSCAPE_ONLY,
        render_packing_list,
    ),
    (
        "ar_invoice",
        Orientation::Landscape,
        BOTH_ORIENTATIONS,
        render_ar_invoice,
    ),
    (
        "ar_credit_memo",
        Orientation::Landscape,
        BOTH_ORIENTATIONS,
        render_ar_credit_memo,
    ),
    (
        "purchase_request",
        Orientation::Landscape,
        BOTH_ORIENTATIONS,
        render_purchase_request,
    ),
    (
        "purchase_order",
        Orientation::Landscape,
        BOTH_ORIENTATIONS,
        render_purchase_order,
    ),
    (
        "ap_invoice",
        Orientation::Landscape,
        BOTH_ORIENTATIONS,
        render_ap_invoice,
    ),
    (
        "ap_credit_memo",
        Orientation::Landscape,
        BOTH_ORIENTATIONS,
        render_ap_credit_memo,
    ),
];

fn letterhead(paper: Paper, logo_png: Vec<u8>) -> Letterhead {
    Letterhead::try_from(LetterheadRecord {
        paper,
        logo_png,
        company_name: "EXAMPLE TRADING LTD".to_string(),
        address_lines: vec![
            "1 Example Street".to_string(),
            "Long Beach, CA 90805".to_string(),
            "United States".to_string(),
        ],
        identifier_lines: vec![
            "Tel +1 562-555-0100".to_string(),
            "sales@example.com".to_string(),
            "www.example.com".to_string(),
            "Resale No. SR-123-456789".to_string(),
        ],
    })
    .unwrap()
}

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

fn party(name: &str, address_lines: &[&str]) -> PartyRecord {
    PartyRecord {
        name: name.to_string(),
        address_lines: address_lines
            .iter()
            .map(|line| (*line).to_string())
            .collect(),
    }
}

fn bill_to() -> PartyRecord {
    party(
        "Natural Stone Online Limited",
        &["1245 Harbor Blvd", "Costa Mesa, CA 92626"],
    )
}

fn ship_to() -> PartyRecord {
    party(
        "Riverside Tower Site",
        &["12 Quayside Road", "Newport Beach, CA 92660"],
    )
}

fn line(
    item_code: &str,
    description: &str,
    quantity: Decimal,
    unit_of_measure: UnitOfMeasure,
    unit_price: Decimal,
) -> PricedLineRecord {
    PricedLineRecord {
        item_code: item_code.to_string(),
        description: description.to_string(),
        quantity,
        unit_of_measure: Some(unit_of_measure),
        unit_price,
        line_total: quantity.checked_mul(unit_price).unwrap().round_dp(2),
    }
}

fn items(line_count: usize) -> PricedItemsRecord {
    let samples = [
        line(
            "FPT1001",
            "Ankara Rustico Brushed Unfilled Chiseled French Pattern Travertine Tile (1/2)",
            Decimal::new(264_000, 2),
            UnitOfMeasure::SquareFeet,
            Decimal::new(10_685, 3),
        ),
        line(
            "PCS2040",
            "Silver Travertine Pool Coping 12x24x1-1/4 Bullnose Tumbled Edge",
            Decimal::new(18_600, 2),
            UnitOfMeasure::LinearFeet,
            Decimal::new(1_475, 2),
        ),
        line(
            "MCW0312",
            "Carrara White Honed Marble Tile 12x24",
            Decimal::new(125_050, 2),
            UnitOfMeasure::SquareFeet,
            Decimal::new(936, 2),
        ),
        line(
            "SRV0001",
            "Delivery Charge",
            Decimal::ONE,
            UnitOfMeasure::Each,
            Decimal::new(18_500, 2),
        ),
    ];
    let lines: Vec<PricedLineRecord> = samples.iter().cycle().take(line_count).cloned().collect();
    let subtotal: Decimal = lines.iter().map(|line| line.line_total).sum();
    let discount_total = Decimal::new(5_000, 2);
    let freight_total = Decimal::new(25_000, 2);
    let tax_total = Decimal::new(43_210, 2);
    PricedItemsRecord {
        currency: "USD".to_string(),
        lines,
        subtotal,
        discount_total,
        freight_total,
        tax_total,
        grand_total: subtotal
            .checked_sub(discount_total)
            .and_then(|total| total.checked_add(freight_total))
            .and_then(|total| total.checked_add(tax_total))
            .unwrap(),
    }
}

fn extra_details() -> Vec<DetailFieldRecord> {
    vec![DetailFieldRecord {
        label: "INCOTERMS".to_string(),
        value: "FOB LONG BEACH".to_string(),
    }]
}

const COMMENTS: &str = "Prices valid for 30 days. Delivery 2-3 weeks from order confirmation.\n\
                        Material is natural stone; shade and veining vary between lots.";

fn sample_sales_quotation(
    paper: Paper,
    orientation: Orientation,
    line_count: usize,
) -> SalesQuotation {
    sales_quotation_on(
        letterhead(paper, ONE_PIXEL_PNG.to_vec()),
        orientation,
        line_count,
    )
}

fn sales_quotation_on(
    letterhead: Letterhead,
    orientation: Orientation,
    line_count: usize,
) -> SalesQuotation {
    let record = SalesQuotationRecord {
        quotation_number: "100245".to_string(),
        customer_number: "C00123".to_string(),
        quotation_date: date(7),
        valid_until: date(31),
        buyer: Some("JANE SMITH".to_string()),
        purchase_order_number: Some("PO-55821".to_string()),
        date_requested: Some(date(20)),
        salesperson: Some("ALEX MORGAN".to_string()),
        payment_terms: Some("NET 30".to_string()),
        extra_details: extra_details(),
        generated_at: NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(14, 5, 0)
            .unwrap()
            .and_utc(),
        source_reference: Some("SAP 48213".to_string()),
        bill_to: bill_to(),
        ship_to: Some(ship_to()),
        items: items(line_count),
        comments: Some(COMMENTS.to_string()),
    };
    SalesQuotation::parse_in(&record, letterhead, orientation).unwrap()
}

fn sample_sales_order(paper: Paper, orientation: Orientation, line_count: usize) -> SalesOrder {
    let record = SalesOrderRecord {
        order_number: "200318".to_string(),
        customer_number: "C00123".to_string(),
        order_date: date(7),
        delivery_date: date(21),
        buyer: Some("JANE SMITH".to_string()),
        purchase_order_number: Some("PO-55821".to_string()),
        salesperson: Some("ALEX MORGAN".to_string()),
        payment_terms: Some("NET 30".to_string()),
        extra_details: extra_details(),
        generated_at: NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(14, 5, 0)
            .unwrap()
            .and_utc(),
        source_reference: Some("SAP 48213".to_string()),
        bill_to: bill_to(),
        ship_to: Some(ship_to()),
        items: items(line_count),
        comments: Some(COMMENTS.to_string()),
    };
    SalesOrder::parse_in(
        &record,
        letterhead(paper, ONE_PIXEL_PNG.to_vec()),
        orientation,
    )
    .unwrap()
}

fn packed(
    item_code: &str,
    description: &str,
    [ordered, shipped]: [Decimal; 2],
    unit_of_measure: UnitOfMeasure,
    [crates, pieces]: [u32; 2],
    weight: Decimal,
) -> PackedLineRecord {
    PackedLineRecord {
        item_code: item_code.to_string(),
        description: description.to_string(),
        ordered,
        shipped,
        unit_of_measure: Some(unit_of_measure),
        crates,
        pieces,
        weight,
    }
}

fn packed_lines(line_count: usize) -> Vec<PackedLineRecord> {
    let samples = [
        packed(
            "FPT1001",
            "Ankara Rustico Brushed Unfilled Chiseled French Pattern Travertine Tile (1/2)",
            [Decimal::new(264_000, 2), Decimal::new(200_000, 2)],
            UnitOfMeasure::SquareFeet,
            [5, 1_000],
            Decimal::new(700_000, 2),
        ),
        packed(
            "PCS2040",
            "Silver Travertine Pool Coping 12x24x1-1/4 Bullnose Tumbled Edge",
            [Decimal::new(18_600, 2), Decimal::new(18_600, 2)],
            UnitOfMeasure::LinearFeet,
            [2, 93],
            Decimal::new(167_400, 2),
        ),
        packed(
            "MCW0312",
            "Carrara White Honed Marble Tile 12x24",
            [Decimal::new(125_050, 2), Decimal::new(125_050, 2)],
            UnitOfMeasure::SquareFeet,
            [3, 625],
            Decimal::new(500_200, 2),
        ),
        packed(
            "BGP1624",
            "Grey Basalt Paver 16x24x1-1/4 Sawn",
            [Decimal::new(48_000, 2), Decimal::new(48_000, 2)],
            UnitOfMeasure::SquareFeet,
            [1, 180],
            Decimal::new(312_000, 2),
        ),
    ];
    samples.iter().cycle().take(line_count).cloned().collect()
}

fn packing_list_on(
    letterhead: Letterhead,
    orientation: Orientation,
    line_count: usize,
) -> PackingList {
    let record = PackingListRecord {
        packing_list_number: "300512".to_string(),
        customer_number: "C00123".to_string(),
        document_date: date(22),
        ship_date: date(23),
        warehouse: "LONG BEACH".to_string(),
        purchase_order_number: Some("PO-55821".to_string()),
        salesperson: Some("ALEX MORGAN".to_string()),
        weight_unit: WeightUnit::Pounds,
        extra_details: Vec::new(),
        generated_at: NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(14, 5, 0)
            .unwrap()
            .and_utc(),
        source_reference: Some("SAP 48213".to_string()),
        bill_to: bill_to(),
        ship_to: Some(ship_to()),
        lines: packed_lines(line_count),
        comments: Some(
            "Inspect every crate on delivery and note any damage before signing.".to_string(),
        ),
    };
    PackingList::parse_in(&record, letterhead, orientation).unwrap()
}

fn sample_packing_list(paper: Paper, orientation: Orientation, line_count: usize) -> PackingList {
    packing_list_on(
        letterhead(paper, ONE_PIXEL_PNG.to_vec()),
        orientation,
        line_count,
    )
}

fn generated_at() -> chrono::DateTime<chrono::Utc> {
    date(22).and_hms_opt(14, 5, 0).unwrap().and_utc()
}

fn vendor() -> PartyRecord {
    party(
        "Anatolian Stone Quarries AS",
        &["Organize Sanayi Bolgesi 4. Cadde", "Denizli 20330, Turkey"],
    )
}

fn our_warehouse() -> PartyRecord {
    party(
        "Example Trading Ltd Warehouse",
        &["1 Example Street", "Long Beach, CA 90805"],
    )
}

fn ar_invoice_on(
    letterhead: Letterhead,
    orientation: Orientation,
    line_count: usize,
) -> crate::ar_invoice::ArInvoice {
    let mut record = crate::ar_invoice::tests::sample(
        items(line_count),
        Some(COMMENTS.to_string()),
        generated_at(),
    );
    record.source_reference = Some("SAP 48213".to_string());
    record.bill_to = bill_to();
    record.ship_to = Some(ship_to());
    crate::ar_invoice::ArInvoice::parse_in(&record, letterhead, orientation).unwrap()
}

fn render_ar_invoice(paper: Paper, orientation: Orientation, line_count: usize) -> Rendered {
    rendered(
        &ar_invoice_on(
            letterhead(paper, ONE_PIXEL_PNG.to_vec()),
            orientation,
            line_count,
        )
        .description(),
    )
}

fn ar_credit_memo_on(
    letterhead: Letterhead,
    orientation: Orientation,
    line_count: usize,
) -> crate::ar_credit_memo::ArCreditMemo {
    let mut record = crate::ar_credit_memo::tests::sample(
        items(line_count),
        Some(COMMENTS.to_string()),
        generated_at(),
    );
    record.source_reference = Some("SAP 48213".to_string());
    record.bill_to = bill_to();
    record.ship_to = Some(ship_to());
    crate::ar_credit_memo::ArCreditMemo::parse_in(&record, letterhead, orientation).unwrap()
}

fn render_ar_credit_memo(paper: Paper, orientation: Orientation, line_count: usize) -> Rendered {
    rendered(
        &ar_credit_memo_on(
            letterhead(paper, ONE_PIXEL_PNG.to_vec()),
            orientation,
            line_count,
        )
        .description(),
    )
}

fn purchase_request_on(
    letterhead: Letterhead,
    orientation: Orientation,
    line_count: usize,
) -> crate::purchase_request::PurchaseRequest {
    let mut record = crate::purchase_request::tests::sample(
        items(line_count),
        Some(COMMENTS.to_string()),
        generated_at(),
    );
    record.source_reference = Some("SAP 48213".to_string());
    record.ship_to = Some(our_warehouse());
    crate::purchase_request::PurchaseRequest::parse_in(&record, letterhead, orientation).unwrap()
}

fn render_purchase_request(paper: Paper, orientation: Orientation, line_count: usize) -> Rendered {
    rendered(
        &purchase_request_on(
            letterhead(paper, ONE_PIXEL_PNG.to_vec()),
            orientation,
            line_count,
        )
        .description(),
    )
}

fn purchase_order_on(
    letterhead: Letterhead,
    orientation: Orientation,
    line_count: usize,
) -> crate::purchase_order::PurchaseOrder {
    let mut record = crate::purchase_order::tests::sample(
        items(line_count),
        Some(COMMENTS.to_string()),
        generated_at(),
    );
    record.source_reference = Some("SAP 48213".to_string());
    record.vendor = vendor();
    record.ship_to = Some(our_warehouse());
    crate::purchase_order::PurchaseOrder::parse_in(&record, letterhead, orientation).unwrap()
}

fn render_purchase_order(paper: Paper, orientation: Orientation, line_count: usize) -> Rendered {
    rendered(
        &purchase_order_on(
            letterhead(paper, ONE_PIXEL_PNG.to_vec()),
            orientation,
            line_count,
        )
        .description(),
    )
}

fn ap_invoice_on(
    letterhead: Letterhead,
    orientation: Orientation,
    line_count: usize,
) -> crate::ap_invoice::ApInvoice {
    let mut record = crate::ap_invoice::tests::sample(
        items(line_count),
        Some(COMMENTS.to_string()),
        generated_at(),
    );
    record.source_reference = Some("SAP 48213".to_string());
    record.vendor = vendor();
    record.ship_to = Some(our_warehouse());
    crate::ap_invoice::ApInvoice::parse_in(&record, letterhead, orientation).unwrap()
}

fn render_ap_invoice(paper: Paper, orientation: Orientation, line_count: usize) -> Rendered {
    rendered(
        &ap_invoice_on(
            letterhead(paper, ONE_PIXEL_PNG.to_vec()),
            orientation,
            line_count,
        )
        .description(),
    )
}

fn ap_credit_memo_on(
    letterhead: Letterhead,
    orientation: Orientation,
    line_count: usize,
) -> crate::ap_credit_memo::ApCreditMemo {
    let mut record = crate::ap_credit_memo::tests::sample(
        items(line_count),
        Some(COMMENTS.to_string()),
        generated_at(),
    );
    record.source_reference = Some("SAP 48213".to_string());
    record.vendor = vendor();
    record.ship_to = Some(our_warehouse());
    crate::ap_credit_memo::ApCreditMemo::parse_in(&record, letterhead, orientation).unwrap()
}

fn render_ap_credit_memo(paper: Paper, orientation: Orientation, line_count: usize) -> Rendered {
    rendered(
        &ap_credit_memo_on(
            letterhead(paper, ONE_PIXEL_PNG.to_vec()),
            orientation,
            line_count,
        )
        .description(),
    )
}

fn fbr_logo() -> Vec<u8> {
    std::fs::read(designs_directory().join("fbr_logo.png")).unwrap()
}

fn designs_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../designs")
}

fn design_path(name: &str) -> PathBuf {
    designs_directory().join(format!("{name}.svg"))
}

fn elements_by_id(svg: &str) -> BTreeMap<String, String> {
    svg.lines()
        .filter_map(|line| {
            let after_id = line.split_once(" id=\"")?.1;
            let id = after_id.split_once('"')?.0;
            Some((id.to_string(), line.to_string()))
        })
        .collect()
}

fn ids_in_order(svg: &str) -> Vec<String> {
    svg.lines()
        .filter_map(|line| {
            let after_id = line.split_once(" id=\"")?.1;
            Some(after_id.split_once('"')?.0.to_string())
        })
        .collect()
}

fn differences(design: &str, rendered: &str) -> Vec<String> {
    let design_elements = elements_by_id(design);
    let rendered_elements = elements_by_id(rendered);
    let ids: BTreeSet<&String> = design_elements
        .keys()
        .chain(rendered_elements.keys())
        .collect();
    ids.into_iter()
        .filter_map(
            |id| match (design_elements.get(id), rendered_elements.get(id)) {
                (Some(drawn), Some(rendered)) if drawn == rendered => None,
                (Some(drawn), Some(rendered)) => Some(format!(
                    "{id} changed\n    design: {drawn}\n    code:   {rendered}"
                )),
                (Some(_), None) => Some(format!(
                    "{id} is in the design but the code no longer draws it"
                )),
                (None, _) => Some(format!(
                    "{id} is drawn by the code but missing from the design"
                )),
            },
        )
        .collect()
}

fn every_layout() -> Vec<(&'static str, Paper, Orientation, Render)> {
    let mut layouts = Vec::new();
    for (name, _, orientations, render) in BUILT_DOCUMENTS {
        for paper in EVERY_PAPER {
            for &orientation in orientations {
                layouts.push((name, paper, orientation, render));
            }
        }
    }
    layouts
}

#[test]
fn every_built_document_matches_its_design() {
    let update = std::env::var_os(UPDATE_VARIABLE).is_some();
    let mut problems = Vec::new();
    for (name, orientation, _, render) in BUILT_DOCUMENTS {
        let pages = render(DESIGN_PAPER, orientation, DESIGN_LINE_COUNT).pages;
        assert_eq!(pages.len(), 1, "the {name} design sample must fit one page");
        let rendered = &pages[0];
        let path = design_path(name);
        if update {
            std::fs::write(&path, rendered).unwrap();
            continue;
        }
        let design = std::fs::read_to_string(&path).unwrap_or_default();
        let found = differences(&design, rendered);
        if !found.is_empty() || &design != rendered {
            problems.push(format!(
                "{name}: {} element differences\n  {}",
                found.len(),
                found.join("\n  ")
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "the code no longer draws what designs/ shows. Review the changes, then run \
         {UPDATE_VARIABLE}=1 cargo test to accept them.\n\n{}",
        problems.join("\n\n")
    );
}

#[test]
fn every_element_on_every_page_has_its_own_well_formed_id() {
    for (name, paper, orientation, render) in every_layout() {
        let pages = render(paper, orientation, MANY_LINES).pages;
        for (page_index, page) in pages.iter().enumerate() {
            let place = format!("{name} {paper:?} {orientation:?} page {page_index}");
            let mut seen = BTreeSet::new();
            for id in ids_in_order(page) {
                let well_formed = id.split('.').all(|segment| {
                    !segment.is_empty()
                        && segment
                            .chars()
                            .all(|character| matches!(character, 'a'..='z' | '0'..='9' | '_'))
                });
                assert!(well_formed, "{place}: {id} breaks the scheme");
                assert!(seen.insert(id.clone()), "{place}: {id} appears twice");
            }
        }
    }
}

#[test]
fn every_header_row_fits_its_page_side_by_side() {
    for (name, paper, orientation, render) in every_layout() {
        let fit = render(paper, orientation, 1);
        assert!(
            fit.widest_header_row <= usize::from(fit.panels_across),
            "{name} on {paper:?} {orientation:?} puts {} panels in a row, more than the {} that fit",
            fit.widest_header_row,
            fit.panels_across
        );
    }
}

fn attribute<'line>(line: &'line str, name: &str) -> Option<&'line str> {
    line.split_once(&format!(" {name}=\""))
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(value, _)| value)
}

fn millimetres(line: &str, name: &str) -> f64 {
    attribute(line, name).unwrap().parse().unwrap()
}

fn text_content(line: &str) -> String {
    let inner = line.split_once('>').unwrap().1;
    let inner = inner.strip_suffix("</text>").unwrap();
    inner
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn cell_id_for(text_id: &str) -> Option<String> {
    if let Some(base) = text_id.strip_suffix(".text") {
        return Some(format!("{base}.cell"));
    }
    let (base, position) = text_id.rsplit_once('.')?;
    let base = base.strip_suffix(".line")?;
    position.parse::<usize>().ok()?;
    Some(format!("{base}.cell"))
}

fn text_span_mm(line: &str) -> (f64, f64) {
    let characters = u32::try_from(text_content(line).chars().count()).unwrap();
    let text_width_mm = f64::from(characters) * CHARACTER_WIDTH_MM;
    let anchor_mm = millimetres(line, "x");
    if line.contains("text-anchor:end") {
        (anchor_mm - text_width_mm, anchor_mm)
    } else if line.contains("text-anchor:middle") {
        (
            anchor_mm - text_width_mm / 2.0,
            anchor_mm + text_width_mm / 2.0,
        )
    } else {
        (anchor_mm, anchor_mm + text_width_mm)
    }
}

#[test]
fn all_text_keeps_its_padding_inside_its_cell_on_every_page() {
    let padding_mm = f64::from(PADDING_COLUMNS) * CHARACTER_WIDTH_MM;
    for (name, paper, orientation, render) in every_layout() {
        let pages = render(paper, orientation, MANY_LINES).pages;
        for (page_index, page) in pages.iter().enumerate() {
            let elements = elements_by_id(page);
            for (id, line) in &elements {
                if !line.starts_with("<text") {
                    continue;
                }
                let Some(cell) = cell_id_for(id).and_then(|cell_id| elements.get(&cell_id)) else {
                    continue;
                };
                let cell_left_mm = millimetres(cell, "x");
                let cell_right_mm = cell_left_mm + millimetres(cell, "width");
                let (text_left_mm, text_right_mm) = text_span_mm(line);
                assert!(
                    text_left_mm + MEASUREMENT_TOLERANCE_MM >= cell_left_mm + padding_mm
                        && text_right_mm <= cell_right_mm - padding_mm + MEASUREMENT_TOLERANCE_MM,
                    "{name} {paper:?} {orientation:?} page {page_index}: {id} runs into the padding of its cell"
                );
            }
        }
    }
}

fn x_of(svg: &str, id: &str) -> String {
    let marker = format!(" id=\"{id}\"");
    let line = svg.lines().find(|line| line.contains(&marker)).unwrap();
    attribute(line, "x").unwrap().to_string()
}

#[test]
fn the_title_ends_level_with_right_aligned_values_on_every_landscape_page() {
    for paper in EVERY_PAPER {
        let page = Page::new(paper, Orientation::Landscape);
        let pages = sample_sales_order(paper, Orientation::Landscape, 1)
            .description()
            .render_svg()
            .unwrap();
        let title_x_mm: f64 = x_of(&pages[0], "document.title").parse().unwrap();
        let right_edge_mm = f64::from(page.grid.x_mm(page.columns - crate::style::PADDING_COLUMNS));
        assert!((title_x_mm - right_edge_mm).abs() < MEASUREMENT_TOLERANCE_MM * 10.0);
    }
}

#[test]
fn write_the_sample_quotation_when_asked() {
    let Some(directory) = std::env::var_os(SAMPLE_DIRECTORY_VARIABLE) else {
        return;
    };
    let directory = PathBuf::from(directory);
    let logo = std::fs::read(designs_directory().join("fbr_logo.png")).unwrap();
    let letterhead = letterhead(Paper::UsLetter, logo);
    let quotation = sales_quotation_on(letterhead, Orientation::Landscape, SAMPLE_LINE_COUNT);
    let path = directory.join("sales_quotation_landscape.pdf");
    std::fs::write(path, quotation.render().unwrap()).unwrap();
    let logo = std::fs::read(designs_directory().join("fbr_logo.png")).unwrap();
    let a4 = sales_quotation_on(
        crate::designs::letterhead(Paper::A4, logo),
        Orientation::Landscape,
        SAMPLE_LINE_COUNT,
    );
    let a4_path = directory.join("sales_quotation_landscape_a4.pdf");
    std::fs::write(a4_path, a4.render().unwrap()).unwrap();
    let logo = std::fs::read(designs_directory().join("fbr_logo.png")).unwrap();
    let packing_list = packing_list_on(
        crate::designs::letterhead(Paper::UsLetter, logo),
        Orientation::Landscape,
        SAMPLE_LINE_COUNT,
    );
    let packing_list_path = directory.join("packing_list_landscape.pdf");
    std::fs::write(packing_list_path, packing_list.render().unwrap()).unwrap();
    let document = ar_invoice_on(
        crate::designs::letterhead(Paper::UsLetter, fbr_logo()),
        Orientation::Landscape,
        SAMPLE_LINE_COUNT,
    );
    std::fs::write(
        directory.join("ar_invoice_landscape.pdf"),
        document.render().unwrap(),
    )
    .unwrap();
    let document = ar_credit_memo_on(
        crate::designs::letterhead(Paper::UsLetter, fbr_logo()),
        Orientation::Landscape,
        SAMPLE_LINE_COUNT,
    );
    std::fs::write(
        directory.join("ar_credit_memo_landscape.pdf"),
        document.render().unwrap(),
    )
    .unwrap();
    let document = purchase_request_on(
        crate::designs::letterhead(Paper::UsLetter, fbr_logo()),
        Orientation::Landscape,
        SAMPLE_LINE_COUNT,
    );
    std::fs::write(
        directory.join("purchase_request_landscape.pdf"),
        document.render().unwrap(),
    )
    .unwrap();
    let document = purchase_order_on(
        crate::designs::letterhead(Paper::UsLetter, fbr_logo()),
        Orientation::Landscape,
        SAMPLE_LINE_COUNT,
    );
    std::fs::write(
        directory.join("purchase_order_landscape.pdf"),
        document.render().unwrap(),
    )
    .unwrap();
    let document = ap_invoice_on(
        crate::designs::letterhead(Paper::UsLetter, fbr_logo()),
        Orientation::Landscape,
        SAMPLE_LINE_COUNT,
    );
    std::fs::write(
        directory.join("ap_invoice_landscape.pdf"),
        document.render().unwrap(),
    )
    .unwrap();
    let document = ap_credit_memo_on(
        crate::designs::letterhead(Paper::UsLetter, fbr_logo()),
        Orientation::Landscape,
        SAMPLE_LINE_COUNT,
    );
    std::fs::write(
        directory.join("ap_credit_memo_landscape.pdf"),
        document.render().unwrap(),
    )
    .unwrap();
}

const LONGEST_TITLE_CHARACTERS: u16 = 16;
const TITLE_COLUMNS_PER_CHARACTER: u16 = 2;

#[test]
fn every_letterhead_block_fits_its_slot_on_every_landscape_page() {
    let padding = crate::style::PADDING_COLUMNS;
    let block_columns = u16::try_from(crate::letterhead::LETTERHEAD_LINE_CHARACTERS).unwrap();
    for paper in EVERY_PAPER {
        let page = Page::new(paper, Orientation::Landscape);
        let number_columns =
            crate::sections::DetailValues::for_document_panel(page).characters() * 3 / 2;
        assert!(
            number_columns <= usize::from(page.panel_columns),
            "{paper:?}: the longest document number overflows the title slot"
        );
        for slot in 1..3 {
            let block_end = page.panel_first_column(slot) + padding + block_columns;
            assert!(
                block_end <= page.panel_first_column(slot + 1),
                "{paper:?}: letterhead slot {slot} overflows into the next"
            );
        }
        let identifiers_end = page.panel_first_column(2) + padding + block_columns;
        let title_start =
            page.columns - padding - LONGEST_TITLE_CHARACTERS * TITLE_COLUMNS_PER_CHARACTER;
        assert!(
            identifiers_end + padding <= title_start,
            "{paper:?}: the longest title runs into the identifiers"
        );
    }
}
