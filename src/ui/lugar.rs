//! Dónde está el equipo y el relieve de alrededor.
//!
//! Un hilo pregunta la ubicación a Windows cada diez minutos. El relieve solo
//! se vuelve a pedir si el equipo se movió más de 300 m. Hacia afuera solo sale la
//! petición de los mosaicos de elevación de la zona (Terrain Tiles, AWS Open
//! Data); las coordenadas se quedan en el equipo.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

const CADA: Duration = Duration::from_secs(600);
const MOVIDO_M: f64 = 300.0;
const ZOOM: u32 = 13;

/// Lado de la cuadrícula de alturas.
const N: usize = 512;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Relieve {
    /// Última posición conocida.
    pub lat: f64,
    pub lon: f64,
    pub alt: i32,
    /// Centro del cuadrado de alturas.
    centro: (f64, f64),
    pub zmin: f32,
    pub zmax: f32,
    /// De 0 a 65535 entre `zmin` y `zmax`; se guardan aparte, en binario.
    #[serde(skip)]
    pub alturas: Arc<Vec<u16>>,
}

impl Relieve {
    pub fn lado(&self) -> usize {
        N
    }

    /// Media anchura del cuadrado, en metros: cubre cuatro mosaicos.
    pub fn semi(&self) -> f64 {
        2.0 * 40_075_016.0 * self.centro.0.to_radians().cos() / f64::from(1_u32 << ZOOM)
    }

    /// Cuánto se ha movido el equipo desde el centro, en el cuadrado de -1 a 1
    /// (x al oriente, y al norte).
    pub fn desvio(&self) -> [f32; 2] {
        let (lat, lon) = self.centro;
        let semi = self.semi();
        let este = (self.lon - lon) * 111_320.0 * lat.to_radians().cos();
        let norte = (self.lat - lat) * 111_320.0;
        [(este / semi) as f32, (norte / semi) as f32]
    }
}

static ACTUAL: Mutex<Option<Arc<Relieve>>> = Mutex::new(None);
static ARRANQUE: Once = Once::new();

/// Lo último que se sabe. La primera llamada arranca el hilo.
pub fn actual(ctx: &egui::Context, carpeta: &Path) -> Option<Arc<Relieve>> {
    ARRANQUE.call_once(|| {
        let ctx = ctx.clone();
        let archivo = carpeta.join("relieve.json");
        // Si no arranca, la app sigue igual, sin curvas.
        let _ = std::thread::Builder::new()
            .name("lugar".into())
            .spawn(move || seguir(&ctx, &archivo));
    });
    ACTUAL.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn publicar(ctx: &egui::Context, relieve: Relieve) {
    *ACTUAL.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(relieve));
    ctx.request_repaint();
}

fn leer(archivo: &PathBuf) -> Option<Relieve> {
    let mut relieve: Relieve = serde_json::from_slice(&std::fs::read(archivo).ok()?).ok()?;
    let bytes = std::fs::read(archivo.with_extension("alt")).ok()?;
    if bytes.len() != N * N * 2 {
        return None;
    }
    relieve.alturas = Arc::new(bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect());
    Some(relieve)
}

fn guardar(archivo: &PathBuf, relieve: &Relieve) {
    let bytes: Vec<u8> = relieve.alturas.iter().flat_map(|v| v.to_le_bytes()).collect();
    if std::fs::write(archivo.with_extension("alt"), bytes).is_ok()
        && let Ok(json) = serde_json::to_vec(relieve)
    {
        let _ = std::fs::write(archivo, json);
    }
}

fn seguir(ctx: &egui::Context, archivo: &PathBuf) {
    let mut conocido = leer(archivo);
    if let Some(relieve) = &conocido {
        publicar(ctx, relieve.clone());
    }
    loop {
        if let Some((lat, lon)) = posicion() {
            let cerca = conocido
                .as_ref()
                .is_some_and(|r| metros(r.centro, (lat, lon)) < MOVIDO_M);
            if cerca {
                if let Some(relieve) = conocido.as_mut() {
                    (relieve.lat, relieve.lon) = (lat, lon);
                    publicar(ctx, relieve.clone());
                }
            } else {
                match calcular(lat, lon) {
                    Ok(relieve) => {
                        guardar(archivo, &relieve);
                        publicar(ctx, relieve.clone());
                        conocido = Some(relieve);
                    }
                    Err(error) => log::warn!("no se pudo traer el relieve: {error}"),
                }
            }
        }
        std::thread::sleep(CADA);
    }
}

#[cfg(windows)]
fn posicion() -> Option<(f64, f64)> {
    use windows::Devices::Geolocation::Geolocator;
    let leer = || -> windows::core::Result<(f64, f64)> {
        let punto = Geolocator::new()?
            .GetGeopositionAsync()?
            .join()?
            .Coordinate()?
            .Point()?
            .Position()?;
        Ok((punto.Latitude, punto.Longitude))
    };
    leer()
        .map_err(|error| log::info!("Windows no dio la ubicación: {error}"))
        .ok()
}

