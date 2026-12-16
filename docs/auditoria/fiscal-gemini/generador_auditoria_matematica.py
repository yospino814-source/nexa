#!/usr/bin/env python3
"""
Motor independiente de referencia y generador de 10.000 casos reproducibles
para la auditoría matemática y tributaria de NEXA POS.

Semilla fija: 20261215
Precisión: Python decimal.Decimal (prec=34, IEEE 754 decimal128)
No modifica código de producción de NEXA POS.
"""

from __future__ import annotations

import csv
import json
import math
import random
from collections import defaultdict
from dataclasses import dataclass
from decimal import Decimal, ROUND_DOWN, ROUND_HALF_EVEN, ROUND_HALF_UP, getcontext
from pathlib import Path
from typing import Dict, List, Optional, Tuple

# Precisión alta (34 dígitos significativos) para el motor de referencia
getcontext().prec = 34

SEED = 20261215
CENT = Decimal("0.01")
ZERO = Decimal("0.00")
NUMERIC_14_2_MAX = Decimal("999999999999.99")


def money_half_up(x: Decimal) -> Decimal:
    """Replica exacta de backend/src/money.rs::money (MidpointAwayFromZero)."""
    return x.quantize(CENT, rounding=ROUND_HALF_UP)


def money_half_even(x: Decimal) -> Decimal:
    """Regla oficial DIAN Anexo Técnico FEV 1.9 (NTC 3711 / ROUND_HALF_EVEN)."""
    return x.quantize(CENT, rounding=ROUND_HALF_EVEN)


def money_floor(x: Decimal) -> Decimal:
    """Replica exacta de backend/src/money.rs::money_floor (ToZero)."""
    return x.quantize(CENT, rounding=ROUND_DOWN)


def nexa_allocate(amount: Decimal, weights: List[Decimal]) -> List[Decimal]:
    """Replica exacta de backend/src/pricing.rs::allocate."""
    if not weights:
        return []
    w_sum = sum(weights, Decimal("0"))
    if w_sum <= 0 or amount <= 0:
        return [ZERO for _ in weights]

    is_capped = amount <= w_sum
    shares: List[Decimal] = []
    for w in weights:
        s = money_floor(amount * w / w_sum)
        shares.append(min(s, w) if is_capped else s)

    shares_sum = sum(shares, Decimal("0"))
    diff = amount - shares_sum
    # En Rust: (diff * Decimal::from(100)).round() usa MidpointNearestEven!
    cents = (diff * Decimal(100)).quantize(Decimal("1"), rounding=ROUND_HALF_EVEN)

    if cents > 0:
        indices = list(range(len(weights)))
        indices.sort(key=lambda idx: (-weights[idx], idx))
        while cents > 0:
            incremented = False
            for idx in indices:
                if cents <= 0:
                    break
                if is_capped and shares[idx] + CENT > weights[idx]:
                    continue
                shares[idx] += CENT
                cents -= 1
                incremented = True
            if not incremented:
                break
    return shares


def nexa_invoice_xml_compute(items: List[Tuple[int, int, int]]) -> Dict[str, Decimal]:
    """
    Replica exacta de backend/src/fiscal/invoice_xml.rs::compute
    items: list of (quantity: int, unit_cents: int, rate_int: int)
    """
    groups: Dict[int, List[int]] = defaultdict(lambda: [0, 0])
    base = 0
    tax = 0
    for qty, unit_cents, rate in items:
        net = qty * unit_cents
        iva = (net * rate + 50) // 100
        base += net
        tax += iva
        groups[rate][0] += net
        groups[rate][1] += iva
    return {
        "base": Decimal(base) / Decimal(100),
        "tax": Decimal(tax) / Decimal(100),
        "total": Decimal(base + tax) / Decimal(100),
        "groups": {r: (Decimal(b) / Decimal(100), Decimal(t) / Decimal(100)) for r, (b, t) in groups.items()},
    }


