# Requisitos Técnicos y Normativos DIAN vs. NEXA POS (y Análisis Modelo SaaS)

**Fecha de verificación en fuentes oficiales:** 15 de diciembre de 2026  
**Normativa base verificada:** Resolución DIAN 000165 de 2023 (modificada por Resoluciones 000008 de 2024, 000119 de 2024 y 000202 de 2025, y compilada en la Resolución Única 000227 del 23 de septiembre de 2025), Concepto Unificado 0106 de 2022 adicionado por el **Concepto 013246 (int. 1169) del 1 de agosto de 2025**.  
**Alcance:** Comparación objetiva del módulo fiscal actual de NEXA POS contra requisitos vigentes verificados en fuentes oficiales de la DIAN, más investigación específica del modelo SaaS multiempresa. No se modificó código de producción.

---

## 1. Fuentes oficiales consultadas directamente

Todas las referencias normativas de este documento se verificaron directamente en portales oficiales de la DIAN:

1. **Documentación Técnica FEV:** https://micrositios.dian.gov.co/sistema-de-facturacion-electronica/documentacion-tecnica/
2. **Marco Normativo y Documentación Técnica DEE (POS):** https://micrositios.dian.gov.co/sistema-de-facturacion-electronica/marco-normativo-y-documentacion-tecnica-del-doc-equivalente-electronico/
3. **Requerimientos para ser Facturador Electrónico:** https://micrositios.dian.gov.co/sistema-de-facturacion-electronica/requerimientos-para-ser-facturador-electronico/
4. **Concepto DIAN 013246 (int. 1169) de 2025 (Normograma DIAN):** https://normograma.dian.gov.co/dian/compilacion/docs/oficio_dian_13246_2025.htm
5. **Resolución DIAN 000165 de 2023 con notas de compilación a Resolución 000227 de 2025 y modificaciones de Resolución 000202 de 2025 (Normograma DIAN):** https://normograma.dian.gov.co/dian/compilacion/docs/resolucion_dian_0165_2023.htm

---

## 2. Versiones vigentes verificadas (2025–2026)

| Instrumento | Versión / Norma vigente verificada | Estado y notas oficiales |
|---|---|---|
| **Anexo Técnico Factura Electrónica de Venta (FEV)** | **Versión 1.9** (+ Caja de Herramientas **v1.9**) | Adoptado por Art. 60 Res. 000165/2023. Publicado como vigente en el micrositio oficial DIAN. |
| **Anexo Técnico Documento Equivalente Electrónico (DEE / POS)** | **Versión 1.0** (+ Caja de Herramientas **v1.3**) | Adoptado por Art. 60 Res. 000165/2023. La Caja de Herramientas vigente en el micrositio es la **v1.3**. |
| **Norma matriz de facturación electrónica** | **Resolución 000165 del 1 de noviembre de 2023** | Compilada íntegramente en la **Resolución Única 000227 del 23 de septiembre de 2025** (Parte Tributaria, artículos `1.5.1.*`). |
| **Modificaciones posteriores a Res. 000165/2023** | - **Resolución 000008 del 31 de enero de 2024** (calendarios DEE)<br>- **Resolución 000119 del 30 de julio de 2024** (ajustes DEE)<br>- **Resolución 000202 del 31 de marzo de 2025** (Art. 3 adiciona Art. 69 sobre datos mínimos del comprador; Art. 70 consulta automatizada)<br>- **Resolución 000227 del 23 de septiembre de 2025** (Resolución Única compilatoria RUE-TAC) | Verificadas directamente en Normograma DIAN y Micrositio DEE. |
| **Doctrina sobre software propio vs. adquirido** | **Concepto DIAN 013246 (int. 1169) del 1 de agosto de 2025** (publicado 29 ago 2025) | Adiciona subnumeral `3.1.3.1` al Concepto Unificado `0106` de 2022. |

---

## 3. Comparación detallada: Requisitos DIAN vs. NEXA POS actual

