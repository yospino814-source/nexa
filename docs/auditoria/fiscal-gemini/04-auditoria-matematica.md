# Auditoría Matemática, Tributaria y de Precisión Numérica — NEXA POS

**Fecha:** 2026-12-15  
**Semilla fija del generador:** `20261215`  
**Casos ejecutados:** `10.000` (5 suites reproducibles con Python `decimal.Decimal`, precisión de 34 dígitos)  
**Artefactos reproducibles:**
- Generador e implementación independiente: `docs/auditoria/fiscal-gemini/generador_auditoria_matematica.py`
- Detalle completo de diferencias: `docs/auditoria/fiscal-gemini/04-diferencias-monetarias.csv`
- Resumen JSON de ejecución: `docs/auditoria/fiscal-gemini/04-resumen-ejecucion.json`

**Comando de reproducción:**
```bash
python nexa/docs/auditoria/fiscal-gemini/generador_auditoria_matematica.py
```

---

## 1. Resumen ejecutivo

El backend de NEXA POS toma una decisión arquitectónica sólida al evitar `f32`/`f64` en la lógica central de cobro (`rust_decimal::Decimal` en `pricing.rs`, `sales.rs`, `refunds.rs`, `money.rs` y `numeric(14,2)` en PostgreSQL) y al usar enteros en centavos (`u64`) en el prototipo `fiscal/cufe.rs` e `invoice_xml.rs`.

Sin embargo, la auditoría de código y la ejecución de **10.000 casos reproducibles** contra un motor independiente de referencia (`decimal.Decimal`, prec=34, regla DIAN FEV 1.9) revelaron **12 familias de divergencias monetarias y riesgos numéricos reales** (10.356 discrepancias registradas en `04-diferencias-monetarias.csv`), que impiden garantizar coherencia exacta al centavo entre caja, devoluciones, base de datos, frontend y XML DIAN:

1. **Divergencia de regla de redondeo frente a la DIAN:** NEXA usa `MidpointAwayFromZero` (`ROUND_HALF_UP`) en Rust (`money.rs:4`), PostgreSQL (`round(numeric, 2)`) e `invoice_xml.rs:191`, mientras el **Anexo Técnico FEV 1.9** establece **`ROUND_HALF_EVEN`** (redondeo bancario / NTC 3711). Además, `pricing.rs:149` usa `.round()` (`MidpointNearestEven`) dentro de `allocate()`, mezclando dos estrategias en el mismo motor.
2. **Sesgo acumulado de impuestos por línea vs. grupo tributario:** tanto `pricing.rs` como `invoice_xml.rs` redondean el impuesto **por cada línea** y suman los montos ya redondeados en el `TaxSubtotal` del grupo. En casos frontera (`.005` / `.0057`), 100 líneas acumulan hasta **`+$0.50`** de sobre-impuesto (ej.: base `$10.00` al 5% reportando `$1.00` de IVA, es decir 10% efectivo); en facturas extensas (>400 líneas) puede superar la tolerancia DIAN de `±$2.00`.
3. **Inconsistencia interna en devoluciones parciales (`refunds.rs:256-263`):** `refunds.rs` prorratea `line_tax * qty / sold_qty` (y ajusta el residuo en la última devolución) en lugar de recalcular el impuesto sobre `refund_line_total * tax_rate`, generando líneas de nota crédito donde `tax_amount != round(line_total * tax_rate)` (733 casos detectados).
4. **Ruptura de invariante en `pricing.rs::allocate()` con promociones/cupones fijos sub-centavo:** `pricing.rs:341` y `431` no envuelven `PromoKind::Fijo` en `money()`. Si un valor fijo tiene >2 decimales, `sum(allocated) != promo_spent` / `coupon.amount` (367 casos).
5. **Descuadre entre `fiscal/mod.rs` y caja cuando hay propina (`tip_amount`):** `fiscal/mod.rs:402` suma solo `line_total + tax_amount` omitiendo `tip_amount`, mientras `payments` incluye la propina (646 casos, diferencias de miles de pesos).
6. **Desbordamiento de límites entre `invoice_xml.rs` y PostgreSQL `numeric(14,2)`:** `invoice_xml.rs:184-185` admite `qty * unit_cents` hasta `$10^{14}` COP, pero `order_items.line_total` y `orders.total_amount` son `numeric(14,2)` (máximo `$999.999.999.999,99`, 100 veces menor).
7. **Errores de punto flotante IEEE-754 (`number`) y parseo en Frontend TypeScript:** `checkout-dialog.tsx:466` resta con `Number(total) - Number(tip)` produciendo cadenas con ruido binario (`"8.920000000000002"`), `lib/api/index.ts:423` falla en `Math.round(17.615 * 100) / 100 -> 17.61`, `format.ts:6` redondea a pesos enteros ocultando centavos, y `fiscal-screen.tsx:310` interpreta `"200.842"` como `$208.42`.

