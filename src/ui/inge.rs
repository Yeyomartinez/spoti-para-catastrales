//! La interfaz «del Inge»: riel angosto, tablero de mitad y mitad con vinilo y
//! el asistente del globo geodésico. El fondo lo pinta `cielo` y por encima
//! anda el monacho (`bicho`), que se para en lo que aquí se va marcando.

use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
    pos2, vec2,
};

use crate::api::models::{Playlist, pick_image};
use crate::app::{App, NowPlaying};
use crate::model::{Action, Page};
use crate::theme::{self, Icon};

use super::cielo;
use super::lugar::{self, Relieve};
use super::mundo::{self, Golpe, Sitio};
use super::vidrio;
use super::widgets;

pub const RAIL_WIDTH: f32 = 62.0;
pub const PILL_HEIGHT: f32 = 84.0;
const ORB: f32 = 92.0;

const ARENA: Color32 = Color32::from_rgb(0xd8, 0xa8, 0x6a);
const COORDENADAS: Color32 = Color32::from_rgb(0xff, 0xe0, 0xae);
const ENCENDIDO: Color32 = Color32::from_rgb(0xff, 0xd7, 0x9a);

fn borde() -> Color32 {
    Color32::from_white_alpha(66)
}

/// El color de la portada, bajado de saturación para que no canse.
pub fn accent(app: &App) -> Color32 {
    let Some(tint) = app.now_playing_tint() else {
        return ARENA;
    };
    let mut hsv = egui::ecolor::Hsva::from(tint);
    hsv.s = hsv.s.min(0.45);
    hsv.v = hsv.v.max(0.62);
    let mut color = Color32::from(hsv);
    // Los tonos muy azules quedan oscuros sobre el fondo: se aclaran.
    let luz = 0.299 * f32::from(color.r()) + 0.587 * f32::from(color.g()) + 0.114 * f32::from(color.b());
    if luz < 140.0 {
        color = super::blend(color, Color32::WHITE, 0.3);
    }
    color
}

fn coordenadas(relieve: &Relieve) -> String {
    let gms = |v: f64| {
        let total = (v.abs() * 3600.0).round() as i64;
        format!("{}°{:02}′{:02}″", total / 3600, total / 60 % 60, total % 60)
    };
    format!(
        "{}{}  {}{}",
        gms(relieve.lat),
        if relieve.lat >= 0.0 { "N" } else { "S" },
        gms(relieve.lon),
        if relieve.lon >= 0.0 { "E" } else { "W" },
    )
}

// --- Texto y saludo --------------------------------------------------------

/// Una sola línea, recortada con puntos suspensivos si no cabe.
fn linea(ui: &Ui, pos: Pos2, align: Align2, texto: &str, fuente: FontId, color: Color32, ancho: f32) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(texto.to_owned(), fuente, color);
    job.wrap.max_width = ancho.max(10.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let rect = align.anchor_size(pos, galley.size());
    ui.painter().galley(rect.min, galley, color);
    rect
}

/// Una línea completa: si no cabe, pasa caminando en vez de recortarse.
fn corrida(ui: &Ui, pos: Pos2, align: Align2, texto: &str, fuente: FontId, color: Color32, ancho: f32) {
    let galera = ui.painter().layout_no_wrap(texto.to_owned(), fuente, color);
    let largo = galera.size().x;
    if largo <= ancho {
        ui.painter().galley(align.anchor_size(pos, galera.size()).min, galera, color);
        return;
    }
    const HUECO: f32 = 46.0;
    let marco = align.anchor_size(pos, vec2(ancho, galera.size().y));
    let vuelta = f64::from((largo + HUECO) / 26.0) + 2.5;
    let avance = ((ui.input(|i| i.time) % vuelta - 2.5).max(0.0) * 26.0) as f32;
    let p = ui.painter().with_clip_rect(marco.expand2(vec2(0.0, 3.0)).intersect(ui.clip_rect()));
    p.galley(marco.min - vec2(avance, 0.0), galera.clone(), color);
    p.galley(marco.min + vec2(largo + HUECO - avance, 0.0), galera, color);
}

fn saludo(hora: i8) -> &'static str {
    match hora {
        5..=11 => "Buenos días, Inge.",
        12..=18 => "Buenas tardes, Inge.",
        _ => "Buenas noches, Inge.",
    }
}

const CORRIDOS: [&str; 12] = [
    "corrido", "fuerza regida", "junior h", "peso pluma", "natanael", "tito double", "conriquez",
    "gabito", "netón vega", "chino pacas", "oscar maydon", "denisse",
];
const URBANO: [&str; 13] = [
    "ryan castro", "reykon", "feid", "blessd", "maluma", "karol g", "bad bunny", "myke towers",
    "don omar", "trueno", "duki", "milo j", "yelsid",
];

/// La frase cambia con lo que suena, con la hora y cada diez minutos.
fn frase(sonando: &str, hora: i8, minuto_del_dia: i32) -> &'static str {
    let sonando = sonando.to_lowercase();
    let opciones: &[&'static str] = if CORRIDOS.iter().any(|c| sonando.contains(c)) {
        &[
            "Inge, ¿un corrido y seguimos solucionando?",
            "Con este corrido no hay polígono que no cierre.",
            "Que suene el corrido, que el plano sale solo.",
        ]
    } else if URBANO.iter().any(|c| sonando.contains(c)) {
        &[
            "Inge, ¿le subimos al parche y cerramos ese plano?",
            "Flow activado. A seguir solucionando.",
            "Un temazo y otro predio listo.",
        ]
    } else {
        match hora {
            5..=11 => &[
                "Inge, ¿qué se escucha hoy?",
                "Tinto servido. ¿Qué ponemos?",
                "Arranquemos suave, que hay mucho por medir.",
            ],
            12..=18 => &[
                "¿Con qué levantamos este polígono?",
                "Inge, ¿un corrido y seguimos solucionando?",
                "¿Qué le ponemos a la tarde?",
            ],
            _ => &[
                "Turno de noche: que suene bajito.",
                "¿Cerramos el día con algo suave?",
                "Inge, una más y guardamos el proyecto.",
            ],
        }
    };
    opciones[(minuto_del_dia / 10) as usize % opciones.len()]
}

// --- Piezas de dibujo ------------------------------------------------------

fn tarjeta(ui: &Ui, rect: Rect) {
    vidrio::lamina(ui.painter(), rect, 26.0, vidrio::OSCURO, vidrio::BORROSO);
}

