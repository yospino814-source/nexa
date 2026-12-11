//! Anti-abuso del bot público: verificación de Turnstile, límites por IP, por
//! sesión y global, y presupuesto diario de tokens. Todo en memoria: si el
//! proceso se reinicia, los contadores vuelven a cero, que es aceptable para un
//! bot público.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Verificación anti-bots de Cloudflare.
pub const TURNSTILE_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

/// Tope de IPs y de sesiones seguidas a la vez: sin poda los mapas crecen sin
/// límite.
const MAX_IPS: usize = 10_000;
const MAX_SESIONES: usize = 10_000;

/// Topes por defecto del límite global y del tope de turnos por sesión.
pub const MAX_GLOBAL: u32 = 200;
pub const MAX_SESION: u32 = 30;

struct Ventana {
    inicio: Instant,
    usos: u32,
}

struct Presupuesto {
    dia: u64,
    tokens: u64,
}

pub struct Limiter {
    por_ip: Mutex<HashMap<IpAddr, Ventana>>,
    por_sesion: Mutex<HashMap<String, Ventana>>,
    global: Mutex<Ventana>,
    presupuesto: Mutex<Presupuesto>,
    max_por_ip: u32,
    max_global: u32,
    max_por_sesion: u32,
    ventana: Duration,
    tope_diario: u64,
    tope_ips: usize,
    tope_sesiones: usize,
}

impl Limiter {
    pub fn new(max_por_ip: u32, ventana: Duration, tope_diario: u64) -> Self {
        Self::with_limits(max_por_ip, ventana, tope_diario, MAX_GLOBAL, MAX_SESION)
    }

    /// Igual que `new` pero con los topes a la vista: lo usan las pruebas para
    /// fijarlos sin depender de los defectos.
    pub fn with_limits(
        max_por_ip: u32,
        ventana: Duration,
        tope_diario: u64,
        max_global: u32,
        max_por_sesion: u32,
    ) -> Self {
        Self {
            por_ip: Mutex::new(HashMap::new()),
            por_sesion: Mutex::new(HashMap::new()),
            global: Mutex::new(Ventana {
                inicio: Instant::now(),
                usos: 0,
            }),
            presupuesto: Mutex::new(Presupuesto {
                dia: dia_actual(),
                tokens: 0,
            }),
            max_por_ip,
            max_global,
            max_por_sesion,
            ventana,
            tope_diario,
            tope_ips: MAX_IPS,
            tope_sesiones: MAX_SESIONES,
        }
    }

    /// Sólo para las pruebas: acota también los mapas para poder podarlos.
    #[cfg(test)]
    fn with_cap(max_por_ip: u32, ventana: Duration, tope_diario: u64, tope_ips: usize) -> Self {
        let mut limiter = Self::new(max_por_ip, ventana, tope_diario);
        limiter.tope_ips = tope_ips;
        limiter.tope_sesiones = tope_ips;
        limiter
    }

    /// Cuántas IPs se están siguiendo ahora mismo; sólo para las pruebas.
    #[cfg(test)]
    fn entradas(&self) -> usize {
        self.por_ip
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .len()
    }

    /// Cuenta un intento para esa IP. Falso cuando se pasó del límite.
    pub fn permite(&self, ip: IpAddr) -> bool {
        let mut mapa = self
            .por_ip
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        contar(&mut mapa, ip, self.ventana, self.max_por_ip, self.tope_ips)
    }

    /// Cuenta un turno para esa sesión del navegador. Falso al pasarse.
    pub fn permitir_sesion(&self, sesion: &str) -> bool {
        let mut mapa = self
            .por_sesion
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        contar(
            &mut mapa,
            sesion.to_string(),
            self.ventana,
            self.max_por_sesion,
            self.tope_sesiones,
        )
    }

    /// Tope de turnos de todo el servicio en la ventana: sin él, unas pocas IPs
    /// se comen el presupuesto del día y los visitantes legítimos quedan en 429.
    pub fn permitir_global(&self) -> bool {
        let mut ventana = self
            .global
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let ahora = Instant::now();

        if ahora.duration_since(ventana.inicio) >= self.ventana {
            ventana.inicio = ahora;
            ventana.usos = 0;
        }
        if ventana.usos >= self.max_global {
            return false;
        }
        ventana.usos += 1;
        true
    }

