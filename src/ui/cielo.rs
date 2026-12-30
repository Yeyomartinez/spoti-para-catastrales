//! El fondo: el terreno de alrededor en 3D y el cielo con nubes y estrellas. La
//! luz y los colores siguen la altura del sol, que no se dibuja. Lo pinta OpenGL
//! detrás de todo.

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{Color32, Id, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};

use super::lugar::Relieve;
use super::mundo::{self, Sitio};

/// Cuántos cuadros por lado tiene la malla del terreno.
const MALLA: usize = 240;
const EXAGERA: f32 = 1.45;
const INCLINA: f32 = 78.0;

#[derive(Clone, Copy)]
pub struct Sol {
    pub alt: f32,
    pub az: f32,
}

/// Posición del sol (aproximación de la NOAA, de sobra para pintar).
pub fn sol(segundos: f64, lat: f64, lon: f64) -> Sol {
    let dias = segundos / 86_400.0 + 2_440_587.5 - 2_451_545.0;
    let g = (357.529 + 0.985_600_28 * dias).rem_euclid(360.0).to_radians();
    let q = (280.459 + 0.985_647_36 * dias).rem_euclid(360.0);
    let l = (q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    let e = (23.439 - 0.000_000_36 * dias).to_radians();
    let ra = (e.cos() * l.sin()).atan2(l.cos());
    let dec = (e.sin() * l.sin()).asin();
    let gmst = (18.697_374_558 + 24.065_709_824_419_08 * dias).rem_euclid(24.0);
    let h = (gmst * 15.0 + lon).to_radians() - ra;
    let fi = lat.to_radians();
    let alt = (fi.sin() * dec.sin() + fi.cos() * dec.cos() * h.cos()).asin();
    let az = (-h.sin()).atan2(dec.tan() * fi.cos() - fi.sin() * h.cos());
    Sol {
        alt: alt.to_degrees() as f32,
        az: az.to_degrees().rem_euclid(360.0) as f32,
    }
}

type Rgb = [f32; 3];

#[derive(Clone, Copy)]
struct Paleta {
    sombra: Rgb,
    ladera: Rgb,
    cumbre: Rgb,
    curva: Rgb,
    cielo: Rgb,
    horizonte: Rgb,
    nube: Rgb,
}

/// Por altura del sol: noche, hora azul, arrebol, dorado, tarde y día.
#[rustfmt::skip]
const CIELOS: [(f32, [[u8; 3]; 7]); 6] = [
    (-12.0, [[16,20,34],[66,82,124],[98,114,160],[170,190,236],[8,11,28],[34,44,78],[72,82,114]]),
    (-6.0,  [[22,23,43],[80,82,128],[118,110,156],[180,182,232],[22,28,62],[82,78,128],[98,94,136]]),
    (-1.0,  [[36,29,47],[124,86,108],[178,120,116],[240,190,198],[52,58,112],[212,122,120],[208,132,144]]),
    (4.0,   [[48,36,44],[162,102,80],[224,156,102],[255,208,156],[86,100,152],[244,170,114],[255,184,146]]),
    (12.0,  [[68,56,58],[180,146,102],[244,192,126],[255,234,194],[104,146,192],[240,208,168],[250,226,200]]),
    (28.0,  [[38,66,70],[134,170,122],[230,208,160],[250,250,232],[86,150,208],[206,230,238],[250,250,246]]),
];

fn paleta(alt: f32) -> Paleta {
    let mut i = 0;
    while i < CIELOS.len() - 2 && alt > CIELOS[i + 1].0 {
        i += 1;
    }
    let (a, x) = CIELOS[i];
    let (b, y) = CIELOS[i + 1];
    let k = ((alt - a) / (b - a)).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let m = |j: usize| -> Rgb {
        std::array::from_fn(|c| {
            (f32::from(x[j][c]) + (f32::from(y[j][c]) - f32::from(x[j][c])) * k) / 255.0
        })
    };
    Paleta {
        sombra: m(0),
        ladera: m(1),
        cumbre: m(2),
        curva: m(3),
        cielo: m(4),
        horizonte: m(5),
        nube: m(6),
    }
}

/// Lo que el usuario mueve de la vista, y lo que se calcula por cuadro.
struct Vista {
    rumbo: f32,
    incl: f32,
    girar: bool,
    pausa: f64,
    luz: Option<f32>,
    alt: Option<f32>,
}

impl Default for Vista {
    fn default() -> Self {
        Self {
            rumbo: 18.0,
            incl: INCLINA,
            girar: true,
            pausa: 0.0,
            luz: None,
            alt: None,
        }
    }
}

thread_local! {
    static VISTA: RefCell<Vista> = RefCell::default();
}

pub fn girando() -> bool {
    VISTA.with(|v| v.borrow().girar)
}

pub fn alternar_giro() {
    VISTA.with(|v| {
        let mut v = v.borrow_mut();
        v.girar = !v.girar;
        v.pausa = 0.0;
    });
}

/// Lo que el monacho necesita saber del cielo.
#[derive(Clone, Copy)]
pub struct Ambiente {
    pub noche: bool,
    /// La hora que se está dibujando, en minutos desde la medianoche.
    pub minutos: f32,
}

thread_local! {
    static AMBIENTE: std::cell::Cell<Ambiente> = const { std::cell::Cell::new(Ambiente { noche: false, minutos: 720.0 }) };
}

pub fn ambiente() -> Ambiente {
    AMBIENTE.with(std::cell::Cell::get)
}

/// La hora que se dibuja: la del reloj, salvo en la demostración, donde se
/// puede fijar para sacar capturas.
fn ahora() -> (f64, f32) {
    let z = jiff::ZonedDateTime::now();
    let segundos = z.timestamp().as_second() as f64;
    let minutos = f32::from(z.hour()) * 60.0 + f32::from(z.minute()) + f32::from(z.second()) / 60.0;
    #[cfg(feature = "demo")]
    if let Some(hora) = std::env::var("INGE_HORA").ok().and_then(|v| v.parse::<f32>().ok()) {
        let fijada = segundos + f64::from(hora * 60.0 - minutos) * 60.0;
        return (fijada, hora * 60.0);
    }
    (segundos, minutos)
}

#[derive(Clone, Copy)]
struct Camara {
    r: [f32; 2],
    ancla: [f32; 2],
    rumbo: f32,
    incl: f32,
    escala: f32,
    lejos: f32,
}

impl Camara {
    /// La misma proyección del sombreador, para poner cosas sobre el mapa.
    fn proyecta(&self, x: f32, y: f32, z: f32) -> [f32; 2] {
        let (sr, cr) = self.rumbo.to_radians().sin_cos();
        let (si, ci) = self.incl.to_radians().sin_cos();
        let (px, py) = (x * cr - y * sr, x * sr + y * cr);
        let sy = py * ci + z * si;
        let d = py * si - z * ci;
        let k = 1.0 + d / self.lejos;
        [
            self.ancla[0] + px * self.escala / k,
            self.ancla[1] - sy * self.escala / k,
        ]
    }
}

#[derive(Clone)]
struct Cuadro {
    camara: Camara,
    t: f32,
    paleta: Paleta,
    luz: [f32; 3],
    fuerza: f32,
    nubes: f32,
    nubes_cielo: f32,
    relieve: Option<Arc<Relieve>>,
}

/// Pinta el fondo de toda la ventana. Se llama antes que cualquier panel.
pub fn fondo(ui: &mut egui::Ui, relieve: Option<Arc<Relieve>>) {
    let ctx = ui.ctx().clone();
    let ventana = ctx.content_rect();
    let (t, dt, ppp) = ctx.input(|i| (i.time, i.stable_dt.min(0.1), i.pixels_per_point));
    let (lat, lon) = relieve.as_ref().map_or((4.6, -74.1), |r| (r.lat, r.lon));
    let (segundos, minutos) = ahora();
    let s = sol(segundos, lat, lon);

    // Arrastrar donde no haya nada gira y acuesta el terreno.
    // La franja de arriba se deja libre: de ahí se arrastra la ventana.
    let franja = crate::theme::titlebar_inset(&ctx) + crate::theme::top_bar_height();
    let zona = ventana.with_min_y(ventana.top() + franja);
    let arrastre = ui.interact(zona, Id::unique("inge-terreno"), Sense::drag());
    // El clic del medio sigue siendo de las listas.
    crate::autoscroll::row(ui, &arrastre);

    let (vista_rumbo, incl, luz_az, alt) = VISTA.with(|v| {
        let mut v = v.borrow_mut();
        if arrastre.dragged() {
            let d = arrastre.drag_delta();
            v.rumbo += d.x * 0.35;
            v.incl = (v.incl - d.y * 0.25).clamp(0.0, INCLINA);
            v.pausa = t + 4.0;
        }
        if v.girar && t > v.pausa {
            v.rumbo += dt * 4.0;
        }
        let alt = v.alt.map_or(s.alt, |a| a + (s.alt - a) * (dt * 2.5).min(1.0));
        v.alt = Some(alt);
        let astro_az = if alt < -4.0 { (s.az + 180.0) % 360.0 } else { s.az };
        // La luz pasea sola alrededor del astro.
        let quiere = astro_az + (t as f32 * 0.22).sin() * 38.0;
        let luz = v.luz.map_or(quiere, |l| l + ((quiere - l + 540.0).rem_euclid(360.0) - 180.0) * 0.05);
        v.luz = Some(luz);
        (v.rumbo, v.incl, luz, alt)
    });

    let noche = alt < -4.0;
    AMBIENTE.with(|a| a.set(Ambiente { noche, minutos }));
    let astro_alt = if noche { -alt } else { alt };
    let p = paleta(alt);
    let ancho = ventana.width() * ppp;
    let alto = ventana.height() * ppp;
    let z = ((incl - 45.0) / 33.0).clamp(0.0, 1.0);
    // El sitio propio queda en el hueco entre las dos columnas.
    let ancla = pos2(ventana.center().x + 35.0, ventana.top() + ventana.height() * 0.54);
    let camara = Camara {
        r: [ancho, alto],
        ancla: [(ancla.x - ventana.left()) * ppp, (ancla.y - ventana.top()) * ppp],
        rumbo: vista_rumbo,
        incl,
        escala: ancho.max(alto) * 1.32,
        lejos: 5.0 - 3.0 * z * z * (3.0 - 2.0 * z),
    };
    let (sl, cl) = luz_az.to_radians().sin_cos();
    let (se, ce) = astro_alt.max(16.0).to_radians().sin_cos();
    let cuadro = Cuadro {
        camara,
        t: (t % 3600.0) as f32,
        paleta: p,
        luz: [sl * ce, cl * ce, se],
        fuerza: ((alt + 4.0).abs() / 5.0).min(1.0),
        nubes: ((alt + 6.0) / 10.0).clamp(0.0, 1.0),
        nubes_cielo: if noche { 0.34 } else { 0.95 },
        relieve: relieve.clone(),
    };
    ui.painter().add(egui::PaintCallback {
        rect: ventana,
        callback: Arc::new(egui_glow::CallbackFn::new(move |_, painter| {
            pintar(painter.gl(), &cuadro);
        })),
    });

    estrellas(ui.painter(), ventana, ancla, incl, camara.lejos, alt, t as f32);

    // El punto de «aquí estás», puesto sobre el terreno.
    if let Some(relieve) = &relieve {
        let [x, y] = relieve.desvio();
        let q = camara.proyecta(x, y, 0.0);
        let centro = ventana.left_top() + vec2(q[0], q[1]) / ppp;
        rastreador(ui.painter(), centro, t as f32);
        mundo::marca(Sitio::Punto, Rect::from_center_size(centro, vec2(10.0, 10.0)));
    }
    // Las láminas de vidrio muestran lo que va hasta aquí.
    super::vidrio::copiar(ui.painter(), ventana);

    // Cuadros seguidos sin gastar de más: menos si la ventana no tiene el foco.
    let (quieta, enfocada) = ctx.input(|i| {
        let v = i.viewport();
        (v.minimized.unwrap_or(false), v.focused.unwrap_or(true))
    });
    if !quieta {
        ctx.request_repaint_after(std::time::Duration::from_millis(if enfocada { 33 } else { 100 }));
    }
}

fn rastreador(pintor: &egui::Painter, centro: Pos2, t: f32) {
    let senal = Color32::from_rgb(0xe2, 0x70, 0x62);
    let fase = (t / 2.4).fract();
    pintor.circle_stroke(centro, 4.0 + 18.0 * fase, Stroke::new(1.2, senal.gamma_multiply(0.55 * (1.0 - fase))));
    pintor.circle_stroke(centro, 8.0, Stroke::new(1.0, senal.gamma_multiply(0.30)));
    pintor.circle_filled(centro, 3.5, senal.gamma_multiply(0.85));
}

fn azar(i: usize, k: f32) -> f32 {
    let v = ((i + 1) as f32 * k).sin() * 43_758.547;
    v - v.floor()
}

fn estrellas(pintor: &egui::Painter, ventana: Rect, ancla: Pos2, incl: f32, lejos: f32, alt: f32, t: f32) {
    let visible = ((-alt - 1.0) / 8.0).clamp(0.0, 1.0);
    if visible <= 0.0 {
        return;
    }
    let (si, ci) = incl.to_radians().sin_cos();
    let escala = ventana.width().max(ventana.height()) * 1.32;
    let borde = ancla.y - ventana.top() - escala * 0.9 * ci / (1.0 + 0.9 * si / lejos);
    let techo = (borde + 30.0).min(ventana.height() * 0.36).max(80.0);
    let mut malla = egui::Mesh::default();
    for i in 0..620 {
        let x = azar(i, 12.9) * ventana.width();
        let y = azar(i, 78.2).abs().powf(1.25) * techo;
        let r = if azar(i, 3.1) < 0.93 { 0.7 + azar(i, 5.7) * 1.1 } else { 2.0 + azar(i, 9.4) };
        let brillo = (0.3 + azar(i, 33.3) * 0.7)
            * visible
            * (1.0 - (y / techo).powi(4))
            * (0.75 + 0.25 * (t * 1.7 + azar(i, 51.7) * 6.28).sin());
        let tinte = if azar(i, 21.1) < 0.15 {
            Color32::from_rgb(255, 226, 190)
        } else {
            Color32::from_rgb(226, 234, 255)
        };
        let color = tinte.gamma_multiply(brillo.clamp(0.0, 1.0));
        let centro = ventana.left_top() + vec2(x, y);
        malla.add_colored_rect(Rect::from_min_size(centro, vec2(r, r)), color);
        if r > 2.0 {
            let fino = color.gamma_multiply(0.35);
            malla.add_colored_rect(Rect::from_min_size(centro + vec2(-r, r * 0.35), vec2(r * 3.0, r * 0.3)), fino);
            malla.add_colored_rect(Rect::from_min_size(centro + vec2(r * 0.35, -r), vec2(r * 0.3, r * 3.0)), fino);
        }
    }
    pintor.add(Shape::mesh(malla));
}

// --- OpenGL ------------------------------------------------------------------

const COMUN: &str = r"
precision highp float;
uniform vec2 uR, uAncla, uRumbo, uIncl;
uniform float uS, uT, uD;
vec4 proyecta(vec3 w) {
    vec2 p = vec2(w.x * uRumbo.x - w.y * uRumbo.y, w.x * uRumbo.y + w.y * uRumbo.x);
    float sx = p.x, sy = p.y * uIncl.x + w.z * uIncl.y, d = p.y * uIncl.y - w.z * uIncl.x, k = 1.0 + d / uD;
    vec2 px = uAncla + vec2(sx, -sy) * uS / k;
    vec2 ndc = vec2(px.x / uR.x * 2.0 - 1.0, 1.0 - px.y / uR.y * 2.0);
    return vec4(ndc * k, d * 0.3 * k, k);
}
// Sin senos de números grandes: en algunas tarjetas dan distinto a cada lado
// de una celda y el ruido sale en franjas.
float h21(vec2 p) {
    vec3 q = fract(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
float ruido(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h21(i), h21(i + vec2(1, 0)), f.x), mix(h21(i + vec2(0, 1)), h21(i + vec2(1, 1)), f.x), f.y);
}
float nube(vec2 p) {
    p = p * 2.7 + vec2(uT * 0.028, uT * 0.009);
    float s = 0.0, a = 0.55;
    for (int i = 0; i < 5; i++) { s += a * ruido(p); p = p * 2.03 + 7.1; a *= 0.5; }
    return smoothstep(0.50, 0.77, s);
}
";

const V_TERRENO: &str = r"
in vec3 aP; out vec2 vUV; out vec3 vW;
void main() {
    vUV = aP.xy;
    vW = vec3(aP.x * 2.0 - 1.0, 1.0 - aP.y * 2.0, aP.z);
    gl_Position = proyecta(vW);
}
";

const F_TERRENO: &str = r"
in vec2 vUV; in vec3 vW; out vec4 color;
uniform sampler2D uH;
uniform float uRango, uZmin, uSemi, uEx, uNubes, uFuerza;
uniform vec3 uL, uOsc, uClaro, uAlto, uCurva;
float H(vec2 q) { vec4 t = texture(uH, q); return (t.r * 65280.0 + t.g * 255.0) / 65535.0 * uRango; }
void main() {
    float e = 1.5 / 512.0, h = H(vUV), paso = e * 4.0 * uSemi;
    float dx = (H(vUV + vec2(e, 0)) - H(vUV - vec2(e, 0))) * uEx / paso * 2.0;
    float dy = (H(vUV - vec2(0, e)) - H(vUV + vec2(0, e))) * uEx / paso * 2.0;
    vec3 nr = normalize(vec3(-dx, -dy, 1.0));
    float s = pow(max(dot(nr, uL), 0.0), 1.25), tapa = 0.0;
    vec2 dir = normalize(uL.xy + 1e-5);
    float sube = uL.z / max(length(uL.xy), 0.001);
    for (int i = 1; i < 34; i++) {
        float k = float(i) * (1.0 + float(i) * 0.06);
        vec2 q = vUV + vec2(dir.x, -dir.y) * k * e;
        float sobra = (H(q) - h) * uEx - k * e * 2.0 * uSemi * sube;
        tapa = max(tapa, clamp(sobra / 45.0, 0.0, 1.0));
    }
    float luz = mix(0.42, 0.12 + 0.88 * s * (1.0 - 0.72 * tapa), uFuerza);
    vec3 c = mix(uOsc, mix(uClaro, uAlto, smoothstep(0.08, 0.62, h / uRango)), luz);
    if (uNubes > 0.0) {
        vec2 q = vW.xy + uL.xy / max(uL.z, 0.3) * (0.29 - vW.z);
        c *= 1.0 - 0.42 * nube(q) * uNubes;
    }
    float m = (h + uZmin) / 25.0, gm = m / 4.0;
    float fina = 1.0 - min(abs(fract(m - 0.5) - 0.5) / fwidth(m), 1.0);
    float gorda = 1.0 - min(abs(fract(gm - 0.5) - 0.5) / (fwidth(gm) * 1.4), 1.0);
    c = mix(c, uCurva, fina * 0.16 + gorda * 0.30);
    float borde = smoothstep(0.66, 0.99, length(vW.xy));
    float bruma = smoothstep(0.80, 1.0, gl_FragCoord.y / uR.y);
    color = vec4(c, (1.0 - borde) * (1.0 - bruma * 0.92));
}
";

const V_PLANO: &str = r"
in vec2 aP; out vec2 vW;
void main() { vW = aP; gl_Position = proyecta(vec3(aP, 0.29)); }
";

const F_NUBES: &str = r"
in vec2 vW; out vec4 color;
uniform float uNubes; uniform vec3 uTinte;
void main() {
    float d = nube(vW);
    float borde = (1.0 - smoothstep(0.55, 0.97, length(vW))) * (1.0 - smoothstep(0.82, 1.0, gl_FragCoord.y / uR.y));
    float luz = 1.0 - 0.25 * nube(vW + vec2(0.025, -0.035));
    color = vec4(uTinte * (0.72 + 0.38 * luz), d * 0.62 * uNubes * borde);
}
";

const V_CIELO: &str = r"
in vec2 aP;
void main() { gl_Position = vec4(aP, 0.0, 1.0); }
";

const F_CIELO: &str = r"
out vec4 color;
uniform vec3 uCielo, uHorizonte, uOsc, uTinte;
uniform float uNubes, uGiro;
void main() {
    float y = gl_FragCoord.y / uR.y;
    vec3 alto = mix(uHorizonte, uCielo, smoothstep(0.55, 1.0, y));
    float h = max(y - 0.56, 0.0), x = (gl_FragCoord.x / uR.x - 0.5) * uR.x / uR.y;
    vec2 q = vec2(x * (1.25 - h) + uGiro * 0.9, 0.34 / (h + 0.11));
    float d = nube(q * vec2(0.42, 0.62)), d2 = nube(q * vec2(0.95, 1.5) + vec2(3.7, 1.3));
    float cubre = clamp(d + d2 * 0.45, 0.0, 1.0) * smoothstep(0.60, 0.72, y) * mix(1.0, 0.75, smoothstep(0.9, 1.0, y));
    float luz = clamp(0.82 + 0.5 * (d - nube(q * vec2(0.42, 0.62) + vec2(0.0, 0.07))), 0.55, 1.12);
    alto = mix(alto, uTinte * luz, cubre * uNubes);
    color = vec4(mix(uOsc * 0.92, alto, smoothstep(0.30, 0.66, y)), 1.0);
}
";

struct Programas {
    vao: glow::VertexArray,
    terreno: glow::Program,
    nubes: glow::Program,
    cielo: glow::Program,
    cuadrado: glow::Buffer,
    malla: glow::Buffer,
    indices: glow::Buffer,
    textura: glow::Texture,
    cuantos: i32,
    /// El relieve que ya está subido.
    cargado: usize,
}

/// `Err` una vez que falla, para no reintentar en cada cuadro.
static PROGRAMAS: Mutex<Option<Result<Programas, ()>>> = Mutex::new(None);

unsafe fn programa(gl: &glow::Context, version: &str, vertice: &str, fragmento: &str) -> Result<glow::Program, String> {
    unsafe {
        let programa = gl.create_program()?;
        for (tipo, fuente) in [(glow::VERTEX_SHADER, vertice), (glow::FRAGMENT_SHADER, fragmento)] {
            let sombreador = gl.create_shader(tipo)?;
            gl.shader_source(sombreador, &format!("{version}\n{COMUN}\n{fuente}"));
            gl.compile_shader(sombreador);
            if !gl.get_shader_compile_status(sombreador) {
                return Err(gl.get_shader_info_log(sombreador));
            }
            gl.attach_shader(programa, sombreador);
        }
        gl.bind_attrib_location(programa, 0, "aP");
        gl.link_program(programa);
        if !gl.get_program_link_status(programa) {
            return Err(gl.get_program_info_log(programa));
        }
        Ok(programa)
    }
}

fn bytes_f32(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_ne_bytes()).collect()
}