/// Los paneles de lado: dejan libre abajo lo que ocupa la píldora.
pub fn marco_lateral() -> egui::Frame {
    egui::Frame::new().inner_margin(egui::Margin {
        left: 14,
        right: 14,
        top: 12,
        bottom: PILL_HEIGHT as i8 + 34,
    })
}

/// La lámina de un panel de lado, desde donde va el contenido hacia abajo.
pub fn cara_lateral(ui: &Ui) {
    let rect = ui.available_rect_before_wrap();
    tarjeta(ui, rect.expand2(vec2(7.0, 6.0)));
}

fn titulo_tarjeta(ui: &Ui, rect: Rect, texto: &str, color: Color32) {
    linea(
        ui,
        rect.min + vec2(22.0, 18.0),
        Align2::LEFT_TOP,
        texto,
        theme::semibold(11.0),
        color,
        rect.width() - 44.0,
    );
}

/// La portada recortada en círculo y girada: egui no redondea una imagen
/// girada, así que el círculo se arma como malla.
fn portada_redonda(ui: &Ui, url: Option<&str>, centro: Pos2, radio: f32, giro: f32) {
    let textura = url.and_then(|url| {
        match egui::Image::new(url.to_owned()).load_for_size(ui.ctx(), vec2(radio, radio) * 2.0) {
            Ok(egui::load::TexturePoll::Ready { texture }) => Some(texture.id),
            _ => None,
        }
    });
    let Some(textura) = textura else {
        ui.painter().circle_filled(centro, radio, Color32::from_rgb(0x2c, 0x27, 0x23));
        return;
    };
    const LADOS: u32 = 64;
    let mut malla = egui::Mesh::with_texture(textura);
    malla.vertices.push(egui::epaint::Vertex {
        pos: centro,
        uv: pos2(0.5, 0.5),
        color: Color32::WHITE,
    });
    for i in 0..=LADOS {
        let a = i as f32 / LADOS as f32 * std::f32::consts::TAU;
        malla.vertices.push(egui::epaint::Vertex {
            pos: centro + radio * vec2((a + giro).cos(), (a + giro).sin()),
            uv: pos2(0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()),
            color: Color32::WHITE,
        });
    }
    for i in 1..=LADOS {
        malla.indices.extend_from_slice(&[0, i, i + 1]);
    }
    ui.painter().add(Shape::mesh(malla));
}

fn disco(ui: &Ui, centro: Pos2, radio: f32) {
    let p = ui.painter();
    p.circle_filled(centro, radio, Color32::from_rgb(0x0d, 0x0c, 0x0b));
    let mut r = radio - 3.0;
    while r > radio * 0.46 {
        p.circle_stroke(centro, r, Stroke::new(1.0, Color32::from_white_alpha(9)));
        r -= 3.5;
    }
}

/// El anillo alrededor del vinilo, con el sonido que de verdad está sonando.
fn anillo(app: &mut App, ui: &Ui, now: Option<&NowPlaying>, centro: Pos2, radio: f32, largo: f32, color: Color32) {
    let sonando = app.visualizer_sounding(now);
    let muestras = if sonando {
        app.winamp.tap.window(crate::vis::WIDE_SAMPLES, app.visualizer_lag())
    } else {
        Vec::new()
    };
    let niveles = app.player_bar_analyser.step(&muestras, std::time::Instant::now());
    const RAYOS: usize = 96;
    let n = niveles.len();
    // Los graves marcan el paso del monacho.
    let bajos = n.min(6);
    super::bicho::oir(niveles.iter().take(bajos).sum::<f32>() / bajos.max(1) as f32);
    for i in 0..RAYOS {
        let a = i as f32 / RAYOS as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        // Espejado: los graves arriba y los agudos abajo, a los dos lados.
        let mitad = if i < RAYOS / 2 { i } else { RAYOS - 1 - i };
        let nivel = niveles[mitad * (n - 1) / (RAYOS / 2)].clamp(0.0, 1.0);
        let l = 3.0 + nivel * largo;
        let dir = vec2(a.cos(), a.sin());
        ui.painter().line_segment(
            [centro + dir * radio, centro + dir * (radio + l)],
            Stroke::new(2.4, color.gamma_multiply(0.3 + nivel * 0.7)),
        );
    }
}

fn boton_texto(ui: &mut Ui, sitio: Sitio, rect: Rect, id: &str, texto: &str, color: Color32) -> bool {
    mundo::marca(sitio, rect);
    let resp = ui.interact(rect, Id::unique(id), Sense::click());
    let t = ui.input(|i| i.time);
    let rect = mundo::golpe(Golpe::Boton(sitio), t, 0.5).map_or(rect, |(p, _)| {
        let k = (p * std::f32::consts::PI * 2.5).sin() * (1.0 - p);
        let tam = vec2(rect.width() * (1.0 + 0.10 * k), rect.height() * (1.0 - 0.32 * k));
        Rect::from_min_size(pos2(rect.center().x - tam.x / 2.0, rect.bottom() - tam.y), tam)
    });
    let encima = resp.hovered();
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(18),
        Stroke::new(1.0, if encima { color } else { borde() }),
        StrokeKind::Inside,
    );
    let tinta = if encima { color } else { Color32::WHITE };
    linea(ui, rect.center(), Align2::CENTER_CENTER, texto, theme::medium(13.0), tinta, rect.width());
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

// --- El riel ---------------------------------------------------------------

