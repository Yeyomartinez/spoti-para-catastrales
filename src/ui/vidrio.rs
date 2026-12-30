//! Vidrio esmerilado: láminas que dejan ver, desenfocado y un poco torcido en
//! los bordes, lo que ya se pintó detrás.
//!
//! `copiar` guarda lo que hay en pantalla hasta ese momento y `lamina` pinta
//! una placa redondeada que lo refracta.

use std::sync::{Arc, Mutex};

use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{Color32, CornerRadius, Painter, Rect, Shape, Stroke, StrokeKind};

const VERTICE: &str = r"
in vec2 aP;
void main() { gl_Position = vec4(aP, 0.0, 1.0); }
";

const FRAGMENTO: &str = r"
precision highp float;
out vec4 color;
uniform sampler2D uFondo;
uniform vec2 uR;
uniform vec4 uCaja;
uniform float uRadio, uPpp, uOscuro, uLod, uAlfa;
float sd(vec2 p, vec2 b) {
    vec2 q = abs(p) - b + uRadio;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - uRadio;
}
void main() {
    vec2 c = (uCaja.xy + uCaja.zw) * 0.5, b = (uCaja.zw - uCaja.xy) * 0.5, p = gl_FragCoord.xy - c;
    float d = sd(p, b);
    float a = clamp(0.5 - d, 0.0, 1.0) * uAlfa;
    vec2 n = vec2(sd(p + vec2(1, 0), b) - sd(p - vec2(1, 0), b), sd(p + vec2(0, 1), b) - sd(p - vec2(0, 1), b));
    n /= max(length(n), 0.001);
    // Cerca del borde el vidrio es curvo y tuerce lo de atrás.
    float canto = smoothstep(-20.0 * uPpp, 0.0, d);
    vec2 uv = gl_FragCoord.xy - n * canto * canto * 26.0 * uPpp;
    vec3 s = textureLod(uFondo, uv / uR, max(uLod, 0.0)).rgb * 2.0;
    float suma = 2.0, paso = exp2(uLod) * 1.15;
    for (int i = 0; i < 12; i++) {
        float g = float(i) * 2.39996, r = sqrt((float(i) + 0.5) / 12.0) * 2.2;
        s += textureLod(uFondo, (uv + vec2(cos(g), sin(g)) * r * paso) / uR, max(uLod, 0.0)).rgb;
        suma += 1.0;
    }
    s /= suma;
    float lum = dot(s, vec3(0.30, 0.59, 0.11));
    s = max(mix(vec3(lum), s, 1.10), 0.0) * (1.0 - uOscuro);
    // Lo muy claro se baja un poquito para que la letra blanca se lea.
    s /= 1.0 + max(lum - 0.60, 0.0) * (0.30 + 2.0 * uOscuro);
    float filo = smoothstep(-1.7 * uPpp, -0.3 * uPpp, d);
    float brillo = dot(n, normalize(vec2(-0.45, 0.89)));
    s += filo * (0.10 + 0.42 * brillo * brillo);
    s += canto * canto * 0.05 * (0.5 + 0.5 * brillo);
    s += 0.035 * smoothstep(0.2, 1.0, p.y / b.y);
    color = vec4(s * a, a);
}
";

struct Lente {
    programa: glow::Program,
    vao: glow::VertexArray,
    textura: glow::Texture,
    tam: [u32; 2],
}

static LENTE: Mutex<Option<Result<Lente, ()>>> = Mutex::new(None);

unsafe fn preparar(gl: &glow::Context) -> Result<Lente, String> {
    unsafe {
        let version = egui_glow::ShaderVersion::get(gl).version_declaration();
        let programa = gl.create_program()?;
        for (tipo, fuente) in [(glow::VERTEX_SHADER, VERTICE), (glow::FRAGMENT_SHADER, FRAGMENTO)] {
            let sombreador = gl.create_shader(tipo)?;
            gl.shader_source(sombreador, &format!("{version}\n{fuente}"));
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
        let vao = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vao));
        let cuadrado = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(cuadrado));
        let puntos: Vec<u8> = [-1.0_f32, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0]
            .iter()
            .flat_map(|x| x.to_ne_bytes())
            .collect();
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &puntos, glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
        gl.bind_vertex_array(None);
        Ok(Lente {
            programa,
            vao,
            textura: gl.create_texture()?,
            tam: [0, 0],
        })
    }
}

fn con_lente(gl: &glow::Context, f: impl FnOnce(&mut Lente)) {
    let mut guardada = LENTE.lock().unwrap_or_else(|e| e.into_inner());
    let lente = guardada.get_or_insert_with(|| {
        unsafe { preparar(gl) }.map_err(|error| log::warn!("sin vidrio: {error}"))
    });
    if let Ok(lente) = lente {
        f(lente);
    }
}

