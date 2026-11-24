# M25: Bot de WhatsApp personalizado para tiendas de barrio

**Objetivo:** Sistema de WhatsApp bot totalmente personalizado e independiente por tienda, optimizado para el modelo de negocio de tiendas de barrio en Colombia.

---

## 1. Funcionamiento de una tienda de barrio colombiana

### 1.1 Modelo de negocio típico

**Horarios y ubicación:**
- Apertura: 6:00 AM - 10:00 PM (algunos hasta 11 PM o medianoche)
- Ubicados en zonas residenciales, a pie de calle
- Atienden el barrio en un radio de 2-5 cuadras
- Domicilios en moto o bicicleta (5-15 minutos)

**Productos principales:**
1. **Abarrotes básicos** (60% ventas): arroz, aceite, panela, sal, azúcar, pasta, enlatados
2. **Bebidas frías** (20%): gaseosas, jugos, agua, cerveza
3. **Lácteos y panadería** (10%): leche, queso, pan del día
4. **Aseo y cuidado personal** (5%): jabón, papel higiénico, cepillos
5. **Snacks y dulces** (5%): paquetes, chicles, galletas

**Clientes típicos:**
- **Amas de casa:** compran para el almuerzo/comida del día
- **Trabajadores:** pasan camino a casa (tarde/noche)
- **Niños:** los mandan a "traer X"
- **Vecinos fieles:** compran diario, conocen al tendero

### 1.2 Flujo de venta presencial

```
Cliente entra → Pide lo que necesita (oral)
              ↓
Tendero busca productos → Va sumando mentalmente o en cuaderno
              ↓
"¿Algo más?" → Cliente: "No, eso es todo" o pide más
              ↓
Tendero dice total → Cliente paga (efectivo 90%, Nequi/Daviplata 10%)
              ↓
Entrega productos → Cliente se va
```

**Características clave:**
- **Memoria del tendero:** "lo de siempre" = saben qué compra cada cliente
- **Fiado:** clientes de confianza pueden "anotar en el cuaderno"
- **Personalizado:** "doña María", "don Pedro", saludan por nombre
- **Rápido:** 2-5 minutos por transacción
- **Flexible:** "¿me cambia este billete?", "¿tiene fósforos?"

### 1.3 Domicilios actuales (sin bot)

**Proceso manual:**
1. Cliente llama por teléfono o WhatsApp
2. Dicta su pedido (tendero anota en papel/celular)
3. Cliente da dirección
4. Tendero empaca y calcula total
5. Domiciliario sale (moto/bicicleta)
6. Cliente paga al recibir (efectivo o datáfono)

**Problemas:**
- Teléfono ocupado en horas pico
- Errores al anotar pedidos
- No hay registro digital del historial
- Difícil coordinar múltiples domicilios
- Cliente no sabe cuándo llega

---

## 2. Diseño del bot para tienda de barrio

### 2.1 Principios de diseño

```
BOT = TENDERO DIGITAL
- Conoce a los clientes (historial)
- Habla como el tendero (voseo, cercano)
- Rápido (3-5 mensajes máximo para pedido completo)
- Flexible (entiende "lo de siempre", "1 Águila", "2 arroces")
- Confiable (nunca pierde un pedido)
```

### 2.2 Personalización por tienda

Cada tienda tiene su bot **totalmente independiente**:

**A nivel de base de datos:**
```sql
-- Tabla: whatsapp_bots (ya existe)
branch_id UUID PRIMARY KEY  -- Una tienda = una fila
phone_number_id TEXT         -- Número de WhatsApp ÚNICO de esta tienda
business_name TEXT           -- "Tienda Don Pedro"
active BOOLEAN               -- Bot prendido/apagado

-- Personalización de comportamiento:
opens_at TIME                -- 06:00
closes_at TIME               -- 22:00
min_order NUMERIC            -- $10.000 para domicilio
prepay_enabled BOOLEAN       -- ¿Acepta pago por link?
usual_enabled BOOLEAN        -- ¿Ofrece "lo de siempre"?
substitutes_enabled BOOLEAN  -- ¿Ofrece productos similares si no hay?
age_check BOOLEAN            -- ¿Pide confirmar mayoría de edad? (licores)

-- Zonas de domicilio:
whatsapp_delivery_zones
  branch_id UUID
  name TEXT                  -- "Centro", "La Paz", "Villa Fátima"
  fee NUMERIC                -- $3.000
  eta_min INT                -- 15 minutos
  eta_max INT                -- 25 minutos
```

**A nivel de API de Meta:**
- Cada tienda registra su propio número en Meta Business
- Cada número tiene su `phone_number_id` único
- El webhook recibe TODOS los mensajes y rutea por `phone_number_id`

