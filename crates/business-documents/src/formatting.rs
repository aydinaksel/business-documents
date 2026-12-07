use chrono::NaiveDate;
use rust_decimal::{Decimal, RoundingStrategy};

pub(crate) const QUANTITY_DECIMAL_PLACES: u8 = 2;
const DIGITS_PER_GROUP: usize = 3;

#[must_use]
pub fn format_figure(value: Decimal, decimal_places: u8) -> String {
    let rounded = value.round_dp_with_strategy(
        u32::from(decimal_places),
        RoundingStrategy::MidpointAwayFromZero,
    );
    let unsigned = format!("{:.*}", usize::from(decimal_places), rounded.abs());
    let sign = if rounded.is_sign_negative() && !rounded.is_zero() {
        "-"
    } else {
        ""
    };
    match unsigned.split_once('.') {
        Some((whole, fraction)) => format!("{sign}{}.{fraction}", group_thousands(whole)),
        None => format!("{sign}{}", group_thousands(&unsigned)),
    }
}

fn group_thousands(digits: &str) -> String {
    let digit_count = digits.chars().count();
    let mut grouped =
        String::with_capacity(digit_count.saturating_add(digit_count / DIGITS_PER_GROUP));
    for (position, digit) in digits.chars().enumerate() {
        let remaining = digit_count.saturating_sub(position);
        if position > 0 && remaining % DIGITS_PER_GROUP == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[must_use]
pub fn format_date(date: NaiveDate) -> String {
    date.format("%d %b %Y").to_string().to_uppercase()
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use proptest::prelude::{prop_assert_eq, proptest};
    use rust_decimal::Decimal;

    use super::{format_date, format_figure};

    #[test]
    fn figures_carry_two_places_and_thousands_separators() {
        assert_eq!(
            format_figure(Decimal::new(123_456_789, 2), 2),
            "1,234,567.89"
        );
        assert_eq!(format_figure(Decimal::new(5, 1), 2), "0.50");
        assert_eq!(format_figure(Decimal::new(100_000, 0), 2), "100,000.00");
        assert_eq!(format_figure(Decimal::new(-12_345, 1), 2), "-1,234.50");
        assert_eq!(format_figure(Decimal::new(12_345, 4), 2), "1.23");
        assert_eq!(format_figure(Decimal::new(-1, 3), 2), "0.00");
    }

    #[test]
    fn figures_follow_the_decimal_places_asked_for() {
        assert_eq!(format_figure(Decimal::new(1_234_567, 0), 0), "1,234,567");
        assert_eq!(format_figure(Decimal::new(12_345, 1), 0), "1,235");
        assert_eq!(format_figure(Decimal::new(-4, 1), 0), "0");
        assert_eq!(format_figure(Decimal::new(12_345_675, 4), 3), "1,234.568");
        assert_eq!(format_figure(Decimal::new(5, 0), 3), "5.000");
    }

    #[test]
    fn dates_read_day_month_year() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        assert_eq!(format_date(date), "07 DEC 2026");
    }

    proptest! {
        #[test]
        fn figures_keep_their_value(
            minor_units in -10_000_000_000_i64..10_000_000_000_i64,
            decimal_places in 0_u8..=4,
        ) {
            let value = Decimal::new(minor_units, u32::from(decimal_places));
            let formatted = format_figure(value, decimal_places);
            let reparsed: Decimal = formatted.replace(',', "").parse().unwrap();
            prop_assert_eq!(reparsed, value);
            let shown_places = formatted.split_once('.').map_or(0, |(_, fraction)| fraction.len());
            prop_assert_eq!(shown_places, usize::from(decimal_places));
        }
    }
}
