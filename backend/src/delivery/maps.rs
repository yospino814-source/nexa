use super::*;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub(super) struct Destination {
    branch_id: Uuid,
    address: String,
}

#[derive(Serialize)]
pub(crate) struct Estimate {
    pub km: Decimal,
    pub minutes: u64,
}

pub(super) fn configured() -> bool {
    std::env::var("GOOGLE_ROUTES_API_KEY").is_ok_and(|key| !key.trim().is_empty())
}

fn waypoint(input: &str) -> Option<Value> {
    let text = input.trim().trim_start_matches("Ubicación ").trim();
    if !(5..=200).contains(&text.chars().count()) {
        return None;
    }
    if let Some((lat, lng)) = text.split_once(',')
        && let (Ok(a), Ok(b)) = (lat.trim().parse::<f64>(), lng.trim().parse::<f64>())
    {
        if a.abs() <= 90.0 && b.abs() <= 180.0 {
            return Some(json!({"location":{"latLng":{"latitude":a,"longitude":b}}}));
        }
        return None;
    }
    Some(json!({"address":text}))
}

fn parse_route(data: &Value) -> Option<Estimate> {
    let route = data.pointer("/routes/0")?;
    let meters = route.get("distanceMeters")?.as_u64()?;
    if meters == 0 || meters > 9_999_000 {
        return None;
    }
    let seconds = route
        .get("duration")?
        .as_str()?
        .strip_suffix('s')?
        .parse::<u64>()
        .ok()?;
    Some(Estimate {
        km: Decimal::new(((meters + 5) / 10).max(1) as i64, 2),
        minutes: seconds.div_ceil(60),
    })
}

// Reserva atómica por sede. Los intentos fallidos también consumen cupo.
pub(crate) async fn reserve(tx: &mut Tx<'_>, branch: Uuid) -> ApiResult<Option<String>> {
    if !configured() {
        return Ok(None);
    }
    Ok(sqlx::query_scalar(
        "update public.delivery_settings set
         maps_calls = case when maps_day = current_date then maps_calls + 1 else 1 end,
         maps_day = current_date
         where branch_id = $1 and fee_mode = 'DISTANCE' and maps_daily_limit > 0
         and (maps_day is distinct from current_date or maps_calls < maps_daily_limit)
         returning maps_origin",
    )
    .bind(branch)
    .fetch_optional(&mut **tx)
    .await?)
}

pub(crate) async fn route(origin: &str, address: &str) -> Option<Estimate> {
    let key = std::env::var("GOOGLE_ROUTES_API_KEY").ok()?;
    let body = json!({"origin":waypoint(origin)?, "destination":waypoint(address)?,
        "travelMode":"DRIVE","routingPreference":"TRAFFIC_UNAWARE","regionCode":"CO"});
    let response = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?
        .post("https://routes.googleapis.com/directions/v2:computeRoutes")
        .header("X-Goog-Api-Key", key.trim())
        .header("X-Goog-FieldMask", "routes.distanceMeters,routes.duration")
        .json(&body)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    parse_route(&response.json::<Value>().await.ok()?)
}

pub(super) async fn distance(
    State(app): State<AppState>,
    user: AuthUser,
    Body(req): Body<Destination>,
) -> ApiResult<Json<Estimate>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    if !scope.has_permission("pos:sell") {
        scope.require_permission("delivery:dispatch")?;
    }
    if waypoint(&req.address).is_none() {
        return Err(validation("Revisa la dirección de entrega"));
    }
    let origin = reserve(&mut tx, req.branch_id)
        .await?
        .ok_or_else(|| validation("Google Maps desactivado o sin cupo. Ingresa los kilómetros."))?;
    tx.commit().await?;
    route(&origin, &req.address)
        .await
        .map(Json)
        .ok_or_else(|| validation("Ruta no disponible. Ingresa los kilómetros."))
}

#[test]
fn maps_estimates() {
    assert!(waypoint("Ubicación 11.5, -72.9").unwrap()["location"].is_object());
    assert!(waypoint("100, -72.9").is_none());
    assert!(waypoint("Calle 12, Riohacha").unwrap()["address"].is_string());
    assert!(parse_route(&json!({"routes":[]})).is_none());
    let result =
        parse_route(&json!({"routes":[{"distanceMeters":3505,"duration":"721s"}]})).unwrap();
    assert_eq!(result.km, Decimal::new(351, 2));
    assert_eq!(result.minutes, 13);
}