**A nivel de conversación:**
```rust
// Ruta: src/whatsapp/mod.rs:191-199
pub(crate) async fn process(pool: &PgPool, m: &cloud::Inbound)
  -> anyhow::Result<Option<(String, Vec<Reply>)>> {
    
    // 1. Busca a qué tienda pertenece este número
    let route: Option<(Uuid, Uuid)> = sqlx::query_as(
        "select tenant_id, branch_id from private.whatsapp_bot_route($1)"
    ).bind(&m.phone_number_id).fetch_optional(pool).await?;
    
    // 2. Si no hay bot activo para ese número → ignora mensaje
    let Some((tenant, branch)) = route else {
        return Ok(None);
    };
    
    // 3. Carga configuración ESPECÍFICA de esa tienda
    let bot: BotRow = sqlx::query_as(
        "select {BOT_COLS} from whatsapp_bots 
         where branch_id = $1 and active"
    ).bind(branch).fetch_one(&mut *tx).await?;
    
    // 4. Carga catálogo ESPECÍFICO de esa tienda
    let products = load_catalog(&mut tx, branch).await?;
    
    // 5. Responde con motor de conversación
    let (conv, replies, outcome) = engine::handle(&conv, &m.input, &ctx);
}
```

### 2.3 Flujo conversacional optimizado para tienda

```
┌─────────────────────────────────────────────┐
│  Cliente envía mensaje por primera vez      │
└──────────────┬──────────────────────────────┘
               ↓
        ¿Tiene historial?
         ├─ Sí → "¡Hola María! Soy Nexi de Tienda Don Pedro"
         │        [Lo de siempre] [Ver catálogo] [Hablar con alguien]
         │
         └─ No → "¡Hola! Soy Nexi de Tienda Don Pedro"
                  "Escribime lo que necesitás: «2 Águila y 1 hielo»"
                  [Ver catálogo] [Hablar con alguien]

               ↓
┌─────────────────────────────────────────────┐
│  Cliente escribe su pedido                  │
│  "2 arroces diana, 1 aceite y 3 aguilas"   │
└──────────────┬──────────────────────────────┘
               ↓
        Motor de NLP (text.rs)
         ├─ Encuentra: Arroz Diana x2, Aceite Gourmet x1
         ├─ Ambiguo: "aguilas" → Águila lata / Águila litro?
         └─ No encuentra: (nada)
         
               ↓
┌─────────────────────────────────────────────┐
│  Bot responde                                │
│  "¿Cuál Águila querés?"                     │
│  1. Águila lata 330ml — $3.200             │
│  2. Águila litro — $7.500                   │
│  [Opción 1] [Opción 2]                      │
└──────────────┬──────────────────────────────┘
               ↓
        Cliente elige
               ↓
┌─────────────────────────────────────────────┐
│  Muestra carrito                             │
│  "Tu pedido:"                                │
│  • Arroz Diana x2 — $14.000                │
│  • Aceite Gourmet x1 — $12.000             │
│  • Águila lata x3 — $9.600                 │
│  Productos: $35.600                         │
│  ¿Lo confirmo?                              │
│  [Sí, así está] [Cambiar algo] [Catálogo]  │
└──────────────┬──────────────────────────────┘
               ↓
        Cliente confirma
               ↓
        ¿Hay licor? → Sí
               ↓
┌─────────────────────────────────────────────┐
│  "Como tiene licor, confirmame que quien    │
│   lo recibe es mayor de 18"                 │
│  [Soy mayor de 18]                          │
└──────────────┬──────────────────────────────┘
               ↓
        Confirma edad
               ↓
┌─────────────────────────────────────────────┐
│  ¿Tiene dirección guardada?                 │
│  Sí → "¿Te lo llevamos a Calle 15 #8-20?"  │
│       [Ahí mismo] [Otra dirección] [Recojo]│
│  No → "¿A qué dirección te lo llevamos?"   │
│       [Paso a recogerlo]                    │
└──────────────┬──────────────────────────────┘
               ↓
        Cliente da dirección
        "Calle 20 # 10-05 Centro"
               ↓
        Bot detecta zona: "Centro"
               ↓
┌─────────────────────────────────────────────┐
│  Tu pedido:                                  │
│  • Arroz Diana x2 — $14.000                │
│  • Aceite Gourmet x1 — $12.000             │
│  • Águila lata x3 — $9.600                 │
│  Productos: $35.600                         │
│  Domicilio · Centro: $3.000                 │
│  Total: $38.600                             │
│  Llega en 15 a 25 minutos                   │
│  ¿Cómo vas a pagar?                         │
│  [Efectivo] [Datáfono] [Pagar ya (link)]   │
└──────────────┬──────────────────────────────┘
               ↓
        Cliente elige "Efectivo"
               ↓
┌─────────────────────────────────────────────┐
│  ✅ Pedido W-0023 registrado por $38.600   │
│  Pagás en efectivo al recibir.              │
│  Te aviso cuando salga.                     │
└─────────────────────────────────────────────┘
```