### 3.1. Estándar UBL 2.1 y Esquemas XSD (FEV 1.9 y DEE POS 1.0)
- **Requisito confirmado (Art. 11 num. 17, Art. 19, Art. 20 y Art. 60 Res. 000165/2023):** Todo documento electrónico debe generarse en XML bajo el estándar **OASIS UBL 2.1** y cumplir estrictamente los esquemas **XSD** y las reglas de validación de los Anexos Técnicos FEV v1.9 (tipo `01` factura, `91` nota crédito, `92` nota débito) y DEE v1.0 / Caja de Herramientas v1.3 (tipo `20` DEE POS, `94` nota de ajuste).
- **Estado en NEXA POS:** **NO CUMPLE (`REQ-01`, `REQ-02`, `REQ-03`).** `backend/src/fiscal/invoice_xml.rs` solo genera un borrador mínimo en memoria sin `ext:UBLExtensions`, `sts:DianExtensions`, `CustomizationID`, `ProfileID`, `LineCountNumeric`, `PaymentMeans`, datos completos de emisor/comprador ni validación XSD (solo `roxmltree::Document::parse`). No existe constructor XML para DEE POS.

### 3.2. Firma Digital XAdES-EPES y Certificados Digitales
- **Requisito confirmado (Art. 11 num. 14, Art. 19 y Art. 22 num. 9 Res. 000165/2023; Ley 527/1999):** Cada documento debe incluir la firma digital del facturador electrónico al momento de la generación bajo **XAdES-EPES** conforme a la Política de Firma DIAN (RSA-SHA256, C14N exclusiva, identificador de política), respaldada por un certificado digital emitido por una Entidad de Certificación Digital (ECD) acreditada por ONAC (o el certificado gratuito DIAN únicamente cuando se usa el servicio gratuito DIAN).
- **Estado en NEXA POS:** **NO CUMPLE (`REQ-07`, `REQ-08`).** No existen dependencias criptográficas para XAdES-EPES/X.509/PKCS#12 en `backend/Cargo.toml`, ni bóveda o modelo de datos para certificados `.p12`/`.pfx` por emisor y ambiente.

### 3.3. CUFE, CUDE y Código de Seguridad del Software (`SoftwareSecurityCode`)
- **Requisito confirmado (Art. 11 num. 15, Art. 22 num. 3, Art. 30 y Art. 36 num. 4 Res. 000165/2023; Anexo Técnico FEV 1.9 sec. 11.2 y DEE 1.0):**
  - **CUFE (FEV):** SHA-384 de `NumFac + FecFac + HorFac + ValFac + 01 + ValImp1 + 04 + ValImp2 + 03 + ValImp3 + ValTot + NitOFE + NumAdq + ClTec + TipoAmbiente`.
  - **CUDE (DEE POS, Notas Crédito, Notas Débito, Notas de Ajuste):** SHA-384 usando `PinSoftware` en lugar de `ClTec`, según la estructura de cada tipo documental.
  - **`SoftwareSecurityCode`:** huella SHA-384 que vincula el `SoftwareID`, `Pin` y número de documento dentro de `sts:DianExtensions/sts:SoftwareSecurityCode` con atributos `schemeAgencyID="195"` y `schemeAgencyName="CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"`.
- **Estado en NEXA POS:** **CUFE PARCIAL (`REQ-04`)**, **CUDE NO CUMPLE (`REQ-05`)**, **`SoftwareSecurityCode` NO CUMPLE (`REQ-06`).** `backend/src/fiscal/cufe.rs` pasa el vector oficial FEV 1.9 sec. 11.2, pero `Environment::Production` está bajo `#[cfg(test)]` y no está conectado al flujo real de ventas.

### 3.4. Transporte SOAP 1.2, WS-Security y Validación Previa
- **Requisito confirmado (Art. 28, 31, 33 y 34 Res. 000165/2023; Guía de Web Services DIAN):** Transmisión de archivo ZIP firmado a los servicios web SOAP 1.2 de la DIAN (`vpfe-hab.dian.gov.co` en habilitación, `vpfe.dian.gov.co` en producción) autenticados con **WS-Security** (`BinarySecurityToken` + firma del `Timestamp`/`To`): `SendTestSetAsync` (habilitación), `SendBillSync`/`SendBillAsync` (producción), `GetStatusZip`, `GetStatus` y `GetNumberingRange`. La validez fiscal requiere el `ApplicationResponse` con `"Documento validado por la DIAN"`.
- **Estado en NEXA POS:** **NO CUMPLE (`REQ-09`, `REQ-10`).** No existe cliente SOAP, WS-Security, empaquetado ZIP fiscal ni procesamiento de `ApplicationResponse`. El worker está bloqueado en `cfg!(test)`.