pub fn riel(app: &mut App, ui: &mut Ui) {
    let palette = app.palette;
    egui::Panel::left("inge-riel")
        .exact_size(RAIL_WIDTH)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new())
        .show(ui, |ui| {
            let area = ui.max_rect();
            let cara = Rect::from_min_max(
                pos2(area.left() + 8.0, area.top() + theme::titlebar_inset(ui.ctx()) + 8.0),
                pos2(area.right() - 2.0, area.bottom() - 10.0),
            );
            tarjeta(ui, cara);
            let x = cara.center().x;
            let mut y = cara.top() + 30.0;
            let entradas = [
                (Icon::House, "Inicio", Some(Page::Home)),
                (Icon::Search, "Buscar", Some(Page::Search)),
                (Icon::Library, "Biblioteca", None),
                (Icon::Heart, "Favoritas", Some(Page::LikedSongs)),
            ];
            for (icono, nombre, destino) in entradas {
                let rect = Rect::from_center_size(pos2(x, y), vec2(42.0, 42.0));
                let activo = match &destino {
                    Some(pagina) => app.page() == pagina,
                    None => app.settings.sidebar_visible,
                };
                if boton_icono(ui, rect, icono, nombre, activo, palette.accent) {
                    match destino {
                        Some(pagina) => app.actions.push(Action::Open(pagina)),
                        None => app.actions.push(Action::ToggleSidebar),
                    }
                }
                y += 50.0;
            }
            let giro = Rect::from_center_size(pos2(x, cara.bottom() - 30.0), vec2(42.0, 42.0));
            let (icono, nombre) = if cielo::girando() {
                (Icon::Pause, "Dejar quieto el terreno")
            } else {
                (Icon::Play, "Girar el terreno")
            };
            if boton_icono(ui, giro, icono, nombre, false, palette.accent) {
                cielo::alternar_giro();
            }
            let ajustes = Rect::from_center_size(pos2(x, cara.bottom() - 80.0), vec2(42.0, 42.0));
            if boton_icono(ui, ajustes, Icon::Settings, "Ajustes", app.page() == &Page::Settings, palette.accent) {
                app.actions.push(Action::Open(Page::Settings));
            }
        });
}

fn boton_icono(ui: &mut Ui, rect: Rect, icono: Icon, nombre: &str, activo: bool, color: Color32) -> bool {
    let resp = ui.interact(rect, Id::unique(("inge-riel", nombre)), Sense::click());
    if activo || resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(13), Color32::from_white_alpha(38));
    }
    let tinta = if activo {
        ENCENDIDO
    } else if resp.hovered() {
        super::blend(color, Color32::WHITE, 0.4)
    } else {
        Color32::WHITE
    };
    theme::paint_icon(ui, icono, rect.translate(vec2(0.0, 1.2)), 20.0, Color32::from_black_alpha(130));
    theme::paint_icon(ui, icono, rect, 20.0, tinta);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, nombre));
    resp.on_hover_text(nombre).clicked()
}

// --- El tablero ------------------------------------------------------------

/// Los tres mixes del día: primero los «Mix» de Spotify, luego los que sigan.
fn mixes(app: &App) -> Vec<Playlist> {
    let hechos = app.home.made_for_you.get().into_iter().flatten();
    let tops = app.home.top_mixes.get().into_iter().flatten();
    let todos: Vec<&Playlist> = hechos.chain(tops).collect();
    let mut elegidos: Vec<Playlist> = Vec::new();
    let es_mix = |p: &&&Playlist| p.name.to_lowercase().contains("mix");
    for p in todos.iter().filter(es_mix).chain(todos.iter()) {
        if elegidos.len() == 3 {
            break;
        }
        if elegidos.iter().all(|e| e.uri != p.uri) {
            elegidos.push((*p).clone());
        }
    }
    elegidos
}

fn tocar(app: &mut App, uri: String) {
    app.actions.push(Action::PlayContext {
        uri,
        offset_uri: None,
        offset_index: None,
    });
}

pub fn tablero(app: &mut App, ui: &mut Ui) {
    let ancho = ui.available_width();
    let alto = (ui.ctx().content_rect().height()
        - theme::top_bar_height()
        - theme::titlebar_inset(ui.ctx())
        - PILL_HEIGHT
        - 40.0)
        .max(440.0);
    let dos = ancho >= 600.0;
    let total = if dos { alto } else { alto * 1.7 };
    let (area, _) = ui.allocate_exact_size(vec2(ancho, total), Sense::hover());
    let (cancion, derecha) = if dos {
        let w = (ancho - 14.0) / 2.0;
        (
            Rect::from_min_size(area.min, vec2(w, alto)),
            Rect::from_min_size(area.min + vec2(w + 14.0, 0.0), vec2(w, alto)),
        )
    } else {
        (
            Rect::from_min_size(area.min, vec2(ancho, alto)),
            Rect::from_min_size(area.min + vec2(0.0, alto + 14.0), vec2(ancho, total - alto - 14.0)),
        )
    };
    lado_cancion(app, ui, cancion);
    // La letra entra deslizándose sobre la columna de la derecha.
    let abre = ui.ctx().animate_bool_with_time_and_easing(
        Id::unique("inge-letra-abre"),
        app.show_lyrics_panel,
        crate::motion::seconds(ui.ctx(), 0.6),
        egui::emath::easing::cubic_out,
    );
    if abre < 1.0 {
        let mut capa = ui.new_child(egui::UiBuilder::new().max_rect(derecha));
        capa.multiply_opacity((1.0 - abre * 1.6).max(0.0));
        lado_derecho(app, &mut capa, derecha.translate(vec2(-30.0 * abre, 0.0)));
    }
    if abre > 0.0 {
        let mut capa = ui.new_child(egui::UiBuilder::new().max_rect(derecha).id_salt("inge-letra-caja"));
        capa.multiply_opacity(abre);
        super::lyrics::tarjeta(app, &mut capa, derecha.translate(vec2(70.0 * (1.0 - abre), 0.0)));
    }
    // Lo que sigue empieza más abajo, para que no se asome tras la píldora.
    ui.add_space(PILL_HEIGHT + 34.0);
}

