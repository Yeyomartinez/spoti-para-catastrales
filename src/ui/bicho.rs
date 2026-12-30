//! El monacho: una planta de cuadritos que camina, trepa, baila según lo que
//! suena, juega con lo que hay en la página y se deja cargar y lanzar.
//!
//! Lo que hace es una fila de tramos; cada tramo sabe cuánto dura, a dónde va
//! y cómo se mueve mientras tanto.
//!
//! Lo que siente vive aparte, en `Alma`: varias emociones a la vez que no se
//! borran entre sí. La que manda le pone la cara, el color y las ganas.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::f32::consts::{PI, TAU};

use egui::{Color32, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, Vec2, pos2, vec2};

use super::mundo::{self, Golpe, Sitio};
use crate::app::App;
use crate::model::Action;

/// Lado de un cuadrito del dibujo.
const U: f32 = 3.4;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pose {
    Libre, Camina, Impulso, Aire, Trepa, Cuelga, Asoma, Jadea, Gira, Vuela, Sentado, Soba, Tirado,
    Apoya, Parandose, Sacudiendo, Estira, Tambalea, Equilibrio, Cae, Empuja, Abraza, Paracaidas,
    Asomado, Canta, Saluda, Teclea, Acostado, Agarrado, Llora, Seca, Berrinche, Brazos, Palma,
    Patada, Tapado, AsomaOjo, Lupa, Lee, Corazonote,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cara {
    Normal, Cerrados, Tuerto, Canta, Sueno, Bostezo, Bizco, Esfuerzo, Mareo, Susto, Cansado, Feliz,
    Bravo, Llanto, Triste, Frustrado, Miedo, Ojeras,
}

#[derive(Clone, Copy, PartialEq)]
enum Gesto { Ninguno, Estira, Bostezo, Estornudo, Mira, Rasca, Saluda }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Genero {
    Regueton, PerreoTriste, Triste, Corrido, Rock, Clasica, Salsa, Vallenato, Electro, Rap, Pop, Lofi,
}

impl Genero {
    fn pulso(self) -> f32 {
        match self {
            Self::Regueton => 94.0,
            Self::PerreoTriste => 78.0,
            Self::Triste => 68.0,
            Self::Corrido => 112.0,
            Self::Rock => 126.0,
            Self::Clasica => 72.0,
            Self::Salsa => 96.0,
            Self::Vallenato => 108.0,
            Self::Electro => 126.0,
            Self::Rap => 90.0,
            Self::Pop => 110.0,
            Self::Lofi => 74.0,
        }
    }
}

/// Se adivina por el nombre de la canción y de quién la canta.
pub fn genero(texto: &str) -> Genero {
    let t = texto.to_lowercase();
    let tiene = |lista: &[&str]| lista.iter().any(|p| t.contains(p));
    let triste = tiene(&["triste", "llor", "adiós", "adios", "olvid", "sin ti", "extraño", "dolor", "soledad", "te fuiste"]);
    let urbano = tiene(&["ryan castro", "reykon", "feid", "blessd", "maluma", "karol g", "bad bunny", "myke towers", "don omar", "daddy yankee", "j balvin", "rauw", "anuel", "ozuna", "arcángel", "yelsid", "duki", "milo j", "quevedo"]);
    if urbano {
        return if triste { Genero::PerreoTriste } else { Genero::Regueton };
    }
    if triste {
        return Genero::Triste;
    }
    let listas: [(Genero, &[&str]); 8] = [
        (Genero::Corrido, &["corrido", "fuerza regida", "junior h", "peso pluma", "natanael", "tito double", "conriquez", "gabito", "netón vega", "chino pacas", "oscar maydon", "xavi"]),
        (Genero::Vallenato, &["vallenato", "diomedes", "silvestre", "binomio", "martín elías", "peter manjarrés", "jorge celedón", "kaleth"]),
        (Genero::Salsa, &["salsa", "grupo niche", "joe arroyo", "guayacán", "frankie ruiz", "héctor lavoe", "willie colón", "la 33"]),
        (Genero::Rock, &["rock", "metallica", "soda stereo", "linkin park", "nirvana", "arctic monkeys", "caifanes", "enanitos", "queen", "ac/dc", "guns n"]),
        (Genero::Clasica, &["mozart", "beethoven", "bach", "chopin", "vivaldi", "debussy", "sinfon", "symphony", "concerto"]),
        (Genero::Electro, &["avicii", "guetta", "tiësto", "tiesto", "garrix", "skrillex", "techno", "house"]),
        (Genero::Rap, &["eminem", "kendrick", "drake", "canserbero", "akapellah", " rap"]),
        (Genero::Lofi, &["lofi", "lo-fi", "chill"]),
    ];
    listas.iter().find(|(_, lista)| tiene(lista)).map_or(Genero::Pop, |(g, _)| *g)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Acto {
    Tocadiscos, Barra, Mundo, Titulo, Portada, Cola, Guardar, Letra, Buscador, Mariposa,
    Medir, Punto, Bailar, Pasear, Colgado, Dormir, Lupa, Leer, Corazon, Verso, Rondar,
}

const ACTOS: [Acto; 17] = [
    Acto::Tocadiscos, Acto::Barra, Acto::Mundo, Acto::Titulo, Acto::Portada,
    Acto::Cola, Acto::Guardar, Acto::Letra, Acto::Buscador, Acto::Mariposa, Acto::Medir,
    Acto::Punto, Acto::Bailar, Acto::Pasear, Acto::Colgado,
    Acto::Verso, Acto::Rondar,
];

/// En qué página está, para lo que le nace hacer en cada una.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hoja { Inicio, Buscar, Biblioteca, MeGusta, Ajustes, Letra, Otra }

impl Hoja {
    fn tema(self) -> Option<Acto> {
        match self {
            Self::Buscar => Some(Acto::Lupa),
            Self::Biblioteca => Some(Acto::Leer),
            Self::MeGusta => Some(Acto::Corazon),
            Self::Letra => Some(Acto::Verso),
            Self::Otra => Some(Acto::Rondar),
            Self::Inicio | Self::Ajustes => None,
        }
    }
}

/// Dónde se acostó.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cama { Borde(Sitio, f32), Piso(f32), Orbe, Disco }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Emo { Miedo, Bravo, Frustrado, Triste }

/// Lo que siente. Cada cosa va de 0 a 1 y se le pasa a su propio ritmo.
struct Alma {
    carino: f32,
    pena: f32,
    rabia: f32,
    frus: f32,
    miedo: f32,
    gozo: f32,
    ojeras: f32,
    /// Hasta cuándo sigue despierto si lo levantaron de noche.
    despierto: f64,
    caricia: f32,
    mimado: f64,
    sacudidas: f32,
    /// Lo último que le quedó mal, para volver a intentarlo.
    fallo: Option<Acto>,
}

impl Default for Alma {
    fn default() -> Self {
        Self {
            carino: 0.75, pena: 0.0, rabia: 0.0, frus: 0.0, miedo: 0.0, gozo: 0.3, ojeras: 0.0,
            despierto: 0.0, caricia: 0.0, mimado: 0.0, sacudidas: 0.0, fallo: None,
        }
    }
}

impl Alma {
    /// La rabia, contando la de que no le den cariño.
    fn ira(&self) -> f32 {
        self.rabia.max(((0.42 - self.carino) / 0.34).clamp(0.0, 1.0))
    }

    /// La emoción que manda, si alguna es fuerte.
    fn emo(&self) -> Option<Emo> {
        [(Emo::Miedo, self.miedo * 1.15), (Emo::Bravo, self.ira()), (Emo::Frustrado, self.frus), (Emo::Triste, self.pena)]
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, v)| *v > 0.5)
            .map(|(e, _)| e)
    }

    fn sentido(&self) -> bool {
        self.carino < 0.38
    }

    /// Una cara alegre no sale si por dentro no lo está.
    fn tinte(&self, cara: Cara) -> Cara {
        if let Some(e) = self.emo()
            && matches!(cara, Cara::Feliz | Cara::Normal | Cara::Susto | Cara::Canta)
        {
            return match e {
                Emo::Miedo => Cara::Miedo,
                Emo::Bravo => Cara::Bravo,
                Emo::Frustrado => Cara::Frustrado,
                Emo::Triste if cara == Cara::Canta => Cara::Llanto,
                Emo::Triste => Cara::Triste,
            };
        }
        if self.ojeras > 0.3 && matches!(cara, Cara::Feliz | Cara::Normal | Cara::Cansado) {
            return Cara::Ojeras;
        }
        cara
    }

    /// Las penas de la canción pesan; lo demás se va pasando. La frustración
    /// acumulada termina en rabia, y la alegría la ablanda.
    fn pasa(&mut self, dt: f32, pena: f32, dormido: bool, de_noche: bool) {
        self.pena += (pena.clamp(0.0, 1.0) - self.pena) * (dt * 0.3).min(1.0);
        if self.frus > 0.75 {
            self.rabia = (self.rabia + dt * 0.035).min(1.0);
        }
        if !dormido {
            self.carino = (self.carino - dt / 900.0).max(0.0);
        }
        self.rabia = (self.rabia - dt * 0.022).max(0.0);
        self.frus = (self.frus - dt * (0.014 + self.gozo * 0.02)).max(0.0);
        self.miedo = (self.miedo - dt * 0.055).max(0.0);
        self.gozo = (self.gozo - dt * (0.02 + self.pena * 0.03)).max(0.0);
        self.sacudidas = (self.sacudidas - dt * 1.6).max(0.0);
        if dormido {
            self.ojeras = (self.ojeras - dt * 0.05).max(0.0);
        } else if !de_noche {
            self.ojeras = (self.ojeras - dt * 0.035).max(0.0);
        }
    }

    /// El cariño consuela todo un poquito.
    fn quiere(&mut self, k: f32) {
        self.carino = (self.carino + k).min(1.0);
        self.rabia = (self.rabia - k * 1.3).max(0.0);
        self.frus = (self.frus - k * 1.3).max(0.0);
        self.miedo = (self.miedo - k * 2.0).max(0.0);
        self.gozo = (self.gozo + k * 2.0).min(1.0);
    }

    fn frustra(&mut self, k: f32) {
        self.frus = (self.frus + k).min(1.0);
    }

    fn asusta(&mut self, k: f32) {
        self.miedo = (self.miedo + k).min(1.0);
    }

    fn calma(&mut self, e: Emo) {
        match e {
            Emo::Bravo => {
                self.rabia *= 0.55;
            }
            Emo::Frustrado => self.frus *= 0.55,
            Emo::Miedo => self.miedo *= 0.4,
            Emo::Triste => {}
        }
    }
}

const PENAS: [&str; 34] = [
    "llor", "trist", "duel", "dolor", "sufr", "soledad", "solo", "sola", "extrañ", "olvid", "adiós", "adios", "perd",
    "muri", "lágrim", "lagrim", "herid", "rota", "roto", "vací", "silencio", "te fuiste", "cry", "sad", "lonely",
    "alone", "miss you", "goodbye", "tears", "broken", "hurt", "pain", "lost", "sorry",
];
const GOZOS: [&str; 17] = [
    "feliz", "alegr", "fiesta", "bail", "goz", "risa", "rumba", "brilla", "canta", "sabor", "contento", "happy",
    "dance", "party", "smile", "sunshine", "celebr",
];

fn cuenta(texto: &str, lista: &[&str]) -> f32 {
    let t = texto.to_lowercase();
    lista.iter().map(|p| t.matches(p).count()).sum::<usize>() as f32
}

/// Qué tan triste es una letra, de 0 a 1.
fn tristeza<'a>(lineas: impl Iterator<Item = &'a str>) -> f32 {
    let (mut n, mut suma) = (0.0, 0.0);
    for linea in lineas.filter(|l| !l.trim().is_empty()) {
        n += 1.0;
        suma += cuenta(linea, &PENAS) - 0.7 * cuenta(linea, &GOZOS);
    }
    if n < 1.0 { 0.0 } else { ((suma / n - 0.15) / 0.7).clamp(0.0, 1.0) }
}

impl Acto {
    /// Cuánto se queda en el sitio después de hacer lo suyo.
    fn reposo(self) -> f32 {
        match self {
            Self::Bailar => 10.0,
            Self::Medir => 8.0,
            Self::Barra | Self::Punto | Self::Colgado => 6.0,
            Self::Portada => 5.0,
            Self::Pasear => 4.0,
            _ => 2.5,
        }
    }
}

/// A dónde va un tramo. Se calcula en cada cuadro, porque las cosas se mueven.
#[derive(Clone, Copy)]
enum Dest {
    Acto(Acto),
    XActo(Acto),
    Subida(Acto),
    Bajo(Acto),
    Parte(Acto),
    Borde(Sitio, f32),
    Letra(usize),
    Mix(u8),
    Fila(u8),
    Boton(Sitio),
    Linea(f32),
    Perilla,
    Desde(f32, f32),
    Piso(f32),
    Izquierda(f32),
}

/// Lo que pasa al aterrizar de un salto.
#[derive(Clone, Copy)]
enum Llega { Nada, Letra(u8), Ola, Disco(u8), Fila(u8), Boton(Sitio), Siguiente, Mundo }

#[derive(Clone, Copy, PartialEq)]
enum Que {
    // Levantarse de una caída.
    Tirado(bool), Tuerto, Apoya, Soba, Parandose, Sacudiendo, Celebra, Tambalea,
    // Disco, mundo y barra.
    Monta, Lanzado, Bola, Resbala, Floja, Tambaleo, CaeColgado, Colgado, Empuja,
    // Letras, mixes, fila, corazón.
    Paracaidas, Feliz, Quieto, PisaPrimera, Saluda, Saca, Asomado, Fila0, Sienta, Mima,
    // Cantar, escribir, cazar.
    Canta, Venia, Teclea, Borra, Bostezo, Acostado, Caza, Posa, Bizco, SeVa,
    // Lo que siente.
    Encoge, Llora, Seca, SientaTriste, Berrinche, Pataleta, Brazos, Consuelo, Perdona, Palma, Patada, Suspira,
    Tapa, AsomaOjo, Resuella, Triunfo, Voltereta, Calma(Emo), Falla(Acto), Equilibrista, Aburrido, Tamborilea,
    // Dormir y que lo despierten.
    Acuesta, Arropa, Duerme, Brinco, Aturdido, Cabecea,
    // Caer con reflejos.
    Amortigua, Balancea, Rueda, Agarra,
    // En cada página.
    Lupa(f32), Lee, Corazonote, CantaVerso,
}

#[derive(Clone, Copy)]
enum Tramo {
    Camina(Dest),
    Impulso,
    Vuela(Dest, Option<f32>, Llega),
    Trepa(Dest),
    Cuelga,
    Asoma(Dest, f32),
    Jadea,
    Sacude,
    Rato(f32, Que),
    Sigue(f32, Dest, Que),
    Viaja(f32, Dest, Que),
    Suelta,
}

struct EnCurso {
    tramo: Tramo,
    a: Pos2,
    p: f32,
    dur: f32,
    /// En qué tirón se resbala trepando, y el último que dio.
    resbala: i32,
    ultimo: i32,
}

#[derive(Clone, Copy, PartialEq)]
enum Forma { Cuadro, Corazon, Nota }

struct Mota {
    pos: Pos2,
    v: Vec2,
    g: f32,
    vida: f32,
    color: Color32,
    tam: f32,
    forma: Forma,
}

struct Caida {
    v: f32,
    vx: f32,
    maximo: f32,
    y0: f32,
    lado: f32,
    t: f32,
    /// Los bordes de los que ya no se alcanzó a agarrar.
    falla: Vec<f32>,
}

impl Caida {
    fn nueva(v: Vec2, y0: f32) -> Self {
        Self { v: v.y, vx: v.x, maximo: 0.0, y0, lado: if v.x < 0.0 { -1.0 } else { 1.0 }, t: 0.0, falla: Vec::new() }
    }
}

struct Bicha {
    pos: Pos2,
    quieta: bool,
}

/// Lo que se ve de la página en este cuadro.
struct Mapa {
    rects: HashMap<Sitio, Rect>,
    letras: Vec<Pos2>,
    ventana: Rect,
    t: f64,
    avance: f32,
    noche: bool,
    raton: Option<Pos2>,
    minutos: f32,
    hoja: Hoja,
    /// Qué tan triste va la canción.
    pena: f32,
    cama: Cell<Option<Cama>>,
}

impl Mapa {
    /// De 6 de la tarde a 6 de la mañana duerme.
    fn de_noche(&self) -> bool {
        !(360.0..1080.0).contains(&self.minutos)
    }

    fn rect(&self, s: Sitio) -> Option<Rect> {
        self.rects.get(&s).copied().filter(|r| self.ventana.expand(8.0).contains(r.center()))
    }

    fn piso(&self) -> f32 {
        self.ventana.bottom() - 6.0
    }

    fn borde(&self, s: Sitio, k: f32) -> Option<Pos2> {
        self.rect(s).map(|r| pos2(r.left() + 24.0 + (r.width() - 48.0) * k, r.top() + 1.0))
    }

    fn linea(&self, k: f32) -> Option<Pos2> {
        self.rect(Sitio::Barra).map(|r| pos2(r.left() + r.width() * k, r.center().y - 1.0))
    }

    fn donde(&self, acto: Acto) -> Option<Pos2> {
        match acto {
            Acto::Tocadiscos => self.rect(Sitio::Disco).map(|r| pos2(r.center().x, r.top() + 4.0)),
            Acto::Barra => self.linea(0.04),
            Acto::Mundo => self.rect(Sitio::Orbe).map(|r| pos2(r.center().x, r.center().y - 30.0)),
            Acto::Titulo => self.letras.first().copied(),
            Acto::Portada => self.sobre_mix(0),
            Acto::Cola => self.sobre_fila(0),
            Acto::Guardar => self.sobre_boton(Sitio::Guardar),
            Acto::Letra => self.sobre_boton(Sitio::Letra),
            Acto::Buscador => Some(pos2(self.rect(Sitio::Buscar)?.right() + 28.0, self.rect(Sitio::Cancion)?.top() + 1.0)),
            Acto::Mariposa => self.borde(Sitio::Pildora, 0.1),
            Acto::Medir => self.borde(Sitio::Reloj, 0.12),
            Acto::Punto => self.rect(Sitio::Punto).map(|r| r.center() + vec2(-18.0, 16.0)),
            Acto::Bailar => self.borde(Sitio::Pildora, 0.14),
            Acto::Pasear => self.borde(Sitio::Cancion, 0.15),
            Acto::Colgado => self.rect(Sitio::Reloj).map(|r| pos2(r.left() + r.width() * 0.72, r.bottom() + 34.0)),
            Acto::Dormir => self.en_cama(self.cama.get()?),
            Acto::Lupa => self.borde(Sitio::Pagina, 0.3),
            Acto::Leer => self.borde(Sitio::Pagina, 0.6).or_else(|| self.borde(Sitio::Cancion, 0.2)),
            Acto::Corazon => self.borde(Sitio::Pagina, 0.4),
            Acto::Rondar => self.borde(Sitio::Pagina, 0.1),
            Acto::Verso => {
                let caja = self.rect(Sitio::LetraCaja)?;
                let v = self.rect(Sitio::Verso)?;
                Some(pos2((v.right() + 28.0).min(caja.right() - 24.0), v.bottom().clamp(caja.top() + 60.0, caja.bottom() - 24.0)))
            }
        }
    }

    fn en_cama(&self, cama: Cama) -> Option<Pos2> {
        match cama {
            Cama::Borde(s, k) => self.rect(s).map(|r| {
                let m = 52.0_f32.min(r.width() / 2.0);
                pos2(r.left() + m + (r.width() - 2.0 * m) * k, r.top() + 1.0)
            }),
            Cama::Piso(k) => Some(pos2(self.ventana.left() + 70.0 + (self.ventana.width() - 140.0) * k, self.piso())),
            Cama::Orbe => self.rect(Sitio::Orbe).map(|r| pos2(r.center().x, r.center().y - 30.0)),
            Cama::Disco => self.rect(Sitio::Disco).map(|r| r.center()),
        }
    }

    fn sobre_mix(&self, i: u8) -> Option<Pos2> {
        self.rect(Sitio::Mix(i)).map(|r| pos2(r.left() + r.width() * 0.45, r.top() + 2.0))
    }

    fn sobre_fila(&self, i: u8) -> Option<Pos2> {
        self.rect(Sitio::Fila(i)).map(|r| pos2(r.left() + 110.0 + f32::from(i) * 46.0, r.top() + 3.0))
    }

    fn sobre_boton(&self, s: Sitio) -> Option<Pos2> {
        self.rect(s).map(|r| pos2(r.center().x, r.top() + 1.0))
    }

    fn filas(&self) -> u8 {
        (0..6).take_while(|&i| self.rect(Sitio::Fila(i)).is_some()).count() as u8
    }