### 3.5. Numeración y Resoluciones
- **Requisito confirmado (Art. 42–48 Res. 000165/2023):** Numeración consecutiva autorizada en MUISCA con prefijo, rango desde/hasta (`range_from`..`range_to`), vigencia (`valid_from`..`valid_until`), número de resolución y clave técnica (`ClTec` para FEV). Las notas crédito, débito y notas de ajuste usan consecutivo interno propio (sin resolución de autorización).
- **Estado en NEXA POS:** **PARCIAL (`REQ-11`).** `sequences::next_tx` garantiza atomicidad sin huecos y valida `range_to` y `valid_until`, pero faltan `range_from`, `technical_key`, soporte de múltiples resoluciones por sede, usa `current_date` en UTC (no `America/Bogota`) y auto-crea filas `POS` sin resolución.

### 3.6. Datos del Emisor, Fabricante del Software y Datos Mínimos del Adquirente
- **Requisitos confirmados:**
  - **Emisor (Art. 11 num. 2, Art. 19 num. 2):** NIT, DV, razón social, tipo de persona, responsabilidades fiscales (`TaxLevelCode`), DANE municipio/departamento, dirección, CIIU, correo.
  - **Fabricante de software (Art. 11 num. 18):** Razón social, NIT del fabricante y nombre del software (y proveedor tecnológico si aplica).
  - **Adquirente (Art. 69 Res. 000165/2023, adicionado por Art. 3 Res. 000202 de 2025, compilado en Art. 1.5.1.12.3 Res. 000227/2025):** Cuando el comprador solicite FEV o DEE POS a su nombre, el obligado **únicamente** debe solicitar: (1) nombre/razón social, (2) tipo y número de identificación, y (3) correo electrónico (este último opcional si se entrega representación gráfica impresa). Si no suministra datos, se emite a consumidor final (`222222222222`, Art. 11 num. 3.3).
- **Estado en NEXA POS:** **Emisor PARCIAL (`REQ-13`)**, **Fabricante NO CUMPLE (`REQ-14`)**, **Adquirente NO CUMPLE (`REQ-15`).** Hallazgo normativo directo: `backend/src/customers.rs:176-211` (`compute_missing_fiscal`) exige `city_code` (municipio) y `billing_address` (dirección) como datos fiscales obligatorios del cliente, lo cual contradice la prohibición expresa de la Resolución 000202 de 2025.

### 3.7. Notas Crédito, Notas Débito y Notas de Ajuste POS
- **Requisito confirmado (Art. 22 y Art. 36 Res. 000165/2023):**
  - **Notas Crédito (91) y Débito (92) de FEV:** CUDE propio, consecutivo interno, referencia a prefijo, número, CUFE y fecha de generación de la FEV, URL QR y firma digital.
  - **Notas de Ajuste de DEE POS (94):** CUDE propio, consecutivo interno (sin resolución), referencia al número y fecha del CUDE del DEE original y firma digital.
- **Estado en NEXA POS:** **NC FEV NO CUMPLE (`REQ-17`)**, **ND FEV NO CUMPLE (`REQ-18`)**, **Nota de Ajuste POS PARCIAL (`REQ-19`)**. `refunds.rs` encola `NOTA_CREDITO`, pero no hay XML/CUDE, `fiscal/mod.rs:295` exige erróneamente `resolution_number` que la UI oculta, usa fecha UTC (`ref_at.date_naive()`) y no existen notas débito (indispensables para aprobar el set de pruebas de habilitación).