---

## 2. Arquitectura de representación monetaria y conversiones

| Capa | Tipo de dato | Precisión / Rango | Estrategia de redondeo | Archivos clave |
|---|---|---|---|---|
| **Backend POS / Pricing / Devoluciones** | `rust_decimal::Decimal` (96-bit mantisa, base 10) | Hasta 28–29 dígitos significativos | `money()` -> `MidpointAwayFromZero` (2 dec); `money_floor()` -> `ToZero`; `allocate():149` -> `.round()` (**`MidpointNearestEven`**) | `backend/src/money.rs:3-9`, `pricing.rs:149,188,462`, `refunds.rs:260-261` |
| **Backend Fiscal XML (prototipo)** | `u64` en centavos enteros | `unit_cents: 1..=10^12`, `qty: 1..=10.000`, `net <= 10^16` centavos (`10^14` COP) | `(net * rate + 50) / 100` (`ROUND_HALF_UP` entero) | `backend/src/fiscal/cufe.rs:18-30`, `invoice_xml.rs:184-196` |
| **PostgreSQL** | `numeric(14,2)` (montos), `numeric(14,4)` (cantidades/unidades), `numeric(5,4)` (`tax_rate`) | Máx. monto: `999,999,999,999.99` (`< 10^12` COP) | `round(numeric, 2)` en columnas `GENERATED ALWAYS AS` (`ROUND_HALF_AWAY_FROM_ZERO`) | `20261103000100_fase1_pos_caja.sql:138-143` |
| **Frontend TypeScript** | JSON string (`Decimal`), convertido frecuentemente a `number` (IEEE-754 `float64`) | 53 bits de mantisa (~15-17 dígitos decimales, inexacto en base 10) | `Math.round(value)` a pesos enteros (`format.ts:6`); `Math.round(n * 100) / 100` (`lib/api/index.ts:423`); parseo manual en `fiscal-screen.tsx:310` | `frontend/lib/format.ts`, `checkout-dialog.tsx:283,466`, `fiscal-screen.tsx:306-310`, `lib/api/index.ts:423` |

### Verificación de coherencia Rust `pricing.rs` vs. PostgreSQL `order_items`
- En `pricing.rs:188,461-462`:
  - `gross = money(qty * unit_price)`
  - `line_total = gross - (manual + promo + order + coupon)`
  - `tax_amount = money(line_total * tax_rate)`
- En PostgreSQL (`20261103000100_fase1_pos_caja.sql:140-143`):
  - `line_total = round(qty * unit_price, 2) - (discount_manual + discount_promotion + discount_order + discount_coupon)`
  - `tax_amount = round(line_total * tax_rate, 2)`
- **Resultado:** Para entradas positivas dentro del rango `numeric(14,2)`, Rust `pricing.rs` y las columnas generadas de PostgreSQL **coinciden exactamente** porque ambos aplican `ROUND_HALF_AWAY_FROM_ZERO` en el mismo orden. La fractura ocurre al cruzar hacia: (a) `allocate()` con valores fijos >2 decimales, (b) `refunds.rs`, (c) `fiscal/mod.rs` con propinas, (d) `invoice_xml.rs` con límites > `numeric(14,2)`, (e) el frontend con `float64`, y (f) la regla `ROUND_HALF_EVEN` / validación por grupo de la DIAN.

---

## 3. Reglas de redondeo oficiales DIAN (Anexo Técnico FEV 1.9)

Verificado en documentación oficial DIAN (Resolución 000165 de 2023, Anexo Técnico FEV 1.9 y Decreto 1625 de 2016 Art. 1.3.1.1.1):