fn lado_cancion(app: &mut App, ui: &mut Ui, rect: Rect) {
    let palette = app.palette;
    let color = palette.accent;
    let t = ui.input(|i| i.time);
    let rect = rect.translate(mundo::hundido(Sitio::Cancion, t));
    mundo::marca(Sitio::Cancion, rect);
    tarjeta(ui, rect);
    let now = app.now_playing();
    let radio = ((rect.width() - 110.0) / 2.0)
        .min((rect.height() - 250.0) / 2.0)
        .clamp(80.0, 190.0);
    let largo = (radio * 0.22).min(30.0);
    let bloque = 2.0 * (radio + largo) + 122.0;
    let arriba = ((rect.height() - bloque) / 2.0).max(28.0);
    let centro = pos2(rect.center().x, rect.top() + arriba + radio + largo);

    anillo(app, ui, now.as_ref(), centro, radio + 8.0, largo, color);
    disco(ui, centro, radio);

    mundo::marca(Sitio::Disco, Rect::from_center_size(centro, vec2(radio, radio) * 2.0));
    let giro = mundo::angulo_disco();
    let url = now.as_ref().and_then(|n| n.art_url.clone().or_else(|| n.art_small.clone()));
    let etiqueta = radio * 0.52;
    ui.painter().circle_filled(centro, etiqueta + 6.0, Color32::from_rgb(0x0d, 0x0c, 0x0b));
    portada_redonda(ui, url.as_deref(), centro, etiqueta, giro);
    ui.painter().circle_stroke(centro, etiqueta + 5.0, Stroke::new(1.2, color));
    ui.painter().circle_filled(centro, 5.5, palette.window);

    let mut y = centro.y + radio + largo + 20.0;
    let ancho = rect.width() - 36.0;
    let (titulo, artista) = now.as_ref().map_or_else(
        || ("Nada sonando".to_owned(), "Escoge un mix o pídeselo al globo".to_owned()),
        |n| (n.title.clone(), n.subtitle.clone()),
    );
    y += titular(ui, pos2(centro.x, y), &titulo, palette.text, ancho) + 6.0;
    corrida(ui, pos2(centro.x, y), Align2::CENTER_TOP, &artista, theme::regular(14.0), palette.secondary, ancho);
    y += 30.0;

    let Some(now) = now else {
        return;
    };
    let letra = Rect::from_min_size(pos2(centro.x - 106.0, y), vec2(100.0, 34.0));
    let guardar = Rect::from_min_size(pos2(centro.x + 6.0, y), vec2(100.0, 34.0));
    if boton_texto(ui, Sitio::Letra, letra, "inge-letra", "Letra", color) {
        app.actions.push(Action::ToggleLyricsPanel);
    }
    let guardada = app.is_saved(&now.uri).unwrap_or(false);
    let rotulo = if guardada { "Guardada" } else { "Guardar" };
    if boton_texto(ui, Sitio::Guardar, guardar, "inge-guardar", rotulo, color) {
        app.actions.push(Action::ToggleSaved(now.uri.clone()));
    }
}

/// El título, que se hunde letra por letra cuando lo pisan.
/// Nunca se recorta: primero se achica y, si aún no cabe, baja a otra línea.
/// Devuelve cuánto ocupó de alto.
fn titular(ui: &Ui, arriba: Pos2, texto: &str, color: Color32, ancho: f32) -> f32 {
    let cabe = |tam: &f32| ui.painter().layout_no_wrap(texto.to_owned(), theme::bold(*tam), color).size().x <= ancho;
    let Some(tam) = [27.0, 25.0, 23.0, 21.0, 19.0].into_iter().find(cabe) else {
        return titular_doble(ui, arriba, texto, color, ancho);
    };
    let fuente = theme::bold(tam);
    let medir = |s: String| ui.painter().layout_no_wrap(s, fuente.clone(), color);
    let entero = medir(texto.to_owned()).size();
    let visible = entero.x;
    let izquierda = arriba.x - visible / 2.0;
    mundo::marca(
        Sitio::Titulo,
        Rect::from_min_size(pos2(izquierda, arriba.y), vec2(visible, entero.y)),
    );
    let mut x = 0.0;
    let mut letras = Vec::new();
    for c in texto.chars().take(80) {
        let galera = medir(c.to_string());
        let w = galera.size().x;
        letras.push((x, galera));
        x += w;
    }
    mundo::marcar_letras(
        letras
            .iter()
            .filter(|(_, g)| !g.text().trim().is_empty())
            .map(|(x, g)| pos2(izquierda + x + g.size().x / 2.0, arriba.y + 5.0))
            .collect(),
    );
    let t = ui.input(|i| i.time);
    let golpes: Vec<Option<(f32, f32)>> = (0..14).map(|i| mundo::golpe(Golpe::Letra(i), t, 0.55)).collect();
    if golpes.iter().all(Option::is_none) {
        ui.painter().text(arriba, Align2::CENTER_TOP, texto, fuente, color);
        return entero.y;
    }
    let mut cual = 0;
    for (x, galera) in letras {
        let mut baja = 0.0;
        if !galera.text().trim().is_empty() {
            if let Some((p, fuerza)) = golpes.get(cual).copied().flatten() {
                baja = (p * std::f32::consts::PI * 2.0).sin() * (1.0 - p) * 9.0 * fuerza;
            }
            cual += 1;
        }
        ui.painter().galley(pos2(izquierda + x, arriba.y + baja), galera, color);
    }
    entero.y
}

/// Un título larguísimo, en dos líneas centradas.
fn titular_doble(ui: &Ui, arriba: Pos2, texto: &str, color: Color32, ancho: f32) -> f32 {
    let mut job = egui::text::LayoutJob::simple(texto.to_owned(), theme::bold(19.0), color, ancho);
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 2;
    let galera = ui.painter().layout_job(job);
    let rect = galera.rect.translate(arriba.to_vec2());
    mundo::marca(Sitio::Titulo, rect);
    mundo::marcar_letras(
        galera
            .rows
            .first()
            .into_iter()
            .flat_map(|fila| fila.glyphs.iter().filter(|g| !g.chr.is_whitespace()).map(|g| arriba + fila.pos.to_vec2() + vec2(g.pos.x + g.advance_width / 2.0, 5.0)))
            .collect(),
    );
    ui.painter().galley(arriba, galera, color);
    rect.height()
}