### 3.8. QR, Representación Gráfica, Entrega Electrónica, Contingencias y Conservación
- **QR y Representación Gráfica (Art. 11 num. 16 y 18, Art. 19, 20 y 35 Res. 000165/2023):** Debe incluir el código QR con la URL oficial de consulta DIAN y los requisitos legales del documento. **NEXA POS:** **QR PARCIAL (`REQ-20`)** (renderiza SVG si existe `qr_url`, pero nunca lo genera), **Representación gráfica NO CUMPLE (`REQ-21`)** (solo tirilla comercial).
- **Entrega electrónica (Art. 35 num. 1 Res. 000165/2023):** Contenedor electrónico (`AttachedDocument` con XML del documento + `ApplicationResponse` `"Documento validado por la DIAN"`) + representación gráfica PDF. **NEXA POS:** **NO CUMPLE (`REQ-22`).**
- **Contingencias (Art. 32 y 37 Res. 000165/2023):** Factura de talonario/papel (tipo `03`) ante falla del facturador con transmisión posterior, y contingencia tipo `04` ante indisponibilidad de la DIAN. **NEXA POS:** **NO CUMPLE (`REQ-23`)** (además `sales::void_tx` deja huecos al marcar `ANULADO`).
- **Conservación (Art. 64 Res. 000165/2023, Art. 632 E.T., Ley 527/1999):** Conservación íntegra, legible y accesible de XML firmados, respuestas DIAN y contenedores electrónicos durante el término legal (mínimo 5 años conforme a Art. 632 E.T. / Art. 46 Ley 962/2005 mod. Art. 304 Ley 1819/2016). **NEXA POS:** **NO CUMPLE (`REQ-24`).**

### 3.9. Conjunto de Pruebas de Habilitación DIAN
- **Requisito confirmado (Art. 28 Res. 000165/2023 y Micrositio DIAN "Requerimientos para ser facturador electrónico"):**
  - En el portal de habilitación (`https://catalogo-vpfe-hab.dian.gov.co/User/Login`), tras registrar el modo de operación (Software propio/adquirido o Proveedor Tecnológico), la DIAN asigna un `TestSetId` y exige la validación exitosa y consecutiva de **8 Facturas Electrónicas, 1 Nota Débito y 1 Nota Crédito** (total 10 documentos firmados con el certificado digital del facturador). *(Para el servicio gratuito DIAN son 2 FEV, 1 ND y 1 NC).*
  - El DEE POS tiene su propio proceso de habilitación y pruebas conforme al Anexo Técnico DEE 1.0.
- **Estado en NEXA POS:** **NO CUMPLE (`REQ-25`).**

---

## 4. Investigación Especial: Modelo SaaS Multiempresa de NEXA POS

A continuación se evalúa el modelo comercial de NEXA POS (SaaS por suscripción vendido a múltiples negocios colombianos) contrastado con el **Art. 616-4 del Estatuto Tributario**, el **Art. 1.6.1.4.24 del Decreto 1625 de 2016**, los **Art. 11, 28 y 55 de la Resolución DIAN 000165 de 2023** (compilados en la Resolución 000227 de 2025) y el **Concepto DIAN 013246 (int. 1169) del 1 de agosto de 2025**.

> **Convención de certeza utilizada en esta sección:**
> - **[CONFIRMADO]:** Establecido textualmente en norma o doctrina oficial vigente de la DIAN.
> - **[INTERPRETACIÓN]:** Derivación técnica/operativa coherente con la norma, pero no regulada con detalle técnico de arquitectura cloud/SaaS en la resolución.
> - **[REQUIERE CONCEPTO JURÍDICO]:** Zona gris contractual o tributaria que debe validarse con abogado tributarista antes de comercializar emisión directa a terceros.

---