1. **Método de redondeo estándar:** **`ROUND_HALF_EVEN`** (redondeo simétrico / bancario, NTC 3711 / JIS Z 8401). Cuando el dígito siguiente es `5` exacto, se redondea al dígito par más próximo (`2.525 -> 2.52`, `2.535 -> 2.54`).
2. **Tolerancia general en valores monetarios:** `±$2.00` en validaciones aritméticas de totales (`LegalMonetaryTotal`, `LineExtensionAmount`, `TaxSubtotal`) para absorber pequeñas diferencias de multiplicación/redondeo.
3. **Tolerancia especial para IVA (`TaxAmount`):** `±$5.00` cuando se aplica la aproximación al múltiplo de `$10` prevista en el Art. 1.3.1.1.1 del Decreto 1625 de 2016.
4. **Implicación para NEXA POS:** Aunque diferencias de `±$0.01` a `±$0.50` caen dentro de la tolerancia de `±$2.00` en facturas pequeñas, **el uso de `HALF_UP` introduce un sesgo sistemático positivo**, produce inconsistencias visibles entre `TaxableAmount * Percent` y `TaxAmount` dentro del propio XML, y puede exceder `±$2.00` en facturas con muchas líneas.

---

## 4. Resultados del motor independiente (10.000 casos, semilla `20261215`)

| Suite | Casos | Alcance probado |
|---|---:|---|
| **Suite A (`A_XML_PREVIEW`)** | 3.500 | 1–100 líneas compatibles con `invoice_xml.rs` (enteros, precios con/sin decimales, IVA 5%/19%) |
| **Suite B (`B_PRICING_SALES`)** | 2.500 | `pricing.rs` completo: cantidades enteras y decimales (peso), tarifas 0/5/8/19%, descuentos manuales, promos pedido (`allocate`), propinas |
| **Suite C (`C_REFUNDS`)** | 2.000 | Devoluciones parciales secuenciales (2–3 entregas hasta 100%) en `refunds.rs` |
| **Suite D (`D_BOUNDARIES`)** | 1.000 | Casos frontera `.005`/`.0057`, acumulación en 100 líneas, desbordamiento `numeric(14,2)` vs XML, `PromoKind::Fijo` sub-centavo |
| **Suite E (`E_FRONTEND_FLOAT`)** | 1.000 | Conversiones `float64` en `checkout-dialog.tsx`, `lib/api/index.ts`, `fiscal-screen.tsx` |
| **Total** | **10.000** | **10.356 discrepancias detectadas en 12 categorías** (algunos casos disparan >1 categoría) |

### Resumen por categoría y caso mínimo reproducible