unsafe fn preparar(gl: &glow::Context) -> Result<Programas, String> {
    unsafe {
        let version = egui_glow::ShaderVersion::get(gl).version_declaration();
        let terreno = programa(gl, version, V_TERRENO, F_TERRENO)?;
        let nubes = programa(gl, version, V_PLANO, F_NUBES)?;
        let cielo = programa(gl, version, V_CIELO, F_CIELO)?;
        let vao = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vao));
        let cuadrado = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(cuadrado));
        gl.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            &bytes_f32(&[-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0]),
            glow::STATIC_DRAW,
        );
        let mut indices = Vec::with_capacity(MALLA * MALLA * 12);
        for y in 0..MALLA {
            for x in 0..MALLA {
                let a = (y * (MALLA + 1) + x) as u16;
                let c = a + MALLA as u16 + 1;
                for i in [a, c, a + 1, a + 1, c, c + 1] {
                    indices.extend_from_slice(&i.to_ne_bytes());
                }
            }
        }
        let buffer_indices = gl.create_buffer()?;
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(buffer_indices));
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &indices, glow::STATIC_DRAW);
        gl.bind_vertex_array(None);
        Ok(Programas {
            vao,
            terreno,
            nubes,
            cielo,
            cuadrado,
            malla: gl.create_buffer()?,
            indices: buffer_indices,
            textura: gl.create_texture()?,
            cuantos: (MALLA * MALLA * 6) as i32,
            cargado: 0,
        })
    }
}

