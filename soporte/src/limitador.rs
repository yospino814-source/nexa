//! Anti-abuso del bot público: verificación de Turnstile, límite por IP y
//! presupuesto diario de tokens. Todo en memoria: si el proceso se reinicia,
//! los contadores vuelven a cero, que es aceptable para un bot público.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Verificación anti-bots de Cloudflare.
pub const TURNSTILE_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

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
}

impl Limiter {
    pub fn new(max_por_ip: u32, ventana: Duration, tope_diario: u64) -> Self {
        Self {
            por_ip: Mutex::new(HashMap::new()),
            presupuesto: Mutex::new(Presupuesto {
                dia: dia_actual(),
                tokens: 0,
            }),
            max_por_ip,
            ventana,
            tope_diario,
        }
    }

    /// Cuenta un intento para esa IP. Falso cuando se pasó del límite.
    pub fn permite(&self, ip: IpAddr) -> bool {
        let mut mapa = self
            .por_ip
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let ahora = Instant::now();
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

    /// Falso cuando el gasto del día ya llegó al tope.
    pub fn hay_presupuesto(&self) -> bool {
        let mut presupuesto = self
            .presupuesto
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let hoy = dia_actual();
        if presupuesto.dia != hoy {
            presupuesto.dia = hoy;
            presupuesto.tokens = 0;
        }
        presupuesto.tokens < self.tope_diario
    }

    pub fn registrar_tokens(&self, tokens: u64) {
        let mut presupuesto = self
            .presupuesto
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        presupuesto.tokens = presupuesto.tokens.saturating_add(tokens);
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
    fn agota_el_presupuesto_diario() {
        let limiter = Limiter::new(10, Duration::from_secs(60), 100);

        assert!(limiter.hay_presupuesto());
        limiter.registrar_tokens(60);
        assert!(limiter.hay_presupuesto());
        limiter.registrar_tokens(40);
        assert!(!limiter.hay_presupuesto());
        assert_eq!(limiter.tokens_del_dia(), 100);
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