### 4.1. ¿Pueden los clientes registrar NEXA como software adquirido?
- **[CONFIRMADO]** El **Concepto DIAN 013246 de 2025** (que adiciona el subnumeral 3.1.3.1 al Concepto Unificado 0106 de 2022) establece expresamente que, conforme al Art. 28 num. 2 de la Resolución 000165 de 2023, el *"software propio"* es el desarrollado directamente por el facturador y el *"software adquirido"* es *"aquel que le compra a un tercero"*. Ambos se registran en el modo de operación **"Desarrollo informático propio / adquirido"** en el portal de habilitación de la DIAN, y **no requieren una certificación previa en abstracto del fabricante**, sino que **cada facturador** debe superar el set de pruebas en el Ambiente de Producción en Habilitación demostrando que el software cumple los anexos técnicos.
- **[REQUIERE CONCEPTO JURÍDICO]** Confirmar con asesoría tributaria que el contrato de suscripción SaaS de NEXA encuadra jurídicamente como *licenciamiento/adquisición de derecho de uso de software* (software adquirido operado por el cliente) y **no** como *prestación de servicios de facturación electrónica por un tercero* (actividad reservada a Proveedores Tecnológicos habilitados según Art. 616-4 E.T. y Art. 55 Res. 000165/2023).

### 4.2. ¿Necesita NEXA convertirse en Proveedor Tecnológico (PT)?
- **[CONFIRMADO]** Según el **Concepto DIAN 013246 de 2025**, el procedimiento de habilitación del software propio o adquirido (Art. 28 Res. 000165/2023) **no se equipara** a la habilitación como Proveedor Tecnológico (Art. 1.6.1.4.24 Decreto 1625/2016 y Art. 55 Res. 000165/2023).
- **[CONFIRMADO]** Si NEXA **sí** presta directamente el servicio de generación, transmisión, expedición, entrega y/o recepción de documentos electrónicos en nombre de terceros como intermediario tecnológico (con su propio `SoftwareID` de PT o cobrando por servicios regulados de facturación electrónica como PT), **sí requiere habilitación como Proveedor Tecnológico** (sociedad colombiana o sucursal, requisitos patrimoniales/financieros, certificación ISO 27001, infraestructura y resolución de autorización de la DIAN por 5 años — Art. 55–56 Res. 000165/2023).
- **[INTERPRETACIÓN]** Si NEXA únicamente licencia el software POS con módulo de conexión directa y cada cliente registra su propio software en su cuenta DIAN, usa su propio certificado digital, su propio `SoftwareID`/`PIN` y sus propias resoluciones, NEXA **no** actuaría como Proveedor Tecnológico.
- **[REQUIERE CONCEPTO JURÍDICO]** Validar dónde traza exactamente la DIAN la frontera cuando un SaaS multi-tenant aloja la infraestructura compartida, ejecuta workers centralizados de transmisión y almacena certificados de múltiples NITs en un mismo VPS. Este es el punto de mayor riesgo regulatorio y requiere concepto legal formal por escrito antes de vender emisión directa.

### 4.3. ¿Qué condiciones permiten ofrecer el software comercialmente bajo la modalidad de software adquirido?
- **[CONFIRMADO]** (Concepto 013246/2025; Art. 11 num. 18 y Art. 28 Res. 000165/2023):
  1. El software debe implementar integralmente los anexos técnicos vigentes (FEV 1.9, DEE 1.0, notas crédito, notas débito, notas de ajuste, recepción/interoperabilidad y validación previa).
  2. Debe permitir que cada facturador ejecute y supere su propio set de pruebas en el Ambiente de Producción en Habilitación.
  3. Debe identificar al fabricante del software (razón social, NIT y nombre del software) en el XML y la representación gráfica (Art. 11 num. 18).
- **[INTERPRETACIÓN]** Operativamente en un SaaS, además debe garantizarse:
  - Aislamiento estricto por NIT/emisor y ambiente (`Habilitación` vs. `Producción`) de credenciales (`SoftwareID`, `PIN`, `TestSetId`, `ClTec`), resoluciones, consecutivos y certificados.
  - Contrato de licencia de software (no de proveedor tecnológico) que delimite claramente que el titular de la obligación tributaria y de la transmisión ante la DIAN es cada negocio cliente.

### 4.4. ¿Quién debe firmar cada documento?
- **[CONFIRMADO]** (Art. 11 num. 14, Art. 19 y Art. 22 num. 9 Res. 000165/2023): La firma digital incorporada en el XML al momento de la generación debe ser **la firma digital del facturador electrónico** (titular del NIT emisor), salvo cuando opere a través de un Proveedor Tecnológico habilitado que firme con su certificado de PT bajo mandato/contrato conforme a la normativa.
- **[INTERPRETACIÓN]** Como NEXA **no** es Proveedor Tecnológico habilitado, **cada negocio cliente debe firmar sus documentos con su propio certificado digital a nombre de su NIT** (emitido por una ECD acreditada por ONAC). NEXA **no puede** firmar facturas de clientes terceros con un certificado propio de NEXA.