**Tiempo total:** 4-6 mensajes, 2-3 minutos

### 2.4 Casos especiales de tienda de barrio

#### "Lo de siempre"
```rust
// engine.rs:356-361
fn usual(&self) -> Option<&'c [CartLine]> {
    if !self.ctx.cfg.usual_enabled { return None; }
    self.ctx.usual.filter(|u| !u.is_empty())
}

// Cuando cliente dice: "lo de siempre" o toca botón [Lo de siempre]
// → Carga su último pedido completo
// → Verifica existencias
// → Muestra carrito pre-armado
```

**Ejemplo:**
```
Cliente: "lo de siempre"
Bot: "Tu pedido:
      • Aguardiente Antioqueño x1 — $62.000
      • Hielo 2kg x2 — $9.000
      Productos: $71.000
      ¿Lo confirmo?"
```

#### Productos sin existencia → Sustitutos
```rust
// engine.rs:306-316
fn substitute(&self, p: &Product, qty: u32) -> Option<&'c Product> {
    if !self.ctx.cfg.substitutes_enabled { return None; }
    
    // Busca en la MISMA categoría, con precio MÁS CERCANO
    self.ctx.catalog.iter()
        .filter(|o| o.id != p.id && o.category == p.category)
        .filter(|o| o.available.is_none_or(|a| a >= qty as i64))
        .min_by_key(|o| (o.price - p.price).abs())
}
```

**Ejemplo:**
```
Cliente: "1 Old Parr"
Bot: "No hay Old Parr. ¿Te sirve Buchanan's 12 años a $170.000?"
     [Sí, ese] [No, gracias]
```

#### Horarios
```rust
// engine.rs:207-216
pub fn is_open(cfg: &BotConfig, now: NaiveTime) -> bool {
    if cfg.opens_at == cfg.closes_at { return true; } // 24 horas
    
    if cfg.opens_at < cfg.closes_at {
        // 10 AM a 10 PM
        now >= cfg.opens_at && now < cfg.closes_at
    } else {
        // 10 AM a 1 AM (pasa medianoche)
        now >= cfg.opens_at || now < cfg.closes_at
    }
}
```

**Ejemplo:**
```
Cliente envía mensaje a las 2:00 AM
Bot: "Ahora estamos cerrados. Atendemos de 6 a. m. a 10 p. m.
      Dejame tu pedido a esa hora y te lo mandamos."
```

#### Mínimo de pedido
```rust
// engine.rs:521-534
if sub < self.ctx.cfg.min_order {
    self.say(buttons(format!(
        "El pedido mínimo para domicilio es {}. Te faltan {}: 
         agregá algo más o pasá a recogerlo.",
        money(self.ctx.cfg.min_order),
        money(self.ctx.cfg.min_order - sub)
    ), &[("PICKUP", "Paso a recogerlo"), ("CATALOG", "Ver catálogo")]))
    return;
}
```

**Ejemplo:**
```
Cliente: "2 cocas"
Subtotal: $13.000
Mínimo: $20.000

Bot: "El pedido mínimo para domicilio es $20.000. 
      Te faltan $7.000: agregá algo más o pasá a recogerlo."
     [Paso a recogerlo] [Ver catálogo]
```

---

## 3. Análisis completo de errores del sistema

### 3.1 Tipos de errores actuales

#### A. Errores de dominio (`error.rs:8-30`)
```rust
pub enum DomainError {
    NotFound,              // 404: recurso no existe
    Conflict,              // 409: duplicado (unique violation)
    Forbidden,             // 403: sin permiso
    Validation(String),    // 422: datos inválidos
    State(String),         // 409: operación no permitida en este estado
    TooManyRequests(String), // 429: rate limit
    Coded {                // Error personalizado con código
        status: StatusCode,
        code: &'static str,
        message: String,
        data: Option<serde_json::Value>,
    },
}
```

#### B. Errores de API (`error.rs:74-84`)
```rust
pub enum ApiError {
    Unauthorized,          // 401: sin token o token inválido
    Domain(DomainError),   // Error de negocio
    Database(sqlx::Error), // Error de BD
    Internal(anyhow::Error), // Error inesperado
}
```

#### C. Errores de base de datos detectados (`error.rs:87-96`)
```rust
fn db_status(err: &sqlx::Error) -> Option<StatusCode> {
    let code = err.as_database_error()?.code()?;
    match code.as_ref() {
        "23505" => Some(StatusCode::CONFLICT),          // unique_violation
        "23514" => Some(StatusCode::UNPROCESSABLE_ENTITY), // check_violation
        "23503" => Some(StatusCode::UNPROCESSABLE_ENTITY), // foreign_key_violation
        "23502" => Some(StatusCode::UNPROCESSABLE_ENTITY), // not_null_violation
        "22P02" => Some(StatusCode::UNPROCESSABLE_ENTITY), // invalid_text_representation
        "22003" => Some(StatusCode::UNPROCESSABLE_ENTITY), // numeric_value_out_of_range
        _ => None, // 500: otros errores de BD
    }
}
```

