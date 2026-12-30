//! El registro que comparten el tablero y el monacho: dónde quedó dibujada cada
//! cosa en este cuadro y qué le está haciendo el monacho (hundirla, girarla…).

use std::cell::RefCell;
use std::collections::HashMap;

use egui::{Pos2, Rect, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sitio {
    Cancion,
    Disco,
    Titulo,
    Letra,
    Guardar,
    Reloj,
    Mixes,
    Mix(u8),
    Cola,
    Fila(u8),
    Pildora,
    Barra,
    Siguiente,
    Buscar,
    Orbe,
    Punto,
    /// La lámina de las páginas que no son el inicio.
    Pagina,
    /// La lámina de la letra y el verso que va sonando.
    LetraCaja,
    Verso,
}

#[derive(Default)]
struct Registro {
    rects: HashMap<Sitio, Rect>,
    /// Centro de arriba de cada letra del título.
    letras: Vec<Pos2>,
    golpes: HashMap<Golpe, (f64, f32)>,
    disco_extra: f32,
    disco_angulo: f32,
    mundo_extra: f32,
    mundo_angulo: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Golpe {
    /// Algo que se hunde bajo el peso.
    Peso(Sitio),
    /// Un botón que se aplasta.
    Boton(Sitio),
    /// Un disco que sale de su funda.
    Disco(u8),
    /// Una fila que se sacude.
    Fila(u8),
    Letra(u8),
}

thread_local! {
    static REGISTRO: RefCell<Registro> = RefCell::default();
}

fn con<T>(f: impl FnOnce(&mut Registro) -> T) -> T {
    REGISTRO.with(|r| f(&mut r.borrow_mut()))
}

/// Al empezar un cuadro: lo que no se vuelva a dibujar ya no existe.
pub fn limpiar() {
    con(|r| {
        r.rects.clear();
        r.letras.clear();
    });
}

pub fn marca(sitio: Sitio, rect: Rect) {
    con(|r| {
        r.rects.insert(sitio, rect);
    });
}

pub fn marcar_letras(letras: Vec<Pos2>) {
    con(|r| r.letras = letras);
}

pub fn foto() -> (HashMap<Sitio, Rect>, Vec<Pos2>) {
    con(|r| (r.rects.clone(), r.letras.clone()))
}

pub fn golpear(golpe: Golpe, ahora: f64, fuerza: f32) {
    con(|r| {
        r.golpes.insert(golpe, (ahora, fuerza));
    });
}

/// Qué tan avanzado va un golpe, de 0 a 1, si sigue vivo, y con qué fuerza.
pub fn golpe(golpe: Golpe, ahora: f64, dura: f32) -> Option<(f32, f32)> {
    con(|r| {
        let &(desde, fuerza) = r.golpes.get(&golpe)?;
        let p = ((ahora - desde) as f32) / dura;
        (0.0..1.0).contains(&p).then_some((p, fuerza))
    })
}

/// Cuánto baja algo que acaba de recibir un pisotón: baja, rebota y se asienta.
pub fn hundido(sitio: Sitio, ahora: f64) -> Vec2 {
    golpe(Golpe::Peso(sitio), ahora, 0.52).map_or(Vec2::ZERO, |(p, fuerza)| {
        let y = (p * std::f32::consts::PI * 2.5).sin() * (1.0 - p) * 6.0 * fuerza;
        egui::vec2(0.0, y)
    })
}

pub fn pedir_giros(disco: f32, mundo: f32) {
    con(|r| {
        r.disco_extra = disco;
        r.mundo_extra = mundo;
    });
}

/// Avanza los giros una vez por cuadro.
pub fn girar(dt: f32, sonando: bool) {
    con(|r| {
        let base = if sonando { 0.7 } else { 0.0 };
        r.disco_angulo = (r.disco_angulo + dt * (base + r.disco_extra)) % std::f32::consts::TAU;
        r.mundo_angulo = (r.mundo_angulo + dt * (0.55 + r.mundo_extra)) % 1000.0;
    });
}

pub fn angulo_disco() -> f32 {
    con(|r| r.disco_angulo)
}

pub fn angulo_mundo() -> f32 {
    con(|r| r.mundo_angulo)
}