    /// Reserva el gasto estimado antes de llamar al proveedor. Falso si no
    /// entra en el tope del día: sin reserva, N turnos simultáneos ven el mismo
    /// presupuesto libre y lo pasan entre todos.
    pub fn reservar_tokens(&self, estimado: u64) -> bool {
        let mut presupuesto = self
            .presupuesto
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let hoy = dia_actual();
        if presupuesto.dia != hoy {
            presupuesto.dia = hoy;
            presupuesto.tokens = 0;
        }
        if presupuesto.tokens.saturating_add(estimado) > self.tope_diario {
            return false;
        }
        presupuesto.tokens = presupuesto.tokens.saturating_add(estimado);
        true
    }

    /// Cambia la reserva por el gasto real que informa el proveedor.
    pub fn ajustar_tokens(&self, estimado: u64, real: u64) {
        let mut presupuesto = self
            .presupuesto
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if real > estimado {
            // El proveedor puede gastar más que la estimación: se suma el
            // gasto, pero el contador nunca queda por encima del tope del día.
            presupuesto.tokens = presupuesto
                .tokens
                .saturating_add(real - estimado)
                .min(self.tope_diario);
        } else {
            presupuesto.tokens = presupuesto.tokens.saturating_sub(estimado - real);
        }
    }

    /// Devuelve la reserva cuando la llamada al proveedor falla.
    pub fn devolver_tokens(&self, estimado: u64) {
        let mut presupuesto = self
            .presupuesto
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        presupuesto.tokens = presupuesto.tokens.saturating_sub(estimado);
    }

    pub fn tokens_del_dia(&self) -> u64 {
        let presupuesto = self
            .presupuesto
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        presupuesto.tokens
    }
}

/// Cuenta un uso en un mapa de ventanas. Con el tope de entradas alcanzado se
/// poda y, si nada venció, se desaloja la ventana más vieja: rechazar la clave
/// nueva dejaba afuera a una IP que nunca gastó su cupo, que es justo lo que
/// busca una inundación de IPs. El mapa sigue acotado y el cupo por clave se
/// sigue cortando como siempre.
///
/// Costo aceptado: desalojar puede reiniciar el contador de una clave que ya
/// había agotado su cupo. Se acepta porque lo acotan el tope global de la
/// ventana y el presupuesto diario de tokens; rechazar la clave nueva, en
/// cambio, dejaba afuera a visitantes legítimos durante toda la ventana.
fn contar<K: std::hash::Hash + Eq + Clone>(
    mapa: &mut HashMap<K, Ventana>,
    clave: K,
    ventana: Duration,
    max: u32,
    tope_entradas: usize,
) -> bool {
    let ahora = Instant::now();

    if mapa.len() >= tope_entradas && !mapa.contains_key(&clave) {
        mapa.retain(|_, v| ahora.duration_since(v.inicio) < ventana);
        if mapa.len() >= tope_entradas
            && let Some(vieja) = mapa
                .iter()
                .min_by_key(|(_, ventana)| ventana.inicio)
                .map(|(clave, _)| clave.clone())
        {
            mapa.remove(&vieja);
        }
    }

    let celda = mapa.entry(clave).or_insert(Ventana {
        inicio: ahora,
        usos: 0,
    });

    if ahora.duration_since(celda.inicio) >= ventana {
        celda.inicio = ahora;
        celda.usos = 0;
    }
    if celda.usos >= max {
        return false;
    }
    celda.usos += 1;
    true
}

fn dia_actual() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duracion| duracion.as_secs() / 86_400)
        .unwrap_or(0)
}

#[derive(Debug, serde::Deserialize)]
struct TurnstileRespuesta {
    #[serde(default)]
    success: bool,
}

