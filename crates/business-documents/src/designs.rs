use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use chrono::NaiveDate;
use rust_decimal::Decimal;

use crate::letterhead::{Letterhead, LetterheadRecord};
use crate::page::Page;
use crate::priced_items::{PricedItemsRecord, PricedLineRecord};
use crate::renderer::Description;
use crate::sales_order::{SalesOrder, SalesOrderRecord};
use crate::sales_quotation::{SalesQuotation, SalesQuotationRecord};
use crate::sections::{DetailFieldRecord, PartyRecord};
use crate::style::PADDING_COLUMNS;
use crate::table::TableLine;

const UPDATE_VARIABLE: &str = "UPDATE_DESIGNS";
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
    panel_capacity: u16,
}

type Render = fn(&Letterhead, usize) -> Rendered;

fn rendered<Line: TableLine>(
    description: &Description<'_, Line>,
    letterhead: &Letterhead,
) -> Rendered {
    Rendered {
        pages: description.render_svg(letterhead).unwrap(),
        widest_header_row: description.widest_header_row(),
        panel_capacity: description.page.panel_capacity(),
    }
}

const BUILT_DOCUMENTS: [(&str, Render); 2] = [
    ("sales_quotation", render_sales_quotation),
    ("sales_order", render_sales_order),
];

fn letterhead() -> Letterhead {
    Letterhead::try_from(LetterheadRecord {
        logo_png: ONE_PIXEL_PNG.to_vec(),
        company_name: "EXAMPLE TRADING LTD".to_string(),
        contact_lines: vec![
            "1 EXAMPLE STREET".to_string(),
            "LONDON EC1A 1AA".to_string(),
            "+44 20 7946 0000".to_string(),
            "SALES@EXAMPLE.COM".to_string(),
        ],
    })
    .unwrap()
}

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

fn party(name: &str, street: &str, locality: &str) -> PartyRecord {
    PartyRecord {
        name: name.to_string(),
        address_lines: vec![street.to_string(), locality.to_string()],
    }
}

fn line(item_code: &str, description: &str, quantity: i64, unit_price: i64) -> PricedLineRecord {
    let quantity = Decimal::new(quantity, 2);
    let unit_price = Decimal::new(unit_price, 2);
    PricedLineRecord {
        item_code: item_code.to_string(),
        description: description.to_string(),
        quantity,
        unit_of_measure: Some("SQFT".to_string()),
        unit_price,
        line_total: quantity.checked_mul(unit_price).unwrap().round_dp(2),
    }
}

fn items(line_count: usize) -> PricedItemsRecord {
    let samples = [
        line(
            "CW-0001",
            "CARRARA WHITE HONED MARBLE TILE 12X24",
            12_550,
            936,
        ),
        line(
            "CG-0002",
            "CALACATTA GOLD POLISHED MARBLE TILE 24X48 RECTIFIED EDGE, PREMIUM SELECTION WITH MATCHED VEINING",
            50_200,
            1_047,
        ),
        line(
            "NM-0003",
            "NERO MARQUINA POLISHED MARBLE MOSAIC 2X2",
            8_000,
            2_215,
        ),
    ];
    let lines: Vec<PricedLineRecord> = samples.iter().cycle().take(line_count).cloned().collect();
    let subtotal: Decimal = lines.iter().map(|line| line.line_total).sum();
    let discount_total = Decimal::new(5_000, 2);
    let freight_total = Decimal::new(25_000, 2);
    let tax_total = Decimal::new(43_210, 2);
    PricedItemsRecord {
        currency: "GBP".to_string(),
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
        value: "FOB SOUTHAMPTON".to_string(),
    }]
}

const COMMENTS: &str = "PRICES VALID FOR 30 DAYS. DELIVERY 2-3 WEEKS FROM ORDER CONFIRMATION.\n\
                        MATERIAL IS NATURAL STONE; SHADE AND VEINING VARY BETWEEN LOTS.";

fn render_sales_quotation(letterhead: &Letterhead, line_count: usize) -> Rendered {
    let quotation = SalesQuotation::try_from(SalesQuotationRecord {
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
        bill_to: party(
            "RIVERSIDE INTERIORS LTD",
            "455 LARKSPUR DRIVE",
            "BRISTOL BS1 4DJ",
        ),
        ship_to: Some(party(
            "RIVERSIDE TOWER SITE",
            "12 QUAYSIDE ROAD",
            "BRISTOL BS1 6XY",
        )),
        items: items(line_count),
        comments: Some(COMMENTS.to_string()),
    })
    .unwrap();
    rendered(&quotation.description(), letterhead)
}

fn render_sales_order(letterhead: &Letterhead, line_count: usize) -> Rendered {
    rendered(&sample_sales_order(line_count).description(), letterhead)
}

fn sample_sales_order(line_count: usize) -> SalesOrder {
    SalesOrder::try_from(SalesOrderRecord {
        order_number: "200318".to_string(),
        customer_number: "C00123".to_string(),
        order_date: date(7),
        delivery_date: date(21),
        buyer: Some("JANE SMITH".to_string()),
        purchase_order_number: Some("PO-55821".to_string()),
        salesperson: Some("ALEX MORGAN".to_string()),
        payment_terms: Some("NET 30".to_string()),
        extra_details: extra_details(),
        bill_to: party(
            "RIVERSIDE INTERIORS LTD",
            "455 LARKSPUR DRIVE",
            "BRISTOL BS1 4DJ",
        ),
        ship_to: Some(party(
            "RIVERSIDE TOWER SITE",
            "12 QUAYSIDE ROAD",
            "BRISTOL BS1 6XY",
        )),
        items: items(line_count),
        comments: Some(COMMENTS.to_string()),
    })
    .unwrap()
}