| Categoría | Casos afectados | Máx. `|delta|` | Caso mínimo (`case_id`) | Entrada mínima reproducible | Valor NEXA | Valor Referencia | Delta | Gravedad |
|---|---:|---:|---|---|---|---|---:|---|
| `ROUNDING_STRATEGY_HALF_UP_VS_DIAN_HALF_EVEN` | 2.715 | `$0.14` | `A-0175` | 1 línea: `qty=10, unit=$5.05, IVA 5%` (`base=$50.50`) | `$2.53` | `$2.52` | `+$0.01` | P2 |
| `LINE_SUM_VS_GROUP_TAX_ACCUMULATION` | 2.813 | `$0.14` | `A-0175` | 1 línea: `qty=10, unit=$5.05, IVA 5%` (`base=$50.50`) | `$2.53` | `$2.52` | `+$0.01` | P1 |
| `ADVERSARIAL_TAX_ACCUMULATION` | 380 | `$0.50` | `D-0006` (mín.) / 100×`$0.10` al 5% (máx.) | Mín: `2 líneas, $0.18, IVA 19%`. Máx: `100 líneas, $0.10, IVA 5%` | `$0.06` / `$1.00` | `$0.07` / `$0.50` | `-$0.01` / `+$0.50` | P1 |
| `SALES_TAX_LINE_VS_DIAN_GROUP` | 1.273 | `$0.07` | `B-0225` | 1 línea: `base=$5.667,30, IVA 5%` | `$283.37` | `$283.36` | `+$0.01` | P2 |
| `GROSS_LINE_HALF_UP_VS_HALF_EVEN` | 485 | `$0.04` | `B-1537` | 1 línea peso: `qty=1.727, unit=$125.715` (`217109.805`) | `$217.109,81` | `$217.109,80` | `+$0.01` | P2 |
| `REFUND_TAX_PROPORTION_VS_RECOMPUTED_LINE_TAX` | 733 | `$0.01` | `C-0020-P1` | `sold_qty=2, line_total=$359.86, line_tax=$28.79 (8%), rq=1 (r_total=$179.93)` | `$14.40` | `$14.39` | `+$0.01` | **P1** |
| `REFUND_HALF_UP_VS_DIAN_HALF_EVEN` | 134 | `$0.01` | `C-0633-P1` | `sold_qty=2, line_total=$17.00, IVA 5%, rq=1 (r_total=$8.50)` | `$0.43` | `$0.42` | `+$0.01` | P2 |
| `ALLOCATE_FIXED_PROMO_SUBCENT_DRIFT` | 367 | `$0.0050` | `B-0230` | 1 línea: `sum_net1=$1.490,84`, `PromoKind::Fijo = 20.412` | `allocated=20.41`, `reported=20.412` | `$20.41` | `-$0.0020` | **P1** |
| `FISCAL_MOD_OMITS_TIP_VS_PAYMENTS` | 646 | `$9.348.605,56` | `B-0020` | `base=$82.350,75, tax=$4.117,54, tip=$8.235,08` | `fiscal=$86.468,29`, `caja=$94.703,37` | `$94.703,37` | `-$8.235,08` | **P1** |
| `POSTGRES_NUMERIC_14_2_OVERFLOW_VS_XML` | 294 | `OVERFLOW` | `D-0586` | `qty=109, unit_cents=918.577.174.755` (`$1.001.249.120.482,95`) | Aceptado en XML | `pg_max=999.999.999.999,99` | `OVERFLOW` | P2 |
| `TS_FLOAT64_SUBTRACTION_NOISE` | 214 | `1e-13` | `E-0305` | `checkout-dialog.tsx:466`: `Number("13.98") - Number("5.06")` | `"8.920000000000002"` | `"8.92"` | `+2e-15` | P2 |
| `TS_FLOAT64_MATH_ROUND_CENT_ERROR` | 2 | `$0.01` | `E-0594` | `lib/api/index.ts:423`: `Math.round(17.615 * 100) / 100` | `$17.61` | `$17.62` | `-$0.01` | P2 |
| `TS_PREVIEW_UNIT_CENTS_PARSE_BUG` | 300 | `$8.98` | `E-0824` | `fiscal-screen.tsx:310`: `price_str = "200.842"` | `$208.42` | `$200.84` | `+$7.58` | **P1** |

---

## 5. Análisis detallado de hallazgos matemáticos y recomendaciones

### M-01. Impuesto de devolución parcial inconsistente con base devuelta (`refunds.rs:256-263`)
- **Causa:** `refunds.rs:261` calcula `money(line_tax * item.qty / sold_qty)` y en la última devolución aplica `line_tax - prev_tax`. Cuando `line_tax` tuvo redondeo previo o hay varias devoluciones parciales, `refund_items.tax_amount` difiere de `round(refund_items.line_total * tax_rate)` en `±$0.01` (verificado en **733 casos**, mínimo `C-0020-P1`).
- **Riesgo:** Al emitir Nota Crédito / Nota de Ajuste DIAN, cada `CreditNoteLine` valida `TaxAmount ≈ TaxableAmount * Percent`.
- **Recomendación:** Definir regla única auditable: calcular `refund_tax = round(refund_line_total * tax_rate)` por línea y registrar cualquier diferencia de `±$0.01` del último tramo como ajuste de redondeo documental (`PayableRoundingAmount`) o validar que no exceda el impuesto original remanente.

### M-02. Promoción/cupón fijo sin redondear en `pricing.rs:341,431` + mezcla de redondeo en `allocate():149`
- **Causa:** `PromoKind::Fijo` no pasa por `money()` en `pricing.rs:341` ni `431`, mientras `allocate()` usa `money_floor()` y luego `.round()` (`MidpointNearestEven`). Con `20.412`, `allocate()` reparte `20.41` pero `promo_spent` y `coupon_applied.amount` reportan `20.412` (`B-0230`).
- **Recomendación:** Aplicar `money()` a `p.value` y `c.value` antes de calcular `final_amount` y usar una única estrategia de redondeo explícita en todo `pricing.rs`.