/// Guarda lo pintado hasta aquí, para que las láminas que siguen lo muestren.
pub fn copiar(pintor: &Painter, zona: Rect) {
    pintor.add(egui::PaintCallback {
        rect: zona,
        callback: Arc::new(egui_glow::CallbackFn::new(|info, painter| {
            let gl = painter.gl();
            let [w, h] = info.screen_size_px;
            con_lente(gl, |lente| unsafe {
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(lente.textura));
                if lente.tam != [w, h] {
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGBA8 as i32,
                        w as i32,
                        h as i32,
                        0,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(None),
                    );
                    for (cual, valor) in [
                        (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                        (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                        (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                        (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                    ] {
                        gl.tex_parameter_i32(glow::TEXTURE_2D, cual, valor as i32);
                    }
                    lente.tam = [w, h];
                }
                gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 0, 0, w as i32, h as i32);
                gl.generate_mipmap(glow::TEXTURE_2D);
            });
        })),
    });
}

/// Qué tan ahumado y qué tan desenfocado va todo el vidrio: casi nada.
pub const OSCURO: f32 = 0.0;
pub const BORROSO: f32 = -0.6;

/// Una placa de vidrio. `oscuro` va de 0 (transparente) a 1, y `borroso` es
/// qué tanto se desenfoca lo de atrás (0 casi nada, 4 harto).
pub fn lamina(pintor: &Painter, rect: Rect, radio: f32, oscuro: f32, borroso: f32) {
    let alfa = pintor.opacity();
    if alfa > 0.0 && rect.is_positive() {
        pintor.extend(formas(rect, radio, oscuro, borroso, alfa));
    }
}

/// Las piezas de una placa, para ponerlas detrás de algo ya dibujado.
pub fn formas(rect: Rect, radio: f32, oscuro: f32, borroso: f32, alfa: f32) -> Vec<Shape> {
    let sombra = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: Color32::from_black_alpha(34).gamma_multiply(alfa),
    };
    let esquina = CornerRadius::same(radio as u8);
    let placa = egui::PaintCallback {
        rect,
        callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
            let gl = painter.gl();
            let ppp = info.pixels_per_point;
            let [w, h] = info.screen_size_px.map(|v| v as f32);
            con_lente(gl, |lente| unsafe {
                gl.use_program(Some(lente.programa));
                let u = |nombre: &str| gl.get_uniform_location(lente.programa, nombre);
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(lente.textura));
                gl.uniform_1_i32(u("uFondo").as_ref(), 0);
                gl.uniform_2_f32(u("uR").as_ref(), w, h);
                gl.uniform_4_f32(
                    u("uCaja").as_ref(),
                    rect.left() * ppp,
                    h - rect.bottom() * ppp,
                    rect.right() * ppp,
                    h - rect.top() * ppp,
                );
                gl.uniform_1_f32(u("uRadio").as_ref(), radio * ppp);
                gl.uniform_1_f32(u("uPpp").as_ref(), ppp);
                gl.uniform_1_f32(u("uOscuro").as_ref(), oscuro);
                gl.uniform_1_f32(u("uLod").as_ref(), borroso);
                gl.uniform_1_f32(u("uAlfa").as_ref(), alfa);
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                gl.bind_vertex_array(Some(lente.vao));
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                gl.bind_vertex_array(None);
            });
        })),
    };
    // Un hilo de luz, que además dibuja la caja si la lámina no se pudo hacer.
    let hilo = egui::epaint::RectShape::stroke(
        rect,
        esquina,
        Stroke::new(1.0, Color32::from_white_alpha(46).gamma_multiply(alfa)),
        StrokeKind::Inside,
    );
    vec![sombra.as_shape(rect, esquina).into(), placa.into(), hilo.into()]
}

/// Dónde va la lista de dibujos de una capa.
pub fn marca(ctx: &egui::Context, capa: egui::LayerId) -> egui::layers::ShapeIdx {
    ctx.graphics_mut(|g| g.entry(capa).next_idx())
}

/// Le pone sombra a todo el texto que se pintó en la capa desde `desde`: con
/// el vidrio en cero es lo que deja leer sobre una nube.
pub fn sombrear(ctx: &egui::Context, capa: egui::LayerId, desde: egui::layers::ShapeIdx) {
    ctx.graphics_mut(|g| {
        let lista = g.entry(capa);
        let hasta = lista.next_idx();
        for i in desde.0..hasta.0 {
            lista.mutate_shape(egui::layers::ShapeIdx(i), |s| con_sombra(&mut s.shape));
        }
    });
}

/// El color con el que de verdad se va a ver un texto.
fn color_de(texto: &egui::epaint::TextShape) -> Color32 {
    let propio = || {
        let vertices = texto.galley.rows.iter().flat_map(|fila| &fila.row.visuals.mesh.vertices);
        vertices.map(|v| v.color).max_by_key(Color32::a).filter(|c| *c != Color32::PLACEHOLDER)
    };
    texto.override_text_color.or_else(propio).unwrap_or(texto.fallback_color)
}

fn con_sombra(forma: &mut Shape) {
    match forma {
        Shape::Vec(varias) => varias.iter_mut().for_each(con_sombra),
        Shape::Text(texto) => {
            // La sombra se apaga con su texto, y al texto oscuro no le sirve.
            let color = color_de(texto);
            let luz = (f32::from(color.r()) + f32::from(color.g()) + f32::from(color.b())) / 3.0;
            let fuerza = f32::from(color.a()) / 255.0 * texto.opacity_factor;
            if fuerza < 0.02 || luz < 110.0 * f32::from(color.a()) / 255.0 {
                return;
            }
            let copia = |x: f32, y: f32, alfa: u8| {
                let mut s = texto.clone();
                s.pos += egui::vec2(x, y);
                s.underline = Stroke::NONE;
                s.override_text_color = Some(Color32::from_black_alpha((f32::from(alfa) * fuerza * fuerza) as u8));
                s.opacity_factor = 1.0;
                Shape::Text(s)
            };
            let sombras = [copia(0.0, 1.0, 120), copia(0.7, 1.6, 70), copia(-0.7, 1.6, 70)];
            let arriba = forma.clone();
            *forma = Shape::Vec(sombras.into_iter().chain([arriba]).collect());
        }
        _ => {}
    }
}