fn lado_derecho(app: &mut App, ui: &mut Ui, rect: Rect) {
    let palette = app.palette;
    let color = palette.accent;
    let now = app.now_playing();
    let ahora = jiff::ZonedDateTime::now();
    let (hora, minuto) = (ahora.hour(), ahora.minute());
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(30));

    // Dónde estoy, saludo y frase.
    let t = ui.input(|i| i.time);
    let reloj = Rect::from_min_size(rect.min, vec2(rect.width(), 138.0))
        .translate(mundo::hundido(Sitio::Reloj, t));
    mundo::marca(Sitio::Reloj, reloj);
    tarjeta(ui, reloj);
    let x = reloj.left() + 22.0;
    let ancho = reloj.width() - 44.0;
    let (donde, altura) = lugar::actual(ui.ctx(), &app.dirs.config).map_or_else(
        || ("Ubicando…".to_owned(), String::new()),
        |r| (coordenadas(&r), format!("{} m s. n. m.", r.alt)),
    );
    linea(ui, pos2(x, reloj.top() + 16.0), Align2::LEFT_TOP, &donde, FontId::monospace(14.0), COORDENADAS, ancho);
    linea(ui, pos2(x, reloj.top() + 36.0), Align2::LEFT_TOP, &altura, FontId::monospace(10.5), palette.dim, ancho);
    linea(ui, pos2(x, reloj.top() + 62.0), Align2::LEFT_TOP, saludo(hora), theme::bold(21.0), palette.text, ancho);
    let sonando = now.as_ref().map(|n| format!("{} {}", n.title, n.subtitle)).unwrap_or_default();
    let dicho = frase(&sonando, hora, i32::from(hora) * 60 + i32::from(minuto));
    let galera = ui.painter().layout(dicho.to_owned(), theme::regular(13.5), palette.secondary, ancho);
    ui.painter().galley(pos2(x, reloj.top() + 92.0), galera, palette.secondary);

    // Mixes del día.
    let lista = mixes(app);
    let celda = (rect.width() - 44.0 - 2.0 * 14.0) / 3.0;
    let tapa = (celda * 0.84).min(120.0);
    let fijo = Rect::from_min_size(pos2(rect.left(), rect.top() + 152.0), vec2(rect.width(), tapa + 82.0));
    let cajon = fijo.translate(mundo::hundido(Sitio::Mixes, t));
    mundo::marca(Sitio::Mixes, cajon);
    tarjeta(ui, cajon);
    titulo_tarjeta(ui, cajon, "TUS MIXES DE HOY", palette.dim);
    let pide = app.art_px(tapa);
    for (i, mix) in lista.iter().enumerate() {
        let origen = pos2(cajon.left() + 22.0 + i as f32 * (celda + 14.0), cajon.top() + 42.0);
        let portada = Rect::from_min_size(origen, vec2(tapa, tapa));
        let zona = Rect::from_min_size(origen, vec2(celda, tapa + 30.0));
        let resp = ui.interact(zona, Id::unique(("inge-mix", i)), Sense::click());
        let salida = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.35);
        let portada = portada.translate(mundo::hundido(Sitio::Mix(i as u8), t));
        mundo::marca(Sitio::Mix(i as u8), portada);
        // Cuando el monacho jala el disco, sale de la funda y vuelve.
        let jalado = mundo::golpe(Golpe::Disco(i as u8), t, 1.6)
            .map_or(0.0, |(p, _)| (p * std::f32::consts::PI).sin());
        let eje = portada.center() + vec2(tapa * (0.24 + 0.14 * salida + 0.36 * jalado), -6.0 * jalado);
        let portada = portada.translate(vec2(-3.0, 2.0) * jalado);
        disco(ui, eje, tapa * 0.45);
        ui.painter().circle_stroke(eje, tapa * 0.45, Stroke::new(1.0, Color32::from_white_alpha(38)));
        ui.painter().circle_filled(eje, tapa * 0.14, color.gamma_multiply(0.5));
        let url = pick_image(&mix.images, pide).map(str::to_string);
        widgets::paint_cover(ui, &palette, url.as_deref(), portada, 12.0, Icon::Music, None);
        corrida(ui, pos2(portada.center().x, portada.bottom() + 8.0), Align2::CENTER_TOP, &mix.name, theme::regular(12.0), palette.secondary, celda);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            tocar(app, mix.uri.clone());
        }
    }
    if lista.is_empty() {
        linea(ui, cajon.center(), Align2::CENTER_CENTER, "Cargando tus mixes…", theme::regular(13.0), palette.dim, ancho);
    }

    // La cola.
    let cola = Rect::from_min_max(pos2(rect.left(), fijo.bottom() + 14.0), rect.max)
        .translate(mundo::hundido(Sitio::Cola, t));
    if cola.height() < 90.0 {
        return;
    }
    mundo::marca(Sitio::Cola, cola);
    tarjeta(ui, cola);
    titulo_tarjeta(ui, cola, "SIGUE EN LA COLA", palette.dim);
    pedir_cola(app, ui, now.as_ref());
    let caben = ((cola.height() - 50.0) / 54.0).floor().clamp(0.0, 6.0) as usize;
    let pide = app.art_px(42.0);
    let filas: Vec<(String, String, Option<String>)> = app
        .queue
        .get()
        .map(|c| {
            c.queue
                .iter()
                .take(caben)
                .map(|p| (p.name().to_owned(), p.subtitle(), p.image(pide).map(str::to_string)))
                .collect()
        })
        .unwrap_or_default();
    if filas.is_empty() {
        linea(ui, cola.center(), Align2::CENTER_CENTER, "La cola está vacía", theme::regular(13.0), palette.dim, ancho);
    }
    for (i, (nombre, quien, url)) in filas.iter().enumerate() {
        let fila = Rect::from_min_size(
            pos2(cola.left() + 14.0, cola.top() + 40.0 + i as f32 * 54.0),
            vec2(cola.width() - 28.0, 50.0),
        );
        mundo::marca(Sitio::Fila(i as u8), fila);
        let resp = ui.interact(fila, Id::unique(("inge-cola", i)), Sense::click());
        let fila = mundo::golpe(Golpe::Fila(i as u8), t, 0.7).map_or(fila, |(p, _)| {
            let sacude = (p * std::f32::consts::PI * 6.0).sin() * (1.0 - p);
            fila.translate(vec2(sacude * 7.0, (p * std::f32::consts::PI).sin() * 3.0))
        });
        if resp.hovered() {
            ui.painter().rect_filled(fila, CornerRadius::same(12), Color32::from_white_alpha(26));
        }
        let cara = Rect::from_center_size(pos2(fila.left() + 29.0, fila.center().y), vec2(42.0, 42.0));
        widgets::paint_cover(ui, &palette, url.as_deref(), cara, 21.0, Icon::Music, None);
        let tx = cara.right() + 12.0;
        let w = fila.right() - tx - 8.0;
        corrida(ui, pos2(tx, fila.top() + 7.0), Align2::LEFT_TOP, nombre, theme::medium(14.0), palette.text, w);
        corrida(ui, pos2(tx, fila.top() + 27.0), Align2::LEFT_TOP, quien, theme::regular(12.0), palette.dim, w);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            app.actions.push(Action::Open(Page::Queue));
        }
    }
}