    /// El punto de un tramo, o `a` si aquello ya no está en la página.
    fn dest(&self, d: Dest, a: Pos2) -> Pos2 {
        let algo = |p: Option<Pos2>| p.unwrap_or(a);
        match d {
            Dest::Acto(k) => algo(self.donde(k)),
            Dest::XActo(k) => pos2(algo(self.donde(k)).x, a.y),
            Dest::Subida(k) => {
                let o = algo(self.donde(k));
                pos2(o.x, (o.y + 28.0).max(a.y - 52.0))
            }
            Dest::Bajo(k) => algo(self.donde(k)) + vec2(0.0, 28.0),
            Dest::Parte(k) => pos2(a.x + (algo(self.donde(k)).x - a.x) * 0.35, a.y),
            Dest::Borde(s, k) => algo(self.borde(s, k)),
            Dest::Letra(i) => algo(self.letras.get(i.min(self.letras.len().saturating_sub(1))).copied()),
            Dest::Mix(i) => algo(self.sobre_mix(i)),
            Dest::Fila(i) => algo(self.sobre_fila(i)),
            Dest::Boton(s) => algo(self.sobre_boton(s)),
            Dest::Linea(k) => algo(self.linea(k)),
            Dest::Perilla => algo(self.linea(self.avance)) + vec2(-17.0, 0.0),
            Dest::Desde(x, y) => a + vec2(x, y),
            Dest::Piso(dx) => pos2((a.x + dx).clamp(self.ventana.left() + 60.0, self.ventana.right() - 60.0), self.piso()),
            Dest::Izquierda(d) => pos2((a.x - d).max(self.ventana.left() + 110.0), a.y),
        }
    }
}