### 4.5. ¿Quién debe custodiar los certificados digitales?
- **[CONFIRMADO]** La normativa exige que el certificado pertenezca al facturador electrónico (emitido por ECD acreditada por ONAC) y garantice autenticidad, integridad y no repudio (Ley 527/1999 y Art. 11 num. 14 Res. 000165/2023).
- **[INTERPRETACIÓN]** En una arquitectura SaaS donde el servidor ejecuta la firma automática en caja, el cliente carga su `.p12`/`.pfx` (o delega la firma a un agente/HSM bajo su control). Si NEXA aloja el archivo `.p12` en su infraestructura para firmar en nombre del usuario autenticado de ese tenant, NEXA asume un deber crítico de custodia técnica (cifrado por tenant, KMS/envelope encryption, cero acceso cruzado, auditoría, revocación y borrado al cancelar suscripción).
- **[REQUIERE CONCEPTO JURÍDICO]** Confirmar con abogado tributarista y especialista en protección de datos/seguridad (y contra los términos de las ECD acreditadas ONAC) si la custodia del `.p12` del cliente en servidores de NEXA requiere mandato expreso, cláusula de encargo tecnológico o si conviene desacoplar la firma a un agente local/HSM del cliente para no asumir responsabilidad de custodia de llave privada.

### 4.6. ¿Qué trámites debe realizar cada negocio cliente ante la DIAN?
- **[CONFIRMADO]** (Micrositio DIAN *Requerimientos para ser Facturador Electrónico* y Art. 28, 42–48 Res. 000165/2023):
  1. Tener **RUT actualizado**, especialmente el correo electrónico del contribuyente (persona natural) o del representante legal (persona jurídica), donde llega el Token de acceso.
  2. Adquirir un **certificado de firma digital** vigente ante una ECD acreditada por ONAC a nombre de su NIT.
  3. Ingresar al portal de **Habilitación DIAN** (`https://catalogo-vpfe-hab.dian.gov.co/User/Login`), registrarse como facturador e indicar el correo de recepción de facturas.
  4. Seleccionar el modo de operación (**Software propio / adquirido**), registrar el nombre del software y su `PIN`, y obtener su **`SoftwareID`**, **`TestSetId`** y rangos de prueba.
  5. Configurar en NEXA su `SoftwareID`, `PIN`, `TestSetId` y certificado `.p12`, y superar el **Set de Pruebas** (para FEV: **8 Facturas Electrónicas, 1 Nota Débito y 1 Nota Crédito** validadas consecutivamente sin error; proceso equivalente para DEE POS si lo utilizará).
  6. Confirmar el cambio de estado a **"Habilitado"** y fijar fecha de inicio de operación (actualiza automáticamente el RUT con responsabilidad **52 — Facturador Electrónico**).
  7. Solicitar en **MUISCA** la **resolución de autorización de numeración** definitiva (FEV y/o DEE POS), asociar prefijos en el portal de facturación electrónica y cargar resolución + `Clave Técnica` (`ClTec`) en NEXA.

### 4.7. ¿Qué responsabilidades tiene NEXA?
- **[INTERPRETACIÓN]** (en modalidad de comercialización de software adquirido):
  - **Técnicas y de producto:** Mantener el motor 100% alineado con los Anexos Técnicos vigentes (FEV 1.9, DEE 1.0 y futuras actualizaciones de la DIAN), garantizar cálculo exacto de impuestos/CUFE/CUDE, firma XAdES-EPES válida, aislamiento multiempresa/multisede, idempotencia de transmisión, contingencia, generación de `AttachedDocument`/PDF/QR y disponibilidad/respaldos de exportación para que el cliente cumpla conservación documental (Art. 64 Res. 000165/2023).
  - **De transparencia comercial:** No presentarse como "Proveedor Tecnológico autorizado por la DIAN", no prometer emisión activa mientras no exista habilitación verificada y separar claramente la tirilla comercial del documento electrónico validado.