def ref_dian_invoice(lines: List[Dict]) -> Dict[str, Decimal]:
    """
    Motor de referencia independiente con Decimal (prec=34) y regla DIAN FEV 1.9 (ROUND_HALF_EVEN).
    Calcula:
      - impuestos por línea (ROUND_HALF_EVEN)
      - impuestos por grupo/tarifa sobre la base acumulada del grupo (ROUND_HALF_EVEN)
    """
    groups_base: Dict[Decimal, Decimal] = defaultdict(lambda: ZERO)
    subtotal_gross = ZERO
    discount_total = ZERO
    base_total = ZERO
    tax_by_line_even = ZERO

    for ln in lines:
        gross = money_half_even(ln["qty"] * ln["unit_price"])
        disc = ln["discount_total"]
        net = gross - disc
        rate = ln["tax_rate"]
        tax_line = money_half_even(net * rate)

        subtotal_gross += gross
        discount_total += disc
        base_total += net
        tax_by_line_even += tax_line
        groups_base[rate] += net

    tax_by_group_even = ZERO
    groups_tax_even: Dict[Decimal, Decimal] = {}
    for rate, g_base in groups_base.items():
        gt = money_half_even(g_base * rate)
        groups_tax_even[rate] = gt
        tax_by_group_even += gt

    return {
        "subtotal_gross": subtotal_gross,
        "discount_total": discount_total,
        "base": base_total,
        "tax_by_line_even": tax_by_line_even,
        "tax_by_group_even": tax_by_group_even,
        "total_by_line_even": base_total + tax_by_line_even,
        "total_by_group_even": base_total + tax_by_group_even,
        "groups_base": dict(groups_base),
        "groups_tax_even": groups_tax_even,
    }


@dataclass
class DiffRecord:
    case_id: str
    suite: str
    category: str
    field: str
    nexa_value: str
    reference_value: str
    delta: str
    description: str
    input_summary: str


