//! Revisiones del servidor. La confianza que diga el modelo no es veredicto:
//! lo es el cuadre de cada línea y del total, el dígito de verificación del
//! NIT y la fecha.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;

use crate::procurement::nit_dv;

/// Diferencia que se acepta entre la suma de las líneas y el total ($100).
pub const TOTAL_TOLERANCE: Decimal = Decimal::from_parts(100, 0, 0, false, 0);
/// Diferencia que se acepta en cada línea (redondeos de la factura).
pub const LINE_TOLERANCE: Decimal = Decimal::from_parts(50, 0, 0, false, 0);
/// Una factura de más de estos días se marca como vieja.
pub const MAX_AGE_DAYS: i64 = 120;

/// El NIT pasa el dígito de verificación de la DIAN. `None` si no hay NIT o
/// no hay dígito para comparar.
pub fn nit_valid(nit: Option<&str>, dv: Option<&str>) -> Option<bool> {
    let nit: String = nit?.chars().filter(char::is_ascii_digit).collect();
    if nit.is_empty() {
        return None;
    }
    let dv = dv?.trim();
    Some(dv == nit_dv(&nit).to_string())
}

/// La fecha no es futura ni tiene más de 120 días.
pub fn date_ok(issue: Option<NaiveDate>, today: NaiveDate) -> Option<bool> {
    let issue = issue?;
    Some(issue <= today && (today - issue).num_days() <= MAX_AGE_DAYS)
}

/// Total sin impuestos de una línea: cantidad × costo − descuento.
pub fn line_net(qty: Decimal, unit_cost: Decimal, discount: Decimal) -> Decimal {
    (qty * unit_cost - discount).round_dp(2)
}

/// Impuesto de la línea según su tarifa.
pub fn line_tax(net: Decimal, tax_rate: Option<Decimal>) -> Decimal {
    (net * tax_rate.unwrap_or(Decimal::ZERO) / Decimal::from(100)).round_dp(2)
}

/// `cant × costo − descuento (+ impuestos) ≈ total de la línea`. Se acepta
/// el total con o sin impuestos porque las facturas impresas traen los dos.
pub fn line_ok(
    qty: Decimal,
    unit_cost: Option<Decimal>,
    discount: Decimal,
    tax_rate: Option<Decimal>,
    icl: Decimal,
    line_total: Option<Decimal>,
) -> bool {
    let (Some(cost), Some(total)) = (unit_cost, line_total) else {
        return true;
    };
    let net = line_net(qty, cost, discount);
    let with_tax = net + line_tax(net, tax_rate) + icl;
    (net - total).abs() <= LINE_TOLERANCE || (with_tax - total).abs() <= LINE_TOLERANCE
}

/// Suma de las líneas con impuestos (lo que se compara con el total).
pub fn lines_sum<I>(lines: I) -> Decimal
where
    I: IntoIterator<Item = (Decimal, Option<Decimal>, Decimal, Option<Decimal>, Decimal)>,
{
    lines
        .into_iter()
        .map(|(qty, cost, discount, rate, icl)| {
            let net = line_net(qty, cost.unwrap_or(Decimal::ZERO), discount);
            net + line_tax(net, rate) + icl
        })
        .sum()
}

pub fn totals_match(sum: Decimal, total: Option<Decimal>) -> Option<bool> {
    total.map(|t| (sum - t).abs() <= TOTAL_TOLERANCE)
}