### 3.2 Errores específicos del WhatsApp bot

#### Errores de webhook (`whatsapp/mod.rs:96-121`)
```rust
async fn webhook(...) -> Response {
    // 1. No hay credenciales de Meta → 503
    let Some(env) = cloud::env() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    
    // 2. Firma inválida → 401
    if !cloud::verify_signature(&env.app_secret, &body, sig) {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    
    // 3. JSON inválido → 400
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    
    // 4. Error al procesar → 500 (Meta reintenta)
    Err(e) => {
        tracing::error!(error = %e, message = %m.wa_message_id, 
                       "falló un mensaje de WhatsApp");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
}
```

#### Errores de procesamiento (`whatsapp/mod.rs:187-199`)
```rust
pub(crate) async fn process(...) -> anyhow::Result<Option<(String, Vec<Reply>)>> {
    // 1. Número sin bot activo → Ok(None)
    let Some((tenant, branch)) = route else {
        tracing::warn!(phone_number_id = %m.phone_number_id, 
                      "mensaje para un número sin bot activo");
        return Ok(None);
    };
    
    // 2. Mensaje duplicado → Ok(None)
    if fresh.is_none() {
        return Ok(None); // Meta reintentó, ya respondimos
    }
    
    // 3. Error de BD → Err propagado
    // 4. Error de serialización → Err propagado
}
```

#### Errores de cambio de estado (`whatsapp/mod.rs:536-614`)
```rust
pub async fn change_status(...) -> ApiResult<(WaOrder, Notice)> {
    // 1. Status inválido → 422
    let to = OrderStatus::parse(&b.status)
        .ok_or_else(|| error::validation("status inválido"))?;
    
    // 2. Pedido no existe → 404
    let cur: (String, bool, String, String, String) = sqlx::query_as(...)
        .fetch_optional(&mut *tx).await?
        .ok_or(ApiError::Domain(DomainError::NotFound))?;
    
    // 3. Transición no permitida → 409
    if !from.can_go_to(to) {
        return Err(error::state(format!(
            "no se puede pasar de {} a {}", from.as_str(), to.as_str()
        )));
    }
    
    // 4. Pedido con link no pagado → 409
    if to == OrderStatus::EnCamino && cur.3 == "LINK" && cur.4 != "PAGADO" {
        return Err(error::state("el pedido aún no está pagado"));
    }
}
```

#### Errores de pago (`whatsapp/mod.rs:632-671`)
```rust
pub async fn confirm_payment(...) -> ApiResult<(WaOrder, Notice)> {
    // 1. Referencia muy corta → 422
    if reference.chars().count() < 3 {
        return Err(error::validation(
            "la referencia debe tener al menos 3 caracteres"
        ));
    }
    
    // 2. Pedido no actualizable → 409
    let Some(code) = code else {
        return Err(error::state(
            "el pedido no existe, ya está pagado o fue cancelado"
        ));
    };
}
```

#### Errores de configuración del bot (`whatsapp/mod.rs:759-786`)
```rust
fn validate_bot(b: &BotDto) -> ApiResult<()> {
    // 1. phone_number_id inválido → 422
    if b.phone_number_id.trim().is_empty() 
       || !b.phone_number_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(error::validation(
            "phone_number_id debe ser el id numérico del número en Meta"
        ));
    }
    
    // 2. Sin nombre de negocio → 422
    if b.business_name.trim().is_empty() {
        return Err(error::validation("falta el nombre del negocio"));
    }
    
    // 3. Pedido mínimo negativo → 422
    if b.min_order < Decimal::ZERO {
        return Err(error::validation("el pedido mínimo no puede ser negativo"));
    }
    
    // 4. Zona inválida → 422
    for z in &b.zones {
        if z.name.trim().is_empty() || z.fee < Decimal::ZERO 
           || z.eta_min < 0 || z.eta_max < z.eta_min {
            return Err(error::validation(format!("zona inválida: {}", z.name)));
        }
        
        // 5. Zona repetida → 422
        if !names.insert(text::normalize(&z.name)) {
            return Err(error::validation(format!("zona repetida: {}", z.name)));
        }
    }
    
    Ok(())
}
```