#[cfg(not(windows))]
fn posicion() -> Option<(f64, f64)> {
    None
}

fn metros(a: (f64, f64), b: (f64, f64)) -> f64 {
    let dy = (a.0 - b.0) * 111_320.0;
    let dx = (a.1 - b.1) * 111_320.0 * a.0.to_radians().cos();
    dx.hypot(dy)
}

fn calcular(lat: f64, lon: f64) -> Result<Relieve, String> {
    const M: usize = 5 * 256;
    let n = f64::from(1_u32 << ZOOM);
    let fx = (lon + 180.0) / 360.0 * n;
    let fy = (1.0 - lat.to_radians().tan().asinh() / std::f64::consts::PI) / 2.0 * n;
    let (x0, y0) = (fx.floor() as i64 - 2, fy.floor() as i64 - 2);
    let cliente = reqwest::blocking::Client::builder()
        .user_agent("curvas-locales")
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let mut mosaico = vec![0.0_f32; M * M];
    for i in 0..5 {
        for j in 0..5 {
            let url = format!(
                "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{ZOOM}/{}/{}.png",
                x0 + i,
                y0 + j
            );
            let bytes = cliente
                .get(url)
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.bytes())
                .map_err(|e| e.to_string())?;
            let imagen = image::load_from_memory(&bytes).map_err(|e| e.to_string())?.to_rgb8();
            if imagen.dimensions() != (256, 256) {
                return Err("mosaico de tamaño inesperado".into());
            }
            for (x, y, pixel) in imagen.enumerate_pixels() {
                let [r, g, b] = pixel.0;
                let altura = f32::from(r) * 256.0 + f32::from(g) + f32::from(b) / 256.0 - 32_768.0;
                mosaico[(j as usize * 256 + y as usize) * M + i as usize * 256 + x as usize] = altura;
            }
        }
    }
    // Cuatro mosaicos de lado centrados en el punto, promediados de dos en dos.
    let cx = ((fx - x0 as f64) * 256.0) as usize;
    let cy = ((fy - y0 as f64) * 256.0) as usize;
    let mut alturas = vec![0.0_f32; N * N];
    for y in 0..N {
        for x in 0..N {
            let (px, py) = (cx - 512 + x * 2, cy - 512 + y * 2);
            alturas[y * N + x] = (mosaico[py * M + px]
                + mosaico[py * M + px + 1]
                + mosaico[(py + 1) * M + px]
                + mosaico[(py + 1) * M + px + 1])
                / 4.0;
        }
    }
    for _ in 0..2 {
        suavizar(&mut alturas, N);
    }
    Ok(armar(lat, lon, &alturas))
}

/// Un desenfoque de tres por tres, para que el sombreado no salga con grano.
fn suavizar(alturas: &mut [f32], n: usize) {
    let antes = alturas.to_vec();
    for y in 1..n - 1 {
        for x in 1..n - 1 {
            let i = y * n + x;
            alturas[i] = (antes[i] * 4.0
                + (antes[i - 1] + antes[i + 1] + antes[i - n] + antes[i + n]) * 2.0
                + antes[i - n - 1]
                + antes[i - n + 1]
                + antes[i + n - 1]
                + antes[i + n + 1])
                / 16.0;
        }
    }
}

fn armar(lat: f64, lon: f64, alturas: &[f32]) -> Relieve {
    let (zmin, zmax) = alturas
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &h| (a.min(h), b.max(h)));
    let rango = (zmax - zmin).max(1.0);
    Relieve {
        lat,
        lon,
        alt: alturas[(N / 2) * N + N / 2].round() as i32,
        centro: (lat, lon),
        zmin,
        zmax: zmin + rango,
        alturas: Arc::new(alturas.iter().map(|h| ((h - zmin) / rango * 65_535.0) as u16).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_alturas_se_reparten_entre_minimo_y_maximo() {
        let mut alturas = vec![2600.0_f32; N * N];
        alturas[0] = 2500.0;
        alturas[N * N - 1] = 3500.0;
        let r = armar(4.0, -74.0, &alturas);
        assert_eq!((r.zmin, r.zmax, r.alt), (2500.0, 3500.0, 2600));
        assert_eq!((r.alturas[0], r.alturas[N * N - 1]), (0, 65_535));
    }

    #[test]
    fn la_posicion_sigue_al_equipo() {
        let mut r = armar(4.0, -74.0, &vec![0.0; N * N]);
        assert_eq!(r.desvio(), [0.0, 0.0]);
        r.lat += 0.002;
        assert!(r.desvio()[1] > 0.0);
    }

    #[test]
    fn distancia_en_metros() {
        assert!((metros((4.0, -74.0), (4.001, -74.0)) - 111.32).abs() < 0.1);
    }
}
