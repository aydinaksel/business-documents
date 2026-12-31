use std::error::Error;

use business_documents::{
    Letterhead, LetterheadRecord, Paper, PartyRecord, PricedItemsRecord, PricedLineRecord,
    SalesQuotation, SalesQuotationRecord, UnitOfMeasure,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;

const SAMPLE_LINE_COUNT: u32 = 12;
const SHORT_DESCRIPTION: &str = "CARRARA WHITE HONED MARBLE TILE 12X24";
const LONG_DESCRIPTION: &str = "CALACATTA GOLD POLISHED MARBLE TILE 24X48 RECTIFIED EDGE, PREMIUM SELECTION WITH MATCHED VEINING";

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let (Some(logo_path), Some(output_path)) = (arguments.next(), arguments.next()) else {
        return Err("usage: sales_quotation <logo.png> <output.pdf>".into());
    };
    let letterhead = Letterhead::try_from(LetterheadRecord {
        paper: Paper::A4,
        logo_png: std::fs::read(logo_path)?,
        company_name: "EXAMPLE TRADING LTD".to_string(),
        address_lines: vec![
            "1 EXAMPLE STREET".to_string(),
            "LONDON EC1A 1AA".to_string(),
            "UNITED KINGDOM".to_string(),
        ],
        identifier_lines: vec![
            "CO. NO. 01234567".to_string(),
            "REGISTERED IN ENGLAND & WALES".to_string(),
            "VAT NO. 123 4567 89".to_string(),
            "+44 20 7946 0000".to_string(),
            "SALES@EXAMPLE.COM".to_string(),
        ],
    })?;
    let quotation = SalesQuotation::parse(&sample_quotation()?, letterhead)?;
    std::fs::write(output_path, quotation.render()?)?;
    Ok(())
}

fn sample_quotation() -> Result<SalesQuotationRecord, Box<dyn Error>> {
    let lines = (1..=SAMPLE_LINE_COUNT)
        .map(sample_line)
        .collect::<Option<Vec<_>>>()
        .ok_or("sample line overflowed")?;
    let subtotal: Decimal = lines.iter().map(|line| line.line_total).sum();
    let discount_total = Decimal::new(5_000, 2);
    let freight_total = Decimal::new(25_000, 2);
    let tax_total = Decimal::new(43_210, 2);
    let grand_total = subtotal
        .checked_sub(discount_total)
        .and_then(|total| total.checked_add(freight_total))
        .and_then(|total| total.checked_add(tax_total))
        .ok_or("sample total overflowed")?;
    Ok(SalesQuotationRecord {
        quotation_number: "100245".to_string(),
        customer_number: "C00123".to_string(),
        quotation_date: NaiveDate::from_ymd_opt(2026, 12, 7).ok_or("invalid date")?,
        valid_until: NaiveDate::from_ymd_opt(2027, 1, 6).ok_or("invalid date")?,
        buyer: Some("JANE SMITH".to_string()),
        purchase_order_number: Some("PO-55821".to_string()),
        date_requested: NaiveDate::from_ymd_opt(2026, 12, 20),
        salesperson: Some("ALEX MORGAN".to_string()),
        payment_terms: Some("NET 30".to_string()),
        extra_details: Vec::new(),
        generated_at: chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now()),
        source_reference: None,
        bill_to: PartyRecord {
            name: "01-METAIRIE -SCP DIST".to_string(),
            address_lines: vec![
                "455 LARKSPUR DR APT 23".to_string(),
                "BAVIERA CA 92908-4601".to_string(),
            ],
        },
        ship_to: Some(PartyRecord {
            name: "01-METAIRIE -SCP DIST".to_string(),
            address_lines: vec![
                "1234 MAIN STREET APT 56".to_string(),
                "SPRINGFIELD IL 62701".to_string(),
            ],
        }),
        items: PricedItemsRecord {
            currency: "GBP".to_string(),
            lines,
            subtotal,
            discount_total,
            freight_total,
            tax_total,
            grand_total,
        },
        comments: Some(
            "PRICES VALID FOR 30 DAYS. DELIVERY 2-3 WEEKS FROM ORDER CONFIRMATION.\n\
             MATERIAL IS NATURAL STONE; SHADE AND VEINING VARY BETWEEN LOTS."
                .to_string(),
        ),
    })
}

fn sample_line(number: u32) -> Option<PricedLineRecord> {
    let multiplier = Decimal::from(number);
    let quantity = Decimal::new(12_550, 2).checked_mul(multiplier)?;
    let unit_price = Decimal::new(37, 2)
        .checked_mul(multiplier)?
        .checked_add(Decimal::new(899, 2))?;
    let description = if number.is_multiple_of(4) {
        LONG_DESCRIPTION
    } else {
        SHORT_DESCRIPTION
    };
    Some(PricedLineRecord {
        item_code: format!("CW-{number:04}"),
        description: description.to_string(),
        quantity,
        unit_of_measure: Some(UnitOfMeasure::SquareFeet),
        unit_price,
        line_total: quantity.checked_mul(unit_price)?.round_dp(2),
    })
}