/// La cola solo se pide cuando cambia la canción, o cada tanto si no llegó.
fn pedir_cola(app: &mut App, ui: &Ui, now: Option<&NowPlaying>) {
    let uri = now.map(|n| n.uri.clone()).unwrap_or_default();
    let t = ui.input(|i| i.time);
    let id = Id::unique("inge-cola-pedida");
    let (antes, cuando) = ui
        .ctx()
        .data(|d| d.get_temp::<(String, f64)>(id))
        .unwrap_or_default();
    let falta = app.queue.get().is_none() && t - cuando > 20.0;
    if !uri.is_empty() && (antes != uri || falta) {
        app.actions.push(Action::RefreshQueue);
        ui.ctx().data_mut(|d| d.insert_temp(id, (uri, t)));
    }
}

// --- El asistente ----------------------------------------------------------

#[derive(Clone, Default)]
struct Charla {
    abierta: bool,
    texto: String,
    respuesta: String,
    desde: f64,
    /// Hasta cuándo se deja ver lo que dijo sin que lo abran.
    hasta: f64,
    /// El DJ: escoge un mix y comenta lo que va sonando.
    dj: bool,
    van: u32,
    uri: String,
}

impl Charla {
    fn dice(&mut self, texto: impl Into<String>, t: f64, segundos: f64) {
        self.respuesta = texto.into();
        self.desde = t;
        self.hasta = t + segundos;
    }

    fn prende(&mut self, app: &mut App, t: f64) {
        let lista = mixes(app);
        let Some(mix) = (!lista.is_empty()).then(|| &lista[t as usize % lista.len()]) else {
            self.dice("Todavía no me cargan sus mixes, Inge. Pruebe en un momentico.", t, 7.0);
            return;
        };
        tocar(app, mix.uri.clone());
        self.dj = true;
        self.van = 0;
        self.uri = app.now_playing().map(|n| n.uri).unwrap_or_default();
        let noche = !(360.0..1080.0).contains(&cielo::ambiente().minutos);
        let dicho = if noche {
            format!("DJ Geoide al aire con «{}». Bajito, para no despertar al monacho.", mix.name)
        } else {
            format!("DJ Geoide al aire con «{}». Yo escojo y usted sigue solucionando.", mix.name)
        };
        self.dice(dicho, t, 9.0);
    }

    fn apaga(&mut self, t: f64) {
        self.dj = false;
        self.dice("Me callo. Usted manda.", t, 5.0);
    }

    /// Comenta cada canción nueva. Cada tercera, el monacho se pone celoso.
    fn comenta(&mut self, now: Option<&NowPlaying>, t: f64) {
        let Some(now) = now.filter(|n| self.dj && n.uri != self.uri) else {
            return;
        };
        self.uri.clone_from(&now.uri);
        self.van += 1;
        if self.van.is_multiple_of(3) {
            super::bicho::celoso();
        }
        let (titulo, quien) = (&now.title, &now.subtitle);
        let dicho = match self.van % 4 {
            0 => format!("Sigue «{titulo}», de {quien}. Esta va fija, Inge."),
            1 => format!("Cambio de capa: ahora «{titulo}», con {quien}."),
            2 => format!("Se la dejo calibrada: «{titulo}»."),
            _ => format!("Esto pega con lo que veníamos oyendo: {quien}."),
        };
        self.dice(dicho, t, 7.0);
    }
}

/// Los altos y los huecos del geoide: latitud, longitud, cuánto y qué tan
/// ancho. Alto en Nueva Guinea y el Atlántico norte, hundido al sur de India.
const BULTOS: [[f32; 4]; 12] = [
    [-5.0, 147.0, 1.0, 26.0],
    [58.0, -22.0, 0.85, 24.0],
    [-46.0, 45.0, 0.65, 24.0],
    [-20.0, -70.0, 0.5, 18.0],
    [42.0, 20.0, 0.5, 16.0],
    [4.0, 79.0, -1.35, 23.0],
    [56.0, -86.0, -0.65, 24.0],
    [25.0, -62.0, -0.65, 20.0],
    [-74.0, -165.0, -0.75, 28.0],
    [22.0, -128.0, -0.55, 24.0],
    [45.0, 92.0, -0.6, 18.0],
    [62.0, 100.0, -0.35, 20.0],
];
const RAMPA: [(f32, [f32; 3]); 6] = [
    (-1.25, [44.0, 58.0, 168.0]),
    (-0.6, [48.0, 132.0, 214.0]),
    (-0.2, [92.0, 196.0, 196.0]),
    (0.1, [134.0, 206.0, 122.0]),
    (0.45, [242.0, 206.0, 92.0]),
    (1.05, [222.0, 78.0, 58.0]),
];
const PARALELOS: usize = 20;
const MERIDIANOS: usize = 40;

fn ondulacion(lat: f32, lon: f32) -> f32 {
    let suma: f32 = BULTOS
        .iter()
        .map(|&[a, b, alto, ancho]| {
            let (a, b) = (a.to_radians(), b.to_radians());
            let c = lat.sin() * a.sin() + lat.cos() * a.cos() * (lon - b).cos();
            let d = c.clamp(-1.0, 1.0).acos().to_degrees();
            alto * (-d * d / (2.0 * ancho * ancho)).exp()
        })
        .sum();
    suma.clamp(-1.25, 1.05)
}

fn color_ondulacion(n: f32) -> [f32; 3] {
    let i = RAMPA[1..RAMPA.len() - 1].iter().take_while(|(v, _)| n > *v).count();
    let ((a, x), (b, y)) = (RAMPA[i], RAMPA[i + 1]);
    let k = ((n - a) / (b - a)).clamp(0.0, 1.0);
    std::array::from_fn(|c| x[c] + (y[c] - x[c]) * k)
}

thread_local! {
    /// Latitud, longitud y ondulación de cada nudo de la malla.
    static GEOIDE: Vec<[f32; 3]> = (0..=PARALELOS)
        .flat_map(|i| {
            (0..MERIDIANOS).map(move |j| {
                let lat = (i as f32 / PARALELOS as f32 - 0.5) * std::f32::consts::PI;
                let lon = j as f32 / MERIDIANOS as f32 * std::f32::consts::TAU;
                [lat, lon, ondulacion(lat, lon)]
            })
        })
        .collect();
}