fn suave(k: f32) -> f32 {
    k * k * (3.0 - 2.0 * k)
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Todo lo del monacho menos la fila de tramos.
struct Cuerpo {
    pos: Pos2,
    ang: f32,
    vang: f32,
    sq: f32,
    vsq: f32,
    paso: f32,
    lean: f32,
    mira: f32,
    cara: Cara,
    cara_hasta: f64,
    pose: Pose,
    cuerda: Option<Pos2>,
    ojo: Vec2,
    ojo_hasta: f64,
    vx: f32,
    gesto: Gesto,
    gesto_hasta: f64,
    proximo: f64,
    motas: Vec<Mota>,
    bicha: Option<Bicha>,
    escrito: Option<String>,
    reposo: f32,
    achis: bool,
    /// Ángulo del disco al montarse.
    desfase: f32,
    /// Dónde quedó tendido y hacia qué lado.
    base: Pos2,
    lado: f32,
    de_bicha: Pos2,
    semilla: u32,
    siguiente: bool,
    alma: Alma,
    dormido: bool,
    /// Qué tanto lo tapa la cobija.
    cobija: f32,
    charco: f32,
    fase: f32,
}

impl Cuerpo {
    fn azar(&mut self) -> f32 {
        self.semilla ^= self.semilla << 13;
        self.semilla ^= self.semilla >> 17;
        self.semilla ^= self.semilla << 5;
        (self.semilla % 100_000) as f32 / 100_000.0
    }

    fn entre(&mut self, a: f32, b: f32) -> f32 {
        a + self.azar() * (b - a)
    }

    fn pon_cara(&mut self, cara: Cara, t: f64, segundos: f64) {
        self.cara = self.alma.tinte(cara);
        self.cara_hasta = t + segundos;
    }

    fn golpea(&mut self, v: f32) {
        self.vsq += v;
    }

    #[allow(clippy::too_many_arguments)]
    fn mota(&mut self, pos: Pos2, v: Vec2, g: f32, vida: f32, color: Color32, tam: f32, forma: Forma) {
        if self.motas.len() < 200 {
            self.motas.push(Mota { pos, v, g, vida, color, tam, forma });
        }
    }

    fn polvo(&mut self, en: Pos2, cuantas: usize) {
        for _ in 0..cuantas {
            let p = en + vec2(self.entre(-9.0, 9.0), -2.0);
            let v = vec2(self.entre(-55.0, 55.0), self.entre(-45.0, -8.0));
            let (vida, tam) = (self.entre(0.35, 0.7), self.entre(2.0, 4.5));
            self.mota(p, v, 110.0, vida, Color32::from_rgb(0xd9, 0xc9, 0xa8).gamma_multiply(0.75), tam, Forma::Cuadro);
        }
    }

    fn gota(&mut self) {
        let p = self.pos + vec2(self.entre(-14.0, 14.0), -32.0);
        let v = vec2(self.entre(-40.0, 40.0), self.entre(-60.0, -20.0));
        self.mota(p, v, 260.0, 0.6, Color32::from_rgb(0x9f, 0xd0, 0xf0), 3.0, Forma::Cuadro);
    }

    fn corazones(&mut self, en: Pos2, cuantos: usize) {
        for i in 0..cuantos {
            let p = en + vec2(self.entre(-20.0, 20.0), -10.0);
            let v = vec2(self.entre(-35.0, 35.0), self.entre(-80.0, -35.0));
            let color = [Color32::from_rgb(0xe2, 0x70, 0x62), Color32::from_rgb(0xf0, 0xa3, 0x9a), Color32::from_rgb(0xd8, 0xa8, 0x6a)][i % 3];
            let (vida, tam) = (self.entre(0.9, 1.6), self.entre(8.0, 13.0));
            self.mota(p, v, 28.0, vida, color, tam, Forma::Corazon);
        }
    }

    fn lagrima(&mut self) {
        for lado in [-1.0, 1.0] {
            let v = vec2(lado * self.entre(14.0, 60.0), self.entre(-70.0, -25.0));
            let (vida, tam) = (self.entre(0.5, 0.8), self.entre(2.4, 4.0));
            self.mota(self.pos + vec2(lado * 11.0, -22.0), v, 260.0, vida, rgb(0xa9d8f7), tam, Forma::Cuadro);
        }
    }

    fn vapor(&mut self) {
        for lado in [-1.0, 1.0] {
            let v = vec2(lado * self.entre(30.0, 70.0), self.entre(-50.0, -20.0));
            let (vida, tam) = (self.entre(0.4, 0.7), self.entre(3.0, 6.0));
            self.mota(self.pos + vec2(lado * 13.0, -30.0), v, -30.0, vida, rgb(0xf4eee2).gamma_multiply(0.75), tam, Forma::Cuadro);
        }
    }

    fn confeti(&mut self) {
        let p = self.pos + vec2(self.entre(-26.0, 26.0), -50.0);
        let v = vec2(self.entre(-30.0, 30.0), self.entre(-60.0, 10.0));
        let color = [0xf4d35e, 0xe27062, 0x6fd3e0, 0xb5d190][(self.azar() * 4.0) as usize % 4];
        let (vida, tam) = (self.entre(0.7, 1.3), self.entre(3.0, 5.0));
        self.mota(p, v, 130.0, vida, rgb(color), tam, Forma::Cuadro);
    }

    fn nubecita(&mut self) {
        for i in 0..26 {
            let p = self.pos + vec2(self.entre(-12.0, 12.0), self.entre(-34.0, -4.0));
            let v = vec2(self.entre(-90.0, 90.0), self.entre(-90.0, 30.0));
            let (vida, tam) = (self.entre(0.4, 0.9), self.entre(3.0, 8.0));
            self.mota(p, v, -10.0, vida, rgb([0xf4eee2, 0xb5d190, 0xe8e2d8][i % 3]).gamma_multiply(0.7), tam, Forma::Cuadro);
        }
    }

    /// Se le cae la cobija.
    fn suelta_cobija(&mut self) {
        if self.cobija > 0.05 {
            for i in 0..14 {
                let p = self.pos + vec2(self.entre(-20.0, 20.0), self.entre(-20.0, 0.0));
                let v = vec2(self.entre(-70.0, 70.0), self.entre(-130.0, -40.0));
                let (vida, tam) = (self.entre(0.5, 0.9), self.entre(4.0, 8.0));
                self.mota(p, v, 380.0, vida, rgb([0xc4564a, 0xe9d6b4, 0x8f3a35][i % 3]), tam, Forma::Cuadro);
            }
        }
        self.cobija = 0.0;
    }

    /// Lo levantaron: queda con ojeras y otro poquito más frustrado.
    fn despierta(&mut self, t: f64) -> bool {
        if !self.dormido {
            return false;
        }
        self.dormido = false;
        self.alma.ojeras = 1.0;
        self.alma.despierto = t + 30.0;
        self.alma.frustra(0.22);
        true
    }

    /// Los paneles sienten el peso.
    fn pisa(&mut self, mapa: &Mapa, fuerza: f32) {
        let sitios = [Sitio::Cancion, Sitio::Reloj, Sitio::Mixes, Sitio::Cola, Sitio::Pildora, Sitio::Buscar, Sitio::Mix(0), Sitio::Mix(1), Sitio::Mix(2), Sitio::Pagina, Sitio::LetraCaja];
        for s in sitios {
            if let Some(r) = mapa.rect(s)
                && self.pos.x > r.left() - 6.0
                && self.pos.x < r.right() + 6.0
                && (self.pos.y - r.top()).abs() < 12.0
            {
                mundo::golpear(Golpe::Peso(s), mapa.t, fuerza);
            }
        }
    }

    /// Al empezar un tramo.
    fn empieza(&mut self, tramo: Tramo, mapa: &Mapa) {
        match tramo {
            Tramo::Vuela(..) => {
                self.golpea(-4.5);
                self.polvo(self.pos, 4);
            }
            Tramo::Rato(_, que) | Tramo::Sigue(_, _, que) | Tramo::Viaja(_, _, que) => match que {
                Que::Tirado(_) => self.base = self.pos,
                Que::Monta => self.desfase = -mundo::angulo_disco(),
                Que::Lanzado => {
                    mundo::pedir_giros(0.0, 0.0);
                    self.golpea(-6.0);
                }
                Que::Resbala => mundo::pedir_giros(0.0, 2.0),
                Que::CaeColgado => {
                    self.gota();
                    self.gota();
                }
                Que::Venia => self.corazones(self.pos - vec2(0.0, 14.0), 5),
                Que::Paracaidas => self.golpea(-3.0),
                Que::PisaPrimera => mundo::golpear(Golpe::Letra(0), mapa.t, 1.0),
                Que::Saca => mundo::golpear(Golpe::Disco(0), mapa.t, 1.0),
                Que::Fila0 => mundo::golpear(Golpe::Fila(0), mapa.t, 1.0),
                Que::Caza => {
                    let p = mapa.rect(Sitio::Pildora).map_or(self.pos - vec2(0.0, 100.0), |r| pos2(r.right() - 30.0, r.top() - 140.0));
                    self.bicha = Some(Bicha { pos: p, quieta: false });
                }
                Que::Triunfo => {
                    self.alma.frus = 0.0;
                    self.alma.gozo = 1.0;
                    self.alma.fallo = None;
                }
                Que::Berrinche => self.fase = 0.0,
                Que::Posa => self.de_bicha = self.bicha.as_ref().map_or(self.pos, |b| b.pos),
                _ => {}
            },
            _ => {}
        }
    }

    /// Un paso del tramo: `p` va de 0 a 1.
    fn paso(&mut self, curso: &mut EnCurso, mapa: &Mapa, dt: f32) {
        let (p, a, t) = (curso.p, curso.a, mapa.t);
        let tf = t as f32;
        match curso.tramo {
            Tramo::Camina(d) => {
                let b = mapa.dest(d, a);
                let antes = self.pos.x;
                self.pos = pos2(lerp(a.x, b.x, suave(p)), lerp(a.y, b.y, suave(p)));
                self.paso += (self.pos.x - antes).abs() * 0.2;
                self.mira = if b.x < a.x { -1.0 } else { 1.0 };
                self.lean = self.mira * 0.1 * (p * PI).sin();
                self.pose = Pose::Camina;
            }
            Tramo::Impulso => {
                self.pose = Pose::Impulso;
                self.sq = 0.32 * (p * PI * 0.7).sin();
                self.vsq = 0.0;
            }
            Tramo::Vuela(d, alto, _) => {
                let b = mapa.dest(d, a);
                let h = alto.unwrap_or(((b.y - a.y).abs() * 0.3).max(36.0));
                self.pos = pos2(lerp(a.x, b.x, p), lerp(a.y, b.y, p) - (p * PI).sin() * h);
                self.pose = Pose::Aire;
                self.mira = if b.x < a.x { -1.0 } else { 1.0 };
                self.lean = self.mira * (p - 0.5) * 0.35;
            }
            Tramo::Trepa(d) => {
                // Sube a tirones, coge aire y a veces se resbala.
                let b = mapa.dest(d, a);
                let n = (((b.y - a.y).abs() / 34.0).ceil() as i32).clamp(2, 11);
                if curso.resbala < 0 {
                    curso.resbala = 1 + (self.azar() * (n - 1) as f32) as i32;
                }
                let u = (p * n as f32).min(n as f32 - 0.0001);
                let i = u.floor() as i32;
                let f = u - i as f32;
                let tiron = if f < 0.42 { suave(f / 0.42) } else { 1.0 };
                let mut y = lerp(a.y, b.y, (i as f32 + tiron) / n as f32);
                if i == curso.resbala && f > 0.55 {
                    y += 16.0 * ((f - 0.55) / 0.45 * PI).sin();
                    if curso.ultimo != -2 {
                        curso.ultimo = -2;
                        self.alma.frustra(0.16);
                        self.gota();
                        self.gota();
                    }
                    self.pon_cara(Cara::Susto, t, 0.3);
                } else {
                    self.pon_cara(Cara::Esfuerzo, t, 0.2);
                }
                if i != curso.ultimo && curso.ultimo != -2 {
                    curso.ultimo = i;
                    self.golpea(-1.6);
                    if i % 2 == 1 {
                        self.gota();
                    }
                } else if i != curso.resbala && curso.ultimo == -2 {
                    curso.ultimo = i;
                }
                self.pos = pos2(b.x + (u * PI).sin() * 3.0, y);
                self.paso = u * PI;
                self.lean = (u * PI).sin() * 0.12;
                self.pose = Pose::Trepa;
                self.cuerda = Some(b - vec2(0.0, 26.0));
            }
            Tramo::Cuelga => {
                self.pose = Pose::Cuelga;
                self.pos = pos2(a.x + (p * 16.0).sin() * 2.0 * (1.0 - p), a.y + (p * PI).sin() * 4.0);
                self.paso += 0.45 * dt * 30.0;
                self.pon_cara(Cara::Esfuerzo, t, 0.2);
                if self.azar() < 0.06 {
                    self.gota();
                }
            }
            Tramo::Asoma(d, _) => {
                let b = mapa.dest(d, a);
                let k = if p < 0.6 { suave(p / 0.6) * 0.8 } else { 0.8 + suave((p - 0.6) / 0.4) * 0.2 };
                self.pos = pos2(lerp(a.x, b.x, k), lerp(a.y, b.y, k));
                self.pose = Pose::Asoma;
                self.lean = (p * PI).sin() * 0.45 * self.mira;
                self.pon_cara(Cara::Esfuerzo, t, 0.2);
                self.cuerda = None;
            }
            Tramo::Jadea => {
                self.pose = Pose::Jadea;
                self.pon_cara(Cara::Cansado, t, 0.2);
                self.sq = 0.1 * (p * 22.0).sin() * (1.0 - p * 0.5);
                self.vsq = 0.0;
                if self.azar() < 0.035 {
                    self.gota();
                }
            }
            Tramo::Sacude => {
                self.pose = Pose::Libre;
                self.pos.x = a.x + (p * 30.0).sin() * 3.0 * (1.0 - p);
            }
            Tramo::Rato(_, que) => self.hace(que, mapa, p, a, a, dt, tf),
            Tramo::Sigue(_, d, que) => {
                let o = mapa.dest(d, self.pos);
                self.pos = o;
                self.hace(que, mapa, p, a, o, dt, tf);
            }
            Tramo::Viaja(_, d, que) => {
                let b = mapa.dest(d, a);
                self.hace(que, mapa, p, a, b, dt, tf);
            }
            Tramo::Suelta => {}
        }
    }

    /// El movimiento propio de cada momento. `b` es el destino del tramo.
    #[allow(clippy::too_many_arguments)]
    fn hace(&mut self, que: Que, mapa: &Mapa, p: f32, a: Pos2, b: Pos2, dt: f32, tf: f32) {
        let t = mapa.t;
        // Tendido: gira sobre los pies y se levanta lo que mide de ancho.
        let tiende = |yo: &mut Self, angulo: f32, dx: f32| {
            yo.ang = yo.lado * angulo;
            yo.pos = pos2(yo.base.x + dx, yo.base.y - 16.0 * (angulo.abs() / 1.5).min(1.0));
        };
        match que {
            Que::Tirado(duro) => {
                self.pose = Pose::Tirado;
                tiende(self, 1.5 * suave((p * 6.0).min(1.0)), 0.0);
                if p > 0.72 {
                    self.paso += 9.0 * dt;
                }
                self.pon_cara(if duro { Cara::Mareo } else { Cara::Cerrados }, t, 0.2);
                self.sq = (p * 13.0).sin() * 0.03;
                self.vsq = 0.0;
            }
            Que::Tuerto => {
                self.pose = Pose::Tirado;
                tiende(self, 1.5 - 0.22 * suave(p), 0.0);
                self.pon_cara(Cara::Tuerto, t, 0.2);
            }
            Que::Apoya => {
                self.pose = Pose::Apoya;
                let angulo = if p < 0.38 {
                    1.28 - 0.6 * suave(p / 0.38)
                } else if p < 0.6 {
                    0.68 + 0.72 * suave((p - 0.38) / 0.22)
                } else {
                    1.4 - 1.1 * suave((p - 0.6) / 0.4)
                };
                tiende(self, angulo, (p * 75.0).sin() * 1.3);
                self.pon_cara(if p > 0.38 && p < 0.62 { Cara::Cansado } else { Cara::Esfuerzo }, t, 0.2);
                if self.azar() < 0.035 {
                    self.gota();
                }
            }
            Que::Soba => {
                self.pose = if p < 0.6 { Pose::Soba } else { Pose::Sentado };
                let tiembla = if p > 0.62 { (p * 48.0).sin() * 3.0 * (1.0 - p) } else { 0.0 };
                tiende(self, 0.3 * (1.0 - suave((p * 3.0).min(1.0))), tiembla);
                self.pon_cara(if p < 0.6 { Cara::Cansado } else { Cara::Esfuerzo }, t, 0.2);
            }
            Que::Parandose => {
                self.pose = Pose::Parandose;
                tiende(self, 0.0, (p * 24.0).sin() * 2.4 * (1.0 - p));
                self.sq = 0.4 * (1.0 - suave(p)) + (p * 30.0).sin() * 0.04 * (1.0 - p);
                self.vsq = 0.0;
                self.pon_cara(if p < 0.8 { Cara::Esfuerzo } else { Cara::Normal }, t, 0.2);
            }
            Que::Sacudiendo => {
                self.pose = Pose::Sacudiendo;
                tiende(self, 0.0, (p * 40.0).sin() * 3.0 * (1.0 - p));
                self.pon_cara(Cara::Normal, t, 0.2);
                if self.azar() < 0.3 {
                    self.polvo(self.pos - vec2(0.0, 10.0), 1);
                }
            }
            Que::Celebra => {
                self.pose = Pose::Estira;
                self.reposo = 8.0;
                self.pon_cara(Cara::Feliz, t, 0.2);
            }
            Que::Tambalea => {
                self.pos = pos2(lerp(a.x, b.x, p) + (p * 15.0).sin() * 11.0 * (1.0 - p * 0.5), lerp(a.y, b.y, p));
                self.paso += 6.6 * dt;
                self.lean = (p * 15.0 + 1.0).sin() * 0.3 * (1.0 - p * 0.6);
                self.pose = Pose::Tambalea;
                self.pon_cara(if p < 0.7 { Cara::Mareo } else { Cara::Cansado }, t, 0.2);
            }
            Que::Monta => {
                if let Some(r) = mapa.rect(Sitio::Disco) {
                    let giro = mundo::angulo_disco() + self.desfase - PI / 2.0;
                    let radio = r.width() / 2.0 - 4.0;
                    self.pos = r.center() + vec2(giro.cos(), giro.sin()) * radio;
                    self.ang = giro + PI / 2.0;
                }
                mundo::pedir_giros(p * p * 10.0, 0.0);
                self.pose = if p < 0.35 { Pose::Libre } else { Pose::Gira };
                self.paso += (6.0 + p * 15.0) * dt;
                let cara = if p < 0.3 { Cara::Feliz } else if p < 0.68 { Cara::Susto } else { Cara::Mareo };
                self.pon_cara(cara, t, 0.2);
                if p > 0.55 && self.azar() < 0.12 {
                    self.gota();
                }
            }
            Que::Lanzado => {
                self.pos = pos2(lerp(a.x, b.x, p), lerp(a.y, b.y, p) - (p * PI).sin() * 150.0);
                self.ang = p * PI * 6.0;
                self.pose = Pose::Vuela;
                self.pon_cara(Cara::Susto, t, 0.2);
            }
            Que::Bola => {
                mundo::pedir_giros(0.0, p * 8.0);
                self.pose = Pose::Equilibrio;
                self.paso += (7.0 + p * 16.0) * dt;
                self.pos.x = b.x + (tf * 5.5).sin() * p * 8.0;
                self.lean = (tf * 6.5).sin() * (0.07 + p * 0.28);
                let cara = if p < 0.55 { Cara::Feliz } else if p < 0.8 { Cara::Esfuerzo } else { Cara::Susto };
                self.pon_cara(cara, t, 0.2);
            }
            Que::Resbala => {
                if let Some(r) = mapa.rect(Sitio::Orbe) {
                    let th = -p * p * 1.75;
                    self.pos = r.center() + vec2(th.sin(), -th.cos()) * 30.0;
                    self.ang = th;
                }
                self.pose = Pose::Cae;
                self.pon_cara(Cara::Susto, t, 0.2);
            }
            Que::Floja => {
                self.pos = pos2(lerp(a.x, b.x, p), b.y - (p * 22.0).sin().abs() * 1.5);
                self.paso += 5.0 * dt;
                self.lean = (p * 19.0).sin() * (0.1 + p * 0.22);
                self.pose = Pose::Equilibrio;
                self.pon_cara(Cara::Esfuerzo, t, 0.2);
            }
            Que::Tambaleo => {
                self.lean = p * 1.1;
                self.pose = Pose::Equilibrio;
                self.pon_cara(Cara::Susto, t, 0.3);
            }
            Que::CaeColgado => {
                self.pos.y = lerp(a.y, b.y, p * p);
                self.lean = (1.0 - p) * 1.1;
                self.pose = Pose::Cae;
            }
            Que::Colgado => {
                self.lean = 0.0;
                self.pose = Pose::Cuelga;
                self.pos = pos2(a.x + (p * 13.0).sin() * 7.0 * (1.0 - p), a.y + (p * 19.0).sin() * 2.0);
                self.paso += 12.0 * dt;
                self.pon_cara(if p < 0.6 { Cara::Esfuerzo } else { Cara::Susto }, t, 0.2);
                if self.azar() < 0.05 {
                    self.gota();
                }
            }
            Que::Empuja => {
                self.mira = 1.0;
                self.lean = 0.24;
                self.pose = Pose::Empuja;
                self.paso += 6.0 * dt;
                self.pon_cara(Cara::Esfuerzo, t, 0.2);
                if self.azar() < 0.04 {
                    self.gota();
                }
            }
            Que::Paracaidas => {
                let k = if p < 0.05 { 0.0 } else { (p - 0.05) / 0.95 };
                self.pos = pos2(
                    lerp(a.x, b.x, suave(k)) + (p * 11.0).sin() * 30.0 * (p * PI).sin(),
                    lerp(a.y, b.y, k) - ((p * 4.0).min(1.0) * PI).sin() * 18.0,
                );
                self.ang = (p * 11.0).cos() * 0.18 * (p * PI).sin();
                self.pose = Pose::Paracaidas;
                self.pon_cara(Cara::Feliz, t, 0.2);
            }
            Que::Feliz => {
                self.pose = Pose::Libre;
                self.pon_cara(Cara::Feliz, t, 0.2);
            }
            Que::Quieto | Que::PisaPrimera | Que::Saca | Que::Fila0 => self.pose = Pose::Libre,
            Que::Saluda => {
                self.pose = Pose::Saluda;
                self.pon_cara(Cara::Feliz, t, 0.2);
            }
            Que::Asomado => {
                self.pose = Pose::Asomado;
                self.lean = ((p * 2.0).min(1.0) * PI / 2.0).sin() * 0.5 * (1.0 - (p - 0.8).max(0.0) * 5.0);
                self.pon_cara(Cara::Normal, t, 0.2);
                self.ojo = vec2(1.0, 0.7);
                self.ojo_hasta = t + 0.3;
            }
            Que::Sienta => {
                self.pose = Pose::Sentado;
                self.pon_cara(Cara::Feliz, t, 0.2);
            }
            Que::Mima => {
                self.pose = Pose::Abraza;
                self.pon_cara(Cara::Feliz, t, 0.2);
                if self.azar() < 0.08 {
                    self.corazones(self.pos - vec2(0.0, 16.0), 1);
                }
            }
            Que::Canta => {
                self.pose = Pose::Canta;
                self.pos.x = a.x + (tf * 3.0).sin() * 5.0;
                self.lean = (tf * 3.0).sin() * 0.12;
                self.pon_cara(Cara::Canta, t, 0.2);
                if self.azar() < 0.07 {
                    let en = self.pos + vec2(self.entre(8.0, 22.0), -30.0);
                    let v = vec2(self.entre(8.0, 45.0), self.entre(-55.0, -30.0));
                    let (vida, tam) = (self.entre(1.0, 1.7), self.entre(9.0, 13.0));
                    self.mota(en, v, -6.0, vida, Color32::from_rgb(0xf0, 0xc9, 0x8a), tam, Forma::Nota);
                }
            }
            Que::Venia => {
                self.pose = Pose::Libre;
                self.lean = (p * PI).sin() * 0.55;
                self.pon_cara(Cara::Feliz, t, 0.2);
            }
            Que::Teclea | Que::Borra => {
                const FRASE: &str = "corridos pa' solucionar";
                let letras = FRASE.chars().count() as f32;
                let cuantas = if que == Que::Teclea { p * 1.15 * letras } else { (1.0 - p) * letras };
                self.escrito = Some(FRASE.chars().take(cuantas.round() as usize).collect());
                self.pos.x = if que == Que::Teclea { b.x + p * 55.0 } else { a.x - p * 30.0 };
                if que == Que::Teclea {
                    self.pos.y = b.y - (tf * 11.0).sin().abs() * 4.0;
                }
                self.mira = -1.0;
                self.pose = Pose::Teclea;
                self.ojo = vec2(-0.5, 0.7);
                self.ojo_hasta = t + 0.3;
            }
            Que::Bostezo => {
                self.pose = Pose::Estira;
                self.escrito = None;
                self.pon_cara(Cara::Bostezo, t, 0.2);
            }
            Que::Acostado => {
                let k = (p * 6.0).min((1.0 - p) * 8.0).min(1.0);
                self.pose = Pose::Acostado;
                self.ang = -1.5 * suave(k);
                self.pos.y = a.y - 15.0 * suave(k) + (tf * 2.0).sin();
                self.pon_cara(Cara::Sueno, t, 0.2);
            }
            Que::Caza => {
                let Some(r) = mapa.rect(Sitio::Pildora) else {
                    return;
                };
                let vuelo = pos2(r.center().x + (tf * 1.25).sin() * r.width() * 0.36, r.top() - 70.0 - (tf * 2.3).sin() * 34.0);
                let Some(bicha) = self.bicha.as_mut() else {
                    return;
                };
                bicha.pos += (vuelo - bicha.pos) * (dt * 3.0).min(1.0);
                let destino = bicha.pos;
                let antes = self.pos.x;
                let f = (p * 5.5) % 1.5;
                self.pos.x += (destino.x - self.pos.x) * (dt * 2.4).min(1.0);
                self.mira = if self.pos.x < antes { -1.0 } else { 1.0 };
                self.paso += (self.pos.x - antes).abs() * 0.3;
                let piso = r.top() + 1.0;
                if f > 0.9 {
                    self.pos.y = piso - ((f - 0.9) / 0.6 * PI).sin() * 44.0;
                    self.pose = Pose::Estira;
                } else {
                    self.pos.y = piso;
                    self.pose = Pose::Camina;
                    self.lean = self.mira * 0.14;
                }
                self.pon_cara(Cara::Normal, t, 0.2);
                self.ojo = vec2((destino.x - self.pos.x).signum(), -0.6);
                self.ojo_hasta = t + 0.3;
            }
            Que::Posa => {
                self.lean = 0.0;
                self.pose = Pose::Libre;
                let cabeza = self.pos - vec2(0.0, 44.0);
                let de = self.de_bicha;
                if let Some(bicha) = self.bicha.as_mut() {
                    bicha.pos = pos2(lerp(de.x, cabeza.x, suave(p)), lerp(de.y, cabeza.y, suave(p)) + (p * 14.0).sin() * 8.0 * (1.0 - p));
                }
                self.ojo = vec2(0.0, -0.6);
                self.ojo_hasta = t + 0.3;
                self.pon_cara(Cara::Normal, t, 0.2);
            }
            Que::Bizco => {
                self.pose = Pose::Libre;
                let cabeza = self.pos - vec2(0.0, 43.0);
                if let Some(bicha) = self.bicha.as_mut() {
                    bicha.pos = cabeza;
                    bicha.quieta = true;
                }
                self.pon_cara(Cara::Bizco, t, 0.2);
            }
            Que::SeVa => {
                let cabeza = self.pos - vec2(0.0, 43.0);
                if let Some(bicha) = self.bicha.as_mut() {
                    bicha.quieta = false;
                    bicha.pos = cabeza + vec2(p * p * 230.0, -p * 150.0 + (p * 20.0).sin() * 10.0);
                }
                self.pose = Pose::Saluda;
                self.pon_cara(Cara::Feliz, t, 0.2);
            }
            Que::Encoge => {
                self.pose = Pose::Parandose;
                self.ang = 0.0;
                self.sq = 0.34 * suave(p);
                self.vsq = 0.0;
                self.pon_cara(Cara::Triste, t, 0.2);
            }
            Que::Llora => {
                self.pose = Pose::Llora;
                self.ang = 0.0;
                let hipo = (tf * 2.1).sin().max(0.0).powi(2);
                self.sq = 0.05 + (tf * 11.0).sin().max(0.0) * 0.07 * hipo;
                self.vsq = 0.0;
                self.lean = (tf * 0.9).sin() * 0.05;
                self.pon_cara(Cara::Llanto, t, 0.2);
                if self.azar() < dt * (5.0 + 9.0 * hipo) {
                    self.lagrima();
                }
                self.charco = (self.charco + dt * 0.38).min(1.0);
            }
            Que::Seca => {
                self.pose = Pose::Seca;
                self.lean = (p * 20.0).sin() * 0.05;
                self.pon_cara(Cara::Triste, t, 0.2);
            }
            Que::SientaTriste => {
                self.pose = Pose::Sentado;
                self.sq = -0.1 * (p * PI).sin();
                self.vsq = 0.0;
                self.pon_cara(Cara::Triste, t, 0.2);
            }
            Que::Berrinche => {
                let j = (p * 3.4 * 2.9) % 1.0;
                self.pose = Pose::Berrinche;
                self.pos.y = a.y - (j * PI).sin().abs() * 17.0;
                self.pon_cara(Cara::Bravo, t, 0.2);
                if j < self.fase {
                    self.golpea(5.0);
                    self.pisa(mapa, 1.4);
                    self.polvo(a, 6);
                    self.vapor();
                }
                self.fase = j;
            }
            Que::Pataleta => {
                let k = (p * 7.0).min((1.0 - p) * 7.0).min(1.0);
                self.pose = Pose::Tirado;
                self.ang = 1.5 * suave(k);
                self.pos.y = a.y - 16.0 * k - (tf * 15.0).sin().abs() * 2.0;
                self.paso += 30.0 * dt;
                self.pon_cara(Cara::Bravo, t, 0.2);
                if self.azar() < 0.1 {
                    self.polvo(a + vec2(20.0, 0.0), 1);
                }
            }
            Que::Brazos => {
                self.pose = Pose::Brazos;
                self.ang = 0.0;
                self.mira = if mapa.raton.is_some_and(|r| r.x > self.pos.x) { -1.0 } else { 1.0 };
                self.lean = -0.05 * self.mira + if p < 0.2 { (p * 110.0).sin() * 0.12 } else { 0.0 };
                self.pon_cara(Cara::Bravo, t, 0.2);
                if self.azar() < 0.012 {
                    self.vapor();
                }
            }
            Que::Consuelo => {
                self.pose = Pose::Abraza;
                self.lean = (p * 7.0).sin() * 0.1;
                self.pon_cara(Cara::Triste, t, 0.2);
                if self.azar() < 0.03 {
                    self.corazones(self.pos - vec2(0.0, 18.0), 1);
                }
            }
            Que::Perdona => {
                self.pose = Pose::Abraza;
                self.lean = (p * 16.0).sin() * 0.14;
                self.pon_cara(Cara::Feliz, t, 0.2);
                if self.azar() < 0.12 {
                    self.corazones(self.pos - vec2(0.0, 18.0), 1);
                }
            }
            Que::Palma => {
                self.pose = Pose::Palma;
                self.lean = (p * 22.0).sin() * 0.09;
                self.pon_cara(Cara::Frustrado, t, 0.2);
            }
            Que::Patada => {
                self.pose = Pose::Patada;
                self.lean = -0.3 * (p * PI).sin();
                self.pon_cara(Cara::Frustrado, t, 0.2);
            }
            Que::Suspira => {
                self.pose = Pose::Sentado;
                self.lean = 0.0;
                self.sq = if p < 0.45 { -0.13 * (p / 0.45 * PI / 2.0).sin() } else { 0.16 * ((p - 0.45) / 0.55 * PI).sin() };
                self.vsq = 0.0;
                self.pon_cara(Cara::Frustrado, t, 0.2);
                if p > 0.5 && self.azar() < 0.2 {
                    let (v, tam) = (vec2(self.mira * self.entre(15.0, 40.0), -8.0), self.entre(3.0, 6.0));
                    self.mota(self.pos + vec2(self.mira * 12.0, -16.0), v, -12.0, 0.8, rgb(0xf4eee2).gamma_multiply(0.5), tam, Forma::Cuadro);
                }
            }
            Que::Tapa => {
                self.pose = Pose::Tapado;
                self.pos.x = a.x + (tf * 60.0).sin() * 1.3;
                self.sq = 0.2;
                self.vsq = 0.0;
                self.pon_cara(Cara::Miedo, t, 0.2);
                if self.azar() < 0.03 {
                    self.gota();
                }
            }
            Que::AsomaOjo => {
                self.pose = Pose::AsomaOjo;
                self.sq = 0.14;
                self.vsq = 0.0;
                self.lean = (p * 6.0).sin() * 0.12;
                self.pon_cara(Cara::Tuerto, t, 0.2);
            }
            Que::Resuella => {
                self.pose = Pose::Jadea;
                self.sq = 0.14 * (1.0 - p);
                self.vsq = 0.0;
                self.pon_cara(Cara::Cansado, t, 0.2);
            }
            Que::Triunfo => {
                self.pose = Pose::Estira;
                self.pos.y = a.y - (p * PI * 3.0).sin().abs() * 16.0;
                self.pon_cara(Cara::Feliz, t, 0.2);
                if self.azar() < 0.35 {
                    self.confeti();
                }
            }
            Que::Voltereta => {
                self.pose = Pose::Vuela;
                self.pos.y = a.y - (p * PI).sin() * 58.0 - 17.0 * (1.0 - (p * TAU).cos()) / 2.0;
                self.ang = p * TAU * self.mira;
                self.pon_cara(Cara::Feliz, t, 0.2);
            }
            Que::Calma(_) | Que::Falla(_) => {}
            Que::Equilibrista => {
                self.pose = Pose::Equilibrio;
                self.paso += 7.0 * dt;
                self.lean = (p * 13.0).sin() * 0.16 * (1.0 - p);
                self.pon_cara(Cara::Esfuerzo, t, 0.2);
            }
            Que::Aburrido => {
                self.pose = Pose::Sentado;
                self.lean = 0.18 * (tf * 0.8).sin();
                self.pon_cara(Cara::Cansado, t, 0.2);
            }
            Que::Tamborilea => {
                self.pose = Pose::Brazos;
                self.lean = (p * 18.0).sin().abs() * 0.05;
                self.pon_cara(Cara::Normal, t, 0.2);
            }
            Que::Acuesta => {
                self.pose = Pose::Acostado;
                self.ang = -1.5 * self.lado * suave(p);
                let alza = if mapa.cama.get() == Some(Cama::Disco) { 0.0 } else { 17.0 };
                self.pos.y = a.y - alza * suave(p);
                self.pon_cara(Cara::Cansado, t, 0.2);
            }
            Que::Arropa => {
                self.dormido = true;
                self.pose = Pose::Acostado;
                self.ang = -1.5 * self.lado;
                self.cobija = suave(p);
                self.sq = (p * 20.0).sin() * 0.05 * (1.0 - p);
                self.vsq = 0.0;
                self.pon_cara(Cara::Sueno, t, 0.2);
            }
            Que::Duerme => {
                self.dormido = true;
                self.pose = Pose::Acostado;
                self.pon_cara(Cara::Sueno, t, 0.3);
                self.sq = (tf * 1.7).sin() * 0.03;
                self.vsq = 0.0;
                // De vez en cuando patea la cobija o se voltea.
                let ciclo = tf % 23.0;
                let patea = (15.0..18.5).contains(&ciclo);
                self.cobija += (if patea { 0.45 } else { 1.0 } - self.cobija) * (dt * 3.6).min(1.0);
                if patea && ciclo < 16.2 {
                    self.paso += 21.0 * dt;
                }
                if mapa.cama.get() == Some(Cama::Disco) {
                    self.ang = mundo::angulo_disco() - 1.5;
                    self.pos = b + vec2(-self.ang.sin(), self.ang.cos()) * 17.0;
                } else {
                    let vuelta = if ciclo < 1.4 { (ciclo / 1.4 * PI).sin() * 0.35 } else { 0.0 };
                    self.ang = (-1.5 + vuelta) * self.lado;
                    self.pos = b + vec2(self.lado * 16.0, -17.0);
                }
            }
            Que::Brinco => {
                self.pose = Pose::Aire;
                self.pos.y = a.y - (p * PI).sin() * 20.0;
                self.pon_cara(Cara::Susto, t, 0.2);
            }
            Que::Aturdido => {
                self.pose = Pose::Libre;
                self.lean = (p * 9.0).sin() * 0.16;
                self.pon_cara(Cara::Ojeras, t, 0.2);
            }
            Que::Cabecea => {
                let k = (p * 3.0) % 1.0;
                self.pose = Pose::Sentado;
                self.lean = 0.38 * suave((k / 0.8).min(1.0)) * if k > 0.8 { 1.0 - (k - 0.8) / 0.2 } else { 1.0 };
                self.pon_cara(if k > 0.45 && k < 0.8 { Cara::Sueno } else { Cara::Ojeras }, t, 0.12);
            }
            Que::Amortigua => {
                self.pose = Pose::Impulso;
                self.sq = 0.4 * (p * PI / 2.0).cos();
                self.vsq = 0.0;
                self.pon_cara(Cara::Esfuerzo, t, 0.2);
            }
            Que::Balancea => {
                self.pose = Pose::Equilibrio;
                self.paso += 15.0 * (1.0 - p) * dt;
                self.lean = (p * 19.0).sin() * 0.42 * (1.0 - p);
                self.pon_cara(if p < 0.6 { Cara::Susto } else { Cara::Feliz }, t, 0.2);
            }
            Que::Rueda => {
                let g = self.lado * TAU * p;
                self.ang = g;
                self.pos = pos2(lerp(a.x, b.x, p) - 17.0 * g.sin(), a.y - 17.0 + 17.0 * g.cos());
                self.pose = Pose::Impulso;
                self.pon_cara(Cara::Cerrados, t, 0.2);
                if self.azar() < 0.4 {
                    self.polvo(pos2(self.pos.x, a.y), 1);
                }
            }
            Que::Agarra => {
                self.pose = Pose::Cuelga;
                self.ang = (p * 17.0).sin() * 0.35 * (1.0 - p);
                self.pos.x = a.x + (p * 17.0).sin() * 5.0 * (1.0 - p);
                self.paso += 12.0 * dt;
                self.pon_cara(if p < 0.5 { Cara::Susto } else { Cara::Esfuerzo }, t, 0.2);
                if self.azar() < 0.05 {
                    self.gota();
                }
            }
            Que::Lupa(vueltas) => {
                let antes = self.pos.x;
                self.pos.x = a.x + (p * TAU * vueltas).sin() * 46.0;
                self.mira = if self.pos.x < antes { -1.0 } else { 1.0 };
                self.paso += 7.0 * dt;
                self.pose = Pose::Lupa;
                self.lean = self.mira * 0.16;
                self.pon_cara(Cara::Normal, t, 0.2);
                self.ojo = vec2(self.mira, 0.8);
                self.ojo_hasta = t + 0.3;
            }
            Que::Lee => {
                self.pose = Pose::Lee;
                self.pon_cara(Cara::Normal, t, 0.2);
                self.ojo = vec2((tf * 2.2).sin(), 1.0);
                self.ojo_hasta = t + 0.3;
            }
            Que::Corazonote => {
                self.pose = Pose::Corazonote;
                self.lean = (tf * 3.0).sin() * 0.1;
                self.pon_cara(Cara::Feliz, t, 0.2);
                if self.azar() < 0.04 {
                    self.corazones(self.pos - vec2(0.0, 34.0), 1);
                }
            }
            Que::CantaVerso => {
                let o = mapa.donde(Acto::Verso).unwrap_or(self.pos);
                let d = o - self.pos;
                self.pos += d * (dt * 7.0).min(1.0);
                self.pose = if d.y.abs() > 9.0 { Pose::Aire } else { Pose::Canta };
                self.lean = (tf * 3.0).sin() * 0.12;
                self.pon_cara(Cara::Canta, t, 0.2);
                if self.azar() < 0.05 {
                    let v = vec2(self.entre(8.0, 40.0), self.entre(-55.0, -30.0));
                    let tam = self.entre(9.0, 13.0);
                    self.mota(self.pos + vec2(12.0, -32.0), v, -6.0, 1.3, Color32::WHITE, tam, Forma::Nota);
                }
            }
        }
    }

    /// Al terminar un tramo.
    fn termina(&mut self, tramo: Tramo, mapa: &Mapa) {
        let t = mapa.t;
        match tramo {
            Tramo::Vuela(_, _, llega) => {
                self.golpea(5.5);
                self.polvo(self.pos, 7);
                self.pisa(mapa, 1.0);
                self.lean = 0.0;
                match llega {
                    Llega::Nada => {}
                    Llega::Letra(i) => mundo::golpear(Golpe::Letra(i), t, 1.0),
                    Llega::Ola => {
                        for i in 0..mapa.letras.len() {
                            mundo::golpear(Golpe::Letra(i as u8), t + i as f64 * 0.07, 1.0);
                        }
                        self.corazones(self.pos, 3);
                    }
                    Llega::Disco(i) => mundo::golpear(Golpe::Disco(i), t, 1.0),
                    Llega::Fila(i) => mundo::golpear(Golpe::Fila(i), t, 1.0),
                    Llega::Boton(s) => {
                        mundo::golpear(Golpe::Boton(s), t, 1.0);
                        self.corazones(self.pos, 7);
                    }
                    Llega::Siguiente => {
                        mundo::golpear(Golpe::Boton(Sitio::Siguiente), t, 1.0);
                        self.corazones(self.pos, 4);
                        self.siguiente = true;
                    }
                    Llega::Mundo => {
                        mundo::pedir_giros(0.0, 0.0);
                        self.ang = 0.0;
                        self.golpea(6.0);
                    }
                }
            }
            Tramo::Asoma(..) => {
                self.golpea(4.0);
                self.lean = 0.0;
                self.polvo(self.pos, 5);
                self.pisa(mapa, 0.7);
            }
            Tramo::Rato(_, que) | Tramo::Sigue(_, _, que) | Tramo::Viaja(_, _, que) => match que {
                Que::Lanzado => {
                    self.ang = 0.0;
                    self.golpea(9.0);
                    self.polvo(self.pos, 18);
                    self.pisa(mapa, 2.4);
                }
                Que::Apoya => self.polvo(pos2(self.pos.x, self.base.y), 4),
                Que::Tambalea => {
                    self.lean = 0.0;
                    self.pon_cara(Cara::Feliz, t, 0.9);
                }
                Que::CaeColgado => mundo::golpear(Golpe::Peso(Sitio::Pildora), t, 1.2),
                Que::Paracaidas => {
                    self.ang = 0.0;
                    self.golpea(4.0);
                    self.polvo(self.pos, 6);
                    self.pisa(mapa, 1.0);
                }
                Que::Borra => self.escrito = None,
                Que::SeVa => self.bicha = None,
                Que::Patada => {
                    let lado = self.mira;
                    self.mota(self.pos + vec2(lado * 16.0, -5.0), vec2(lado * 260.0, -170.0), 520.0, 1.1, rgb(0x8d8069), 5.0, Forma::Cuadro);
                    self.polvo(self.pos + vec2(lado * 12.0, 0.0), 4);
                }
                Que::Voltereta => {
                    self.ang = 0.0;
                    self.golpea(6.0);
                    self.polvo(self.pos, 8);
                    self.pisa(mapa, 1.0);
                }
                Que::Rueda => self.ang = 0.0,
                Que::Calma(e) => self.alma.calma(e),
                Que::Falla(k) => {
                    self.alma.frustra(0.38);
                    self.alma.fallo = Some(k);
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn duracion(&self, tramo: Tramo, a: Pos2, mapa: &Mapa) -> f32 {
        match tramo {
            Tramo::Camina(d) => {
                let ganas = match self.alma.emo() {
                    _ if self.alma.ojeras > 0.3 => 1.6,
                    Some(Emo::Triste) => 1.5,
                    Some(Emo::Bravo) => 0.7,
                    _ => 1.0,
                };
                (0.3 + (mapa.dest(d, a).x - a.x).abs() / 95.0) * ganas
            }
            Tramo::Impulso => 0.34,
            Tramo::Vuela(d, ..) => {
                let b = mapa.dest(d, a);
                0.42 + (b.y - a.y).abs() / 650.0 + (b.x - a.x).abs() / 1100.0
            }
            Tramo::Trepa(d) => (1.4 + (mapa.dest(d, a).y - a.y).abs() / 65.0).min(8.0),
            Tramo::Cuelga => 0.8,
            Tramo::Asoma(_, d) => d,
            Tramo::Jadea => 1.5,
            Tramo::Sacude => 0.45,
            Tramo::Rato(d, _) | Tramo::Sigue(d, _, _) | Tramo::Viaja(d, _, _) => d,
            Tramo::Suelta => 0.05,
        }
    }
}

/// Queda tendido y se levanta por partes: abre un ojo, se apoya, se le van los
/// brazos, se soba, se para y se sacude.
fn levantarse(duro: bool) -> Vec<Tramo> {
    vec![
        Tramo::Rato(if duro { 2.8 } else { 1.9 }, Que::Tirado(duro)),
        Tramo::Rato(1.0, Que::Tuerto),
        Tramo::Rato(1.8, Que::Apoya),
        Tramo::Rato(2.0, Que::Soba),
        Tramo::Rato(1.3, Que::Parandose),
        Tramo::Rato(1.0, Que::Sacudiendo),
        Tramo::Rato(0.9, Que::Celebra),
    ]
}

/// Lo que hace, donde esté, cuando una emoción lo coge.
fn escena(e: Emo) -> Vec<Tramo> {
    use Tramo::Rato;
    let mut l = match e {
        Emo::Triste => vec![Rato(0.9, Que::Encoge), Rato(9.0, Que::Llora), Rato(1.8, Que::Seca), Rato(1.2, Que::SientaTriste)],
        Emo::Bravo => vec![Rato(3.4, Que::Berrinche), Rato(2.6, Que::Pataleta), Rato(4.0, Que::Brazos)],
        Emo::Frustrado => vec![Rato(2.0, Que::Palma), Rato(0.55, Que::Patada), Rato(1.9, Que::Suspira)],
        Emo::Miedo => vec![Rato(3.2, Que::Tapa), Rato(1.5, Que::AsomaOjo), Rato(1.0, Que::Resuella)],
    };
    l.push(Rato(0.05, Que::Calma(e)));
    l
}

/// Trasnochado: se tambalea, bosteza y cabecea sentado.
fn trasnochado() -> Vec<Tramo> {
    vec![Tramo::Rato(2.4, Que::Aturdido), Tramo::Rato(1.5, Que::Bostezo), Tramo::Rato(4.0, Que::Cabecea)]
}

/// Lo mismo, y además sale caminando torcido.
fn mareado() -> Vec<Tramo> {
    let mut l = levantarse(true);
    l.push(Tramo::Viaja(2.6, Dest::Izquierda(85.0), Que::Tambalea));
    l
}

/// Lo que hace cuando llega a cada sitio.
fn acto(k: Acto, mapa: &Mapa) -> Vec<Tramo> {
    use Tramo::{Asoma, Camina, Impulso, Rato, Sacude, Sigue, Suelta, Viaja, Vuela};
    let salto = |d: Dest, alto: f32, llega: Llega| Vuela(d, Some(alto), llega);
    match k {
        Acto::Tocadiscos => {
            let mut l = vec![
                Sigue(6.5, Dest::Acto(Acto::Tocadiscos), Que::Monta),
                Viaja(1.25, Dest::Borde(Sitio::Pildora, 0.86), Que::Lanzado),
                salto(Dest::Desde(26.0, 0.0), 24.0, Llega::Nada),
            ];
            l.extend(mareado());
            l.push(Suelta);
            l
        }
        Acto::Mundo => {
            let mut l = vec![
                Sigue(5.0, Dest::Acto(Acto::Mundo), Que::Bola),
                Rato(0.65, Que::Resbala),
                salto(Dest::Piso(-55.0), 12.0, Llega::Mundo),
            ];
            l.extend(mareado());
            l.push(Suelta);
            l
        }
        Acto::Barra => vec![
            Viaja(3.4, Dest::Linea(0.52), Que::Floja),
            Rato(0.4, Que::Tambaleo),
            Viaja(0.28, Dest::Desde(0.0, 40.0), Que::CaeColgado),
            Rato(2.4, Que::Colgado),
            Asoma(Dest::Desde(0.0, -40.0), 0.9),
            Camina(Dest::Perilla),
            Sigue(2.2, Dest::Perilla, Que::Empuja),
        ],
        Acto::Titulo => {
            let n = mapa.letras.len().min(14);
            let mut l = vec![Rato(0.2, Que::PisaPrimera)];
            for i in 1..n {
                l.push(salto(Dest::Letra(i), 24.0, Llega::Letra(i as u8)));
                l.push(Rato(0.14, Que::Quieto));
            }
            l.extend([Impulso, salto(Dest::Letra(n / 2), 74.0, Llega::Ola), Rato(1.0, Que::Saluda), Suelta]);
            l
        }
        Acto::Portada => vec![
            Rato(0.1, Que::Saca),
            Rato(1.3, Que::Asomado),
            salto(Dest::Mix(1), 34.0, Llega::Disco(1)),
            Rato(1.3, Que::Asomado),
            salto(Dest::Mix(2), 34.0, Llega::Disco(2)),
            Rato(1.3, Que::Asomado),
        ],
        Acto::Cola => {
            let mut l = vec![Rato(0.5, Que::Fila0)];
            for i in 1..mapa.filas() {
                l.extend([Impulso, salto(Dest::Fila(i), 22.0, Llega::Fila(i)), Rato(0.35, Que::Feliz)]);
            }
            l.extend([Rato(2.4, Que::Sienta), Suelta]);
            l
        }
        Acto::Guardar => {
            let boton = Dest::Boton(Sitio::Guardar);
            let llega = Llega::Boton(Sitio::Guardar);
            vec![
                Impulso, salto(boton, 34.0, llega),
                Impulso, salto(boton, 48.0, llega),
                Impulso, salto(boton, 66.0, llega),
                Rato(1.4, Que::Mima),
                Suelta,
            ]
        }
        Acto::Letra => vec![Rato(6.0, Que::Canta), Rato(1.1, Que::Venia), Suelta],
        Acto::Buscador => vec![
            Sigue(3.4, Dest::Acto(Acto::Buscador), Que::Teclea),
            Rato(0.9, Que::Saluda),
            Rato(1.1, Que::Borra),
            Rato(1.3, Que::Bostezo),
            Rato(4.0, Que::Acostado),
            Sacude,
            Suelta,
        ],
        Acto::Mariposa => vec![
            Rato(5.5, Que::Caza),
            Rato(1.3, Que::Posa),
            Rato(2.6, Que::Bizco),
            Rato(1.6, Que::SeVa),
            Suelta,
        ],
        Acto::Dormir => vec![
            Rato(1.5, Que::Bostezo),
            Rato(0.9, Que::Acuesta),
            Rato(1.2, Que::Arropa),
            Sigue(1.0e9, Dest::Acto(Acto::Dormir), Que::Duerme),
        ],
        Acto::Lupa => vec![
            Rato(5.0, Que::Lupa(1.0)),
            Camina(Dest::Borde(Sitio::Pagina, 0.62)),
            Rato(4.0, Que::Lupa(1.0)),
            Rato(1.2, Que::Saluda),
            Suelta,
        ],
        Acto::Leer => vec![Rato(9.0, Que::Lee), Rato(1.3, Que::Bostezo), Rato(2.0, Que::Sienta), Suelta],
        Acto::Corazon => vec![Rato(8.0, Que::Corazonote), Rato(1.4, Que::Mima), Suelta],
        Acto::Rondar => vec![
            Camina(Dest::Borde(Sitio::Pagina, 0.85)),
            Rato(3.0, Que::Sienta),
            Camina(Dest::Borde(Sitio::Pagina, 0.4)),
            Suelta,
        ],
        Acto::Verso => vec![Rato(11.0, Que::CantaVerso), Suelta],
        Acto::Medir | Acto::Punto | Acto::Bailar | Acto::Pasear | Acto::Colgado => Vec::new(),
    }
}

struct Bicho {
    c: Cuerpo,
    act: Option<Acto>,
    ultimo: Option<Acto>,
    cola: VecDeque<Tramo>,
    curso: Option<EnCurso>,
    hasta: f64,
    fijo: bool,
    agarrado: bool,
    caida: Option<Caida>,
    raton_antes: Option<Pos2>,
    raton_quieto: f64,
    /// Fase del pulso de la música y su golpe, de 0 a 1.
    beat: f32,
    golpe: f32,
    listo: bool,
    cama: Option<Cama>,
    hoja: Hoja,
    oculto: bool,
    /// Lo que le nace hacer en la página recién abierta.
    tema: Option<Acto>,
    /// La canción y las líneas de letra ya leídas, y lo triste que es.
    leida: (String, usize),
    pena_letra: f32,
    raton_vx: f32,
}

impl Default for Bicho {
    fn default() -> Self {
        Self {
            c: Cuerpo {
                pos: Pos2::ZERO,
                ang: 0.0,
                vang: 0.0,
                sq: 0.0,
                vsq: 0.0,
                paso: 0.0,
                lean: 0.0,
                mira: 1.0,
                cara: Cara::Normal,
                cara_hasta: 0.0,
                pose: Pose::Libre,
                cuerda: None,
                ojo: Vec2::ZERO,
                ojo_hasta: 0.0,
                vx: 0.0,
                gesto: Gesto::Ninguno,
                gesto_hasta: 0.0,
                proximo: 4.0,
                motas: Vec::new(),
                bicha: None,
                escrito: None,
                reposo: 0.0,
                achis: false,
                desfase: 0.0,
                base: Pos2::ZERO,
                lado: 1.0,
                de_bicha: Pos2::ZERO,
                semilla: 0x2545_f491,
                siguiente: false,
                alma: Alma::default(),
                dormido: false,
                cobija: 0.0,
                charco: 0.0,
                fase: 0.0,
            },
            act: None,
            ultimo: None,
            cola: VecDeque::new(),
            curso: None,
            hasta: 0.0,
            fijo: false,
            agarrado: false,
            caida: None,
            raton_antes: None,
            raton_quieto: 0.0,
            beat: 0.0,
            golpe: 0.0,
            listo: false,
            cama: None,
            hoja: Hoja::Inicio,
            oculto: false,
            tema: None,
            leida: (String::new(), 0),
            pena_letra: 0.0,
            raton_vx: 0.0,
        }
    }
}

impl Bicho {
    fn ocupado(&self) -> bool {
        self.curso.is_some() || !self.cola.is_empty()
    }

    /// Deja todo como estaba antes de empezar otra cosa.
    fn limpia(&mut self) {
        self.c.suelta_cobija();
        self.c.dormido = false;
        mundo::pedir_giros(0.0, 0.0);
        self.cola.clear();
        self.curso = None;
        self.caida = None;
        self.c.bicha = None;
        self.c.escrito = None;
        self.c.ang = 0.0;
        self.c.cuerda = None;
        self.c.lean = 0.0;
        self.c.gesto = Gesto::Ninguno;
    }

    /// Ir caminando, saltando y trepando hasta el sitio, y hacer lo suyo.
    fn ir_a(&mut self, k: Acto, mapa: &Mapa) {
        let Some(o) = mapa.donde(k) else {
            return;
        };
        self.limpia();
        let (dx, dy) = (o.x - self.c.pos.x, o.y - self.c.pos.y);
        let mut l: Vec<Tramo> = if dy < -45.0 {
            vec![
                Tramo::Camina(Dest::XActo(k)),
                Tramo::Impulso,
                Tramo::Vuela(Dest::Subida(k), Some(18.0), Llega::Nada),
                Tramo::Trepa(Dest::Bajo(k)),
                Tramo::Cuelga,
                Tramo::Asoma(Dest::Acto(k), 0.75),
                Tramo::Jadea,
            ]
        } else if dy > 45.0 {
            vec![Tramo::Camina(Dest::Parte(k)), Tramo::Impulso, Tramo::Vuela(Dest::Acto(k), None, Llega::Nada), Tramo::Sacude]
        } else if dx.abs() > 60.0 {
            vec![Tramo::Camina(Dest::Acto(k))]
        } else {
            vec![Tramo::Impulso, Tramo::Vuela(Dest::Acto(k), Some(26.0), Llega::Nada)]
        };
        l.extend(acto(k, mapa));
        self.act = Some(k);
        self.fijo = false;
        self.cola = l.into();
    }

    /// Empieza una escena ahí mismo donde está.
    fn haz_aqui(&mut self, tramos: Vec<Tramo>) {
        self.curso = None;
        self.cola = tramos.into();
    }

    /// Lo que viene sintiendo, hecho escena.
    fn sentir(&self) -> Vec<Tramo> {
        match self.c.alma.emo() {
            Some(e) => escena(e),
            None if self.c.alma.ojeras > 0.3 => trasnochado(),
            None => Vec::new(),
        }
    }

    /// Le cambiaron el piso: brinca del susto y cae en lo que haya.
    fn sobresalta(&mut self, t: f64) {
        self.c.despierta(t);
        self.limpia();
        self.act = None;
        self.fijo = false;
        self.c.golpea(-6.0);
        self.c.pon_cara(Cara::Susto, t, 0.7);
        let vx = self.c.entre(-40.0, 40.0);
        self.caida = Some(Caida::nueva(vec2(vx, -260.0), self.c.pos.y));
    }

    fn cambia_hoja(&mut self, mapa: &Mapa) {
        if self.hoja == mapa.hoja {
            return;
        }
        self.hoja = mapa.hoja;
        self.tema = mapa.hoja.tema();
        if mapa.hoja == Hoja::Ajustes {
            // Ahí no estorba.
            self.limpia();
            self.act = None;
            self.agarrado = false;
            self.c.nubecita();
            self.oculto = true;
        } else if self.oculto {
            self.oculto = false;
            self.c.pos = pos2(mapa.ventana.center().x, mapa.ventana.top() + 70.0);
            self.cola = VecDeque::from([Tramo::Viaja(4.5, Dest::Piso(-60.0), Que::Paracaidas), Tramo::Rato(0.8, Que::Feliz)]);
        } else if !self.agarrado {
            self.sobresalta(mapa.t);
        }
    }

    /// Un sitio al azar donde acostarse: la barra, una caja, el disco…
    fn busca_cama(&mut self, mapa: &Mapa) {
        let k = self.c.azar();
        let mut l = vec![Cama::Piso(k), Cama::Orbe, Cama::Disco, Cama::Borde(Sitio::Pildora, k), Cama::Borde(Sitio::Pildora, k)];
        for s in [Sitio::Cancion, Sitio::Reloj, Sitio::Mixes, Sitio::Cola, Sitio::Buscar, Sitio::Mix(1), Sitio::Pagina, Sitio::LetraCaja] {
            l.push(Cama::Borde(s, k));
        }
        l.retain(|&c| mapa.en_cama(c).is_some());
        let i = (self.c.azar() * l.len() as f32) as usize % l.len();
        self.cama = Some(l[i]);
        mapa.cama.set(self.cama);
        let x = mapa.en_cama(l[i]).map_or(0.0, |p| p.x);
        let lado = if self.c.azar() < 0.5 { -1.0 } else { 1.0 };
        self.c.lado = if x < mapa.ventana.left() + 70.0 {
            -1.0
        } else if x > mapa.ventana.right() - 70.0 {
            1.0
        } else {
            lado
        };
    }

    /// Qué hacer ahora: primero el sueño, luego lo que siente, luego lo demás.
    fn decide(&mut self, mapa: &Mapa, genero: Genero, sonando: bool) {
        let u = self.c.azar();
        let emo = self.c.alma.emo();
        if mapa.de_noche() && mapa.t > self.c.alma.despierto {
            self.busca_cama(mapa);
            self.ir_a(Acto::Dormir, mapa);
            return;
        }
        let ahi = |yo: &mut Self, l: Vec<Tramo>| {
            // En el aire no se puede: primero se deja caer y ahí sí.
            if matches!(yo.act, Some(Acto::Colgado | Acto::Punto | Acto::Verso)) {
                yo.act = None;
                yo.caida = Some(Caida::nueva(Vec2::ZERO, yo.c.pos.y));
            } else {
                yo.haz_aqui(l);
            }
        };
        if let Some(e) = emo.filter(|_| u < 0.72) {
            ahi(self, escena(e));
            return;
        }
        if self.c.alma.ojeras > 0.3 && u < 0.6 {
            ahi(self, trasnochado());
            return;
        }
        if let Some(k) = self.tema.take().filter(|&k| mapa.donde(k).is_some()) {
            self.ultimo = Some(k);
            self.ir_a(k, mapa);
            return;
        }
        if !sonando {
            ahi(self, vec![Tramo::Rato(5.0, Que::Aburrido), Tramo::Rato(1.4, Que::Bostezo), Tramo::Rato(3.0, Que::Tamborilea)]);
            return;
        }
        // Lo que le quedó mal lo vuelve a intentar; si le sale, se le pasa.
        if let Some(k) = self.c.alma.fallo.filter(|&k| u < 0.6 && mapa.donde(k).is_some()) {
            self.ir_a(k, mapa);
            let sobra = acto(k, mapa).len();
            self.cola.truncate(self.cola.len() - sobra);
            self.cola.extend([Tramo::Rato(2.6, Que::Equilibrista), Tramo::Rato(2.2, Que::Triunfo), Tramo::Suelta]);
            return;
        }
        if self.c.alma.sentido() && u < 0.45 {
            ahi(self, vec![Tramo::Rato(5.0, Que::Brazos)]);
            return;
        }
        if self.c.alma.gozo > 0.6 && u < 0.3 {
            ahi(self, vec![Tramo::Impulso, Tramo::Rato(0.8, Que::Voltereta), Tramo::Rato(1.2, Que::Saluda)]);
            return;
        }
        self.otro_plan(mapa, genero);
    }

    fn otro_plan(&mut self, mapa: &Mapa, genero: Genero) {
        let gusto: &[Acto] = match genero {
            Genero::Clasica => &[Acto::Medir, Acto::Mundo],
            Genero::Triste => &[Acto::Colgado, Acto::Buscador],
            Genero::PerreoTriste => &[Acto::Bailar],
            Genero::Regueton => &[Acto::Bailar, Acto::Titulo],
            Genero::Rock => &[Acto::Bailar, Acto::Tocadiscos],
            Genero::Lofi => &[Acto::Buscador, Acto::Mariposa],
            _ => &[Acto::Bailar],
        };
        let todos: Vec<Acto> = ACTOS
            .iter()
            .chain(gusto)
            .chain(&[Acto::Tocadiscos, Acto::Mariposa, Acto::Verso, Acto::Verso])
            .copied()
            .filter(|&k| Some(k) != self.ultimo && mapa.donde(k).is_some())
            .collect();
        if todos.is_empty() {
            self.hasta = mapa.t + 3.0;
            return;
        }
        let k = todos[(self.c.azar() * todos.len() as f32) as usize % todos.len()];
        self.ultimo = Some(k);
        self.ir_a(k, mapa);
        if matches!(k, Acto::Tocadiscos | Acto::Mundo | Acto::Barra) {
            self.cola.push_back(Tramo::Rato(0.05, Que::Falla(k)));
        }
        // Con una emoción encima no se pone a jugar: llega y la vive ahí.
        if let Some(e) = self.c.alma.emo().filter(|_| k != Acto::Verso) {
            let sobra = acto(k, mapa).len();
            if sobra > 0 {
                self.cola.truncate(self.cola.len().saturating_sub(sobra));
                self.cola.extend(escena(e));
                self.cola.push_back(Tramo::Suelta);
            }
        }
    }

    /// Lo soltaron en el aire: según dónde, hace algo.
    fn dejar(&mut self, puntero: Pos2, v: Vec2, mapa: &Mapa) {
        self.agarrado = false;
        self.c.ang = 0.0;
        let zona = (v.length() < 500.0).then(|| zona(puntero, mapa)).flatten();
        if v.length() > 700.0 {
            self.c.alma.carino = (self.c.alma.carino - 0.1).max(0.0);
            self.c.alma.rabia = (self.c.alma.rabia + 0.16).min(1.0);
            self.c.alma.asusta(0.12);
        }
        let siente = self.sentir();
        match zona {
            Some(Zona::Acto(k)) => {
                let mut l = vec![Tramo::Vuela(Dest::Acto(k), Some(20.0), Llega::Nada)];
                if siente.is_empty() {
                    l.extend(acto(k, mapa));
                } else {
                    l.extend(siente);
                    l.push(Tramo::Suelta);
                }
                self.act = Some(k);
                self.cola = l.into();
            }
            Some(Zona::Siguiente) => {
                let sobre = Dest::Boton(Sitio::Siguiente);
                self.act = None;
                self.cola = VecDeque::from([
                    Tramo::Vuela(sobre, Some(18.0), Llega::Nada),
                    Tramo::Impulso,
                    Tramo::Vuela(sobre, Some(52.0), Llega::Siguiente),
                    Tramo::Rato(0.8, Que::Saluda),
                    Tramo::Suelta,
                ]);
            }
            Some(Zona::Cielo) => {
                self.act = None;
                self.cola = VecDeque::from([
                    Tramo::Viaja(6.0, Dest::Piso(-90.0), Que::Paracaidas),
                    Tramo::Rato(0.8, Que::Celebra),
                ]);
            }
            None => {
                self.act = None;
                self.caida = Some(Caida::nueva(v, self.c.pos.y));
            }
        }
    }

    fn superficies(&self, mapa: &Mapa) -> Vec<(f32, f32, f32)> {
        let sitios = [Sitio::Cancion, Sitio::Reloj, Sitio::Mixes, Sitio::Cola, Sitio::Pildora, Sitio::Buscar, Sitio::Mix(0), Sitio::Mix(1), Sitio::Mix(2), Sitio::Disco, Sitio::Pagina, Sitio::LetraCaja];
        let mut l: Vec<(f32, f32, f32)> = sitios
            .iter()
            .filter_map(|&s| mapa.rect(s))
            .map(|r| (r.left() + 8.0, r.right() - 8.0, r.top() + 1.0))
            .collect();
        l.push((mapa.ventana.left(), mapa.ventana.right(), mapa.piso()));
        l
    }

    /// Lanzado o soltado: vuela con el impulso de la mano y rebota.
    fn cae(&mut self, dt: f32, mapa: &Mapa) {
        let Some(mut c) = self.caida.take() else {
            return;
        };
        c.v += 1500.0 * dt;
        self.c.pos.x += c.vx * dt;
        let (izq, der) = (mapa.ventana.left() + 22.0, mapa.ventana.right() - 22.0);
        if self.c.pos.x < izq || self.c.pos.x > der {
            self.c.pos.x = self.c.pos.x.clamp(izq, der);
            c.vx *= -0.62;
            self.c.golpea(4.0);
        }
        self.c.ang += c.vx * dt * 0.011;
        // Como un gato: se endereza en el aire y mira el piso.
        c.t += dt;
        if c.t > 0.18 {
            let vuelta = (self.c.ang + PI).rem_euclid(TAU) - PI;
            self.c.ang = vuelta * 0.004_f32.powf(dt);
            self.c.ojo = vec2(self.c.ojo.x, 0.8);
            self.c.ojo_hasta = mapa.t + 0.2;
        }
        let antes = self.c.pos.y;
        let y = (self.c.pos.y + c.v * dt).max(mapa.ventana.top() + 30.0);
        self.c.pose = Pose::Cae;
        self.c.paso += 22.0 * dt;
        self.c.pon_cara(Cara::Susto, mapa.t, 0.1);
        // Alcanza a agarrarse del borde de una caja, y no siempre.
        if c.v > 220.0 {
            for (a, b, s) in self.superficies(mapa) {
                let x = self.c.pos.x;
                let (izq, der) = ((x - (a - 14.0)).abs() < 20.0, (x - (b + 14.0)).abs() < 20.0);
                if !(antes - 34.0 < s && y - 34.0 >= s && (izq || der)) || c.falla.contains(&s) {
                    continue;
                }
                if self.c.azar() < 0.35 {
                    c.falla.push(s);
                    continue;
                }
                let hacia = if izq { 1.0 } else { -1.0 };
                self.c.pos = pos2(if izq { a - 10.0 } else { b + 10.0 }, s + 32.0);
                self.c.ang = 0.0;
                self.c.mira = hacia;
                self.c.golpea(-5.0);
                self.c.gota();
                self.c.gota();
                self.hasta = mapa.t + 2.5;
                let mut l = vec![Tramo::Rato(1.9, Que::Agarra), Tramo::Asoma(Dest::Desde(hacia * 30.0, -32.0), 0.9), Tramo::Jadea];
                l.extend(self.sentir());
                self.cola = l.into();
                return;
            }
        }
        let piso = if c.v > 0.0 {
            self.superficies(mapa)
                .into_iter()
                .filter(|&(a, b, s)| self.c.pos.x >= a && self.c.pos.x <= b && s >= self.c.pos.y - 2.0)
                .map(|(_, _, s)| s)
                .fold(None, |m: Option<f32>, s| Some(m.map_or(s, |m| m.min(s))))
                .unwrap_or(mapa.piso())
        } else {
            f32::MAX
        };
        if y < piso {
            self.c.pos.y = y;
            self.caida = Some(c);
            return;
        }
        self.c.pos.y = piso;
        c.maximo = c.maximo.max(c.v);
        self.c.polvo(self.c.pos, (c.v / 60.0).clamp(0.0, 14.0) as usize);
        self.c.pisa(mapa, (c.v / 400.0).min(2.5));
        self.c.golpea((c.v / 90.0).min(9.0));
        let duro = c.maximo > 1050.0;
        if c.v > 300.0 && duro {
            c.v *= -0.4;
            c.vx *= 0.65;
            if c.vx.abs() > 40.0 {
                c.lado = c.vx.signum();
            }
            self.caida = Some(c);
            return;
        }
        self.c.ang = 0.0;
        self.c.pose = Pose::Libre;
        self.hasta = mapa.t + if self.tema.is_some() { 0.4 } else { 2.5 };
        self.c.lado = if self.c.pos.x > mapa.ventana.right() - 90.0 {
            -1.0
        } else if self.c.pos.x < mapa.ventana.left() + 90.0 {
            1.0
        } else {
            c.lado
        };
        let mut l = if duro {
            self.c.alma.asusta(0.18);
            mareado()
        } else if c.maximo > 560.0 && c.vx.abs() > 130.0 {
            vec![Tramo::Viaja(0.8, Dest::Desde(self.c.lado * 80.0, 0.0), Que::Rueda), Tramo::Rato(1.3, Que::Balancea)]
        } else if c.maximo > 760.0 || piso - c.y0 > 420.0 {
            self.c.base = self.c.pos;
            vec![Tramo::Rato(0.6, Que::Amortigua), Tramo::Rato(1.5, Que::Soba), Tramo::Rato(1.2, Que::Parandose), Tramo::Rato(1.0, Que::Sacudiendo)]
        } else if c.maximo > 330.0 {
            vec![Tramo::Rato(0.3, Que::Amortigua), Tramo::Rato(1.3, Que::Balancea)]
        } else {
            Vec::new()
        };
        if c.maximo > 560.0 {
            self.c.alma.frustra(0.14);
        }
        // Lo que venía sintiendo lo sigue sintiendo al caer.
        l.extend(self.sentir());
        if l.is_empty() {
            self.c.pon_cara(Cara::Feliz, mapa.t, 0.6);
        }
        self.cola = l.into();
    }

    /// Se le nota en cualquier cosa que esté haciendo, hasta volando.
    fn aura(&mut self, dt: f32) {
        if self.c.dormido {
            return;
        }
        let aire = self.agarrado || self.caida.is_some();
        let k = if aire { 9.0 } else { 1.3 };
        match self.c.alma.emo() {
            Some(Emo::Triste) if self.c.pose != Pose::Llora && self.c.azar() < dt * k => self.c.lagrima(),
            Some(Emo::Bravo) if self.c.azar() < dt * k * 0.7 => self.c.vapor(),
            Some(Emo::Miedo) if self.c.azar() < dt * 3.0 => self.c.gota(),
            _ => {}
        }
    }

    /// Un toque.
    fn tocado(&mut self, t: f64) {
        if self.c.dormido {
            self.c.despierta(t);
            self.limpia();
            self.act = None;
            self.c.golpea(-7.0);
            let mut l = vec![Tramo::Rato(0.5, Que::Brinco)];
            l.extend(trasnochado());
            self.haz_aqui(l);
            return;
        }
        let (antes, sentido) = (self.c.alma.emo(), self.c.alma.sentido());
        self.c.alma.quiere(0.13);
        let ahora = self.c.alma.emo();
        if self.caida.is_some() {
            return;
        }
        match (antes, ahora) {
            (Some(Emo::Bravo), Some(Emo::Bravo)) => self.haz_aqui(vec![Tramo::Rato(2.3, Que::Brazos)]),
            (Some(Emo::Triste), Some(Emo::Triste)) => {
                self.limpia();
                self.haz_aqui(vec![Tramo::Rato(2.6, Que::Consuelo), Tramo::Rato(1.4, Que::Seca)]);
            }
            _ if (antes.is_some() && ahora.is_none()) || (sentido && !self.c.alma.sentido()) => self.perdona(),
            _ => {
                self.c.golpea(5.0);
                self.c.pon_cara(Cara::Feliz, t, 1.0);
                self.c.corazones(self.c.pos - vec2(0.0, 20.0), 3);
            }
        }
    }

    fn perdona(&mut self) {
        self.limpia();
        self.haz_aqui(vec![Tramo::Impulso, Tramo::Vuela(Dest::Desde(0.0, 0.0), Some(46.0), Llega::Nada), Tramo::Rato(2.2, Que::Perdona)]);
    }

    /// Pasarle el mouse por encima es consentirlo.
    fn consiente(&mut self, cuanto: f32, t: f64) {
        self.c.alma.caricia += cuanto;
        if self.c.alma.caricia < 120.0 {
            return;
        }
        self.c.alma.caricia = 0.0;
        self.c.corazones(self.c.pos - vec2(0.0, 24.0), 1);
        if self.c.dormido {
            return;
        }
        let (antes, sentido) = (self.c.alma.emo(), self.c.alma.sentido());
        self.c.alma.quiere(0.08);
        if self.caida.is_none() && ((antes.is_some() && self.c.alma.emo().is_none()) || (sentido && !self.c.alma.sentido())) {
            self.perdona();
        } else {
            self.c.alma.mimado = t + 1.3;
        }
    }

    /// Cuando está quieto hace cosas de ser vivo y le pone cuidado al mouse.
    fn vive(&mut self, dt: f32, mapa: &Mapa) {
        let t = mapa.t;
        if t > self.c.gesto_hasta {
            self.c.gesto = Gesto::Ninguno;
        }
        let libre = self.c.pose == Pose::Libre && !self.ocupado() && self.caida.is_none() && !self.agarrado;
        if let Some(raton) = mapa.raton {
            let d = raton - (self.c.pos - vec2(0.0, 24.0));
            let vel = self.raton_antes.map_or(0.0, |a| (raton - a).length() / dt.max(0.001));
            if vel > 25.0 {
                self.raton_quieto = t;
            }
            if libre && d.length() < 260.0 {
                self.c.ojo = vec2((d.x / 55.0).clamp(-1.0, 1.0), (d.y / 70.0).clamp(-0.6, 0.8));
                self.c.ojo_hasta = t + 0.4;
            }
            if libre && d.length() < 55.0 && vel > 700.0 && t > self.c.proximo - 2.0 {
                self.c.golpea(-7.0);
                self.c.pon_cara(Cara::Susto, t, 0.6);
                self.c.proximo = t + 3.0;
            } else if libre && d.length() < 95.0 && t - self.raton_quieto > 0.7 && self.c.gesto == Gesto::Ninguno {
                self.c.gesto = Gesto::Saluda;
                self.c.gesto_hasta = t + 1.4;
                self.raton_quieto = t + 4.0;
                self.c.pon_cara(Cara::Feliz, t, 1.4);
            }
        }
        self.raton_antes = mapa.raton;
        if libre && t > self.c.proximo {
            let g = [Gesto::Estira, Gesto::Bostezo, Gesto::Estornudo, Gesto::Mira, Gesto::Rasca, Gesto::Saluda];
            self.c.gesto = g[(self.c.azar() * 6.0) as usize % 6];
            self.c.gesto_hasta = t + if self.c.gesto == Gesto::Estornudo { 1.1 } else { 1.6 };
            self.c.proximo = t + f64::from(self.c.entre(3.5, 7.0));
        }
        if !libre {
            self.c.gesto = Gesto::Ninguno;
        }
        match self.c.gesto {
            Gesto::Estornudo => {
                let q = 1.0 - ((self.c.gesto_hasta - t) / 1.1) as f32;
                if q < 0.6 {
                    self.c.sq = -0.14 * q / 0.6;
                    self.c.pon_cara(Cara::Esfuerzo, t, 0.1);
                } else if !self.c.achis {
                    self.c.achis = true;
                    self.c.golpea(7.0);
                    for _ in 0..8 {
                        let v = vec2(self.c.entre(-90.0, 90.0), self.c.entre(-40.0, 10.0));
                        self.c.mota(self.c.pos - vec2(0.0, 24.0), v, 120.0, 0.45, Color32::from_rgb(0xdf, 0xf0, 0xff), 3.0, Forma::Cuadro);
                    }
                }
            }
            Gesto::Estira => self.c.pon_cara(Cara::Feliz, t, 0.1),
            Gesto::Bostezo => self.c.pon_cara(Cara::Bostezo, t, 0.1),
            Gesto::Mira => {
                self.c.ojo = vec2(if (t * 4.0).sin() > 0.0 { 1.0 } else { -1.0 }, 0.0);
                self.c.ojo_hasta = t + 0.2;
            }
            _ => {}
        }
        if self.c.gesto != Gesto::Estornudo {
            self.c.achis = false;
        }
    }

    fn mover(&mut self, dt: f32, mapa: &Mapa, genero: Genero, sonando: bool) {
        let t = mapa.t;
        // Resorte del cuerpo y partículas.
        self.c.vsq += (-230.0 * self.c.sq - 13.0 * self.c.vsq) * dt;
        self.c.sq = (self.c.sq + self.c.vsq * dt).clamp(-0.35, 0.45);
        self.c.motas.retain_mut(|m| {
            m.vida -= dt;
            m.v.y += m.g * dt;
            m.pos += m.v * dt;
            m.vida > 0.0
        });
        if t > self.c.cara_hasta {
            self.c.cara = self.c.alma.tinte(Cara::Normal);
        }
        self.c.charco = (self.c.charco - dt * 0.12).max(0.0);
        self.cambia_hoja(mapa);
        if self.oculto {
            return;
        }
        let triste = matches!(genero, Genero::Triste | Genero::PerreoTriste);
        let pena = if sonando { mapa.pena.max(if triste { 0.62 } else { 0.0 }) } else { 0.0 };
        self.c.alma.pasa(dt, pena, self.c.dormido, mapa.de_noche());
        self.aura(dt);
        if t < self.c.alma.mimado && !self.agarrado {
            self.c.pon_cara(Cara::Feliz, t, 0.2);
        }
        if self.c.dormido && (mapa.donde(Acto::Dormir).is_none() || !mapa.de_noche()) {
            // Amaneció, o ya no está aquello donde dormía.
            if mapa.de_noche() {
                self.sobresalta(t);
            } else {
                self.limpia();
                self.act = None;
                self.c.pose = Pose::Libre;
                self.caida = Some(Caida::nueva(Vec2::ZERO, self.c.pos.y));
            }
        }
        if t > self.c.ojo_hasta {
            let x = [-0.7, 0.0, 0.0, 0.7][(self.c.azar() * 4.0) as usize % 4];
            self.c.ojo = vec2(x, 0.0);
            self.c.ojo_hasta = t + f64::from(self.c.entre(0.8, 2.6));
        }
        self.vive(dt, mapa);
        if self.agarrado {
            self.c.pose = Pose::Agarrado;
            self.c.paso += 13.0 * dt;
            self.c.vang += (-70.0 * self.c.ang.sin() - 5.0 * self.c.vang + self.c.vx * 0.02) * dt;
            self.c.ang += self.c.vang * dt;
            self.c.vx *= 0.02_f32.powf(dt);
            return;
        }
        if self.caida.is_some() {
            self.cae(dt, mapa);
            return;
        }
        if self.curso.is_none()
            && let Some(tramo) = self.cola.pop_front()
        {
            let a = self.c.pos;
            let dur = self.c.duracion(tramo, a, mapa);
            self.c.empieza(tramo, mapa);
            self.curso = Some(EnCurso { tramo, a, p: 0.0, dur, resbala: -1, ultimo: -1 });
        }
        if let Some(mut curso) = self.curso.take() {
            curso.p = (curso.p + dt / curso.dur.max(0.01)).min(1.0);
            self.c.paso(&mut curso, mapa, dt);
            if curso.p < 1.0 {
                self.curso = Some(curso);
                return;
            }
            self.c.termina(curso.tramo, mapa);
            if matches!(curso.tramo, Tramo::Suelta) {
                self.act = None;
            }
            if self.cola.is_empty() {
                self.c.cuerda = None;
                self.c.pose = Pose::Libre;
                self.c.lean = 0.0;
                self.c.ang = 0.0;
                let reposo = self.act.map_or(if self.c.reposo > 0.0 { self.c.reposo } else { 1.2 }, Acto::reposo);
                self.hasta = t + f64::from(reposo);
                self.c.reposo = 0.0;
                self.c.pon_cara(Cara::Feliz, t, 0.8);
            }
            return;
        }
        self.c.pose = Pose::Libre;
        self.c.lean *= 0.01_f32.powf(dt);
        self.c.ang *= 0.001_f32.powf(dt);
        if self.fijo {
            return;
        }
        if let Some(k) = self.act {
            let donde = match k {
                Acto::Barra => mapa.linea(mapa.avance),
                Acto::Portada => mapa.sobre_mix(2),
                _ => mapa.donde(k),
            };
            if let Some(o) = donde {
                self.c.pos = o;
            } else {
                // Cambió la página y se quedó sin piso.
                self.act = None;
                self.caida = Some(Caida::nueva(Vec2::ZERO, self.c.pos.y));
                return;
            }
        }
        if t > self.hasta {
            self.decide(mapa, genero, sonando);
        }
    }
}

enum Zona {
    Acto(Acto),
    Siguiente,
    Cielo,
}

fn zona(p: Pos2, mapa: &Mapa) -> Option<Zona> {
    let cerca = |s: Sitio, d: f32| mapa.rect(s).is_some_and(|r| r.center().distance(p) < d);
    let en = |s: Sitio, m: f32| mapa.rect(s).is_some_and(|r| r.expand(m).contains(p));
    let k = if mapa.rect(Sitio::Disco).is_some_and(|r| r.center().distance(p) < r.width() / 2.0 + 10.0) {
        Acto::Tocadiscos
    } else if en(Sitio::Guardar, 7.0) {
        Acto::Guardar
    } else if en(Sitio::Letra, 7.0) {
        Acto::Letra
    } else if en(Sitio::Titulo, 8.0) && !mapa.letras.is_empty() {
        Acto::Titulo
    } else if cerca(Sitio::Orbe, 54.0) {
        Acto::Mundo
    } else if en(Sitio::Siguiente, 5.0) {
        return Some(Zona::Siguiente);
    } else if mapa.rect(Sitio::Barra).is_some_and(|r| p.x > r.left() - 6.0 && p.x < r.right() + 6.0 && (p.y - r.center().y).abs() < 24.0) {
        Acto::Barra
    } else if en(Sitio::Pildora, 4.0) {
        Acto::Bailar
    } else if en(Sitio::Buscar, 10.0) {
        Acto::Buscador
    } else if (0..3).any(|i| en(Sitio::Mix(i), 4.0)) {
        Acto::Portada
    } else if en(Sitio::Cola, 0.0) {
        Acto::Cola
    } else if cerca(Sitio::Punto, 30.0) {
        Acto::Punto
    } else if en(Sitio::Reloj, 0.0) {
        Acto::Medir
    } else {
        return (p.y < mapa.ventana.top() + 80.0).then_some(Zona::Cielo);
    };
    mapa.donde(k).map(|_| Zona::Acto(k))
}

// --- El dibujo ---------------------------------------------------------------

/// Cuadritos sueltos que comparten la posición, el giro y el aplaste.
struct Pincel {
    malla: egui::Mesh,
    origen: Pos2,
    sen: f32,
    cos: f32,
    ancho: f32,
    alto: f32,
    bx: f32,
}

impl Pincel {
    fn punto(&self, x: f32, y: f32) -> Pos2 {
        let (x, y) = ((x + self.bx) * U * self.ancho, y * U * self.alto);
        self.origen + vec2(x * self.cos - y * self.sen, x * self.sen + y * self.cos)
    }

    fn q(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color32) {
        let n = self.malla.vertices.len() as u32;
        for p in [self.punto(x, y), self.punto(x + w, y), self.punto(x + w, y + h), self.punto(x, y + h)] {
            self.malla.colored_vertex(p, color);
        }
        self.malla.add_triangle(n, n + 1, n + 2);
        self.malla.add_triangle(n, n + 2, n + 3);
    }

    fn marco(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color32) {
        let g = 0.45;
        self.q(x, y, w, g, color);
        self.q(x, y + h - g, w, g, color);
        self.q(x, y, g, h, color);
        self.q(x + w - g, y, g, h, color);
    }
}

fn mezcla(a: Color32, b: Color32, k: f32) -> Color32 {
    let m = |a: u8, b: u8| lerp(f32::from(a), f32::from(b), k.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn corazon(p: &Painter, c: Pos2, t: f32, color: Color32) {
    let r = t * 0.28;
    p.circle_filled(c + vec2(-r * 0.9, -r * 0.4), r, color);
    p.circle_filled(c + vec2(r * 0.9, -r * 0.4), r, color);
    p.add(Shape::convex_polygon(vec![c + vec2(-r * 1.85, 0.0), c + vec2(r * 1.85, 0.0), c + vec2(0.0, r * 2.2)], color, Stroke::NONE));
}

fn nota(p: &Painter, c: Pos2, t: f32, color: Color32) {
    let r = t * 0.22;
    p.circle_filled(c, r, color);
    let punta = c + vec2(r * 0.8, -t * 0.85);
    p.line_segment([c + vec2(r * 0.8, 0.0), punta], Stroke::new(1.5, color));
    p.line_segment([punta, punta + vec2(t * 0.35, t * 0.25)], Stroke::new(2.0, color));
}

fn destello(p: &Painter, c: Pos2, r: f32, color: Color32) {
    for (a, b) in [(vec2(r, 0.0), vec2(0.0, r * 0.3)), (vec2(0.0, r), vec2(r * 0.3, 0.0))] {
        p.add(Shape::convex_polygon(vec![c - a, c - b, c + a, c + b], color, Stroke::NONE));
    }
}

fn pinta_motas(p: &Painter, motas: &[Mota]) {
    for m in motas {
        let color = m.color.gamma_multiply((m.vida * 2.2).min(1.0));
        match m.forma {
            Forma::Cuadro => {
                p.rect_filled(Rect::from_min_size(m.pos, vec2(m.tam, m.tam)), 0.0, color);
            }
            Forma::Corazon => corazon(p, m.pos, m.tam, color),
            Forma::Nota => nota(p, m.pos, m.tam, color),
        }
    }
}

fn dibuja(p: &Painter, yo: &Bicho, mapa: &Mapa, genero: Genero, sonando: bool) {
    let c = &yo.c;
    let t = mapa.t as f32;
    let pose = c.pose;
    let libre = pose == Pose::Libre;
    let k = yo.act;
    let ge = if libre { c.gesto } else { Gesto::Ninguno };
    let dormido = c.dormido || c.cara == Cara::Sueno;
    let emo = c.alma.emo();
    let sube = pose == Pose::Trepa || pose == Pose::Cuelga;
    let baila = libre && ge == Gesto::Ninguno && sonando && !yo.ocupado() && (matches!(k, None | Some(Acto::Bailar)) || yo.fijo);
    let triste = emo == Some(Emo::Triste);
    let golpe = yo.golpe;
    let s = (yo.beat * PI).sin();
    let s2 = (yo.beat * TAU).sin().abs();

    let (mut bx, mut baja, mut salto, mut ai, mut ad, mut inc) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    if baila {
        match genero {
            Genero::Regueton => { bx = s * 2.6; baja = s2 * 2.0; ai = golpe * 3.0; ad = (1.0 - golpe) * 3.0; }
            Genero::PerreoTriste => { bx = s * 1.6; baja = s2 * 1.4; }
            Genero::Triste => { bx = t.sin() * 0.6; baja = 1.2; }
            Genero::Rock => { inc = golpe * 0.34; baja = golpe * 1.3; ad = (yo.beat * TAU * 2.0).sin() * 1.5; }
            Genero::Salsa => { bx = (yo.beat * TAU).sin() * 3.0; ai = 2.0 + s * 1.5; ad = ai; }
            Genero::Corrido => { bx = s * 2.2; salto = golpe * 1.6; inc = s * 0.13; }
            Genero::Vallenato => { bx = s * 1.8; salto = golpe; }
            Genero::Electro => { salto = golpe * 5.0; ai = golpe * 4.0; ad = ai; }
            Genero::Pop => { salto = s.abs() * 5.0; ai = s.abs() * 3.0; ad = ai; }
            Genero::Rap => { inc = golpe * 0.18 - 0.07; ad = golpe * 3.0; }
            Genero::Clasica | Genero::Lofi => baja = golpe * 0.7,
        }
    } else if libre {
        baja = (t * 2.2).sin() * 0.25;
    }
    if matches!(pose, Pose::Camina | Pose::Tambalea) {
        salto = c.paso.sin().abs() * 0.7;
    }

    if c.charco > 0.02 {
        p.add(egui::epaint::EllipseShape::filled(c.pos + vec2(0.0, 2.0), vec2(10.0 + c.charco * 24.0, 2.0 + c.charco * 3.0), rgb(0xa9d8f7).gamma_multiply(0.6)));
    }
    if let Some(cuerda) = c.cuerda {
        let medio = pos2(cuerda.x + (t * 5.0).sin() * 4.0, (cuerda.y + c.pos.y) / 2.0);
        p.add(Shape::line(vec![cuerda, medio, c.pos - vec2(0.0, 26.0)], Stroke::new(2.0, rgb(0xe8d9b8))));
        p.circle_filled(cuerda, 4.0, rgb(0xd8a86a));
    }
    if libre && k == Some(Acto::Colgado) {
        p.line_segment([c.pos - vec2(0.0, 66.0), c.pos - vec2(0.0, 36.0)], Stroke::new(2.0, rgb(0xe8d9b8)));
    }
    if libre && k != Some(Acto::Colgado) && !yo.ocupado() {
        p.add(egui::epaint::EllipseShape::filled(c.pos + vec2(0.0, 1.0), vec2(17.0 - salto * 1.5, 3.5), Color32::from_black_alpha(110)));
    }

    let angulo = c.ang + inc + c.lean;
    let (sen, cos) = angulo.sin_cos();
    let mut d = Pincel {
        malla: egui::Mesh::default(),
        origen: c.pos - vec2(0.0, salto * U),
        sen,
        cos,
        ancho: 1.0 + c.sq,
        alto: 1.0 - c.sq,
        bx,
    };

    // Acostado: de qué lado queda la cabeza, y la almohada por detrás.
    let hacia = if c.ang > 0.0 { -1.0 } else { 1.0 };
    if c.dormido {
        d.q(if hacia > 0.0 { -5.6 } else { 2.2 }, -14.2, 3.4, 8.0, rgb(0xf4eee2));
        d.q(if hacia > 0.0 { -5.6 } else { 4.8 }, -14.2, 0.8, 8.0, rgb(0xd9cfbd));
    }

    // Patas.
    let anda = matches!(pose, Pose::Tirado | Pose::Apoya | Pose::Camina | Pose::Trepa | Pose::Cuelga | Pose::Agarrado | Pose::Cae | Pose::Asoma | Pose::Equilibrio | Pose::Tambalea | Pose::Vuela | Pose::Gira | Pose::Empuja | Pose::Paracaidas | Pose::Lupa | Pose::Berrinche);
    let fase = if libre { t * 9.0 } else { c.paso };
    let a1 = if anda { fase.sin().max(0.0) * 1.3 } else { 0.0 };
    let a2 = if anda { (-fase.sin()).max(0.0) * 1.3 } else { 0.0 };
    let z = if matches!(pose, Pose::Camina | Pose::Tambalea) { fase.cos() * 0.9 * c.mira } else { 0.0 };
    let pata = rgb(0x6d8752);
    if matches!(pose, Pose::Sentado | Pose::Soba | Pose::Llora | Pose::Seca | Pose::Lee) {
        let m = (t * 2.5).sin() * 0.5;
        d.q(-4.0, -2.0, 2.0, 1.0, pata);
        d.q(2.0, -2.0, 2.0, 1.0, pata);
        d.q(-4.0 + m, -1.0, 1.0, 3.0, pata);
        d.q(3.0 - m, -1.0, 1.0, 3.0, pata);
    } else if pose == Pose::Aire {
        d.q(-3.5, -2.6, 2.0, 1.6, pata);
        d.q(1.5, -2.6, 2.0, 1.6, pata);
    } else {
        d.q(-3.5 + z, -2.0 - a1, 2.0, 2.0, pata);
        d.q(1.5 - z, -2.0 - a2, 2.0, 2.0, pata);
    }
    let y0 = -10.0 + baja.min(1.6);

    // Brazos.
    let (mut by1, mut by2, mut bx1, mut bx2, mut bw) = (y0 + 4.0 - ai, y0 + 4.0 - ad, -7.0, 5.0, 2.0);
    let onda = |v: f32| (t * v).sin();
    match pose {
        Pose::Trepa | Pose::Cuelga => { by1 = y0 - 2.4 + fase.sin().max(0.0) * 3.0; by2 = y0 - 2.4 + (-fase.sin()).max(0.0) * 3.0; bx1 = -6.0; bx2 = 4.0; }
        Pose::Asoma => { by1 = y0 + 7.0; by2 = by1; }
        Pose::Impulso => { by1 = y0 + 6.0; by2 = by1; }
        Pose::Aire => { by1 = y0 + 0.5; by2 = by1; }
        Pose::Cae | Pose::Agarrado | Pose::Vuela | Pose::Gira => { by1 = y0 + 1.0 + onda(16.0) * 2.5; by2 = y0 + 1.0 - onda(16.0) * 2.5; }
        Pose::Camina | Pose::Tambalea => { bx1 -= z * 0.7; bx2 += z * 0.7; }
        Pose::Jadea => { by1 = y0 + 6.0; by2 = y0 + 1.0 + onda(9.0); }
        Pose::Equilibrio => { bw = 4.0; bx1 = -9.0; bx2 = 5.0; by1 = y0 + 2.5 + onda(9.0) * 1.8; by2 = y0 + 2.5 - onda(9.0) * 1.8; }
        Pose::Abraza => { bx1 = 3.0; bx2 = 5.5; bw = 3.0; by1 = y0 + 1.0; by2 = y0 + 4.5; }
        Pose::Empuja => { bx1 = 4.0; bx2 = 5.0; bw = 3.0; by1 = y0 + 2.5; by2 = y0 + 5.0; }
        Pose::Paracaidas => { by1 = y0 + 1.0; by2 = by1; bx1 = -6.6; bx2 = 4.6; }
        Pose::Estira => { by1 = y0 - 2.6; by2 = by1; bx1 = -6.0; bx2 = 4.0; }
        Pose::Tirado => { by1 = y0 + 2.5; by2 = y0 + 5.0; bx1 = -7.6; bx2 = 5.6; }
        Pose::Apoya => { by1 = y0 + 6.6; by2 = by1; bx1 = -6.6; bx2 = 4.6; }
        Pose::Soba => { bx2 = 2.4; by2 = y0 - 1.2 + onda(9.0) * 0.8; by1 = y0 + 6.0; }
        Pose::Parandose => { by1 = y0 + 6.4; by2 = by1; bx1 = -6.4; bx2 = 4.4; }
        Pose::Sacudiendo => { by1 = y0 + 5.0 + onda(30.0) * 1.6; by2 = y0 + 5.0 - onda(30.0) * 1.6; }
        Pose::Canta => { bx2 = 2.2; by2 = y0 + 5.0; by1 = y0 + 2.0 - s.abs() * 3.0; }
        Pose::Teclea => { by1 = y0 + 6.0 + onda(22.0).max(0.0) * 1.8; by2 = y0 + 6.0 + (-onda(22.0)).max(0.0) * 1.8; }
        Pose::Saluda => { by2 = y0 - 1.6 + onda(13.0) * 1.2; bx2 = 5.4 + onda(13.0) * 0.8; }
        Pose::Llora => { let m = onda(8.0) * 0.6; bx1 = -4.4; bx2 = 2.4; by1 = y0 + 2.4 + m; by2 = y0 + 2.4 - m; }
        Pose::Seca => { bx1 = -6.0; by1 = y0 + 6.0; bx2 = -1.0 + onda(9.0) * 2.6; by2 = y0 + 2.6; }
        Pose::Berrinche => { by1 = y0 - 1.5 + onda(18.0) * 3.0; by2 = y0 - 1.5 - onda(18.0) * 3.0; bx1 = -6.6; bx2 = 4.6; }
        Pose::Palma => { bx2 = -2.4; by2 = y0 + 2.6; bw = 3.4; by1 = y0 + 5.0; bx1 = -6.6; }
        Pose::Patada => { by1 = y0 + 3.0; by2 = by1; bx1 = -7.6; bx2 = 5.6; }
        Pose::Tapado => { bx1 = -4.0; bx2 = 1.0; bw = 3.0; by1 = y0 + 2.8; by2 = by1; }
        Pose::AsomaOjo => { bx1 = -4.0; bw = 3.0; by1 = y0 + 2.8; bx2 = 2.6; by2 = y0 + 5.4; }
        Pose::Lupa => if c.mira > 0.0 { bx2 = 5.4; by2 = y0 + 3.0; } else { bx1 = -7.4; by1 = y0 + 3.0; },
        Pose::Lee => { bx1 = -5.4; bx2 = 3.4; by1 = y0 + 6.4; by2 = by1; }
        Pose::Corazonote => { by1 = y0 - 2.0; by2 = by1; bx1 = -5.6; bx2 = 3.6; }
        _ => match ge {
            Gesto::Estira => { by1 = y0 - 2.6; by2 = by1; bx1 = -6.0; bx2 = 4.0; }
            Gesto::Saluda => { by2 = y0 - 1.6 + onda(13.0) * 1.2; bx2 = 5.4 + onda(13.0) * 0.8; }
            Gesto::Rasca => { bx2 = 2.6; by2 = y0 - 1.0 + onda(24.0) * 0.6; }
            Gesto::Bostezo => { bx2 = 1.6; by2 = y0 + 5.0; }
            _ => if libre && k == Some(Acto::Colgado) { by1 = y0 - 2.0; by2 = by1; },
        },
    }
    let brazo = rgb(0x86a366);
    let delante = matches!(pose, Pose::Abraza | Pose::Empuja);
    // Dormido no se le ve el brazo de abajo.
    if !delante && !(c.dormido && hacia > 0.0) {
        d.q(bx1, by1, bw, 2.0, brazo);
    }
    if !(c.dormido && hacia < 0.0) {
        d.q(bx2, by2, bw, 2.0, brazo);
    }

    // Cuerpo.
    // La rabia lo pone rojo, el miedo pálido y la pena azuloso.
    let tono = |base: u32, rojo: u32| {
        let color = mezcla(rgb(base), rgb(rojo), c.alma.ira() * 0.75);
        mezcla(mezcla(color, rgb(0xc4d6de), c.alma.miedo * 0.55), rgb(0x7a96aa), c.alma.pena * 0.28)
    };
    d.q(-4.0, y0, 8.0, 1.0, tono(0xaac985, 0xe88468));
    d.q(-5.0, y0 + 1.0, 10.0, 6.0, tono(0x9dbb7a, 0xd86852));
    d.q(-5.0, y0 + 6.0, 10.0, 1.0, tono(0x86a366, 0xba5442));
    d.q(-4.0, y0 + 7.0, 8.0, 1.0, tono(0x7f9d60, 0xac4c3c));
    d.q(-3.6, y0 + 1.2, 1.4, 1.4, rgb(0xc9e0a8));
    if delante {
        d.q(bx1, by1, bw, 2.0, brazo);
    }

    // El brote; en paracaídas gira como hélice.
    let (hoja1, hoja2) = (rgb(0xb5d190), rgb(0x8fae6c));
    if pose == Pose::Paracaidas {
        let w = 2.0 + (t * 19.0).cos().abs() * 9.0;
        d.q(-0.5, y0 - 4.0, 1.0, 4.0, pata);
        d.q(-w, y0 - 5.0, w, 1.4, hoja1);
        d.q(0.0, y0 - 5.0, w, 1.4, hoja2);
    } else {
        let cae = if triste { 1.0 } else { 0.0 };
        let v = c.sq * 5.0 - c.lean * 3.0 + (t * 2.6).sin() * 0.18;
        d.q(-0.5, y0 - 2.0, 1.0, 2.0, pata);
        d.q(-3.0 + v * 0.5, y0 - 3.0 + cae * 1.6 - v * 0.6, 3.0, 1.2, hoja1);
        d.q(0.3 + v * 0.5, y0 - 3.6 + cae * 2.2 + v * 0.6, 3.0, 1.2, hoja2);
    }

    // La cara.
    let ey = y0 + 3.0;
    let o = if matches!(pose, Pose::Camina | Pose::Aire) { c.mira * 0.8 } else { c.ojo.x * 0.8 };
    let oy = c.ojo.y * 0.7;
    let n = rgb(0x1d2618);
    let boca = rgb(0x2c1c16);
    let blanco = rgb(0xf4eee2);
    let parp = (t % 3.7) < 0.13 || (t % 8.3) < 0.1;
    let feliz_ojos = |d: &mut Pincel| {
        for x0 in [-3.2, 1.2] {
            d.q(x0, ey + 1.0, 0.7, 0.6, n);
            d.q(x0 + 0.7, ey + 0.4, 0.7, 0.6, n);
            d.q(x0 + 1.4, ey + 1.0, 0.7, 0.6, n);
        }
    };
    let cerrados = |d: &mut Pincel, y: f32| {
        d.q(-3.0, ey + y, 1.8, 0.5, n);
        d.q(1.2, ey + y, 1.8, 0.5, n);
    };
    let cara = c.cara;
    if cara == Cara::Bravo {
        for (x0, lado) in [(-3.6, 1.0), (1.4, -1.0)] {
            for i in 0..3 {
                let i = i as f32;
                d.q(x0 + i * 0.75, ey - 1.1 + if lado > 0.0 { i } else { 2.0 - i } * 0.5, 0.8, 0.7, n);
            }
            d.q(x0 + 0.7, ey + 0.5, 1.2, 1.4, n);
        }
        d.q(-1.4, ey + 3.2, 2.8, 0.6, n);
        d.q(-1.9, ey + 3.7, 0.6, 0.6, n);
        d.q(1.3, ey + 3.7, 0.6, 0.6, n);
    } else if cara == Cara::Frustrado {
        for (x0, lado) in [(-3.6, 1.0), (1.4, -1.0)] {
            for i in 0..3 {
                let i = i as f32;
                d.q(x0 + i * 0.75, ey - 0.7 + if lado > 0.0 { i } else { 2.0 - i } * 0.35, 0.8, 0.65, n);
            }
            d.q(x0 + 0.4, ey + 0.9, 1.7, 0.8, n);
        }
        for i in 0..4 {
            d.q(-1.7 + i as f32 * 0.85, ey + 3.0 + (i % 2) as f32 * 0.55, 0.9, 0.55, n);
        }
    } else if cara == Cara::Miedo {
        for x0 in [-3.2, 1.2] {
            d.q(x0, ey - 0.6, 2.0, 2.4, Color32::WHITE);
            d.q(x0 + 0.65 + (t * 31.0).sin() * 0.15, ey + 0.3, 0.7, 0.8, n);
        }
        d.q(-3.4, ey - 1.7, 1.6, 0.5, n);
        d.q(1.8, ey - 1.7, 1.6, 0.5, n);
        for i in 0..4 {
            d.q(-1.7 + i as f32 * 0.85, ey + 3.0 + ((i + (t * 9.0) as i32) % 2) as f32 * 0.45, 0.9, 0.5, n);
        }
    } else if cara == Cara::Llanto {
        for (x0, desfase) in [(-3.2, 0.0), (1.2, 0.5)] {
            d.q(x0, ey + 0.4, 0.7, 0.6, n);
            d.q(x0 + 0.7, ey + 1.0, 0.7, 0.6, n);
            d.q(x0 + 1.4, ey + 0.4, 0.7, 0.6, n);
            let l = (t * 1.6 + desfase) % 1.0;
            d.q(x0 + 0.5, ey + 1.6, 0.9, 2.6, rgb(0xa9d8f7).gamma_multiply(0.8));
            d.q(x0 + 0.4, ey + 1.8 + l * 3.0, 1.1, 1.1, rgb(0xd4ecfb));
        }
        d.q(-3.6, ey - 0.9, 1.6, 0.6, n);
        d.q(2.0, ey - 0.9, 1.6, 0.6, n);
        d.q(-1.0, ey + 2.6, 2.0, 1.1 + (t * 6.0).sin().abs() * 0.9, boca);
    } else if cara == Cara::Triste {
        for x0 in [-2.7, 1.5] {
            d.q(x0, ey + 0.5, 1.2, 1.7, n);
            d.q(x0, ey + 0.6, 0.5, 0.5, Color32::WHITE);
        }
        d.q(-3.5, ey - 0.7, 1.6, 0.6, n);
        d.q(1.9, ey - 0.7, 1.6, 0.6, n);
        d.q(-1.1, ey + 3.2, 2.2, 0.5, n);
        d.q(-1.6, ey + 3.7, 0.6, 0.6, n);
        d.q(1.0, ey + 3.7, 0.6, 0.6, n);
        d.q(-2.5, ey + 2.2 + (t * 0.8) % 1.0 * 3.0, 0.8, 1.1, rgb(0xa9d8f7));
    } else if cara == Cara::Ojeras {
        let cab = 0.35 * (t * 1.3).sin();
        for x0 in [-3.0, 1.2] {
            d.q(x0 + 0.2, ey + 0.9 + cab * 0.3, 1.4, 1.1, n);
            d.q(x0 - 0.2, ey - 0.1, 2.3, 1.1 + cab * 0.4, rgb(0x8aa968));
            d.q(x0 - 0.2, ey + 0.9 + cab * 0.4, 2.3, 0.35, rgb(0x5d7446));
            d.q(x0 - 0.2, ey + 2.2, 2.3, 0.55, rgb(0x6b5a8a));
            d.q(x0 + 0.2, ey + 2.8, 1.5, 0.4, rgb(0x6b5a8a).gamma_multiply(0.5));
        }
        d.q(-1.1, ey + 3.6, 2.2, 0.5, n);
    } else if cara == Cara::Cerrados {
        cerrados(&mut d, 0.8);
        d.q(-0.8, ey + 3.0, 1.6, 0.9, boca);
    } else if cara == Cara::Tuerto {
        d.q(-3.0, ey + 0.8, 1.8, 0.5, n);
        d.q(1.5, ey + 0.2, 1.2, 1.6, n);
        d.q(-1.0, ey + 3.2, 2.0, 0.5, n);
    } else if cara == Cara::Canta {
        feliz_ojos(&mut d);
        d.q(-1.1, ey + 2.5, 2.2, 0.8 + s2 * 1.8, boca);
    } else if dormido {
        cerrados(&mut d, 0.6);
        d.q(-0.5, ey + 3.0, 1.0, 0.5, n);
    } else if cara == Cara::Bostezo {
        cerrados(&mut d, 0.6);
        d.q(-1.2, ey + 2.2, 2.4, 2.4, boca);
        d.q(-0.6, ey + 3.8, 1.2, 0.6, rgb(0xe27062));
    } else if cara == Cara::Bizco {
        d.q(-2.7, ey, 1.6, 2.0, Color32::WHITE);
        d.q(1.1, ey, 1.6, 2.0, Color32::WHITE);
        d.q(-2.0, ey, 0.9, 1.0, n);
        d.q(1.1, ey, 0.9, 1.0, n);
        d.q(-1.0, ey + 3.0, 2.0, 0.6, n);
    } else if cara == Cara::Esfuerzo {
        for (x0, lado) in [(-3.2, 1.0), (1.6, -1.0)] {
            let dentro = if lado > 0.0 { 0.0 } else { 1.0 };
            d.q(x0 + dentro, ey, 0.7, 0.6, n);
            d.q(x0 + if lado > 0.0 { 0.7 } else { 0.3 }, ey + 0.6, 0.7, 0.6, n);
            d.q(x0 + dentro, ey + 1.2, 0.7, 0.6, n);
        }
        d.q(-1.6, ey + 2.8, 3.2, 1.2, boca);
        d.q(-1.4, ey + 3.0, 2.8, 0.5, blanco);
    } else if cara == Cara::Mareo {
        for x0 in [-3.0, 1.2] {
            for i in 0..3 {
                let i = i as f32 * 0.6;
                d.q(x0 + i, ey + i, 0.6, 0.6, n);
                d.q(x0 + 1.2 - i, ey + i, 0.6, 0.6, n);
            }
        }
        d.q(-1.2, ey + 3.0, 0.8, 0.5, n);
        d.q(-0.4, ey + 3.5, 0.8, 0.5, n);
        d.q(0.4, ey + 3.0, 0.8, 0.5, n);
    } else if cara == Cara::Susto || (cara == Cara::Normal && matches!(pose, Pose::Agarrado | Pose::Cae)) {
        d.q(-3.0, ey - 0.4, 1.8, 2.0, Color32::WHITE);
        d.q(1.2, ey - 0.4, 1.8, 2.0, Color32::WHITE);
        d.q(-2.6, ey, 1.0, 1.0, n);
        d.q(1.6, ey, 1.0, 1.0, n);
        d.q(-0.8, ey + 2.4, 1.6, 1.4, boca);
    } else if cara == Cara::Cansado {
        d.q(-2.9, ey + 0.8, 1.6, 0.7, n);
        d.q(1.3, ey + 0.8, 1.6, 0.7, n);
        d.q(-1.2, ey + 2.6, 2.4, 1.5, boca);
        d.q(-0.6, ey + 3.6, 1.2, 0.8, rgb(0xe27062));
    } else if cara == Cara::Feliz {
        feliz_ojos(&mut d);
        d.q(-1.4, ey + 2.8, 2.8, 1.1, boca);
    } else {
        let h = if parp { 0.4 } else { 2.0 };
        d.q(-2.7 + o, ey + oy, 1.2, h, n);
        d.q(1.5 + o, ey + oy, 1.2, h, n);
        if !parp {
            d.q(-2.7 + o, ey + oy, 0.45, 0.5, Color32::WHITE);
            d.q(1.5 + o, ey + oy, 0.45, 0.5, Color32::WHITE);
        }
        if genero == Genero::Rock && baila {
            d.q(-1.2, ey + 2.4, 2.4, 1.0 + golpe * 1.4, boca);
        } else {
            d.q(-1.2, ey + 3.0, 2.4, 0.5, n);
            d.q(-1.8, ey + 2.5, 0.7, 0.6, n);
            d.q(1.1, ey + 2.5, 0.7, 0.6, n);
        }
    }
    if !triste && cara != Cara::Mareo {
        let rojo = if pose == Pose::Jadea || sube { 0.75 } else { 0.45 };
        let color = rgb(0xe27062).gamma_multiply(rojo);
        d.q(-4.2, ey + 2.2, 1.1, 0.8, color);
        d.q(3.1, ey + 2.2, 1.1, 0.8, color);
    }

    // Lo que se pone según el género.
    if !dormido {
        match genero {
            Genero::Regueton | Genero::PerreoTriste => {
                let marco = if genero == Genero::Regueton { rgb(0xe0b34c) } else { rgb(0x7b93b5) };
                if cara == Cara::Normal && baila {
                    d.q(-4.0, ey - 0.3, 3.4, 2.0, rgb(0x111111));
                    d.q(0.6, ey - 0.3, 3.4, 2.0, rgb(0x111111));
                    d.q(-4.0, ey - 0.8, 8.0, 0.6, marco);
                    d.q(-3.5, ey, 1.0, 0.5, Color32::from_white_alpha(150));
                }
                d.q(-2.0, y0 + 7.0, 4.0, 0.6, rgb(0xe0b34c));
                d.q(-0.7, y0 + 7.5, 1.4, 1.4, rgb(0xe0b34c));
            }
            Genero::Corrido => {
                d.q(-8.0, y0 - 0.6, 16.0, 1.2, rgb(0xc9a06b));
                d.q(-3.5, y0 - 4.0, 7.0, 3.6, rgb(0xd9b37c));
                d.q(-3.5, y0 - 1.8, 7.0, 1.0, rgb(0x5b3b26));
            }
            Genero::Vallenato => {
                d.q(-8.0, y0 - 0.6, 16.0, 1.2, rgb(0xefe3c8));
                d.q(-3.5, y0 - 3.6, 7.0, 3.0, rgb(0xefe3c8));
                for i in 0..3 {
                    d.q(-3.5, y0 - 3.0 + i as f32 * 1.1, 7.0, 0.45, rgb(0x2a221a));
                }
                if baila {
                    let a = 2.0 + s.abs() * 2.4;
                    d.q(-a - 2.0, y0 + 5.0, 2.0, 4.0, rgb(0xb8382f));
                    d.q(a, y0 + 5.0, 2.0, 4.0, rgb(0xb8382f));
                    for i in 0..5 {
                        d.q(-a + i as f32 * a * 0.42, y0 + 5.4, a * 0.2, 3.2, rgb(0xe6d8ba));
                    }
                }
            }
            Genero::Rock => {
                for i in 0..5 {
                    let par = (i % 2) as f32;
                    d.q(-4.6 + i as f32 * 2.0, y0 - 2.4 + par, 1.4, 2.6 - par, rgb(0x26221f));
                }
                d.q(-5.0, y0 + 0.6, 10.0, 1.0, rgb(0xb8382f));
                if baila {
                    d.q(-6.0, y0 + 6.0, 5.0, 3.0, rgb(0xc2453b));
                    d.q(-2.0, y0 + 6.6, 8.0, 1.0, rgb(0x8a5a34));
                    d.q(5.6, y0 + 6.0, 2.0, 2.0, rgb(0x1b1918));
                }
            }
            Genero::Clasica => {
                d.marco(-3.9 + o, ey - 0.5, 3.4, 3.0, rgb(0xf0dfc0));
                d.marco(0.5 + o, ey - 0.5, 3.4, 3.0, rgb(0xf0dfc0));
                if baila {
                    d.q(-4.0, y0 + 6.0, 4.0, 3.0, rgb(0xefe3c8));
                    d.q(0.0, y0 + 6.0, 4.0, 3.0, rgb(0xdccfb0));
                    d.q(-0.3, y0 + 6.0, 0.6, 3.0, rgb(0x8a6a3f));
                }
            }
            Genero::Salsa if baila => {
                for (lado, alza) in [(-1.0, ai), (1.0, ad)] {
                    let yy = y0 + 4.0 - alza;
                    d.q(lado * 6.6 - 1.0, yy - 3.0, 2.4, 2.6, rgb(0xd9534a));
                    d.q(lado * 6.6 - 1.0, yy - 2.0, 2.4, 0.5, rgb(0xf4d35e));
                }
            }
            Genero::Electro | Genero::Lofi => {
                d.q(-4.6, y0 - 1.6, 9.2, 0.9, rgb(0x3b3733));
                let cc = if genero == Genero::Electro { rgb(0x6fd3e0) } else { rgb(0xd8a86a) };
                d.q(-6.0, y0 + 1.4, 1.6, 3.6, cc);
                d.q(4.4, y0 + 1.4, 1.6, 3.6, cc);
                if genero == Genero::Lofi && baila {
                    d.q(5.6, y0 + 4.6, 3.0, 3.0, rgb(0xe6d8ba));
                    d.q(6.4, y0 + 2.4 + (t * 3.0).sin() * 0.4, 0.5, 1.4, Color32::from_white_alpha(120));
                }
            }
            Genero::Rap => {
                d.q(-4.4, y0 - 1.8, 8.8, 2.6, rgb(0x35506e));
                d.q(3.0, y0 - 0.2, 5.0, 1.0, rgb(0x2a4059));
            }
            _ => {}
        }
    }
    if pose == Pose::Canta {
        d.q(2.6, y0 + 4.4, 0.9, 2.8, rgb(0x55504a));
        d.q(2.0, y0 + 3.0, 2.1, 1.8, rgb(0xcfc8bd));
    }
    match pose {
        Pose::Palma | Pose::Tapado | Pose::AsomaOjo => {
            d.q(bx1, by1, bw, 2.0, rgb(0x7f9d60));
            if pose != Pose::AsomaOjo {
                d.q(bx2, by2, bw, 2.0, rgb(0x7f9d60));
            }
        }
        Pose::Patada => d.q(if c.mira > 0.0 { 2.4 } else { -5.4 }, -2.6, 3.0, 1.8, pata),
        Pose::Brazos => {
            d.q(-4.6, y0 + 4.6, 9.2, 1.9, rgb(0x7f9d60));
            d.q(-4.6, y0 + 4.6, 3.6, 1.9, tono(0x86a366, 0xba5442));
            d.q(1.6, y0 + 5.4, 3.0, 1.2, pata);
        }
        Pose::Lee => {
            d.q(-4.4, y0 + 5.6, 4.4, 3.4, rgb(0xf3ead6));
            d.q(0.0, y0 + 5.6, 4.4, 3.4, rgb(0xe4d9c0));
            d.q(-4.8, y0 + 8.8, 9.6, 0.6, rgb(0xa8553f));
            for i in 0..3 {
                let y = y0 + 6.2 + i as f32 * 0.8;
                d.q(-3.8, y, 3.0, 0.3, rgb(0x8d8069));
                d.q(0.8, y, 3.0, 0.3, rgb(0x8d8069));
            }
            let pasa = t % 3.2;
            if pasa < 0.35 {
                let h = (pasa / 0.35 * PI).sin();
                d.q(-0.2, y0 + 5.6 - h * 2.0, 0.5 + 2.4 * (1.0 - h), 3.4, rgb(0xfffaf0));
            }
        }
        Pose::Lupa => d.q(if c.mira > 0.0 { 7.0 } else { -8.2 }, y0 + 3.6, 1.2, 2.6, rgb(0xa8553f)),
        _ => {}
    }
    if c.alma.ojeras > 0.3 && !dormido && cara != Cara::Ojeras && pose != Pose::Tapado {
        for x0 in [-3.3, 1.3] {
            d.q(x0, ey + 2.1, 2.0, 0.6, rgb(0x6b5a8a).gamma_multiply(0.7));
        }
    }
    if c.dormido {
        // Gorro y cobija a cuadros, que deja la cara afuera.
        let m = hacia;
        let lado = |x: f32, w: f32| if m > 0.0 { x } else { -x - w };
        d.q(-4.4, y0 - 1.2, 8.8, 1.6, rgb(0xf1ebdf));
        d.q(-3.6, y0 - 2.8, 7.2, 1.7, rgb(0x5672b4));
        d.q(lado(-1.6, 5.8), y0 - 4.2, 5.8, 1.6, rgb(0x5672b4));
        d.q(lado(1.4, 3.6), y0 - 5.2, 3.6, 1.3, rgb(0x486199));
        d.q(lado(4.2, 1.9), y0 - 5.0 + (t * 1.7).sin() * 0.4, 1.9, 1.9, Color32::WHITE);
        if c.cobija > 0.02 {
            let tope = 1.4 - 4.3 * c.cobija;
            let alto = 2.6 - tope;
            let lomo = 6.1 + (t * 1.7).sin() * 0.35;
            let ancho = 5.3 + lomo;
            let x0 = if m > 0.0 { -5.3 } else { -lomo };
            d.q(x0, tope, ancho, alto, rgb(0xc4564a));
            let mut y = 1.5;
            while y + 0.55 < alto {
                d.q(x0, tope + y, ancho, 0.55, rgb(0xe9d6b4));
                y += 2.4;
            }
            for i in 0..4 {
                d.q(x0 + 1.2 + i as f32 * 2.9, tope, 0.6, alto, rgb(0x8f3a35).gamma_multiply(0.6));
            }
            d.q(x0 - 0.25, tope - 0.9, ancho + 0.5, 1.3, rgb(0xf3e6cd));
        }
    }
    let (lente, grande) = (d.punto(c.mira * 10.4, y0 + 1.6), d.punto(0.0, y0 - 9.0));
    p.add(Shape::mesh(std::mem::take(&mut d.malla)));
    if pose == Pose::Lupa {
        p.circle_filled(lente, 2.7 * U, rgb(0xbfe3f7).gamma_multiply(0.27));
        p.circle_stroke(lente, 2.7 * U, Stroke::new(3.0, rgb(0xe8d9b8)));
    }
    if pose == Pose::Corazonote {
        corazon(p, grande, 34.0 * (1.0 + golpe * 0.18), rgb(0xef6f63));
        p.circle_filled(grande + vec2(-9.0, -6.0), 2.6, rgb(0xffd0c9));
    }

    pinta_motas(p, &c.motas);
    if let Some(bicha) = &c.bicha {
        let b = bicha.pos;
        if mapa.noche {
            let brillo = 0.65 + 0.35 * (t * 6.0).sin();
            for i in 0..6 {
                p.circle_filled(b, 3.0 + i as f32 * 2.4, rgb(0xd9f56a).gamma_multiply(0.07 * brillo));
            }
            p.circle_filled(b, 2.8, rgb(0xeaff9a).gamma_multiply(brillo));
        } else {
            let a = if bicha.quieta { 0.55 + 0.45 * (t * 3.0).sin().abs() } else { (t * 17.0).sin().abs() };
            let ala = rgb(0xf0b86a);
            for lado in [-1.0, 1.0] {
                p.add(egui::epaint::EllipseShape::filled(b + vec2(lado * (1.0 + a * 5.0), -3.0), vec2(1.0 + a * 5.0, 6.0), ala));
                p.add(egui::epaint::EllipseShape::filled(b + vec2(lado * (1.0 + a * 3.0), 4.0), vec2(0.5 + a * 3.0, 3.5), ala));
            }
            p.line_segment([b - vec2(0.0, 6.0), b + vec2(0.0, 6.0)], Stroke::new(2.0, rgb(0x3b2a1c)));
        }
    }

    let at = c.pos;
    if !c.dormido && emo == Some(Emo::Frustrado) {
        let garabato = (0..=46)
            .map(|i| {
                let a = i as f32 * 0.62;
                let r = 4.0 + (i % 7) as f32 * 0.9 + (t * 3.0 + i as f32).sin() * 1.3;
                at + vec2(a.cos() * r * 1.7, -62.0 + (a * 1.13).sin() * r)
            })
            .collect();
        p.add(Shape::line(garabato, Stroke::new(1.8, rgb(0x1b1714).gamma_multiply(0.8))));
    }
    if !c.dormido && emo == Some(Emo::Bravo) {
        let (centro, m) = (at + vec2(17.0, -46.0), 1.0 + 0.18 * (t * 9.0).sin());
        for i in 0..4 {
            let a = i as f32 * PI / 2.0 + PI / 4.0;
            let c0 = centro + vec2(a.cos(), a.sin()) * 7.0 * m;
            let arco = (0..=6).map(|j| { let b = a + PI - 0.8 + j as f32 * 0.27; c0 + vec2(b.cos(), b.sin()) * 4.0 }).collect();
            p.add(Shape::line(arco, Stroke::new(2.4, rgb(0xef5b4a))));
        }
    }
    if c.dormido {
        // Sueña con lo que venía sintiendo.
        let k = (t * 0.12) % 1.0;
        let ver = ((k - 0.25) * 8.0).min((0.85 - k) * 8.0).clamp(0.0, 1.0);
        if ver > 0.0 {
            let o = at + vec2(44.0, -62.0);
            let nube = rgb(0xf4eee2).gamma_multiply(ver * 0.9);
            for (x, y, r) in [(-10.0, 2.0, 9.0), (2.0, -3.0, 12.0), (13.0, 2.0, 9.0), (2.0, 5.0, 10.0), (-20.0, 20.0, 3.5), (-26.0, 28.0, 2.0)] {
                p.circle_filled(o + vec2(x, y), r, nube);
            }
            let o = o + vec2(2.0, 1.0);
            if c.alma.pena > 0.5 {
                for x in [-5.0, 0.0, 5.0] {
                    p.rect_filled(Rect::from_center_size(o + vec2(x, (t * 12.0 + x) % 8.0 - 3.0), vec2(2.0, 5.0)), 0.0, rgb(0x6f8fb5).gamma_multiply(ver));
                }
            } else if c.alma.ira().max(c.alma.frus) > 0.5 {
                let rayo = vec![o + vec2(3.0, -7.0), o + vec2(-3.0, 1.0), o + vec2(2.0, 1.0), o + vec2(-2.0, 8.0)];
                p.add(Shape::line(rayo, Stroke::new(2.4, rgb(0xd9534a).gamma_multiply(ver))));
            } else if (t * 0.12) as i32 % 2 == 0 {
                corazon(p, o, 13.0, rgb(0xc4564a).gamma_multiply(ver));
            } else {
                nota(p, o + vec2(-2.0, 5.0), 14.0, rgb(0xc4564a).gamma_multiply(ver));
            }
        }
    }
    if cara == Cara::Mareo {
        for i in 0..3 {
            let a = t * 4.0 + i as f32 * 2.1;
            destello(p, at + vec2(a.cos() * 22.0, -48.0 + a.sin() * 7.0), 6.0, rgb(0xf4d35e));
        }
    }
    let letra = |texto: &str, en: Pos2, color: Color32, talla: f32| {
        p.text(en, egui::Align2::CENTER_CENTER, texto, egui::FontId::proportional(talla), color);
    };
    if dormido {
        for i in 0..3 {
            let l = (t * 0.3 + i as f32 / 3.0) % 1.0;
            letra("z", at + vec2(18.0 + l * 20.0, -34.0 - l * 40.0), rgb(0xd8cfbf).gamma_multiply((l * PI).sin()), 9.0 + l * 10.0);
        }
    } else if baila && triste {
        let cy = at.y - 76.0;
        for (a, b, r) in [(-11.0, 0.0, 10.0), (2.0, -5.0, 13.0), (14.0, 0.0, 10.0)] {
            p.circle_filled(pos2(at.x + a, cy + b), r, rgb(0x7a8496));
        }
        for i in 0..4 {
            let l = (t * 1.3 + i as f32 * 0.29) % 1.0;
            p.rect_filled(Rect::from_min_size(pos2(at.x - 14.0 + i as f32 * 9.0, cy + 10.0 + l * 24.0), vec2(2.0, 6.0)), 0.0, rgb(0x9fd0f0));
        }
    } else if baila {
        for i in 0..2 {
            let l = (yo.beat * 0.3 + i as f32 / 2.0) % 1.0;
            let lado = if i == 0 { -30.0 } else { 30.0 };
            nota(p, at + vec2(lado, -24.0 - l * 40.0), 14.0, rgb(0xf0c98a).gamma_multiply((l * PI).sin()));
        }
    }
    if libre && !yo.ocupado() && k == Some(Acto::Medir) {
        let tx = at.x + 28.0;
        let palo = Stroke::new(2.0, rgb(0xe8d9b8));
        for dx in [-12.0, 0.0, 12.0] {
            p.line_segment([pos2(tx, at.y - 20.0), pos2(tx + dx, at.y)], palo);
        }
        p.rect_filled(Rect::from_min_size(pos2(tx - 9.0, at.y - 33.0), vec2(18.0, 11.0)), 2.0, rgb(0xd8a86a));
        p.rect_filled(Rect::from_min_size(pos2(tx + 8.0, at.y - 30.0), vec2(9.0, 5.0)), 0.0, rgb(0x222222));
        let celeste = rgb(0x8cc4e8);
        let fin = tx + 130.0 + t.sin() * 40.0;
        p.extend(Shape::dashed_line(&[pos2(tx + 18.0, at.y - 28.0), pos2(fin, at.y - 28.0)], Stroke::new(1.5, celeste.gamma_multiply(0.7)), 3.0, 4.0));
        letra(&format!("{:.2} m", 124.6 + t.sin() * 14.0), pos2(tx + 80.0, at.y - 40.0), celeste, 11.0);
    }
    if libre && !yo.ocupado() && k == Some(Acto::Punto) {
        p.line_segment([at + vec2(17.0, 0.0), at + vec2(17.0, -44.0)], Stroke::new(2.0, rgb(0xe8d9b8)));
        p.add(Shape::convex_polygon(vec![at + vec2(18.0, -44.0), at + vec2(38.0, -38.0 + (t * 5.0).sin() * 2.0), at + vec2(18.0, -31.0)], rgb(0xe27062), Stroke::NONE));
    }
    if yo.fijo {
        p.circle_filled(at + vec2(22.0, -36.0), 4.0, rgb(0xe27062));
        p.line_segment([at + vec2(22.0, -33.0), at + vec2(22.0, -25.0)], Stroke::new(1.5, rgb(0xefe8dc)));
    }
}

// --- Lo público --------------------------------------------------------------

thread_local! {
    static BICHO: RefCell<Bicho> = RefCell::default();
    static GRAVES: Cell<f32> = const { Cell::new(0.0) };
    static CELOS: Cell<bool> = const { Cell::new(false) };
}

/// La energía de los graves de lo que está sonando, de 0 a 1.
pub fn oir(graves: f32) {
    GRAVES.with(|g| g.set(graves));
}

/// El globo le está robando cámara.
pub fn celoso() {
    CELOS.with(|c| c.set(true));
}

fn hoja(app: &App) -> Hoja {
    use crate::model::Page;
    if app.lyrics_fullscreen.is_some() {
        return Hoja::Letra;
    }
    match app.page() {
        Page::Home if app.show_lyrics_panel => Hoja::Letra,
        Page::Home if app.settings.sidebar_visible => Hoja::Biblioteca,
        Page::Home => Hoja::Inicio,
        Page::Search => Hoja::Buscar,
        Page::Albums | Page::Artists | Page::Playlist(_) | Page::Album(_) => Hoja::Biblioteca,
        Page::LikedSongs => Hoja::MeGusta,
        Page::Settings => Hoja::Ajustes,
        _ => Hoja::Otra,
    }
}

/// Mueve, dibuja y deja cargar al monacho. Va después de todo lo demás.
pub fn mostrar(app: &mut App, ctx: &egui::Context) {
    let now = app.now_playing();
    let sonando = now.as_ref().is_some_and(|n| n.playing);
    let genero = now.as_ref().map_or(Genero::Lofi, |n| genero(&format!("{} {}", n.title, n.subtitle)));
    let avance = now
        .as_ref()
        .filter(|n| n.duration_ms > 0)
        .map_or(0.0, |n| n.position_ms as f32 / n.duration_ms as f32);
    let (t, dt, raton) = ctx.input(|i| (i.time, i.stable_dt.min(0.1), i.pointer.hover_pos()));
    let (rects, letras) = mundo::foto();
    let mut mapa = Mapa {
        rects,
        letras,
        ventana: ctx.content_rect(),
        t,
        avance,
        noche: super::cielo::ambiente().noche,
        raton,
        minutos: super::cielo::ambiente().minutos,
        hoja: hoja(app),
        pena: 0.0,
        cama: Cell::new(None),
    };
    mundo::girar(dt, sonando);
    // Con un diálogo abierto no se atraviesa.
    if ctx.memory(|m| m.top_modal_layer().is_some()) {
        return;
    }
    #[cfg(feature = "demo")]
    let animo = std::env::var("INGE_ANIMO").ok();
    #[cfg(feature = "demo")]
    let forzado = std::env::var("INGE_ACTO").ok();

    BICHO.with(|bicho| {
        let yo = &mut *bicho.borrow_mut();
        if !yo.listo {
            yo.listo = true;
            // Cada vez que se abre hace cosas distintas; en las pruebas no.
            if !cfg!(test) {
                yo.c.semilla ^= jiff::Timestamp::now().subsec_nanosecond() as u32 | 1;
                yo.c.semilla = yo.c.semilla.max(1);
            }
            yo.c.pos = pos2(mapa.ventana.left() + 260.0, mapa.piso());
            yo.hasta = t + 2.5;
        }
        // Lee la letra una sola vez; la línea que va sonando pesa aparte.
        if let (Some(now), crate::model::Loadable::Loaded(Some(letra))) = (&now, &app.lyrics) {
            if yo.leida.0 != now.uri || yo.leida.1 != letra.lines.len() {
                yo.leida = (now.uri.clone(), letra.lines.len());
                yo.pena_letra = tristeza(letra.lines.iter().map(|l| l.text.as_str()));
            }
            let linea = letra.active_line(now.position_ms).and_then(|i| letra.lines.get(i)).map_or("", |l| l.text.as_str());
            let ya = if cuenta(linea, &PENAS) > 0.0 { 0.3 } else if cuenta(linea, &GOZOS) > 0.0 { -0.15 } else { 0.0 };
            mapa.pena = yo.pena_letra + ya;
        }
        mapa.cama.set(yo.cama);
        if CELOS.with(|c| c.replace(false)) && !yo.ocupado() && !yo.oculto && !yo.agarrado && yo.caida.is_none() {
            yo.c.alma.carino = (yo.c.alma.carino - 0.05).max(0.0);
            yo.haz_aqui(vec![Tramo::Rato(3.0, Que::Brazos)]);
        }
        yo.c.pos.x = yo.c.pos.x.clamp(mapa.ventana.left(), mapa.ventana.right());
        yo.c.pos.y = yo.c.pos.y.clamp(mapa.ventana.top(), mapa.ventana.bottom());

        #[cfg(feature = "demo")]
        if let Some(animo) = &animo {
            let a = &mut yo.c.alma;
            match animo.as_str() {
                "triste" => a.pena = 1.0,
                "bravo" => a.rabia = 1.0,
                "frustrado" => a.frus = 1.0,
                "miedo" => a.miedo = 1.0,
                "ojeras" => (a.ojeras, a.despierto) = (1.0, f64::MAX),
                _ => {}
            }
        }
        #[cfg(feature = "demo")]
        if let Some(cual) = &forzado
            && yo.ultimo.is_none()
            && t > 1.0
            && let Some(&k) = ACTOS.iter().find(|k| format!("{k:?}").eq_ignore_ascii_case(cual))
            && let Some(o) = mapa.donde(k)
        {
            yo.ultimo = Some(k);
            yo.limpia();
            yo.c.alma.despierto = f64::MAX;
            yo.c.pos = o;
            yo.act = Some(k);
            yo.cola = acto(k, &mapa).into();
        }

        // El pulso: con los graves de verdad si suena aquí; si no, a ojo.
        let graves = GRAVES.with(Cell::get);
        if sonando {
            yo.beat += dt * genero.pulso() / 60.0;
            let reloj = (-(yo.beat % 1.0) * 5.0).exp();
            yo.golpe = if graves > 0.02 { (graves * 1.6 - 0.25).clamp(0.0, 1.0) } else { reloj };
        } else {
            yo.golpe = 0.0;
        }

        // Cargarlo, lanzarlo, consentirlo y tocarlo.
        if !yo.oculto {
            let tendido = matches!(yo.c.pose, Pose::Tirado | Pose::Apoya | Pose::Acostado);
            let ancho = if tendido { 100.0 } else { 52.0 };
            let caja = Rect::from_min_size(yo.c.pos - vec2(ancho / 2.0, 46.0), vec2(ancho, 64.0));
            let respuesta = egui::Area::new(Id::unique("inge-bicho"))
                .fixed_pos(caja.min)
                .constrain(false)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| ui.allocate_exact_size(caja.size(), Sense::click_and_drag()).1)
                .inner;
            let (puntero, v, delta) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.velocity(), i.pointer.delta()));
            if respuesta.drag_started() {
                yo.c.despierta(t);
                if yo.ocupado()
                    && let Some(k) = yo.act.filter(|&k| k != Acto::Dormir && !acto(k, &mapa).is_empty())
                {
                    // Lo interrumpieron a mitad de lo suyo.
                    yo.c.alma.frustra(0.2);
                    yo.c.alma.fallo = Some(k);
                }
                yo.limpia();
                yo.act = None;
                yo.fijo = false;
                yo.agarrado = true;
            }
            if yo.agarrado
                && let Some(p) = puntero
            {
                yo.c.vx = (p.x - yo.c.pos.x) / dt.max(0.001) * 0.25;
                yo.c.pos = p + vec2(0.0, 24.0);
                // Sacudirlo lo asusta.
                if v.x * yo.raton_vx < 0.0 && (v.x - yo.raton_vx).abs() > 500.0 {
                    yo.c.alma.sacudidas += 1.0;
                    if yo.c.alma.sacudidas > 3.0 {
                        yo.c.alma.asusta(0.14);
                    }
                }
                if v.x.abs() > 60.0 {
                    yo.raton_vx = v.x;
                }
            }
            if respuesta.drag_stopped() && yo.agarrado {
                let v = vec2(v.x.clamp(-1100.0, 1100.0), v.y.clamp(-1100.0, 1100.0));
                yo.dejar(puntero.unwrap_or(yo.c.pos), v, &mapa);
            }
            if respuesta.double_clicked() {
                yo.limpia();
                yo.fijo = !yo.fijo;
                if !yo.fijo {
                    yo.hasta = t;
                }
            } else if respuesta.clicked() {
                yo.tocado(t);
            } else if respuesta.hovered() && !yo.agarrado {
                yo.consiente(delta.length(), t);
            }
            respuesta.on_hover_cursor(egui::CursorIcon::Grab);
        }

        // Pasitos parejos aunque el cuadro llegue tarde.
        let pasos = (dt / (1.0 / 60.0)).ceil().max(1.0);
        for _ in 0..pasos as usize {
            yo.mover(dt / pasos, &mapa, genero, sonando);
        }

        let pintor = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("inge-bicho-dibujo")));
        if let Some(texto) = yo.c.escrito.as_ref().filter(|_| app.search.query.is_empty())
            && let Some(r) = mapa.rect(Sitio::Buscar)
        {
            let zona = Rect::from_min_max(pos2(r.left() + 34.0, r.top() + 4.0), pos2(r.right() - 10.0, r.bottom() - 4.0));
            pintor.rect_filled(zona, 14.0, app.palette.surface);
            pintor.text(zona.left_center() + vec2(2.0, 0.0), egui::Align2::LEFT_CENTER, format!("{texto}▏"), egui::FontId::proportional(14.0), app.palette.text);
        }
        if yo.oculto {
            pinta_motas(&pintor, &yo.c.motas);
        } else {
            dibuja(&pintor, yo, &mapa, genero, sonando);
        }

        if std::mem::take(&mut yo.c.siguiente) {
            app.actions.push(Action::Next);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapa(t: f64, noche: bool) -> Mapa {
        let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
        let mut rects = HashMap::from([
            (Sitio::Cancion, r(84.0, 74.0, 520.0, 590.0)),
            (Sitio::Disco, r(220.0, 190.0, 250.0, 250.0)),
            (Sitio::Titulo, r(290.0, 480.0, 100.0, 34.0)),
            (Sitio::Letra, r(240.0, 560.0, 100.0, 34.0)),
            (Sitio::Guardar, r(350.0, 560.0, 100.0, 34.0)),
            (Sitio::Reloj, r(640.0, 74.0, 520.0, 118.0)),
            (Sitio::Mixes, r(640.0, 206.0, 520.0, 230.0)),
            (Sitio::Cola, r(640.0, 450.0, 520.0, 214.0)),
            (Sitio::Pildora, r(380.0, 690.0, 470.0, 68.0)),
            (Sitio::Barra, r(560.0, 715.0, 220.0, 8.0)),
            (Sitio::Siguiente, r(510.0, 705.0, 30.0, 30.0)),
            (Sitio::Buscar, r(84.0, 16.0, 290.0, 36.0)),
            (Sitio::Orbe, r(1070.0, 680.0, 90.0, 90.0)),
            (Sitio::Punto, r(620.0, 420.0, 10.0, 10.0)),
            (Sitio::Pagina, r(84.0, 74.0, 1070.0, 590.0)),
            (Sitio::LetraCaja, r(640.0, 74.0, 520.0, 590.0)),
            (Sitio::Verso, r(660.0, 300.0, 300.0, 34.0)),
        ]);
        for i in 0..3_u8 {
            rects.insert(Sitio::Mix(i), r(660.0 + f32::from(i) * 165.0, 250.0, 136.0, 136.0));
            rects.insert(Sitio::Fila(i), r(654.0, 490.0 + f32::from(i) * 54.0, 490.0, 50.0));
        }
        Mapa {
            rects,
            letras: (0..5).map(|i| pos2(300.0 + i as f32 * 20.0, 490.0)).collect(),
            ventana: r(0.0, 0.0, 1180.0, 780.0),
            t,
            avance: 0.3,
            noche,
            raton: None,
            minutos: 600.0,
            hoja: Hoja::Inicio,
            pena: 0.0,
            cama: Cell::new(None),
        }
    }

    /// Corre hasta que se desocupe y devuelve las poses por las que pasó.
    fn correr(yo: &mut Bicho, noche: bool) -> Vec<Pose> {
        let mut poses = Vec::new();
        for i in 0..60 * 90 {
            yo.mover(1.0 / 60.0, &mapa(f64::from(i) / 60.0, noche), Genero::Regueton, false);
            assert!(yo.c.pos.x.is_finite() && yo.c.pos.y.is_finite());
            if poses.last() != Some(&yo.c.pose) {
                poses.push(yo.c.pose);
            }
            if !yo.ocupado() && yo.caida.is_none() {
                return poses;
            }
        }
        panic!("no termina: {poses:?}");
    }

    #[test]
    fn todos_los_actos_terminan() {
        for k in ACTOS.into_iter().chain([Acto::Lupa, Acto::Leer, Acto::Corazon]) {
            for noche in [false, true] {
                let mut yo = Bicho::default();
                yo.c.pos = pos2(260.0, 774.0);
                yo.ir_a(k, &mapa(0.0, noche));
                correr(&mut yo, noche);
            }
        }
    }

    #[test]
    fn al_caer_de_alto_queda_tendido_y_se_levanta() {
        let mut yo = Bicho::default();
        yo.c.pos = pos2(40.0, 200.0);
        yo.dejar(pos2(40.0, 176.0), Vec2::ZERO, &mapa(0.0, false));
        let poses = correr(&mut yo, false);
        for p in [Pose::Cae, Pose::Tirado, Pose::Apoya, Pose::Soba, Pose::Parandose] {
            assert!(poses.contains(&p), "{p:?} en {poses:?}");
        }
    }

    #[test]
    fn duerme_en_sitios_distintos_y_se_levanta_con_ojeras() {
        let mut camas = Vec::new();
        for semilla in 1..20 {
            let mut yo = Bicho::default();
            yo.c.semilla = semilla * 7919;
            yo.c.pos = pos2(260.0, 774.0);
            let mut m = mapa(0.0, true);
            m.minutos = 1320.0;
            let mut t = 1.0;
            while !(yo.c.dormido && yo.c.cobija > 0.9) {
                t += 1.0 / 60.0;
                assert!(t < 60.0, "no se durmió en {:?}", yo.cama);
                m.t = t;
                m.cama.set(yo.cama);
                yo.mover(1.0 / 60.0, &m, Genero::Lofi, true);
            }
            if !camas.contains(&yo.cama) {
                camas.push(yo.cama);
            }
            // Acostado queda encima de la cama, no metido en ella.
            let cama = yo.cama.unwrap();
            for _ in 0..300 {
                t += 1.0 / 60.0;
                m.t = t;
                yo.mover(1.0 / 60.0, &m, Genero::Lofi, true);
                if cama != Cama::Disco {
                    let alto = m.en_cama(cama).unwrap().y - yo.c.pos.y;
                    assert!((alto - 17.0).abs() < 1.0, "{cama:?}: {alto}");
                }
            }
            yo.tocado(t);
            assert!(!yo.c.dormido && yo.c.alma.ojeras > 0.9);
        }
        assert!(camas.len() > 4, "{camas:?}");
    }

    #[test]
    fn lanzado_sigue_sintiendo_lo_mismo() {
        for (e, cara, pose) in [
            (Emo::Triste, Cara::Triste, Pose::Llora),
            (Emo::Bravo, Cara::Bravo, Pose::Berrinche),
            (Emo::Frustrado, Cara::Frustrado, Pose::Palma),
            (Emo::Miedo, Cara::Miedo, Pose::Tapado),
        ] {
            let mut yo = Bicho::default();
            yo.c.pos = pos2(700.0, 500.0);
            let pon = |a: &mut Alma| match e {
                Emo::Triste => a.pena = 1.0,
                Emo::Bravo => a.rabia = 1.0,
                Emo::Frustrado => a.frus = 1.0,
                Emo::Miedo => a.miedo = 1.0,
            };
            pon(&mut yo.c.alma);
            yo.dejar(pos2(700.0, 476.0), vec2(500.0, -500.0), &mapa(0.0, false));
            let mut poses = Vec::new();
            for i in 0..60 * 14 {
                pon(&mut yo.c.alma);
                yo.mover(1.0 / 60.0, &mapa(f64::from(i) / 60.0, false), Genero::Pop, true);
                if yo.caida.is_some() {
                    assert_eq!(yo.c.cara, cara);
                }
                poses.push(yo.c.pose);
            }
            assert!(poses.contains(&pose), "{e:?}: {poses:?}");
        }
    }

    #[test]
    fn el_carino_le_quita_la_rabia() {
        let mut yo = Bicho::default();
        yo.c.alma.rabia = 0.9;
        assert_eq!(yo.c.alma.emo(), Some(Emo::Bravo));
        for _ in 0..5 {
            yo.tocado(1.0);
        }
        assert_eq!(yo.c.alma.emo(), None);
        // Y sin cariño se pone bravo solo.
        yo.c.alma.pasa(900.0, 0.0, false, false);
        assert_eq!(yo.c.alma.emo(), Some(Emo::Bravo));
    }

    #[test]
    fn la_letra_dice_si_es_triste() {
        assert!(tristeza(["Lloro en la cocina, nadie viene aquí", "Me duele el silencio que dejaste"].into_iter()) > 0.5);
        assert!(tristeza(["Bailando pegaíto se me pasa el día", "La fiesta la ponemos aquí"].into_iter()) < 0.1);
        assert!(tristeza(std::iter::empty()) < 0.1);
    }

    #[test]
    fn en_ajustes_se_va_y_despues_vuelve() {
        let mut yo = Bicho::default();
        yo.c.pos = pos2(300.0, 700.0);
        let mut m = mapa(0.0, false);
        m.hoja = Hoja::Ajustes;
        yo.mover(1.0 / 60.0, &m, Genero::Pop, true);
        assert!(yo.oculto);
        m.hoja = Hoja::Buscar;
        yo.mover(1.0 / 60.0, &m, Genero::Pop, true);
        assert!(!yo.oculto && yo.c.pose == Pose::Paracaidas && yo.tema == Some(Acto::Lupa));
    }

    #[test]
    fn segun_donde_se_suelta() {
        let m = mapa(0.0, false);
        let en = |x, y| zona(pos2(x, y), &m);
        assert!(matches!(en(345.0, 315.0), Some(Zona::Acto(Acto::Tocadiscos))));
        assert!(matches!(en(400.0, 577.0), Some(Zona::Acto(Acto::Guardar))));
        assert!(matches!(en(525.0, 720.0), Some(Zona::Siguiente)));
        assert!(matches!(en(500.0, 40.0), Some(Zona::Cielo)));
        assert!(en(30.0, 400.0).is_none());
    }

    #[test]
    fn el_genero_se_adivina() {
        assert_eq!(genero("SENDÉ Ryan Castro"), Genero::Regueton);
        assert_eq!(genero("Sin ti Feid"), Genero::PerreoTriste);
        assert_eq!(genero("TE ACUERDAS Fuerza Regida"), Genero::Corrido);
    }
}
