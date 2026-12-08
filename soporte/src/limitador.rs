//! Anti-abuso del bot público: verificación de Turnstile, límite por IP y
//! presupuesto diario de tokens. Todo en memoria: si el proceso se reinicia,
//! los contadores vuelven a cero, que es aceptable para un bot público.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Verificación anti-bots de Cloudflare.
pub const TURNSTILE_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

/// Tope de IPs seguidas a la vez: sin poda el mapa crece sin límite.
const MAX_IPS: usize = 10_000;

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
    presupuesto: Mutex<Presupuesto>,
    max_por_ip: u32,
    ventana: Duration,
    tope_diario: u64,
    tope_ips: usize,
}

impl Limiter {
    pub fn new(max_por_ip: u32, ventana: Duration, tope_diario: u64) -> Self {
        Self::with_cap(max_por_ip, ventana, tope_diario, MAX_IPS)
    }

    fn with_cap(max_por_ip: u32, ventana: Duration, tope_diario: u64, tope_ips: usize) -> Self {
        Self {
            por_ip: Mutex::new(HashMap::new()),
            presupuesto: Mutex::new(Presupuesto {
                dia: dia_actual(),
                tokens: 0,
            }),
            max_por_ip,
            ventana,
            tope_diario,
            tope_ips,
        }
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
        let ahora = Instant::now();

        // Con el tope alcanzado se poda y, si nada venció, la IP nueva se
        // rechaza: si no, una IP nueva por request hace crecer el mapa sin fin.
        if mapa.len() >= self.tope_ips && !mapa.contains_key(&ip) {
            mapa.retain(|_, v| ahora.duration_since(v.inicio) < self.ventana);
            if mapa.len() >= self.tope_ips {
                return false;
            }
        }

        let ventana = mapa.entry(ip).or_insert(Ventana {
            inicio: ahora,
            usos: 0,
        });

        if ahora.duration_since(ventana.inicio) >= self.ventana {
            ventana.inicio = ahora;
            ventana.usos = 0;
        }
        if ventana.usos >= self.max_por_ip {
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
            presupuesto.tokens = presupuesto.tokens.saturating_add(real - estimado);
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
    fn rechaza_la_ip_nueva_cuando_el_mapa_esta_lleno() {
        let limiter = Limiter::with_cap(5, Duration::from_secs(60), 1000, 2);

        assert!(limiter.permite(ip("10.0.0.1")));
        assert!(limiter.permite(ip("10.0.0.2")));
        assert!(!limiter.permite(ip("10.0.0.3")));
        assert_eq!(limiter.entradas(), 2);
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