/// Valida el token de Turnstile contra Cloudflare. Cierra por defecto: si
/// Cloudflare no contesta o no se puede leer la respuesta, se rechaza.
pub async fn verificar_turnstile(url: &str, secret: &str, token: &str, ip: Option<IpAddr>) -> bool {
    if token.trim().is_empty() {
        return false;
    }

    let cliente = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build();

    let Ok(cliente) = cliente else {
        return false;
    };

    let mut formulario = vec![("secret", secret), ("response", token)];
    let ip_texto;
    if let Some(ip) = ip {
        ip_texto = ip.to_string();
        formulario.push(("remoteip", ip_texto.as_str()));
    }

    let respuesta = cliente.post(url).form(&formulario).send().await;

    match respuesta {
        Ok(respuesta) => match respuesta.json::<TurnstileRespuesta>().await {
            Ok(cuerpo) => cuerpo.success,
            Err(error) => {
                tracing::warn!(%error, "turnstile: respuesta ilegible");
                false
            }
        },
        Err(error) => {
            tracing::warn!(%error, "turnstile: no se pudo verificar");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(texto: &str) -> IpAddr {
        texto.parse().expect("ip")
    }

    #[test]
    fn corta_despues_del_maximo_por_ip() {
        let limiter = Limiter::new(2, Duration::from_secs(60), 1000);

        assert!(limiter.permite(ip("10.0.0.1")));
        assert!(limiter.permite(ip("10.0.0.1")));
        assert!(!limiter.permite(ip("10.0.0.1")));
        assert!(limiter.permite(ip("10.0.0.2")));
    }

    #[test]
    fn reabre_al_terminar_la_ventana() {
        let limiter = Limiter::new(1, Duration::from_millis(20), 1000);

        assert!(limiter.permite(ip("10.0.0.1")));
        assert!(!limiter.permite(ip("10.0.0.1")));
        std::thread::sleep(Duration::from_millis(30));
        assert!(limiter.permite(ip("10.0.0.1")));
    }

    #[test]
    fn poda_las_ventanas_vencidas_al_llegar_al_tope() {
        let limiter = Limiter::with_cap(5, Duration::from_millis(10), 1000, 2);

        assert!(limiter.permite(ip("10.0.0.1")));
        assert!(limiter.permite(ip("10.0.0.2")));
        assert_eq!(limiter.entradas(), 2);

        std::thread::sleep(Duration::from_millis(30));
        assert!(limiter.permite(ip("10.0.0.3")));
        assert_eq!(limiter.entradas(), 1);
    }

    #[test]
    fn con_el_mapa_lleno_admite_una_ip_que_no_gasto_su_cupo() {
        // Ventana larga: nada vence, así que el mapa no puede podar.
        let limiter = Limiter::with_cap(1, Duration::from_secs(60), 1000, 1);

        assert!(limiter.permite(ip("10.0.0.1")));
        // IP nueva: el mapa está lleno, pero esta IP no gastó nada.
        assert!(limiter.permite(ip("10.0.0.2")));
        // La desalojada arranca de cero en vez de quedar afuera...
        assert!(limiter.permite(ip("10.0.0.1")));
        // ...y su cupo propio sigue cortando.
        assert!(!limiter.permite(ip("10.0.0.1")));
        assert_eq!(limiter.entradas(), 1);
    }

    #[test]
    fn con_el_mapa_en_el_tope_real_una_ip_nueva_sigue_pasando() {
        use std::net::Ipv4Addr;

        let limiter = Limiter::new(1, Duration::from_secs(600), 1_000_000);

        // Ventana larga: nada vence, así que el mapa llega al tope real.
        for n in 1u32..=10_000 {
            assert!(
                limiter.permite(IpAddr::V4(Ipv4Addr::from(n))),
                "la ip {n} no gastó su cupo"
            );
        }
        assert_eq!(limiter.entradas(), 10_000);

        // Una IP nueva entra igual: desaloja a la ventana más vieja.
        assert!(limiter.permite(IpAddr::V4(Ipv4Addr::from(20_001))));
        assert_eq!(limiter.entradas(), 10_000);
    }

    #[test]
    fn agota_el_presupuesto_diario() {
        let limiter = Limiter::new(10, Duration::from_secs(60), 100);

        assert!(limiter.reservar_tokens(60));
        assert!(limiter.reservar_tokens(40));
        assert!(!limiter.reservar_tokens(1));
        assert_eq!(limiter.tokens_del_dia(), 100);
    }

    #[test]
    fn la_reserva_rechazada_no_consume() {
        let limiter = Limiter::new(10, Duration::from_secs(60), 100);

        assert!(limiter.reservar_tokens(90));
        assert!(!limiter.reservar_tokens(20));
        assert_eq!(limiter.tokens_del_dia(), 90);
        assert!(limiter.reservar_tokens(10));
    }

    #[test]
    fn ajustar_con_menos_devuelve_el_excedente() {
        let limiter = Limiter::new(10, Duration::from_secs(60), 100);

        assert!(limiter.reservar_tokens(50));
        limiter.ajustar_tokens(50, 20);
        assert_eq!(limiter.tokens_del_dia(), 20);

        limiter.ajustar_tokens(50, 80);
        assert_eq!(limiter.tokens_del_dia(), 50);
    }

    #[test]
    fn devolver_la_reserva_no_baja_de_cero() {
        let limiter = Limiter::new(10, Duration::from_secs(60), 100);
        assert!(limiter.reservar_tokens(40));
        limiter.devolver_tokens(100);
        assert_eq!(limiter.tokens_del_dia(), 0);
        assert!(limiter.reservar_tokens(100));
    }

    #[test]
    fn con_el_mapa_lleno_la_ip_nueva_pasa_y_desaloja_a_la_mas_vieja() {
        let limiter = Limiter::with_cap(5, Duration::from_secs(60), 1000, 2);

        assert!(limiter.permite(ip("10.0.0.1")));
        assert!(limiter.permite(ip("10.0.0.2")));
        assert!(limiter.permite(ip("10.0.0.3")));
        assert_eq!(limiter.entradas(), 2);
    }

    #[test]
    fn el_tope_global_corta_y_reabre_al_vencer_la_ventana() {
        let limiter = Limiter::with_limits(10, Duration::from_millis(20), 1000, 2, 10);

        assert!(limiter.permitir_global());
        assert!(limiter.permitir_global());
        assert!(!limiter.permitir_global());

        std::thread::sleep(Duration::from_millis(30));
        assert!(limiter.permitir_global());
    }

    #[test]
    fn el_tope_por_sesion_no_frena_a_otra_sesion() {
        let limiter = Limiter::with_limits(10, Duration::from_secs(60), 1000, 100, 1);

        assert!(limiter.permitir_sesion("sesion-a"));
        assert!(!limiter.permitir_sesion("sesion-a"));
        assert!(limiter.permitir_sesion("sesion-b"));
    }

    #[test]
    fn con_el_mapa_lleno_la_sesion_nueva_pasa_y_desaloja_a_la_mas_vieja() {
        let limiter = Limiter::with_cap(5, Duration::from_secs(60), 1000, 2);

        assert!(limiter.permitir_sesion("sesion-a"));
        assert!(limiter.permitir_sesion("sesion-b"));
        assert!(limiter.permitir_sesion("sesion-c"));
    }

    #[test]
    fn el_gasto_real_satura_en_el_tope_diario() {
        let limiter = Limiter::new(10, Duration::from_secs(60), 100);

        assert!(limiter.reservar_tokens(10));
        limiter.ajustar_tokens(10, 500);
        assert_eq!(limiter.tokens_del_dia(), 100);
        assert!(!limiter.reservar_tokens(1));
    }

    #[tokio::test]
    async fn turnstile_acepta_solo_success() {
        let url = fake_server(r#"{"success":true}"#).await;
        assert!(verificar_turnstile(&url, "secreto", "token", None).await);

        let url = fake_server(r#"{"success":false}"#).await;
        assert!(!verificar_turnstile(&url, "secreto", "token", None).await);
    }

    #[tokio::test]
    async fn turnstile_rechaza_token_vacio() {
        assert!(!verificar_turnstile(TURNSTILE_URL, "secreto", "  ", None).await);
    }

    async fn fake_server(body: &'static str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");

        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buffer = [0u8; 4096];
                let _ = stream.read(&mut buffer).await;
                let response = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
                let _ = stream.flush().await;
            }
        });

        format!("http://{addr}/siteverify")
    }
}