#### Errores de QR (`whatsapp/mod.rs:907-951`)
```rust
async fn get_qr(...) -> ApiResult<Json<StoreQr>> {
    // 1. Bot no configurado → 409
    let Some((business_name, phone)) = row else {
        return Err(error::state(
            "esta sede todavía no tiene configurado el WhatsApp del bot"
        ));
    };
    
    // 2. Número inválido → 409
    let number = wa_number(&phone).ok_or_else(|| error::state(
        "el número de WhatsApp de la sede no es válido: revisalo en la configuración del bot"
    ))?;
    
    // 3. Mensaje muy largo → 422
    if text.chars().count() > 200 {
        return Err(error::validation(
            "el mensaje del QR es muy largo (máximo 200 caracteres)"
        ));
    }
    
    // 4. Error generando QR → 422
    let svg = qr_svg(&link)
        .ok_or_else(|| error::validation("no se pudo generar el QR"))?;
}
```

### 3.3 Errores del motor de conversación (engine.rs)

**El motor es PURO (sin I/O)**, devuelve errores como parte del estado:

```rust
pub fn handle(
    conv: &Conversation,
    input: &Input,
    ctx: &Context<'_>,
) -> (Conversation, Vec<Reply>, Outcome)
//     ↑ siempre devuelve, nunca falla
```

**Manejo de errores por casos:**

#### Sin existencia
```rust
// engine.rs:272-303
fn add(&mut self, p: &Product, qty: u32) -> Option<String> {
    let can = match p.available {
        Some(a) => (a.max(0) as u32).saturating_sub(in_cart).min(qty),
        None => qty,
    };
    
    if can == qty { None }
    else if can == 0 { Some(format!("No hay {} en este momento.", p.name)) }
    else { Some(format!("Solo quedan {can} de {}, te puse esas.", p.name)) }
}
```

#### Producto no encontrado
```rust
// engine.rs:388-451
fn take_text(&mut self, raw: &str) {
    for w in &items {
        match text::find(&w.words, catalog) {
            Match::Found(i) => { /* agrega */ },
            Match::Ambiguous(opts) => { 
                // Pregunta cuál quiere
                self.say(Reply::Buttons { body, buttons });
            },
            Match::NotFound => { 
                notes.push(format!("No encontré «{}».", w.raw));
            },
        }
    }
    
    if notes.is_empty() { /* todo bien */ }
    else {
        notes.push("Escribí el nombre como aparece en la etiqueta...".into());
        self.say(buttons(notes.join("\n"), &[...]));
    }
}
```

#### Zona no reconocida
```rust
// engine.rs:504-520
fn set_address(&mut self, addr: String, zone: Option<Uuid>) {
    if zone.is_none() && !self.ctx.zones.is_empty() {
        self.say(buttons(format!(
            "No reconozco el barrio. Hacemos domicilios a: {}. 
             Escribime la dirección con el barrio.", 
            list.join(", ")
        ), &[("PICKUP", "Paso a recogerlo")]));
        return;
    }
}
```

#### Pedido debajo del mínimo
```rust
// engine.rs:521-534
if sub < self.ctx.cfg.min_order {
    self.say(buttons(format!(
        "El pedido mínimo para domicilio es {}. Te faltan {}...",
        money(self.ctx.cfg.min_order), money(self.ctx.cfg.min_order - sub)
    ), &[("PICKUP", "Paso a recogerlo"), ("CATALOG", "Ver catálogo")]));
    return;
}
```

#### Fuera de horario
```rust
// engine.rs:668-675
if !is_open(ctx.cfg, ctx.now) {
    t.text(format!(
        "Ahora estamos cerrados. Atendemos de {} a {}. 
         Dejame tu pedido a esa hora y te lo mandamos.",
        hour(ctx.cfg.opens_at), hour(ctx.cfg.closes_at)
    ));
    return (t.conv, t.replies, t.outcome);
}
```

---

## 4. Estrategia de manejo de errores para el bot

### 4.1 Principios

```
1. NUNCA ROMPER LA CONVERSACIÓN
   El cliente no debe ver errores técnicos ni quedar sin respuesta
   
2. DEGRADAR GRACIOSAMENTE
   Si algo falla, ofrecer alternativa manual
   
3. REGISTRAR TODO
   Logs estructurados para debuggear después
   
4. REINTENTOS INTELIGENTES
   Meta reintenta webhooks → idempotencia obligatoria
   
5. MENSAJES HUMANOS
   Error técnico → "Estoy teniendo un problema. ¿Me escribís en un ratito?"
```

### 4.2 Tabla de errores y respuestas