fn design_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../designs")
        .join(format!("{name}.svg"))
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

#[test]
fn every_built_document_matches_its_design() {
    let letterhead = letterhead();
    let update = std::env::var_os(UPDATE_VARIABLE).is_some();
    let mut problems = Vec::new();
    for (name, render) in BUILT_DOCUMENTS {
        let pages = render(&letterhead, 3).pages;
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
    let letterhead = letterhead();
    for (name, render) in BUILT_DOCUMENTS {
        for (page_index, page) in render(&letterhead, 40).pages.iter().enumerate() {
            let mut seen = BTreeSet::new();
            for id in elements_by_id_in_order(page) {
                let well_formed = id.split('.').all(|segment| {
                    !segment.is_empty()
                        && segment
                            .chars()
                            .all(|character| matches!(character, 'a'..='z' | '0'..='9' | '_'))
                });
                assert!(
                    well_formed,
                    "{name} page {page_index}: {id} breaks the scheme"
                );
                assert!(
                    seen.insert(id.clone()),
                    "{name} page {page_index}: {id} appears twice"
                );
            }
        }
    }
}

fn elements_by_id_in_order(svg: &str) -> Vec<String> {
    svg.lines()
        .filter_map(|line| {
            let after_id = line.split_once(" id=\"")?.1;
            Some(after_id.split_once('"')?.0.to_string())
        })
        .collect()
}

#[test]
fn every_built_document_header_fits_its_page_side_by_side() {
    let letterhead = letterhead();
    for (name, render) in BUILT_DOCUMENTS {
        let fit = render(&letterhead, 1);
        assert!(
            fit.widest_header_row <= usize::from(fit.panel_capacity),
            "{name} puts {} panels in a row, more than the {} its page holds",
            fit.widest_header_row,
            fit.panel_capacity
        );
    }
}

fn x_of(svg: &str, id: &str) -> String {
    let marker = format!(" id=\"{id}\"");
    let line = svg.lines().find(|line| line.contains(&marker)).unwrap();
    line.split_once(" x=\"")
        .unwrap()
        .1
        .split_once('"')
        .unwrap()
        .0
        .to_string()
}

#[test]
fn a_landscape_header_row_places_its_panels_where_the_packing_list_design_does() {
    let order = sample_sales_order(3);
    let mut description = order.description();
    description.page = Page::A4_LANDSCAPE;
    let mut panels = description.header.into_iter().flatten();
    let references = panels.next().unwrap();
    let parties: Vec<_> = panels.skip(1).collect();
    description.header = vec![std::iter::once(references).chain(parties).collect()];
    let pages = description.render_svg(&letterhead()).unwrap();
    let page = &pages[0];
    assert!(page.contains("width=\"297mm\" height=\"210mm\""));
    assert_eq!(
        x_of(page, "details.references.purchase_order_number.label.cell"),
        "15"
    );
    assert_eq!(x_of(page, "parties.bill_to.heading.cell"), "105");
    assert_eq!(x_of(page, "parties.ship_to.heading.cell"), "195");
    assert_eq!(x_of(page, "document.title"), "281.4");
    assert_eq!(x_of(page, "totals.grand_total.value.cell"), "252.6");
    if let Some(directory) = std::env::var_os("LANDSCAPE_PREVIEW_DIRECTORY") {
        std::fs::write(PathBuf::from(directory).join("landscape.svg"), page).unwrap();
    }
}

const CHARACTER_WIDTH_MM: f64 = 1.8;
const MEASUREMENT_TOLERANCE_MM: f64 = 0.001;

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

#[test]
fn all_text_keeps_its_padding_inside_its_cell() {
    let letterhead = letterhead();
    let padding_mm = f64::from(PADDING_COLUMNS) * CHARACTER_WIDTH_MM;
    for (name, render) in BUILT_DOCUMENTS {
        for (page_index, page) in render(&letterhead, 40).pages.iter().enumerate() {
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
                let text_width_mm =
                    f64::from(u32::try_from(text_content(line).chars().count()).unwrap())
                        * CHARACTER_WIDTH_MM;
                let anchor_mm = millimetres(line, "x");
                let (text_left_mm, text_right_mm) = if line.contains("text-anchor:end") {
                    (anchor_mm - text_width_mm, anchor_mm)
                } else if line.contains("text-anchor:middle") {
                    (
                        anchor_mm - text_width_mm / 2.0,
                        anchor_mm + text_width_mm / 2.0,
                    )
                } else {
                    (anchor_mm, anchor_mm + text_width_mm)
                };
                assert!(
                    text_left_mm + MEASUREMENT_TOLERANCE_MM >= cell_left_mm + padding_mm
                        && text_right_mm <= cell_right_mm - padding_mm + MEASUREMENT_TOLERANCE_MM,
                    "{name} page {page_index}: {id} runs into the padding of its cell"
                );
            }
        }
    }
}