/// La Tierra como la ve un geodesta: el geoide exagerado, girando.
fn globo(ui: &Ui, centro: Pos2, t: f32, habla: bool, dj: bool) {
    let p = ui.painter();
    let giro = mundo::angulo_mundo() * 0.8;
    let (si, ci) = 0.38_f32.sin_cos();
    // Cada nudo: dónde cae en pantalla, hacia dónde mira y su ondulación.
    let nudos: Vec<(Pos2, [f32; 3], f32)> = GEOIDE.with(|g| {
        g.iter()
            .map(|&[lat, lon, n]| {
                let habla = if habla { 0.05 * (t * 13.0 + lat * 5.0).sin() } else { 0.0 };
                let k = ORB * 0.34 * (1.0 + 0.15 * n + habla);
                let (x, y, z) = (lat.cos() * (lon + giro).sin(), lat.sin(), lat.cos() * (lon + giro).cos());
                let (y, z) = (y * ci - z * si, y * si + z * ci);
                (centro + vec2(x, -y) * k, [x, y, z], n)
            })
            .collect()
    });
    let en = |i: usize, j: usize| &nudos[i * MERIDIANOS + j % MERIDIANOS];
    let mut malla = egui::Mesh::default();
    for i in 0..PARALELOS {
        for j in 0..MERIDIANOS {
            let cuatro = [en(i, j), en(i, j + 1), en(i + 1, j + 1), en(i + 1, j)];
            if cuatro.iter().map(|q| q.1[2]).sum::<f32>() < 0.0 {
                continue;
            }
            let base = malla.vertices.len() as u32;
            for (pos, [x, y, z], n) in cuatro {
                let luz = 0.42 + 0.72 * (-0.42 * x + 0.5 * y + 0.75 * z).max(0.0);
                let [r, g, b] = color_ondulacion(*n).map(|c| (c * luz).min(255.0) as u8);
                malla.colored_vertex(*pos, Color32::from_rgb(r, g, b));
            }
            malla.add_triangle(base, base + 1, base + 2);
            malla.add_triangle(base, base + 2, base + 3);
        }
    }
    p.add(Shape::mesh(malla));
    let fino = Stroke::new(0.7, Color32::from_white_alpha(56));
    let traza = |a: &(Pos2, [f32; 3], f32), b: &(Pos2, [f32; 3], f32)| {
        if a.1[2] > 0.0 && b.1[2] > 0.0 {
            p.line_segment([a.0, b.0], fino);
        }
    };
    for i in (0..=PARALELOS).step_by(5) {
        (0..MERIDIANOS).for_each(|j| traza(en(i, j), en(i, j + 1)));
    }
    for j in (0..MERIDIANOS).step_by(5) {
        (0..PARALELOS).for_each(|i| traza(en(i, j), en(i + 1, j)));
    }
    let r = ORB * 0.45;
    if dj || habla {
        // Arcos de instrumento alrededor.
        let v = t * if habla { 3.0 } else { 1.0 };
        for desde in [v, v + std::f32::consts::PI] {
            let puntos = (0..=16)
                .map(|i| {
                    let a = desde + 1.2 * i as f32 / 16.0;
                    centro + r * vec2(a.cos(), a.sin())
                })
                .collect();
            p.add(Shape::line(puntos, Stroke::new(1.6, Color32::from_white_alpha(176))));
        }
    }
    // El satélite.
    let s = t * 1.1;
    if s.sin() > -0.2 {
        p.circle_filled(centro + vec2(s.cos() * r, s.sin() * r * 0.42), 2.2, Color32::WHITE);
    }
}

fn nombres_de_playlists(app: &App) -> Vec<(String, String)> {
    app.library
        .playlists
        .get()
        .into_iter()
        .flatten()
        .chain(app.home.made_for_you.get().into_iter().flatten())
        .map(|p| (p.name.to_lowercase(), p.uri.clone()))
        .collect()
}

/// Entiende órdenes sencillas en español y devuelve qué contestar.
fn obedecer(app: &mut App, orden: &str) -> String {
    let o = orden.trim().to_lowercase();
    let tiene = |palabras: &[&str]| palabras.iter().any(|p| o.contains(p));
    let sonando = app.now_playing().is_some_and(|n| n.playing);
    if tiene(&["pausa", "silencio", "detén", "deten", "para la"]) {
        if sonando {
            app.actions.push(Action::TogglePlay);
        }
        return "En pausa, Inge.".into();
    }
    if tiene(&["siguiente", "cambia", "otra"]) && !o.starts_with("pon") {
        app.actions.push(Action::Next);
        return "Va la siguiente.".into();
    }
    if tiene(&["anterior", "devuelve", "regresa"]) {
        app.actions.push(Action::Previous);
        return "Devuelvo una.".into();
    }
    if tiene(&["sube", "más duro", "mas duro"]) {
        app.actions.push(Action::VolumeBy(10));
        return "Subiéndole.".into();
    }
    if tiene(&["baja", "bajito", "más suave el volumen"]) {
        app.actions.push(Action::VolumeBy(-10));
        return "Bajándole.".into();
    }
    if tiene(&["letra"]) {
        if !app.show_lyrics_panel {
            app.actions.push(Action::ToggleLyricsPanel);
        }
        return "Ahí le va la letra.".into();
    }
    if tiene(&["aleatorio", "revuelve", "mezcla"]) {
        app.actions.push(Action::ToggleShuffle);
        return "Aleatorio cambiado.".into();
    }
    if o == "play" || tiene(&["sigue", "reanuda", "continúa", "continua", "dale"]) {
        if !sonando {
            app.actions.push(Action::TogglePlay);
        }
        return "Sigue sonando.".into();
    }
    if tiene(&["favorit", "me gustan", "mis likes"]) {
        if let Some(uri) = app.user.as_ref().map(|u| crate::link::liked_songs_uri(&u.id)) {
            tocar(app, uri);
            return "Van tus favoritas.".into();
        }
    }
    let mut pedido = o.as_str();
    for prefijo in ["ponme ", "pon ", "quiero oír ", "quiero oir ", "quiero ", "reproduce ", "algo de ", "algo ", "música de ", "musica de ", "los ", "las ", "a "] {
        pedido = pedido.strip_prefix(prefijo).unwrap_or(pedido);
    }
    let pedido = pedido.trim().to_owned();
    if pedido.is_empty() {
        return "¿Qué le pongo, Inge?".into();
    }
    if tiene(&["qgis", "estudi", "concentr", "tranqui", "programar", "programando", "relaj"]) {
        app.actions.push(Action::PlaySearch {
            kind: "playlist".into(),
            query: "lofi para concentrarse".into(),
        });
        return "Modo concentración. Algo sin sobresaltos.".into();
    }
    if let Some((nombre, uri)) = nombres_de_playlists(app)
        .into_iter()
        .find(|(nombre, _)| nombre.contains(&pedido))
    {
        tocar(app, uri);
        return format!("De una: «{nombre}».");
    }
    let (kind, dicho) = if pedido.contains("corrido") {
        ("playlist", "Listo, Inge. Van los corridos.".to_owned())
    } else {
        ("artist", format!("Buscando «{pedido}»…"))
    };
    app.actions.push(Action::PlaySearch {
        kind: kind.into(),
        query: pedido,
    });
    dicho
}