### M-03. Divergencia `ROUND_HALF_UP` (NEXA) vs. `ROUND_HALF_EVEN` (DIAN FEV 1.9) y acumulación por línea
- **Causa:** `money.rs:4`, `invoice_xml.rs:191` y PostgreSQL `round(numeric, 2)` usan `HALF_UP`, y los impuestos se redondean por línea y se suman para el `TaxSubtotal` del grupo. En 100 líneas de `$0.10` al 5%, la base es `$10.00` pero el XML reporta IVA `$1.00` en lugar de `$0.50` (`+$0.50` de sesgo).
- **Recomendación:** Adoptar `ROUND_HALF_EVEN` de forma consistente o, al construir el XML DIAN, validar explícitamente que `|sum(line_tax) - round(group_base * rate)| <= 2.00` y documentar/conciliar cualquier diferencia mediante `cbc:PayableRoundingAmount` sin alterar la igualdad exacta entre caja y XML.

### M-04. Descuadre por propinas (`tip_amount`) entre caja (`payments`) y `fiscal/mod.rs:402`
- **Causa:** `fiscal/mod.rs:402` suma únicamente `line_total + tax_amount` y nunca lee `orders.tip_amount`. En toda venta con propina (`B-0020`), el total cobrado en `payments` supera el total del documento fiscal.
- **Recomendación:** Modelar explícitamente la propina voluntaria en el snapshot fiscal y en la conciliación con `payments` (excluyéndola de la base gravable e informándola según anexo DIAN o separándola del pago fiscal).

### M-05. Uso de `float64` (`number`) y parseo manual de centavos en Frontend TypeScript
- **Archivos:** `checkout-dialog.tsx:466`, `lib/api/index.ts:423`, `fiscal-screen.tsx:310`, `lib/format.ts:6`.
- **Impacto:** Ruido binario IEEE-754 en restas (`"8.920000000000002"`), error de redondeo en `17.615 -> 17.61`, ocultamiento de centavos en `formatCOP()` (`Math.round(value)`), y corrupción severa de precios en `fiscal-screen.tsx:310` si entran >2 decimales (`"200.842" -> $208.42`).
- **Recomendación:** Operar montos en frontend únicamente como enteros en centavos (`bigint`/`number` entero validado) o librería decimal exacta, rechazar >2 decimales en `fiscal-screen.tsx` y mostrar centavos cuando existan en totales fiscales.

### M-06. Incompatibilidad de techo numérico entre `invoice_xml.rs` y PostgreSQL `numeric(14,2)`
- **Causa:** `invoice_xml.rs:184-185` admite hasta `$10^{14}` COP por línea, mientras `order_items` y `orders` usan `numeric(14,2)` (máximo `$999.999.999.999,99`).
- **Recomendación:** Alinear los límites máximos de `invoice_xml.rs` con el esquema de base de datos (`<= numeric(14,2)` o ampliar columnas si se requiere).

---

## 6. Cobertura pendiente (funcionalidades aún no implementadas en NEXA)

Las siguientes capacidades monetarias/tributarias **no existen hoy en el motor fiscal de NEXA POS** y no fueron simuladas como operativas:

1. **Precios con IVA incluido (`tax-inclusive pricing`):** NEXA `pricing.rs` y `invoice_xml.rs` asumen precios **antes de impuestos** (`unit_price` neto + `tax_amount`). Si un comercio configura precios de vitrina con IVA incluido, hoy no existe cálculo inverso `base = total / (1 + rate)` con verificación de redondeo exacto.
2. **Descuentos en XML UBL (`cac:AllowanceCharge`):** `invoice_xml.rs` no soporta descuentos por línea ni globales.
3. **Impuestos distintos a IVA 5% y 19% en XML:** `invoice_xml.rs` rechaza IVA 0% (exento/excluido), INC 8%, ICL (licores, ad-valorem + específico por grado de alcohol y ml), impuesto a bolsas plásticas e impuestos saludables (IBUA/ICUI).
4. **Cantidades fraccionarias (peso) en XML:** `invoice_xml.rs` solo acepta `quantity: u32`.
5. **Retenciones (ReteFuente, ReteIVA, ReteICA) y autorretenciones (`WithholdingTaxTotal`):** no modeladas en ventas ni en XML.
6. **Notas débito (`DebitNote`):** inexistentes en backend, BD y frontend.
7. **Operaciones multimoneda (`PaymentExchangeRate`):** solo COP está soportado.