- **[REQUIERE CONCEPTO JURÍDICO]** Definir en Términos y Condiciones la limitación de responsabilidad por sanciones tributarias derivadas de datos erróneos ingresados por el cliente, vencimiento de certificados/resoluciones o caídas de red, así como las obligaciones de portabilidad y conservación al terminar la suscripción.

### 4.8. Diferencias entre comercializar software y prestar servicios de facturación electrónica

| Dimensión | Comercializar software (Software Adquirido / Licencia) | Prestar servicios de facturación electrónica (Proveedor Tecnológico — PT) |
|---|---|---|
| **Marco normativo [CONFIRMADO]** | Art. 28 num. 2 Res. 000165/2023 y Concepto DIAN 013246 de 2025. | Art. 616-4 E.T., Art. 1.6.1.4.24 Decreto 1625/2016 y Art. 55–57 Res. 000165/2023. |
| **Habilitación del tercero ante DIAN [CONFIRMADO]** | No existe autorización previa del fabricante; cada cliente habilita el software con su set de pruebas. | Requiere resolución expresa de habilitación de la DIAN como PT (vigencia 5 años), patrimonio/activos mínimos, ISO 27001 e infraestructura auditada. |
| **Modo de operación del cliente en DIAN [CONFIRMADO]** | "Software propio" (incluye adquirido a tercero). | "Software de proveedor tecnológico" (selecciona al PT habilitado de la lista DIAN). |
| **Certificado de firma digital [CONFIRMADO / INTERPRETACIÓN]** | Certificado propio de cada cliente (NIT emisor). | Puede firmar con el certificado del PT autorizado o del cliente según acuerdo. |
| **Responsabilidad ante la DIAN [CONFIRMADO]** | Recae directamente en el facturador electrónico titular de la operación. | El PT responde solidaria/administrativamente por sus obligaciones y sanciones específicas del Art. 616-4 E.T. (incluyendo cancelación de habilitación). |
| **Frontera en modelo SaaS [REQUIERE CONCEPTO JURÍDICO]** | Licenciamiento del software operado por el cliente con sus credenciales y certificado. | Operación centralizada como intermediario de transmisión/recepción/custodia por volumen de documentos. **Debe validarse jurídicamente antes de salir a mercado.** |

---

## 5. Resumen cuantitativo de cumplimiento (verificado)

El cálculo se realizó estrictamente sobre los **25 requisitos técnicos y normativos verificados** en la matriz [02-matriz-cumplimiento.csv](file:///c:/Users/pedro/Documents/universidad/desarrolloconjunto/nexa/docs/auditoria/fiscal-gemini/02-matriz-cumplimiento.csv) (sin incluir requisitos no verificados):

| Estado de cumplimiento | Cantidad | Porcentaje sobre 25 requisitos | Requisitos |
|---|---:|---:|---|
| **`CUMPLE`** | 0 | **0.0%** | Ninguno cumple de extremo a extremo en compilación de producción |
| **`PARCIAL`** | 5 | **20.0%** | `REQ-04` (CUFE), `REQ-11` (Numeración), `REQ-13` (Emisor), `REQ-19` (Nota Ajuste POS), `REQ-20` (QR) |
| **`NO_CUMPLE`** | 20 | **80.0%** | `REQ-01` a `REQ-03`, `REQ-05` a `REQ-10`, `REQ-12`, `REQ-14` a `REQ-18`, `REQ-21` a `REQ-25` |
| **Total verificados** | **25** | **100.0%** | |

- **Porcentaje de cumplimiento estricto (requisitos plenamente cumplidos para habilitación DIAN):** **0.0% (0 / 25)**.
- **Índice ponderado de avance técnico** (`CUMPLE = 1.0`, `PARCIAL = 0.5`, `NO_CUMPLE = 0.0`): **10.0% (2.5 / 25)**. *(Nota: ante la DIAN un requisito parcial impide superar las validaciones del set de pruebas, por lo que el porcentaje efectivo de preparación para habilitación sigue siendo **0%**).*