| Error | Código | Qué hace el sistema | Qué ve el cliente |
|-------|--------|---------------------|-------------------|
| **Webhook sin firma** | 401 | Rechaza, no procesa | (nada, Meta lo reintenta) |
| **JSON inválido** | 400 | Rechaza | (nada, error de Meta) |
| **Número sin bot** | - | Ignora (Ok(None)) | (nada) |
| **Mensaje duplicado** | - | Ignora (Ok(None)) | (nada, ya respondió) |
| **Error de BD al procesar** | 500 | Log + retorna 500 | (nada, Meta reintenta) |
| **Bot inactivo** | - | Ignora | (nada) |
| **Producto no encontrado** | - | Pregunta o dice que no hay | "No encontré «X». Escribí el nombre como..." |
| **Sin existencia** | - | Ofrece sustituto o avisa | "No hay X. ¿Te sirve Y a $Z?" |
| **Ambigüedad** | - | Pregunta cuál | "¿Cuál X querés? 1. ... 2. ..." |
| **Fuera de horario** | - | Dice horario | "Estamos cerrados. Atendemos de X a Y" |
| **Zona no reconocida** | - | Pregunta dirección completa | "No reconozco el barrio. Hacemos a: ..." |
| **Pedido < mínimo** | - | Ofrece pickup | "El mínimo es $X. Te faltan $Y..." |
| **Pedido no existe** | 404 | Responde al frontend | `{"error": "not found"}` |
| **Transición inválida** | 409 | Responde al frontend | `{"error": "no se puede pasar de X a Y"}` |
| **Pedido no pagado** | 409 | Responde al frontend | `{"error": "el pedido aún no está pagado"}` |
| **Config inválida** | 422 | Responde al frontend | `{"error": "phone_number_id debe ser..."}` |
| **Link de pago falla** | - | Registra en outbox, reintenta | Cliente: "En un momento te mando el link" |
| **Envío de mensaje falla** | - | Registra, no falla la tx | Log, no afecta al pedido |

### 4.3 Implementación por capas

#### Capa 1: Webhook (punto de entrada)
```rust
// whatsapp/mod.rs:96-121
async fn webhook(...) -> Response {
    // Validaciones críticas → rechazo inmediato
    let Some(env) = cloud::env() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    
    if !cloud::verify_signature(...) {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    
    // Procesamiento → captura errores, loguea, retorna 500
    for m in cloud::parse_webhook(&v) {
        match process(&state.pool, &m).await {
            Ok(Some((pnid, replies))) => cloud::send_all(...).await,
            Ok(None) => {}, // Ignorado (duplicado o sin bot)
            Err(e) => {
                tracing::error!(
                    error = %e, 
                    message = %m.wa_message_id, 
                    phone = %m.from,
                    "falló un mensaje de WhatsApp"
                );
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        }
    }
    StatusCode::OK.into_response()
}
```

**Estrategia:**
- 503/401/400 → Meta NO reintenta (error permanente)
- 500 → Meta SÍ reintenta (error temporal)
- OK → Meta confirma entrega

#### Capa 2: Procesamiento (lógica de negocio)
```rust
// whatsapp/mod.rs:187-389
pub(crate) async fn process(...) -> anyhow::Result<Option<(String, Vec<Reply>)>> {
    // 1. Sin bot → Ok(None) (silencioso)
    let Some((tenant, branch)) = route else {
        tracing::warn!("mensaje para número sin bot: {}", m.phone_number_id);
        return Ok(None);
    };
    
    // 2. Duplicado → Ok(None) (idempotencia)
    if fresh.is_none() {
        return Ok(None);
    }
    
    // 3. Lógica protegida en transacción
    let bot = sqlx::query_as(...).fetch_one(&mut *tx).await?;
    let (conv, replies, outcome) = engine::handle(&conv, &m.input, &ctx);
    
    // 4. Si hay pedido → registra
    if let Outcome::PlaceOrder(draft) = &outcome {
        let order_id = sqlx::query_scalar(...).fetch_one(&mut *tx).await?;
        
        // Link de pago → encola para worker de fondo
        if draft.payment == PaymentMethod::Link {
            outbox::enqueue_tx(&mut tx, tenant, "WHATSAPP_PAYMENT_LINK", ...)
                .await
                .map_err(|e| anyhow::anyhow!("outbox: {e:?}"))?;
        }
    }
    
    // 5. Guarda conversación y mensajes
    sqlx::query(...).execute(&mut *tx).await?;
    
    // 6. Commit → si falla, Meta reintenta TODO
    tx.commit().await?;
    
    Ok(Some((bot.phone_number_id, replies)))
}
```

**Estrategia:**
- Transacción → todo o nada
- Outbox pattern → garantiza envío eventual del link de pago
- Errores de BD → propagan a webhook (500)

#### Capa 3: Motor de conversación (puro, sin I/O)
```rust
// whatsapp/engine.rs:616-861
pub fn handle(...) -> (Conversation, Vec<Reply>, Outcome) {
    let mut t = Turn { conv: conv.clone(), replies: Vec::new(), ... };
    
    // NUNCA falla, siempre devuelve algo
    if !is_open(ctx.cfg, ctx.now) {
        t.text("Ahora estamos cerrados...");
        return (t.conv, t.replies, t.outcome);
    }
    
    match t.conv.step {
        Step::Idle => t.take_text(s), // Busca productos, maneja no-encontrados
        Step::ConfirmCart => t.after_confirm(),
        Step::Address => t.set_address(...), // Detecta zona, maneja desconocidas
        Step::Payment => t.place(...),
        _ => {}
    }
    
    (t.conv, t.replies, t.outcome)
}
```