/// Sube el relieve: la textura de alturas y la malla levantada.
unsafe fn cargar(gl: &glow::Context, p: &mut Programas, relieve: &Relieve) {
    let n = relieve.lado();
    let alturas = &relieve.alturas;
    let rango = relieve.zmax - relieve.zmin;
    let semi = relieve.semi() as f32;
    let aqui = f32::from(alturas[(n / 2) * n + n / 2]) / 65_535.0 * rango;
    let mut pixeles = Vec::with_capacity(n * n * 4);
    for &v in alturas.iter() {
        let [alto, bajo] = v.to_be_bytes();
        pixeles.extend_from_slice(&[alto, bajo, 0, 255]);
    }
    let mut vertices = Vec::with_capacity((MALLA + 1) * (MALLA + 1) * 3);
    for y in 0..=MALLA {
        for x in 0..=MALLA {
            let i = y * (n - 1) / MALLA * n + x * (n - 1) / MALLA;
            let h = f32::from(alturas[i]) / 65_535.0 * rango;
            vertices.extend_from_slice(&[x as f32 / MALLA as f32, y as f32 / MALLA as f32, (h - aqui) * EXAGERA / semi]);
        }
    }
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(p.textura));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            n as i32,
            n as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&pixeles)),
        );
        for (cual, valor) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, cual, valor as i32);
        }
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(p.malla));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes_f32(&vertices), glow::STATIC_DRAW);
    }
}