/// Costo por unidad de inventario: el de la presentación menos su parte del
/// descuento, más su parte del ICL (que no se descuenta), entre el factor.
pub fn unit_cost_per_unit(
    qty: Decimal,
    pack_cost: Decimal,
    discount: Decimal,
    icl: Decimal,
    pack_factor: Decimal,
) -> Decimal {
    if pack_factor <= Decimal::ZERO {
        return Decimal::ZERO;
    }
    let per_pack = if qty > Decimal::ZERO {
        pack_cost + (icl - discount) / qty
    } else {
        pack_cost
    };
    (per_pack.max(Decimal::ZERO) / pack_factor).round_dp(4)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CostAlert {
    pub avg_cost: Option<Decimal>,
    pub new_unit_cost: Decimal,
    pub change_pct: Option<Decimal>,
    pub sale_price: Option<Decimal>,
    pub new_margin_pct: Option<Decimal>,
}

/// Cuánto cambia el costo contra el promedio y cómo queda el margen con el
/// precio de venta actual (sin IVA).
pub fn cost_alert(
    avg_cost: Option<Decimal>,
    new_unit_cost: Decimal,
    sale_price: Option<Decimal>,
) -> CostAlert {
    let hundred = Decimal::from(100);
    let avg = avg_cost.filter(|a| *a > Decimal::ZERO);
    let sale = sale_price.filter(|s| *s > Decimal::ZERO);
    CostAlert {
        avg_cost: avg.map(|a| a.round_dp(2)),
        new_unit_cost: new_unit_cost.round_dp(2),
        change_pct: avg.map(|a| ((new_unit_cost - a) / a * hundred).round_dp(2)),
        sale_price: sale.map(|s| s.round_dp(2)),
        new_margin_pct: sale.map(|s| ((s - new_unit_cost) / s * hundred).round_dp(2)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn digito_de_verificacion_del_nit() {
        // Pesos DIAN 3, 7, 13, 17, 19, 23, 29, 37, 41… de derecha a izquierda.
        assert_eq!(nit_valid(Some("900456789"), Some("4")), Some(true));
        assert_eq!(nit_valid(Some("901234567"), Some("7")), Some(true));
        assert_eq!(nit_valid(Some("900.456.789"), Some("4")), Some(true));
        assert_eq!(nit_valid(Some("900456789"), Some("5")), Some(false));
        assert_eq!(nit_valid(Some("800197268"), Some("4")), Some(true));
        assert_eq!(nit_valid(None, Some("4")), None);
        assert_eq!(nit_valid(Some("900456789"), None), None);
    }

    #[test]
    fn fecha_ni_futura_ni_vieja() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        assert_eq!(date_ok(Some(today), today), Some(true));
        assert_eq!(date_ok(today.succ_opt(), today), Some(false));
        assert_eq!(
            date_ok(NaiveDate::from_ymd_opt(2026, 8, 7), today),
            Some(true)
        );
        assert_eq!(
            date_ok(NaiveDate::from_ymd_opt(2026, 8, 6), today),
            Some(false)
        );
        assert_eq!(date_ok(None, today), None);
    }

    #[test]
    fn cuadre_de_linea_con_o_sin_impuestos() {
        // 2 × 480.000 = 960.000 sin IVA.
        assert!(line_ok(
            d("2"),
            Some(d("480000")),
            d("0"),
            Some(d("5")),
            d("0"),
            Some(d("960000"))
        ));
        // con IVA 5 % y ICL 62.400
        assert!(line_ok(
            d("2"),
            Some(d("480000")),
            d("0"),
            Some(d("5")),
            d("62400"),
            Some(d("1070400"))
        ));
        // descuento
        assert!(line_ok(
            d("1"),
            Some(d("600000")),
            d("12000"),
            None,
            d("0"),
            Some(d("588000"))
        ));
        // no cuadra
        assert!(!line_ok(
            d("3"),
            Some(d("480000")),
            d("0"),
            Some(d("5")),
            d("0"),
            Some(d("960000"))
        ));
        // sin total no se puede decir nada
        assert!(line_ok(d("3"), Some(d("1")), d("0"), None, d("0"), None));
    }

    #[test]
    fn cuadre_de_totales_con_tolerancia() {
        let sum = lines_sum([
            (d("2"), Some(d("480000")), d("0"), Some(d("5")), d("62400")),
            (
                d("1"),
                Some(d("600000")),
                d("12000"),
                Some(d("5")),
                d("36000"),
            ),
        ]);
        assert_eq!(sum, d("1723800"));
        assert_eq!(totals_match(sum, Some(d("1723850"))), Some(true));
        assert_eq!(totals_match(sum, Some(d("1724000"))), Some(false));
        assert_eq!(totals_match(sum, None), None);
    }

    #[test]
    fn costo_por_unidad_con_descuento_e_icl() {
        // caja de 12 a 480.000 con 62.400 de ICL en 2 cajas: (480.000 + 31.200) / 12
        assert_eq!(
            unit_cost_per_unit(d("2"), d("480000"), d("0"), d("62400"), d("12")),
            d("42600")
        );
        // descuento de 12.000 en 1 caja de 24
        assert_eq!(
            unit_cost_per_unit(d("1"), d("600000"), d("12000"), d("0"), d("24")),
            d("24500")
        );
        assert_eq!(
            unit_cost_per_unit(d("1"), d("100"), d("0"), d("0"), d("0")),
            d("0")
        );
    }

    #[test]
    fn alerta_de_costo_y_margen() {
        let a = cost_alert(Some(d("40000")), d("45000"), Some(d("60000")));
        assert_eq!(a.change_pct, Some(d("12.50")));
        assert_eq!(a.new_margin_pct, Some(d("25.00")));
        let sin_historia = cost_alert(Some(d("0")), d("45000"), None);
        assert_eq!(sin_historia.avg_cost, None);
        assert_eq!(sin_historia.change_pct, None);
        assert_eq!(sin_historia.new_margin_pct, None);
    }
}