def run_audit() -> None:
    rng = random.Random(SEED)
    out_dir = Path(__file__).resolve().parent
    csv_path = out_dir / "04-diferencias-monetarias.csv"
    summary_path = out_dir / "04-resumen-ejecucion.json"

    diffs: List[DiffRecord] = []
    counts_by_category: Dict[str, int] = defaultdict(int)
    max_abs_delta_by_category: Dict[str, Decimal] = defaultdict(lambda: ZERO)
    minimal_case_by_category: Dict[str, Tuple[int, DiffRecord]] = {}

    def record_diff(rec: DiffRecord, complexity: int) -> None:
        diffs.append(rec)
        counts_by_category[rec.category] += 1
        d_abs = abs(Decimal(rec.delta)) if rec.delta not in ("N/A", "OVERFLOW", "PARSE_ERR") else Decimal("999999999")
        if d_abs > max_abs_delta_by_category[rec.category]:
            max_abs_delta_by_category[rec.category] = d_abs
        if rec.category not in minimal_case_by_category or complexity < minimal_case_by_category[rec.category][0]:
            minimal_case_by_category[rec.category] = (complexity, rec)

    total_cases = 0

    # =========================================================================
    # SUITE A (3.500 casos): Facturas compatibles con invoice_xml.rs (FEV preview)
    # 1..100 líneas, qty entera 1..10000, precios con/sin decimales, IVA 5% y 19%
    # =========================================================================
    for idx in range(1, 3501):
        total_cases += 1
        cid = f"A-{idx:04d}"
        n_lines = rng.choice([1, 2, 3, 5, 10, 25, 50, 100]) if idx % 5 == 0 else rng.randint(1, 100)
        xml_items: List[Tuple[int, int, int]] = []
        ref_lines: List[Dict] = []

        for _ in range(n_lines):
            qty = rng.choice([1, 2, 3, 5, 10, 100]) if rng.random() < 0.5 else rng.randint(1, 500)
            # Incluir precios con decimales y cercanos a fronteras .05 / .10 / .50
            if rng.random() < 0.35:
                unit_cents = rng.choice([10, 30, 50, 90, 110, 150, 333, 505, 1005, 1010, 2550, 9999])
            elif rng.random() < 0.65:
                unit_cents = rng.randint(1, 500000) * 100  # enteros sin centavos
            else:
                unit_cents = rng.randint(1, 50000000)  # con centavos
            rate_int = rng.choice([5, 19])
            xml_items.append((qty, unit_cents, rate_int))
            ref_lines.append({
                "qty": Decimal(qty),
                "unit_price": Decimal(unit_cents) / Decimal(100),
                "discount_total": ZERO,
                "tax_rate": Decimal(rate_int) / Decimal(100),
            })

        nexa_xml = nexa_invoice_xml_compute(xml_items)
        ref = ref_dian_invoice(ref_lines)

        # 1. Comparar XML (HALF_UP por línea) vs Referencia DIAN (HALF_EVEN por línea)
        if nexa_xml["tax"] != ref["tax_by_line_even"]:
            delta = nexa_xml["tax"] - ref["tax_by_line_even"]
            record_diff(
                DiffRecord(
                    case_id=cid,
                    suite="A_XML_PREVIEW",
                    category="ROUNDING_STRATEGY_HALF_UP_VS_DIAN_HALF_EVEN",
                    field="tax_total",
                    nexa_value=f"{nexa_xml['tax']:.2f}",
                    reference_value=f"{ref['tax_by_line_even']:.2f}",
                    delta=f"{delta:.2f}",
                    description="invoice_xml.rs redondea empates .005 hacia arriba (HALF_UP) vs DIAN Anexo 1.9 (HALF_EVEN)",
                    input_summary=f"lines={n_lines}, sample={xml_items[:3]}",
                ),
                complexity=n_lines * 1000 + abs(int(delta * 100)),
            )

        # 2. Comparar XML (suma de impuestos redondeados por línea) vs DIAN por grupo (TaxableAmount * Percent)
        if nexa_xml["tax"] != ref["tax_by_group_even"]:
            delta = nexa_xml["tax"] - ref["tax_by_group_even"]
            record_diff(
                DiffRecord(
                    case_id=cid,
                    suite="A_XML_PREVIEW",
                    category="LINE_SUM_VS_GROUP_TAX_ACCUMULATION",
                    field="TaxSubtotal.TaxAmount",
                    nexa_value=f"{nexa_xml['tax']:.2f}",
                    reference_value=f"{ref['tax_by_group_even']:.2f}",
                    delta=f"{delta:.2f}",
                    description="Acumulación de redondeo por línea diverge de TaxableAmount * Percent del grupo tributario",
                    input_summary=f"lines={n_lines}, base={nexa_xml['base']:.2f}, sample={xml_items[:3]}",
                ),
                complexity=n_lines * 1000 + (0 if abs(delta) >= Decimal("0.50") else 500),
            )

    # =========================================================================
    # SUITE B (2.500 casos): Ventas completas pricing.rs + PostgreSQL order_items
    # Incluye cantidades decimales (peso), tarifas 0/5/8/19%, descuentos manuales,
    # promo línea, promo pedido (allocate), cupón (allocate) y propina.
    # =========================================================================
    for idx in range(1, 2501):
        total_cases += 1
        cid = f"B-{idx:04d}"
        n_lines = rng.choice([1, 2, 3, 5, 10, 50, 100]) if idx % 5 == 0 else rng.randint(1, 40)

        lines_in = []
        for _ in range(n_lines):
            # Cantidades enteras y decimales (venta por peso)
            if rng.random() < 0.35:
                qty = Decimal(rng.randint(1, 5000)) / Decimal(1000)  # 0.001 .. 5.000 kg
            else:
                qty = Decimal(rng.randint(1, 50))
            if rng.random() < 0.4:
                unit_price = Decimal(rng.randint(1, 200000)) / Decimal(100)
            else:
                unit_price = Decimal(rng.randint(500, 150000))
            rate = rng.choice([Decimal("0.00"), Decimal("0.05"), Decimal("0.08"), Decimal("0.19")])
            manual_pct = Decimal(rng.choice([0, 5, 7, 10, 12, 15])) if rng.random() < 0.35 else None
            lines_in.append((qty, unit_price, rate, manual_pct))

        # Paso 1-2: bruto y descuento manual (pricing.rs)
        gross_nexa = [money_half_up(q * p) for q, p, _, _ in lines_in]
        manual_nexa = [
            min(money_half_up(g * pct / Decimal(100)), g) if pct is not None else ZERO
            for (_, _, _, pct), g in zip(lines_in, gross_nexa)
        ]
        net1 = [g - m for g, m in zip(gross_nexa, manual_nexa)]
        sum_net1 = sum(net1, ZERO)

        # Paso 5: promoción de pedido (porcentaje o fijo) con allocate()
        order_disc = [ZERO] * n_lines
        promo_reported = ZERO
        if sum_net1 > 0 and rng.random() < 0.5:
            if rng.random() < 0.5:
                pct = Decimal(rng.choice([5, 7, 10, 15, 20]))
                promo_reported = money_half_up(sum_net1 * pct / Decimal(100))
            else:
                # Probar también valores fijos con 3 decimales (sin money() en pricing.rs:341)
                if rng.random() < 0.15:
                    raw_fijo = Decimal(rng.randint(1, 50000)) / Decimal(1000)
                else:
                    raw_fijo = Decimal(rng.randint(100, 50000))
                promo_reported = min(raw_fijo, sum_net1)
            order_disc = nexa_allocate(promo_reported, net1)

        # Verificar invariante interna de pricing.rs: sum(order_disc) == promo_reported
        alloc_sum = sum(order_disc, ZERO)
        if alloc_sum != promo_reported:
            delta = alloc_sum - promo_reported
            record_diff(
                DiffRecord(
                    case_id=cid,
                    suite="B_PRICING_SALES",
                    category="ALLOCATE_FIXED_PROMO_SUBCENT_DRIFT",
                    field="order_discount_vs_promo_amount",
                    nexa_value=f"allocated={alloc_sum}, reported={promo_reported}",
                    reference_value=f"{money_half_up(promo_reported):.2f}",
                    delta=f"{delta:.4f}",
                    description="pricing.rs:341/431 no redondea PromoKind::Fijo con money(); allocate() redondea diff con HALF_EVEN y diverge de promo_spent/coupon.amount",
                    input_summary=f"lines={n_lines}, promo_fijo={promo_reported}, sum_net1={sum_net1}",
                ),
                complexity=n_lines,
            )

        net2 = [n1 - od for n1, od in zip(net1, order_disc)]
        sum_net2 = sum(net2, ZERO)

        # Paso 8: impuestos pricing.rs (HALF_UP por línea) vs Referencia DIAN (HALF_EVEN)
        nexa_tax_total = ZERO
        ref_lines = []
        for (q, p, rate, _), g, m, od, n2 in zip(lines_in, gross_nexa, manual_nexa, order_disc, net2):
            nexa_tax_total += money_half_up(n2 * rate)
            ref_lines.append({
                "qty": q,
                "unit_price": p,
                "discount_total": m + od,
                "tax_rate": rate,
            })

        ref = ref_dian_invoice(ref_lines)

        # Comparar bruto (qty * unit_price con cantidades decimales): HALF_UP vs HALF_EVEN
        nexa_gross_sum = sum(gross_nexa, ZERO)
        if nexa_gross_sum != ref["subtotal_gross"]:
            delta = nexa_gross_sum - ref["subtotal_gross"]
            record_diff(
                DiffRecord(
                    case_id=cid,
                    suite="B_PRICING_SALES",
                    category="GROSS_LINE_HALF_UP_VS_HALF_EVEN",
                    field="subtotal_gross",
                    nexa_value=f"{nexa_gross_sum:.2f}",
                    reference_value=f"{ref['subtotal_gross']:.2f}",
                    delta=f"{delta:.2f}",
                    description="Redondeo de qty*unit_price (ventas por peso/decimales) HALF_UP en pricing.rs/Postgres vs HALF_EVEN DIAN",
                    input_summary=f"lines={n_lines}, sample=[(qty={lines_in[0][0]}, price={lines_in[0][1]})]",
                ),
                complexity=n_lines,
            )

        # Comparar impuesto total pricing.rs vs DIAN por grupo
        if nexa_tax_total != ref["tax_by_group_even"]:
            delta = nexa_tax_total - ref["tax_by_group_even"]
            record_diff(
                DiffRecord(
                    case_id=cid,
                    suite="B_PRICING_SALES",
                    category="SALES_TAX_LINE_VS_DIAN_GROUP",
                    field="tax_total",
                    nexa_value=f"{nexa_tax_total:.2f}",
                    reference_value=f"{ref['tax_by_group_even']:.2f}",
                    delta=f"{delta:.2f}",
                    description="Impuesto de venta (pricing.rs / order_items) diverge del cálculo agrupado DIAN HALF_EVEN",
                    input_summary=f"lines={n_lines}, base={sum_net2:.2f}",
                ),
                complexity=n_lines,
            )

        # Propina vs total fiscal (fiscal/mod.rs:402 omite tip_amount mientras payments lo incluye)
        if rng.random() < 0.25:
            tip = money_half_up(sum_net2 * Decimal("0.10"))
            if tip > 0:
                sale_total_with_tip = sum_net2 + nexa_tax_total + tip
                fiscal_mod_total = sum_net2 + nexa_tax_total
                delta = fiscal_mod_total - sale_total_with_tip
                record_diff(
                    DiffRecord(
                        case_id=cid,
                        suite="B_PRICING_SALES",
                        category="FISCAL_MOD_OMITS_TIP_VS_PAYMENTS",
                        field="total_vs_payments",
                        nexa_value=f"fiscal={fiscal_mod_total:.2f}, caja={sale_total_with_tip:.2f}",
                        reference_value=f"{sale_total_with_tip:.2f}",
                        delta=f"{delta:.2f}",
                        description="fiscal/mod.rs:402 suma solo line_total+tax_amount omitiendo tip_amount; pagos superan el total fiscal",
                        input_summary=f"base={sum_net2:.2f}, tax={nexa_tax_total:.2f}, tip={tip:.2f}",
                    ),
                    complexity=n_lines,
                )

    # =========================================================================
    # SUITE C (2.000 casos): Devoluciones parciales y totales (refunds.rs:256-263)
    # =========================================================================
    for idx in range(1, 2001):
        total_cases += 1
        cid = f"C-{idx:04d}"
        sold_qty = Decimal(rng.choice([2, 3, 4, 5, 6, 7, 10]))
        if rng.random() < 0.3:
            unit_price = Decimal(rng.randint(10, 50000)) / Decimal(100)
        else:
            unit_price = Decimal(rng.choice([100, 333, 1000, 1003, 2500, 9999, 15000])) / Decimal(100)
        rate = rng.choice([Decimal("0.05"), Decimal("0.08"), Decimal("0.19")])
        disc = money_half_up(money_half_up(sold_qty * unit_price) * Decimal(rng.choice([0, 5, 10, 15])) / Decimal(100))
        line_total = money_half_up(sold_qty * unit_price) - disc
        if line_total <= 0:
            line_total = Decimal("1.00")
        line_tax = money_half_up(line_total * rate)

        # Dividir en 2 o 3 devoluciones parciales secuenciales hasta devolver 100%
        parts: List[Decimal] = []
        rem = sold_qty
        while rem > 0:
            if rem == 1 or len(parts) == 2:
                parts.append(rem)
                rem = Decimal(0)
            else:
                take = Decimal(rng.randint(1, int(rem) - 1))
                parts.append(take)
                rem -= take

        prev_qty = Decimal(0)
        prev_total = ZERO
        prev_tax = ZERO
        for step_i, rq in enumerate(parts, 1):
            refundable = sold_qty - prev_qty
            if rq == refundable:
                r_total = line_total - prev_total
                r_tax = line_tax - prev_tax
            else:
                r_total = money_half_up(line_total * rq / sold_qty)
                r_tax = money_half_up(line_tax * rq / sold_qty)

            expected_tax_up = money_half_up(r_total * rate)
            expected_tax_even = money_half_even(r_total * rate)

            if r_tax != expected_tax_up:
                delta = r_tax - expected_tax_up
                record_diff(
                    DiffRecord(
                        case_id=f"{cid}-P{step_i}",
                        suite="C_REFUNDS",
                        category="REFUND_TAX_PROPORTION_VS_RECOMPUTED_LINE_TAX",
                        field="refund_items.tax_amount",
                        nexa_value=f"{r_tax:.2f}",
                        reference_value=f"{expected_tax_up:.2f}",
                        delta=f"{delta:.2f}",
                        description="refunds.rs:256-263 prorratea line_tax o ajusta residuo final; tax_amount != round(refund_line_total * tax_rate)",
                        input_summary=f"sold_qty={sold_qty}, line_total={line_total}, line_tax={line_tax}, rate={rate}, step={step_i}/{len(parts)}, rq={rq}, r_total={r_total}",
                    ),
                    complexity=int(sold_qty) * 10 + step_i,
                )
            elif r_tax != expected_tax_even:
                delta = r_tax - expected_tax_even
                record_diff(
                    DiffRecord(
                        case_id=f"{cid}-P{step_i}",
                        suite="C_REFUNDS",
                        category="REFUND_HALF_UP_VS_DIAN_HALF_EVEN",
                        field="refund_items.tax_amount",
                        nexa_value=f"{r_tax:.2f}",
                        reference_value=f"{expected_tax_even:.2f}",
                        delta=f"{delta:.2f}",
                        description="Impuesto de devolución redondeado HALF_UP vs DIAN HALF_EVEN",
                        input_summary=f"sold_qty={sold_qty}, line_total={line_total}, rate={rate}, rq={rq}, r_total={r_total}",
                    ),
                    complexity=int(sold_qty) * 10 + step_i,
                )

            prev_qty += rq
            prev_total += r_total
            prev_tax += r_tax

    # =========================================================================
    # SUITE D (1.000 casos): Fronteras de redondeo y límites numéricos extremos
    # =========================================================================
    for idx in range(1, 1001):
        total_cases += 1
        cid = f"D-{idx:04d}"
        if idx <= 400:
            # Casos adversarios de acumulación de centavos (100 líneas con sesgo .005 / .0057)
            n_lines = rng.choice([2, 10, 50, 100])
            unit_cents = rng.choice([10, 30, 50, 70, 90, 3, 8, 13, 18])
            rate_int = rng.choice([5, 19])
            xml_items = [(1, unit_cents, rate_int) for _ in range(n_lines)]
            ref_lines = [
                {"qty": Decimal(1), "unit_price": Decimal(unit_cents) / Decimal(100), "discount_total": ZERO, "tax_rate": Decimal(rate_int) / Decimal(100)}
                for _ in range(n_lines)
            ]
            nexa_xml = nexa_invoice_xml_compute(xml_items)
            ref = ref_dian_invoice(ref_lines)
            if nexa_xml["tax"] != ref["tax_by_group_even"]:
                delta = nexa_xml["tax"] - ref["tax_by_group_even"]
                record_diff(
                    DiffRecord(
                        case_id=cid,
                        suite="D_BOUNDARIES",
                        category="ADVERSARIAL_TAX_ACCUMULATION",
                        field="TaxSubtotal.TaxAmount",
                        nexa_value=f"{nexa_xml['tax']:.2f}",
                        reference_value=f"{ref['tax_by_group_even']:.2f}",
                        delta=f"{delta:.2f}",
                        description="Sesgo acumulado por redondeo por línea en fronteras .005/.0057 (hasta +$0.50 en 100 líneas)",
                        input_summary=f"n_lines={n_lines}, unit_cents={unit_cents}, rate={rate_int}%",
                    ),
                    complexity=n_lines,
                )
        elif idx <= 700:
            # Desbordamiento de límite PostgreSQL numeric(14,2) vs invoice_xml.rs (qty<=10000, unit_cents<=1e12)
            qty = rng.randint(101, 10000)
            unit_cents = rng.randint(10**10, 10**12)  # permitido por invoice_xml.rs:185
            net_cop = Decimal(qty * unit_cents) / Decimal(100)
            if net_cop > NUMERIC_14_2_MAX:
                record_diff(
                    DiffRecord(
                        case_id=cid,
                        suite="D_BOUNDARIES",
                        category="POSTGRES_NUMERIC_14_2_OVERFLOW_VS_XML",
                        field="order_items.line_total",
                        nexa_value=f"xml_ok={net_cop:.2f}",
                        reference_value=f"pg_max={NUMERIC_14_2_MAX:.2f}",
                        delta="OVERFLOW",
                        description="invoice_xml.rs acepta qty*unit_cents hasta 10^14 COP, pero PostgreSQL numeric(14,2) desborda en 10^12 COP",
                        input_summary=f"qty={qty}, unit_cents={unit_cents}, net_cop={net_cop:.2f}",
                    ),
                    complexity=qty,
                )
        else:
            # PromoKind::Fijo con >2 decimales en allocate()
            w1 = Decimal(rng.randint(100, 1000))
            w2 = Decimal(rng.randint(100, 1000))
            raw_amt = Decimal(rng.randint(1, 9999)) / Decimal(1000)  # 3 decimales, ej 10.005
            shares = nexa_allocate(raw_amt, [w1, w2])
            if sum(shares, ZERO) != raw_amt:
                delta = sum(shares, ZERO) - raw_amt
                record_diff(
                    DiffRecord(
                        case_id=cid,
                        suite="D_BOUNDARIES",
                        category="ALLOCATE_FIXED_PROMO_SUBCENT_DRIFT",
                        field="allocate_sum_vs_amount",
                        nexa_value=f"{sum(shares, ZERO):.2f}",
                        reference_value=f"{raw_amt}",
                        delta=f"{delta:.4f}",
                        description="allocate() recibe monto con >2 decimales y produce suma diferente al monto reportado en promo_spent/coupon.amount",
                        input_summary=f"amount={raw_amt}, weights=[{w1}, {w2}]",
                    ),
                    complexity=1,
                )

    # =========================================================================
    # SUITE E (1.000 casos): Conversiones Frontend TypeScript (IEEE-754 float64)
    # =========================================================================
    for idx in range(1, 1001):
        total_cases += 1
        cid = f"E-{idx:04d}"
        if idx <= 400:
            # checkout-dialog.tsx:466 -> String(Number(fresh.total) - Number(fresh.tip_amount))
            a_dec = Decimal(rng.randint(100, 100000)) / Decimal(100)
            b_dec = Decimal(rng.randint(1, int(a_dec * 100))) / Decimal(100)
            js_sub_str = repr(float(a_dec) - float(b_dec))
            exact_str = f"{a_dec - b_dec:.2f}"
            # Detectar ruido binario IEEE-754 (más de 2 decimales en la cadena)
            if "." in js_sub_str and len(js_sub_str.split(".")[1]) > 2:
                delta = Decimal(js_sub_str) - (a_dec - b_dec)
                record_diff(
                    DiffRecord(
                        case_id=cid,
                        suite="E_FRONTEND_FLOAT",
                        category="TS_FLOAT64_SUBTRACTION_NOISE",
                        field="checkout_dialog.quote.total",
                        nexa_value=js_sub_str,
                        reference_value=exact_str,
                        delta=f"{delta:.16f}",
                        description="checkout-dialog.tsx:466 resta con float64 IEEE-754 (Number(total) - Number(tip)) produciendo ruido binario",
                        input_summary=f"total={a_dec:.2f}, tip={b_dec:.2f}",
                    ),
                    complexity=int(a_dec * 100),
                )
        elif idx <= 700:
            # lib/api/index.ts:423 -> Math.round(n * 100) / 100
            # En JS/Python float64: 1.005 * 100 = 100.49999999999999 -> Math.round = 100 -> 1.00 != 1.01
            n_dec = Decimal(rng.randint(1, 50000)) / Decimal(1000)
            n_f = float(n_dec)
            # Math.round en JS redondea x+0.5 hacia +inf para positivos
            js_cents = math.floor(n_f * 100.0 + 0.5) / 100.0
            exact_up = money_half_up(n_dec)
            if Decimal(str(js_cents)).quantize(CENT) != exact_up:
                delta = Decimal(str(js_cents)).quantize(CENT) - exact_up
                record_diff(
                    DiffRecord(
                        case_id=cid,
                        suite="E_FRONTEND_FLOAT",
                        category="TS_FLOAT64_MATH_ROUND_CENT_ERROR",
                        field="lib/api/index.ts:cents()",
                        nexa_value=f"{js_cents:.2f}",
                        reference_value=f"{exact_up:.2f}",
                        delta=f"{delta:.2f}",
                        description="lib/api/index.ts:423 usa Math.round(n*100)/100 en IEEE-754; falla en binarios como 1.005 -> 1.00",
                        input_summary=f"n={n_dec}",
                    ),
                    complexity=int(n_dec * 1000),
                )
        else:
            # fiscal-screen.tsx:310 -> Number(pesos) * 100 + Number(fraction.padEnd(2, "0"))
            pesos = rng.randint(1, 100000)
            frac_3 = f"{rng.randint(100, 999)}"  # 3 decimales (ej. paste / API)
            price_str = f"{pesos}.{frac_3}"
            js_unit_cents = int(pesos) * 100 + int(frac_3.ljust(2, "0"))
            exact_cents = int(money_half_up(Decimal(price_str)) * 100)
            if js_unit_cents != exact_cents:
                delta = Decimal(js_unit_cents - exact_cents) / Decimal(100)
                record_diff(
                    DiffRecord(
                        case_id=cid,
                        suite="E_FRONTEND_FLOAT",
                        category="TS_PREVIEW_UNIT_CENTS_PARSE_BUG",
                        field="fiscal-screen.tsx:unit_cents",
                        nexa_value=f"{Decimal(js_unit_cents)/100:.2f}",
                        reference_value=f"{Decimal(exact_cents)/100:.2f}",
                        delta=f"{delta:.2f}",
                        description="fiscal-screen.tsx:310 suma Number(fraction.padEnd(2,'0')) sin limitar a 2 dígitos; '10.125' se convierte en 11.25",
                        input_summary=f"price_str='{price_str}'",
                    ),
                    complexity=pesos,
                )

    # Escribir CSV (muestra representativa ordenada + todos los mínimos; limitar CSV a máximo razonable o escribir todas las diferencias)
    # Escribimos TODAS las diferencias encontradas para trazabilidad completa.
    with csv_path.open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow([
            "case_id",
            "suite",
            "category",
            "field",
            "nexa_value",
            "reference_value",
            "delta",
            "description",
            "input_summary",
        ])
        for d in diffs:
            writer.writerow([
                d.case_id,
                d.suite,
                d.category,
                d.field,
                d.nexa_value,
                d.reference_value,
                d.delta,
                d.description,
                d.input_summary,
            ])

    summary = {
        "seed": SEED,
        "total_cases": total_cases,
        "total_differences": len(diffs),
        "categories": {
            cat: {
                "count": counts_by_category[cat],
                "max_abs_delta": str(max_abs_delta_by_category[cat]),
                "minimal_case": {
                    "case_id": minimal_case_by_category[cat][1].case_id,
                    "field": minimal_case_by_category[cat][1].field,
                    "nexa_value": minimal_case_by_category[cat][1].nexa_value,
                    "reference_value": minimal_case_by_category[cat][1].reference_value,
                    "delta": minimal_case_by_category[cat][1].delta,
                    "input_summary": minimal_case_by_category[cat][1].input_summary,
                },
            }
            for cat in sorted(counts_by_category.keys())
        },
    }
    summary_path.write_text(json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf-8")
    print(json.dumps(summary, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    run_audit()