**Estrategia:**
- Sin Result → nunca falla
- Errores de negocio → Reply con mensaje claro
- Estado siempre consistente

#### Capa 4: Envío a Meta (eventual)
```rust
// whatsapp/cloud.rs (hipotético, no implementado aún)
pub async fn send_all(env: &Env, pnid: &str, to: &str, replies: &[Reply]) {
    for r in replies {
        match send_one(env, pnid, to, r).await {
            Ok(_) => {},
            Err(e) => {
                // NO FALLA LA TRANSACCIÓN
                tracing::error!(
                    error = %e,
                    to = %to,
                    pnid = %pnid,
                    "no se pudo enviar mensaje a WhatsApp"
                );
                // TODO: guardar en tabla de reintentos
            }
        }
    }
}
```

**Estrategia:**
- Envío fire-and-forget
- Falla de envío NO revierte el pedido
- Log para debuggear

### 4.4 Nuevos errores específicos del bot

#### E1: Cliente bloqueó el bot
```rust
// Detectado en cloud.rs al enviar
// Meta retorna: {"error": {"code": 131047, "message": "User is not reachable"}}

// Acción:
// 1. Marcar whatsapp_conversations.blocked = true
// 2. No reintentar envíos
// 3. Frontend muestra advertencia al tendero
```

#### E2: Número de la tienda suspendido
```rust
// Meta retorna: {"error": {"code": 100, "message": "Invalid phone number"}}

// Acción:
// 1. Desactivar whatsapp_bots.active = false
// 2. Notificar al admin
// 3. Webhook sigue recibiendo pero ignora mensajes
```

#### E3: Rate limit de Meta excedido
```rust
// Meta retorna: 429 Too Many Requests

// Acción:
// 1. Encolar mensajes pendientes (tabla whatsapp_outbox)
// 2. Worker de fondo reintenta con backoff exponencial
// 3. Cliente NO VE error, recibe mensaje cuando se pueda
```

#### E4: Catálogo vacío
```rust
// whatsapp/mod.rs:164
let products = load_catalog(&mut tx, branch).await?;

if products.is_empty() {
    // Bot responde pero sin catálogo
    // Acepta "hablar con alguien" solamente
}
```

#### E5: Conversación corrupta
```rust
// whatsapp/mod.rs:242
let mut conv: Conversation = serde_json::from_value(state)
    .unwrap_or_default(); // ← REINICIA conversación si JSON inválido

// Cliente NO VE error, simplemente empieza de cero
```

### 4.5 Monitoreo y alertas

```sql
-- Vista de salud del bot
create or replace view whatsapp_bot_health as
select 
    b.branch_id,
    b.business_name,
    b.active,
    count(distinct o.id) filter (where o.created_at > now() - interval '24 hours') as orders_24h,
    count(distinct c.id) filter (where c.updated_at > now() - interval '1 hour') as active_conversations,
    count(distinct c.id) filter (where c.needs_human) as needs_human_count,
    max(o.created_at) as last_order_at,
    max(c.updated_at) as last_message_at
from whatsapp_bots b
left join whatsapp_orders o on o.branch_id = b.branch_id
left join whatsapp_conversations c on c.branch_id = b.branch_id
where b.active
group by b.branch_id, b.business_name, b.active;

-- Tabla de logs de errores del bot
create table whatsapp_errors (
    id uuid primary key default gen_random_uuid(),
    tenant_id uuid not null references tenants(id),
    branch_id uuid references branches(id),
    phone_number_id text,
    wa_message_id text,
    wa_phone text,
    error_type text not null, -- 'webhook', 'processing', 'sending', 'rate_limit'
    error_code text,
    error_message text not null,
    context jsonb, -- { input, state, stack_trace, etc }
    created_at timestamptz not null default now()
);

create index idx_whatsapp_errors_created on whatsapp_errors(created_at desc);
create index idx_whatsapp_errors_branch on whatsapp_errors(branch_id, created_at desc);
```

**Alertas sugeridas:**
1. ❌ Bot sin pedidos en 2 horas (horario de apertura)
2. ❌ >5 errores en 10 minutos
3. ⚠️ >10 conversaciones esperando humano
4. ⚠️ Rate limit alcanzado
5. ⚠️ Número suspendido

---

## 5. Plan de implementación

### Fase 1: M25.1 - Infraestructura base ✅ (ya existe)
- [x] Tabla `whatsapp_bots` con configuración por tienda
- [x] Tabla `whatsapp_delivery_zones`
- [x] Tabla `whatsapp_conversations` con estado JSON
- [x] Tabla `whatsapp_orders`
- [x] Motor de conversación puro (`engine.rs`)
- [x] Webhook con verificación de firma

