use rust_decimal::{Decimal, RoundingStrategy};

pub fn money(x: Decimal) -> Decimal {
    x.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

pub fn money_floor(x: Decimal) -> Decimal {
    x.round_dp_with_strategy(2, RoundingStrategy::ToZero)
}

/// Redondeo fiscal estándar DIAN FEV 1.9 sec. 13.3 (ROUND_HALF_EVEN / banker's rounding).
pub fn money_half_even(x: Decimal) -> Decimal {
    x.round_dp_with_strategy(2, RoundingStrategy::MidpointNearestEven)
}

/// Verifica tolerancia DIAN FEV 1.9 sec. 13.3: |sum(line_tax) - group_base * rate| <= $2.00.
pub fn within_dian_tax_tolerance(
    sum_line_tax: Decimal,
    group_base: Decimal,
    rate_fraction: Decimal,
) -> bool {
    let expected = money_half_even(group_base * rate_fraction);
    (sum_line_tax - expected).abs() <= Decimal::from(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn money_rounds_half_away_from_zero() {
        assert_eq!(money(d("0.005")), d("0.01"));
        assert_eq!(money(d("-0.005")), d("-0.01"));
        assert_eq!(money(d("1.234")), d("1.23"));
    }

    #[test]
    fn money_half_even_and_dian_tolerance() {
        assert_eq!(money_half_even(d("0.005")), d("0.00"));
        assert_eq!(money_half_even(d("0.015")), d("0.02"));
        assert_eq!(money_half_even(d("0.025")), d("0.02"));
        assert_eq!(money_half_even(d("0.505")), d("0.50"));
        assert!(within_dian_tax_tolerance(d("190.00"), d("1000.00"), d("0.19")));
        assert!(within_dian_tax_tolerance(d("191.99"), d("1000.00"), d("0.19")));
        assert!(!within_dian_tax_tolerance(d("192.01"), d("1000.00"), d("0.19")));
    }
}