fn pintar(gl: &glow::Context, c: &Cuadro) {
    let mut guardados = PROGRAMAS.lock().unwrap_or_else(|e| e.into_inner());
    let programas = guardados.get_or_insert_with(|| {
        unsafe { preparar(gl) }.map_err(|error| log::warn!("sin fondo 3D: {error}"))
    });
    let Ok(p) = programas else {
        return;
    };
    let cam = c.camara;
    let comunes = |programa: glow::Program| unsafe {
        gl.use_program(Some(programa));
        let u = |nombre: &str| gl.get_uniform_location(programa, nombre);
        let (sr, cr) = cam.rumbo.to_radians().sin_cos();
        let (si, ci) = cam.incl.to_radians().sin_cos();
        gl.uniform_2_f32(u("uR").as_ref(), cam.r[0], cam.r[1]);
        gl.uniform_2_f32(u("uAncla").as_ref(), cam.ancla[0], cam.ancla[1]);
        gl.uniform_2_f32(u("uRumbo").as_ref(), cr, sr);
        gl.uniform_2_f32(u("uIncl").as_ref(), ci, si);
        gl.uniform_1_f32(u("uS").as_ref(), cam.escala);
        gl.uniform_1_f32(u("uT").as_ref(), c.t);
        gl.uniform_1_f32(u("uD").as_ref(), cam.lejos);
    };
    let uno = |programa: glow::Program, nombre: &str, v: f32| unsafe {
        gl.uniform_1_f32(gl.get_uniform_location(programa, nombre).as_ref(), v);
    };
    let tres = |programa: glow::Program, nombre: &str, v: [f32; 3]| unsafe {
        gl.uniform_3_f32(gl.get_uniform_location(programa, nombre).as_ref(), v[0], v[1], v[2]);
    };
    unsafe {
        gl.bind_vertex_array(Some(p.vao));
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.enable(glow::BLEND);
        gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA, glow::ZERO, glow::ONE);
        gl.active_texture(glow::TEXTURE0);

        comunes(p.cielo);
        tres(p.cielo, "uCielo", c.paleta.cielo);
        tres(p.cielo, "uHorizonte", c.paleta.horizonte);
        tres(p.cielo, "uOsc", c.paleta.sombra);
        tres(p.cielo, "uTinte", c.paleta.nube);
        uno(p.cielo, "uNubes", c.nubes_cielo);
        uno(p.cielo, "uGiro", cam.rumbo.to_radians() % 1000.0);
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(p.cuadrado));
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);

        if let Some(relieve) = &c.relieve {
            let cual = Arc::as_ptr(&relieve.alturas) as usize;
            if p.cargado != cual {
                cargar(gl, p, relieve);
                p.cargado = cual;
            }
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LESS);
            gl.depth_mask(true);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            comunes(p.terreno);
            gl.bind_texture(glow::TEXTURE_2D, Some(p.textura));
            gl.uniform_1_i32(gl.get_uniform_location(p.terreno, "uH").as_ref(), 0);
            uno(p.terreno, "uRango", relieve.zmax - relieve.zmin);
            uno(p.terreno, "uZmin", relieve.zmin);
            uno(p.terreno, "uSemi", relieve.semi() as f32);
            uno(p.terreno, "uEx", EXAGERA);
            uno(p.terreno, "uNubes", c.nubes);
            uno(p.terreno, "uFuerza", c.fuerza);
            tres(p.terreno, "uL", c.luz);
            tres(p.terreno, "uOsc", c.paleta.sombra);
            tres(p.terreno, "uClaro", c.paleta.ladera);
            tres(p.terreno, "uAlto", c.paleta.cumbre);
            tres(p.terreno, "uCurva", c.paleta.curva);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(p.malla));
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 0, 0);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(p.indices));
            // Primero solo la profundidad y luego el color: así el borde, que
            // es transparente, se mezcla una sola vez y no salen franjas.
            gl.color_mask(false, false, false, false);
            gl.draw_elements(glow::TRIANGLES, p.cuantos, glow::UNSIGNED_SHORT, 0);
            gl.color_mask(true, true, true, true);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(false);
            gl.draw_elements(glow::TRIANGLES, p.cuantos, glow::UNSIGNED_SHORT, 0);

            if c.nubes > 0.0 {
                comunes(p.nubes);
                tres(p.nubes, "uTinte", c.paleta.nube);
                uno(p.nubes, "uNubes", c.nubes);
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(p.cuadrado));
                gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            }
            gl.depth_mask(true);
            gl.disable(glow::DEPTH_TEST);
        }
        gl.bind_vertex_array(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_sol_de_bogota() {
        // 21 de marzo de 2026, mediodía local (17:00 UTC): casi en el cenit.
        let mediodia = 1_774_112_400.0;
        assert!(sol(mediodia, 4.6, -74.1).alt > 80.0);
        // A las 6 p. m. ya va casi en el horizonte, por el occidente.
        let tarde = sol(mediodia + 6.0 * 3600.0, 4.6, -74.1);
        assert!(tarde.alt.abs() < 6.0 && (tarde.az - 270.0).abs() < 10.0);
    }

    #[test]
    fn la_paleta_no_salta() {
        for i in -200..400 {
            let (a, b) = (paleta(i as f32 / 10.0), paleta((i + 1) as f32 / 10.0));
            assert!((a.cielo[0] - b.cielo[0]).abs() < 0.05);
        }
    }
}