### Fase 2: M25.2 - Mejoras de errores (nueva)
- [ ] Tabla `whatsapp_errors` para logging estructurado
- [ ] Vista `whatsapp_bot_health` para monitoreo
- [ ] Wrapper de `cloud::send_all` con reintentos
- [ ] Manejo de números bloqueados/suspendidos
- [ ] Rate limiting inteligente

### Fase 3: M25.3 - UX de tienda de barrio (nueva)
- [ ] Mejora de NLP para nombres coloquiales ("aguila", "roa" = "Royal")
- [ ] Detección de expresiones locales ("mecato" = snacks, "tinto" = café)
- [ ] Sugerencias inteligentes por horario (mañana = pan, tarde = cerveza)
- [ ] "Carrito express": un solo mensaje → pedido confirmado

### Fase 4: M25.4 - Admin del bot (nueva)
- [ ] Frontend: configuración del bot por tienda
- [ ] Frontend: bandeja de pedidos en tiempo real
- [ ] Frontend: dashboard de métricas (ventas, productos top, horarios)
- [ ] Frontend: conversaciones que necesitan humano

### Fase 5: M25.5 - Outbox para pagos (nueva)
- [ ] Worker de fondo para generar links de pago (Bold)
- [ ] Worker para enviar links por WhatsApp
- [ ] Webhook de Bold → confirmar pago automáticamente

---

## 6. Próximos pasos

1. **Revisar este documento** con el usuario
2. **Priorizar fases** según necesidad de salida
3. **Implementar M25.2** (errores) primero
4. **Probar con tienda piloto** antes de M25.3-5

---

## Apéndice: Estructura de datos completa

### Tablas principales
```sql
-- Bot por tienda
whatsapp_bots (
    tenant_id uuid,
    branch_id uuid PRIMARY KEY,
    phone_number_id text UNIQUE,
    display_phone text,
    business_name text,
    active boolean,
    opens_at time,
    closes_at time,
    min_order numeric(14,2),
    prepay_enabled boolean,
    usual_enabled boolean,
    substitutes_enabled boolean,
    age_check boolean,
    next_order_number int,
    created_at timestamptz,
    updated_at timestamptz
)

-- Zonas de domicilio
whatsapp_delivery_zones (
    id uuid PRIMARY KEY,
    tenant_id uuid,
    branch_id uuid REFERENCES branches(id),
    name text,
    fee numeric(14,2),
    eta_min int,
    eta_max int,
    active boolean,
    UNIQUE(branch_id, name)
)

-- Conversaciones
whatsapp_conversations (
    id uuid PRIMARY KEY,
    tenant_id uuid,
    branch_id uuid,
    customer_id uuid REFERENCES customers(id),
    wa_phone text,
    contact_name text,
    state jsonb, -- Conversation struct serializado
    needs_human boolean,
    created_at timestamptz,
    updated_at timestamptz,
    UNIQUE(branch_id, wa_phone)
)

-- Mensajes
whatsapp_messages (
    id uuid PRIMARY KEY,
    tenant_id uuid,
    conversation_id uuid REFERENCES whatsapp_conversations(id),
    direction text CHECK (direction IN ('IN', 'OUT')),
    wa_message_id text UNIQUE,
    body text,
    created_at timestamptz
)

-- Pedidos
whatsapp_orders (
    id uuid PRIMARY KEY,
    tenant_id uuid,
    branch_id uuid,
    code text,
    conversation_id uuid,
    customer_id uuid,
    wa_phone text,
    contact_name text,
    items jsonb, -- Vec<CartLine>
    subtotal numeric(14,2),
    delivery_fee numeric(14,2),
    total numeric(14,2),
    pickup boolean,
    address text,
    zone_id uuid REFERENCES whatsapp_delivery_zones(id),
    age_confirmed boolean,
    payment_method text, -- LINK | EFECTIVO | DATAFONO
    payment_status text, -- PENDIENTE | PAGADO
    payment_reference text,
    status text, -- NUEVO | PREPARANDO | EN_CAMINO | ENTREGADO | CANCELADO
    courier_name text,
    sale_id uuid,
    created_at timestamptz,
    updated_at timestamptz
)
```

### Estado de conversación
```rust
#[derive(Serialize, Deserialize)]
pub struct Conversation {
    pub step: Step, // IDLE | CONFIRM_CART | AGE_CHECK | ADDRESS | PAYMENT | HUMAN
    pub cart: Vec<CartLine>,
    pub age_confirmed: bool,
    pub address: Option<String>,
    pub zone_id: Option<Uuid>,
    pub pickup: bool,
}

#[derive(Serialize, Deserialize)]
pub struct CartLine {
    pub product_id: Uuid,
    pub name: String,
    pub qty: u32,
    pub unit_price: Decimal, // con impuesto
}
```

---

**Fin del documento M25**