/// Lo que flota sobre todo: el globo y, al abrirlo, la conversación.
pub fn asistente(app: &mut App, ctx: &egui::Context) {
    let palette = app.palette;
    let id = Id::unique("inge-charla");
    let mut charla = ctx.data(|d| d.get_temp::<Charla>(id)).unwrap_or_default();
    let t = ctx.input(|i| i.time);
    charla.comenta(app.now_playing().as_ref(), t);
    let letras = ((t - charla.desde) * 42.0).max(0.0) as usize;
    let escribiendo = letras < charla.respuesta.chars().count();

    egui::Area::new(Id::unique("inge-orbe"))
        .anchor(Align2::RIGHT_BOTTOM, vec2(-14.0, -14.0))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(ORB, ORB), Sense::click());
            mundo::marca(Sitio::Orbe, rect);
            vidrio::lamina(ui.painter(), rect, ORB / 2.0, vidrio::OSCURO, vidrio::BORROSO);
            globo(ui, rect.center(), t as f32, escribiendo, charla.dj || resp.hovered());
            if resp.on_hover_text("Pídeme algo, Inge").clicked() {
                charla.abierta = !charla.abierta;
                if charla.abierta {
                    let dicho = if charla.dj { "Aquí sigo, Inge. ¿Le cambio la onda?" } else { "A la orden, Inge. ¿Qué pongo?" };
                    charla.dice(dicho, t, 0.0);
                } else {
                    charla.hasta = 0.0;
                }
            }
        });

    if charla.abierta || t < charla.hasta {
        egui::Area::new(Id::unique("inge-panel"))
            .anchor(Align2::RIGHT_BOTTOM, vec2(-14.0, -(ORB + 26.0)))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let desde = vidrio::marca(ui.ctx(), ui.layer_id());
                // Aquí sí se desenfoca, que queda encima de otras letras.
                vidrio::copiar(ui.painter(), ctx.content_rect());
                let fondo = ui.painter().add(Shape::Noop);
                let marco = egui::Frame::new()
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_width(340.0);
                        let visto: String = charla.respuesta.chars().take(letras).collect();
                        ui.label(egui::RichText::new(format!("● {visto}")).font(FontId::monospace(13.0)).color(palette.text));
                        if !charla.abierta {
                            return;
                        }
                        ui.add_space(10.0);
                        let caja = ui.add(
                            egui::TextEdit::singleline(&mut charla.texto)
                                .hint_text("> pídeme algo")
                                .desired_width(f32::INFINITY)
                                .font(FontId::monospace(13.0))
                                .margin(egui::Margin::symmetric(10, 8)),
                        );
                        let enviar = caja.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let mut orden = enviar.then(|| std::mem::take(&mut charla.texto));
                        ui.add_space(6.0);
                        let rotulo = if charla.dj { "Apagar el DJ" } else { "Prender el DJ" };
                        if ui.add(egui::Button::new(egui::RichText::new(rotulo).size(13.0).color(ENCENDIDO)).frame(false)).clicked() {
                            if charla.dj {
                                charla.apaga(t);
                            } else {
                                charla.prende(app, t);
                            }
                        }
                        for sugerencia in ["ponme corridos", "algo tranquilo para QGIS", "pon mis favoritas"] {
                            let boton = egui::Button::new(egui::RichText::new(sugerencia).size(12.0).color(palette.dim)).frame(false);
                            if ui.add(boton).clicked() {
                                orden = Some(sugerencia.to_owned());
                            }
                        }
                        if let Some(orden) = orden.filter(|o| !o.trim().is_empty()) {
                            let o = orden.to_lowercase();
                            let dj = o.split(|c: char| !c.is_alphanumeric()).any(|p| p == "dj");
                            if dj && ["apaga", "quita", "calla"].iter().any(|p| o.contains(p)) {
                                charla.apaga(t);
                            } else if dj || (charla.dj && o.contains("onda")) {
                                charla.prende(app, t);
                            } else {
                                let dicho = obedecer(app, &orden);
                                charla.dice(dicho, t, 0.0);
                            }
                        }
                        if enviar {
                            caja.request_focus();
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            charla.abierta = false;
                        }
                    });
                let placa = vidrio::formas(marco.response.rect, 22.0, 0.18, 3.0, 1.0);
                ui.painter().set(fondo, Shape::Vec(placa));
                vidrio::sombrear(ui.ctx(), ui.layer_id(), desde);
            });
    }
    ctx.data_mut(|d| d.insert_temp(id, charla));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_geoide_se_hunde_en_la_india_y_sube_en_nueva_guinea() {
        let n = |lat: f32, lon: f32| ondulacion(lat.to_radians(), lon.to_radians());
        assert!(n(4.0, 79.0) < -1.0);
        assert!(n(-5.0, 147.0) > 0.8);
        assert_eq!(color_ondulacion(-1.25), RAMPA[0].1);
        assert_eq!(color_ondulacion(1.05), RAMPA[5].1);
    }

    #[test]
    fn el_dj_comenta_solo_lo_nuevo() {
        let mut charla = Charla { dj: true, ..Charla::default() };
        charla.comenta(None, 1.0);
        assert!(charla.respuesta.is_empty());
        charla.apaga(2.0);
        assert!(!charla.dj && charla.hasta > 2.0);
    }

    #[test]
    fn la_frase_sigue_lo_que_suena() {
        assert!(frase("Fuerza Regida TE ACUERDAS", 15, 0).contains("corrido"));
        assert!(frase("SENDÉ Ryan Castro", 15, 0).contains("parche"));
        assert!(frase("", 8, 0).contains("escucha"));
        assert_eq!(saludo(8), "Buenos días, Inge.");
        assert_eq!(saludo(22), "Buenas noches, Inge.");
    }
}
