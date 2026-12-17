# Vista previa fiscal de NEXA

En Configuración → Facturación, un administrador puede preparar un XML de prueba. La API obtiene al emisor del negocio asociado a la sede autorizada. El comprobante no se guarda, firma ni envía. El consecutivo BORRADOR1, la clave de prueba y el adquirente genérico solo se usan en memoria.

## Contrato

POST `/v1/fiscal/preview?branch_id=<uuid>` con autenticación de NEXA.

```json
{"lines":[{"description":"A","quantity":2,"unit_cents":10000,"rate":19},{"description":"B","quantity":1,"unit_cents":1010,"rate":5}]}
```

Resultado esperado en COP: base 210.10, IVA 38.50, total 248.60 (usando `ROUND_HALF_EVEN` en centavos enteros). La respuesta incluye `xml`, `base`, `iva`, `total`, `signed=false` y `submitted=false`. La entrada usa centavos enteros sin IVA (`unit_cents`), admite entre 1 y 100 líneas, cantidades enteras de 1 a 10 000, descuentos por línea (`discount_cents`) y códigos de tributo `01` (IVA), `04` (INC) y `ZZ` (no aplica). Reutiliza directamente el serializador `ubl::build_invoice_xml` de `backend/src/fiscal/ubl/mod.rs`.

## Procedencia

Implementación Rust propia, sin instalar servidores ni bibliotecas externas adicionales. Se revisaron los siguientes archivos y licencias de raíz.

- [ubl-engine/src/model.rs](https://github.com/VulnerablePlanet/Dian-Service/blob/main/ubl-engine/src/model.rs) · Apache-2.0 · blob 9f8a0b85f3e59babb187f16d148bca6907321288
- [examples/basic-invoice.ts](https://github.com/sergioarojasm98/dian-kit/blob/main/examples/basic-invoice.ts) · MIT · blob b66a8e66f19f16ce0805be9f9fc79aafaa3e318d
- [pydian/validacion/__init__.py](https://github.com/Fofimatic/PyDian/blob/main/pydian/validacion/__init__.py) · MIT · blob fac5a11ce439965b8f202d1140abbfd65ccb9858
- [docs/examples/factura-electronica.json](https://github.com/alvarojhr/facturacion-dian-api/blob/main/docs/examples/factura-electronica.json) · Apache-2.0 · blob bb5b92d2cbfd99708d803b834d17270ac3632aae
- [routes/api.php](https://github.com/facturalatam/apidian/blob/main/routes/api.php) · MIT · blob eae2c35f1d34094c5c8b4d2c451d5f99145ef790

Dian-Service orientó la agrupación por tarifa. NEXA evita convertir importes a punto flotante. Los importes públicos de dian-kit y facturacion-dian-api sirven como casos de regresión. APIDIAN orientó la separación entre previsualizar y enviar. No se incorporó el validador de PyDian porque no se pudo verificar el archivo que importa su paquete.

## Pruebas y límites

Ejecutar `cargo test fiscal::` desde `backend/`. El análisis XML verifica que esté bien formado con `roxmltree`. Quedan pendientes validación XSD externa en CI, verificación de firma XAdES-EPES con implementador independiente y habilitación oficial DIAN (ver `docs/auditoria/fiscal-gemini/11-PLAN-HABILITACION-DIAN.md`).
