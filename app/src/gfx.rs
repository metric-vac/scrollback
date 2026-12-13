//! Drawing helpers: palettes, type, shapes, easing and the shaders.

use crate::data::Platform;
use macroquad::models::Vertex;
use macroquad::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const BLACK: Color = hex(0x000000);
pub const INK: Color = hex(0x161823);
pub const RED: Color = hex(0xFE2C55);
pub const CYAN: Color = hex(0x25F4EE);
pub const WHITE: Color = hex(0xFFFFFF);
pub const YT_RED: Color = hex(0xFF0033);
pub const YT_INK: Color = hex(0x0F0F0F);
/// Instagram's corner-to-corner gradient.
pub const GRAM: [Color; 4] = [hex(0xFFC93C), hex(0xF56A1E), hex(0xD62976), hex(0x8A2FC0)];

/// A colour along a list of stops, 0..1.
pub fn ramp(stops: &[Color], t: f32) -> Color {
    let x = t.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let i = (x as usize).min(stops.len() - 2);
    mix(stops[i], stops[i + 1], x - i as f32)
}

/// Stage width in design units. Height follows the window, never less than 9:16.
pub const W: f32 = 390.0;
pub const MIN_H: f32 = W * 16.0 / 9.0;

pub const fn hex(v: u32) -> Color {
    Color::new(((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, 1.0)
}
pub fn fade(c: Color, a: f32) -> Color {
    Color { a: c.a * a.clamp(0.0, 1.0), ..c }
}
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::from_vec(a.to_vec().lerp(b.to_vec(), t.clamp(0.0, 1.0)))
}

// ---- easing ---------------------------------------------------------------

/// 0..1 progress of a move that starts at `delay` and lasts `dur`.
pub fn prog(t: f32, delay: f32, dur: f32) -> f32 {
    ((t - delay) / dur).clamp(0.0, 1.0)
}
pub fn expo(t: f32) -> f32 {
    if t >= 1.0 { 1.0 } else { 1.0 - 2f32.powf(-10.0 * t) }
}
/// Overshoots by a few percent, then settles.
pub fn pop(t: f32) -> f32 {
    if t >= 1.0 { 1.0 } else { 1.0 - (-7.0 * t).exp() * (t * 9.0).cos() * (1.0 - t) }
}
pub fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}
/// Frame-rate independent approach.
pub fn approach(v: &mut f32, target: f32, rate: f32, dt: f32) {
    *v = target + (*v - target) * (-rate * dt).exp();
}

// ---- fonts and materials --------------------------------------------------

#[derive(Clone, Copy)]
pub enum Face {
    /// Expanded black: numbers and headlines.
    Big,
    /// Condensed extra bold: long names and words that fill a line.
    Slim,
    Bold,
    Text,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Assets {
    /// Font files by platform, then [`Face`].
    faces: [[&'static [u8]; 4]; 3],
    /// Loaded fonts by platform, face and size band: see [`band`].
    fonts: RefCell<HashMap<(usize, usize, i32), Font>>,
    backdrops: [Material; 3],
    split: Material,
    /// The viewer's own pictures by path, and when each arrived.
    photos: RefCell<HashMap<String, (Texture2D, f64)>>,
}

const VERTEX: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying highp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}";

/// Flat colour with slow liquid shapes pooling at the edges, printed twice and
/// slightly out of register. The middle stays clear for type.
const LIQUID: &str = "#version 100
precision highp float;
varying vec2 uv;
uniform vec4 bg;
uniform vec4 blob_a;
uniform vec4 blob_b;
uniform vec4 overlap;
uniform vec4 size; // width, height (design units), softness, time
uniform vec2 lean;
uniform vec2 tuck; // pushes the shapes further off the edges
float field(vec2 p) {
    float t = size.w;
    vec2 s = size.xy;
    float f = 0.0;
    vec2 c;
    c = vec2(s.x * 0.5 + 190.0 + tuck.x + 26.0 * sin(t * 0.31), 18.0 - tuck.y + 34.0 * cos(t * 0.27)) - p;  f += 12500.0 / dot(c, c);
    c = vec2(s.x * 0.5 + 60.0 + 60.0 * sin(t * 0.21 + 1.0) + tuck.x, -48.0 - tuck.y + 22.0 * cos(t * 0.4)) - p; f += 5200.0 / dot(c, c);
    c = vec2(s.x * 0.5 - 205.0 - tuck.x + 24.0 * cos(t * 0.25), s.y - 8.0 + tuck.y + 30.0 * sin(t * 0.33)) - p; f += 13500.0 / dot(c, c);
    c = vec2(s.x * 0.5 - 70.0 - tuck.x * 2.0 + 70.0 * cos(t * 0.19 + 2.0), s.y + 52.0 + tuck.y + 20.0 * sin(t * 0.37)) - p; f += 6500.0 / dot(c, c);
    c = vec2(s.x * 0.5 + 215.0 + 12.0 * sin(t * 0.5), s.y * 0.62 + 60.0 * sin(t * 0.17)) - p; f += 1500.0 / dot(c, c);
    return f;
}
void main() {
    vec2 p = uv * size.xy;
    float w = size.z;
    float a = smoothstep(1.0 - w, 1.0 + w, field(p + lean));
    float b = smoothstep(1.0 - w, 1.0 + w, field(p - lean));
    vec4 c = mix(bg, blob_a, a);
    c = mix(c, blob_b, b);
    c = mix(c, overlap, a * b);
    gl_FragColor = vec4(c.rgb, 1.0);
}";

/// Instagram: one gradient rising out of the bottom-left corner, slowly folding.
const GRADIENT: &str = "#version 100
precision highp float;
varying vec2 uv;
uniform vec4 bg;
uniform vec4 blob_a;
uniform vec4 blob_b;
uniform vec4 overlap;
uniform vec4 size;
uniform vec2 lean;
uniform vec2 tuck;
void main() {
    float t = size.w;
    // From the window's corner, stretched less than fully on wide windows.
    vec2 p = uv * size.xy / vec2(max(390.0, size.x * 0.72), size.y);
    p += lean * 0.0016;
    p.x += 0.10 * sin(p.y * 3.1 + t * 0.31) + 0.05 * sin(p.y * 6.3 - t * 0.23);
    p.y += 0.07 * sin(p.x * 2.7 - t * 0.27) + 0.04 * cos(p.x * 5.1 + t * 0.19);
    float d = length((p - vec2(-0.05, 1.08)) * vec2(0.62, 0.95));
    vec3 c = mix(overlap.rgb, blob_b.rgb, smoothstep(0.02, 0.22, d));
    c = mix(c, blob_a.rgb, smoothstep(0.12, 0.48, d));
    c = mix(c, bg.rgb, smoothstep(0.42, 1.10, d));
    // A little noise hides banding.
    c += (fract(52.9829 * fract(dot(gl_FragCoord.xy, vec2(0.06711, 0.00584)))) - 0.5) / 160.0;
    gl_FragColor = vec4(c, 1.0);
}";

/// YouTube: oversized play buttons drifting half out of frame.
const PLAY: &str = "#version 100
precision highp float;
varying vec2 uv;
uniform vec4 bg;
uniform vec4 blob_a;
uniform vec4 blob_b;
uniform vec4 overlap;
uniform vec4 size;
uniform vec2 lean;
uniform vec2 tuck;
float play(vec2 p, float r, float a) {
    float s = sin(a);
    float c = cos(a);
    p = vec2(c * p.x - s * p.y, s * p.x + c * p.y);
    // Distance to an equilateral triangle pointing right, then rounded.
    float half_side = r * 0.62;
    vec2 q = vec2(abs(p.y) - half_side, p.x + half_side / 1.732);
    if (q.x + 1.732 * q.y > 0.0) q = vec2(q.x - 1.732 * q.y, -1.732 * q.x - q.y) / 2.0;
    q.x -= clamp(q.x, -2.0 * half_side, 0.0);
    return -length(q) * sign(q.y) - r * 0.22;
}
void main() {
    float t = size.w;
    float w = 0.75 * size.z / 0.012;
    vec2 p = uv * size.xy;
    float mid = size.x * 0.5;
    vec2 a = vec2(mid + 168.0 + tuck.x, 70.0 - tuck.y + 14.0 * sin(t * 0.30)) + lean * 1.6;
    vec2 b = vec2(mid - 178.0 - tuck.x, size.y - 70.0 + tuck.y + 16.0 * cos(t * 0.26)) - lean * 1.6;
    float da = play(p - a, 190.0, 0.20 * sin(t * 0.17) - 0.15);
    float db = play(p - b, 230.0, 0.16 * cos(t * 0.15) + 0.35);
    vec3 c = mix(blob_a.rgb, bg.rgb, smoothstep(-w, w, da));
    c = mix(overlap.rgb, c, smoothstep(-w, w, da + 46.0));
    c = mix(blob_b.rgb, c, smoothstep(-w, w, db));
    gl_FragColor = vec4(c, 1.0);
}";

/// Final pass: pulls red and cyan apart along the direction of travel.
const SPLIT: &str = "#version 100
precision highp float;
varying vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
uniform vec2 offset;
void main() {
    // Frames hold finished colour; their alpha is leftover from blending.
    if (offset == vec2(0.0)) {
        gl_FragColor = vec4(texture2D(Texture, uv).rgb * color.rgb, 1.0);
        return;
    }
    float r = 0.0;
    vec2 gb = vec2(0.0);
    for (int i = 0; i < 6; i++) {
        float k = 0.7 + 0.3 * float(i) / 5.0;
        r += texture2D(Texture, uv + offset * k).r;
        gb += texture2D(Texture, uv - offset * k).gb;
    }
    gl_FragColor = vec4(r / 6.0, gb / 6.0, 1.0);
}";

impl Assets {
    pub fn load() -> Assets {
        let material = |fragment, uniforms: Vec<UniformDesc>| {
            load_material(
                ShaderSource::Glsl { vertex: VERTEX, fragment },
                MaterialParams { uniforms, ..Default::default() },
            )
            .expect("bundled shader")
        };
        let u4 = |n| UniformDesc::new(n, UniformType::Float4);
        let u2 = |n| UniformDesc::new(n, UniformType::Float2);
        Assets {
            faces: [
                [
                    include_bytes!("../assets/tiktok-big.ttf"),
                    include_bytes!("../assets/tiktok-slim.ttf"),
                    include_bytes!("../assets/tiktok-bold.ttf"),
                    include_bytes!("../assets/tiktok-text.ttf"),
                ],
                [
                    include_bytes!("../assets/instagram-big.ttf"),
                    include_bytes!("../assets/instagram-slim.ttf"),
                    include_bytes!("../assets/instagram-bold.ttf"),
                    include_bytes!("../assets/instagram-text.ttf"),
                ],
                [
                    include_bytes!("../assets/youtube-big.ttf"),
                    include_bytes!("../assets/youtube-slim.ttf"),
                    include_bytes!("../assets/youtube-bold.ttf"),
                    include_bytes!("../assets/youtube-text.ttf"),
                ],
            ],
            fonts: RefCell::default(),
            backdrops: [LIQUID, GRADIENT, PLAY]
                .map(|f| material(f, vec![u4("bg"), u4("blob_a"), u4("blob_b"), u4("overlap"), u4("size"), u2("lean"), u2("tuck")])),
            split: material(SPLIT, vec![u2("offset")]),
            photos: RefCell::default(),
        }
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn add_photo(&self, path: String, w: u16, h: u16, rgba: &[u8]) {
        let tex = Texture2D::from_rgba8(w, h, rgba);
        tex.set_filter(FilterMode::Linear);
        self.photos.borrow_mut().insert(path, (tex, get_time()));
    }
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn clear_photos(&self) {
        self.photos.borrow_mut().clear();
    }

    /// Draws the finished frame to the window. `offset` is in UV units.
    pub fn present(&self, tex: &Texture2D, offset: Vec2) {
        self.split.set_uniform("offset", if offset.length() < 0.0002 { Vec2::ZERO } else { offset });
        gl_use_material(&self.split);
        draw_texture_ex(
            tex,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(screen_width(), screen_height())),
                flip_y: true,
                ..Default::default()
            },
        );
        gl_use_default_material();
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Color,
    pub a: Color,
    pub b: Color,
    pub overlap: Color,
    pub ink: Color,
    /// The two misregistered copies headline type arrives in.
    pub ghosts: [Color; 2],
    /// Extra room around the type, for pages whose liquid matches the ink.
    pub tuck: Vec2,
}

// ---- canvas ---------------------------------------------------------------

/// Maps design units (390 wide, origin at the stage's top left) to pixels.
#[derive(Clone, Copy)]
pub struct Canvas<'a> {
    pub assets: &'a Assets,
    pub platform: Platform,
    pub ox: f32,
    pub oy: f32,
    pub u: f32,
    pub h: f32,
    pub time: f32,
    /// Pointer position relative to the stage centre, -1..1, smoothed.
    pub lean: Vec2,
    /// Drawing only to fill the glyph cache, ahead of the real thing.
    pub warm: bool,
}

/// The size to rasterise type at, and the scale that corrects it. Large sizes
/// are rounded and capped so counting, resizing and dense screens don't fill
/// the glyph atlas with near-duplicates: large type snaps up to a short ladder
/// of device-pixel sizes, 20% apart, and is scaled down from there.
fn raster(px: f32) -> (u16, f32) {
    let dpi = screen_dpi_scale();
    let dev = px * dpi;
    let used = if dev < 96.0 {
        let step = if px < 32.0 { 1.0 } else { 2.0 };
        (px / step).round() * step
    } else {
        let mut rung = 96.0;
        while rung < dev && rung < RASTER_CAP {
            rung = (rung * 1.2_f32).min(RASTER_CAP);
        }
        (rung / dpi).floor()
    };
    let used = used.max(1.0);
    (used as u16, px / used)
}

/// Which font object, and so which glyph atlas, type rasterised at `px` uses.
///
/// Each atlas doubles when full, and many phone GPUs refuse textures over 4096
/// pixels: past that every glyph draws as a solid box. With one atlas per face,
/// a phone screen grew the headline face's to 8192, because macroquad packs
/// glyphs in rows as tall as their tallest, and refills them in random order on
/// each growth, so a few huge digits left most rows empty. Sizes within 25% of
/// each other share an atlas, which keeps every row close to full.
fn band(px: u16) -> i32 {
    (f32::from(px) * screen_dpi_scale()).max(1.0).log(1.25).floor() as i32
}

/// The largest size, in device pixels, glyphs are rasterised at.
const RASTER_CAP: f32 = 320.0;

impl Canvas<'_> {
    pub fn shifted(self, dy: f32) -> Self {
        Self { oy: self.oy + dy * self.u, ..self }
    }
    fn p(&self, x: f32, y: f32) -> Vec2 {
        vec2(self.ox + x * self.u, self.oy + y * self.u)
    }

    pub fn backdrop(&self, t: &Theme, screen_w: f32) {
        let m = &self.assets.backdrops[self.platform as usize];
        for (n, c) in [("bg", t.bg), ("blob_a", t.a), ("blob_b", t.b), ("overlap", t.overlap)] {
            m.set_uniform(n, c.to_vec());
        }
        let size = vec4(screen_w / self.u, self.h, 0.012 / self.u.max(0.5), self.time);
        m.set_uniform("size", size);
        m.set_uniform("lean", vec2(5.0, 4.0) + self.lean * 7.0);
        m.set_uniform("tuck", t.tuck);
        gl_use_material(m);
        draw_rectangle(0.0, self.oy, screen_w, self.h * self.u + 1.0, WHITE);
        gl_use_default_material();
    }

    // -- type

    /// The font to rasterise `face` at `px` with. Loaded on first use.
    fn font(&self, face: Face, px: u16) -> Font {
        let key = (self.platform as usize, face as usize, band(px));
        let mut fonts = self.assets.fonts.borrow_mut();
        fonts
            .entry(key)
            .or_insert_with(|| {
                let mut f = load_ttf_font_from_bytes(self.assets.faces[key.0][key.1]).expect("bundled font");
                f.set_filter(FilterMode::Linear);
                f
            })
            .clone()
    }

    pub fn width(&self, s: &str, size: f32, face: Face) -> f32 {
        let (px, k) = raster(size * self.u);
        measure_text(s, Some(&self.font(face, px)), px, k).width / self.u
    }

    /// Largest size up to `max` at which `s` fits in `w`.
    pub fn fit(&self, s: &str, face: Face, w: f32, max: f32) -> f32 {
        max.min(max * w / self.width(s, max, face).max(1.0))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(&self, s: &str, x: f32, y: f32, size: f32, face: Face, align: Align, c: Color) {
        self.text_scaled(s, x, y, size, face, align, c, 1.0);
    }

    /// `scale` is for animation: it reuses the glyphs rasterised at `size`.
    #[allow(clippy::too_many_arguments)]
    pub fn text_scaled(&self, s: &str, x: f32, y: f32, size: f32, face: Face, align: Align, c: Color, scale: f32) {
        if c.a <= 0.003 || scale <= 0.0 || s.is_empty() {
            return;
        }
        let (px, k) = raster(size * self.u);
        let font = &self.font(face, px);
        let scale = scale * k;
        if self.warm {
            // Measuring caches the glyphs; counters pass through every digit.
            let digits = s.contains(|c: char| c.is_ascii_digit());
            measure_text(if digits { "0123456789,." } else { s }, Some(font), px, 1.0);
            measure_text(s, Some(font), px, 1.0);
            return;
        }
        let w = if align == Align::Left { 0.0 } else { measure_text(s, Some(font), px, scale).width };
        let at = self.p(x, y);
        let dx = match align {
            Align::Left => 0.0,
            Align::Center => w / 2.0,
            Align::Right => w,
        };
        let params = TextParams { font: Some(font), font_size: px, font_scale: scale, color: c, ..Default::default() };
        draw_text_ex(s, at.x - dx, at.y, params);
    }

    /// Headline entrance, in the platform's own manner.
    #[allow(clippy::too_many_arguments)]
    pub fn reveal(&self, s: &str, x: f32, y: f32, size: f32, face: Face, align: Align, t: &Theme, age: f32) {
        if age <= 0.0 {
            return;
        }
        match self.platform {
            // Two coloured copies slide into register under the ink.
            Platform::TikTok => {
                let k = expo(prog(age, 0.0, 0.8));
                let d = (1.0 - k) * size * 0.45;
                if k < 0.995 {
                    self.text(s, x - d, y - d * 0.35, size, face, align, fade(t.ghosts[0], k * 1.6));
                    self.text(s, x + d, y + d * 0.35, size, face, align, fade(t.ghosts[1], k * 1.6));
                }
                self.text(s, x, y, size, face, align, fade(t.ink, prog(age, 0.1, 0.25)));
            }
            // Slapped on like a sticker: overshoots, then settles.
            Platform::Instagram => {
                let k = pop(prog(age, 0.0, 0.75));
                let y = y - size * 0.35 * (1.0 - k);
                self.text_scaled(s, x, y, size, face, align, fade(t.ink, prog(age, 0.0, 0.12)), 0.5 + 0.5 * k);
            }
            // Played in from the left behind a red playhead.
            Platform::YouTube => {
                let k = smooth(prog(age, 0.0, 0.5));
                let n = s.chars().count();
                let shown: String = s.chars().take((n as f32 * k).ceil() as usize).collect();
                let left = match align {
                    Align::Left => x,
                    Align::Center => x - self.width(s, size, face) / 2.0,
                    Align::Right => x - self.width(s, size, face),
                };
                self.text(&shown, left, y, size, face, Align::Left, t.ink);
                let out = 1.0 - prog(age, 0.5, 0.2);
                if out > 0.0 {
                    let cx = left + self.width(&shown, size, face) + size * 0.08;
                    let red = if t.bg == YT_RED { WHITE } else { YT_RED };
                    self.rrect(cx, y - size * 0.74, size * 0.07 + 1.0, size * 0.78, 2.0, fade(red, out));
                }
            }
        }
    }

    pub fn wrap(&self, s: &str, size: f32, face: Face, w: f32) -> Vec<String> {
        let mut lines: Vec<String> = vec![];
        for word in s.split_whitespace() {
            match lines.last_mut() {
                Some(l) if self.width(&format!("{l} {word}"), size, face) <= w => {
                    l.push(' ');
                    l.push_str(word);
                }
                _ => lines.push(word.into()),
            }
        }
        lines
    }

    /// Wrapped copy that eases up into place. Returns the y after the last line.
    #[allow(clippy::too_many_arguments)]
    pub fn para(&self, s: &str, x: f32, y: f32, size: f32, face: Face, align: Align, w: f32, c: Color, age: f32) -> f32 {
        let k = expo(prog(age, 0.0, 0.7));
        let lines = self.wrap(s, size, face, w);
        for (i, l) in lines.iter().enumerate() {
            self.text(l, x, y + i as f32 * size * 1.28 + (1.0 - k) * 14.0, size, face, align, fade(c, k));
        }
        y + lines.len() as f32 * size * 1.28
    }

    // -- shapes

    /// Fills a shape that is star-convex around `center` (given in design units).
    fn fan(&self, center: Vec2, rim: impl Iterator<Item = Vec2>, c: Color) {
        if c.a <= 0.003 {
            return;
        }
        let v = |p: Vec2| {
            let q = self.p(p.x, p.y);
            Vertex::new(q.x, q.y, 0.0, 0.0, 0.0, c)
        };
        let mut vertices = vec![v(center)];
        vertices.extend(rim.map(v));
        let n = vertices.len() as u16 - 1;
        let indices = (0..n).flat_map(|i| [0, i + 1, (i + 1) % n + 1]).collect();
        draw_mesh(&Mesh { vertices, indices, texture: None });
    }

    pub fn rrect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let r = r.min(w / 2.0).min(h / 2.0);
        let corners = [(x + w - r, y + r, -FRAC_PI_2), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, FRAC_PI_2), (x + r, y + r, PI)];
        let n = self.segments(r) / 4 + 1;
        let rim = corners.into_iter().flat_map(move |(cx, cy, a0)| {
            (0..=n).map(move |i| vec2(cx, cy) + Vec2::from_angle(a0 + FRAC_PI_2 * i as f32 / n as f32) * r)
        });
        self.fan(vec2(x + w / 2.0, y + h / 2.0), rim, c);
    }

    /// A rounded card turned by `tilt` around its centre.
    #[allow(clippy::too_many_arguments)]
    pub fn card(&self, at: Vec2, w: f32, h: f32, r: f32, tilt: f32, c: Color) {
        self.panel(at, vec2(w, h), r, tilt, c, None);
    }

    /// One of the viewer's pictures, cropped to fill a card. It fades in over
    /// whatever is underneath; until it has loaded this draws nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn photo(&self, path: &str, at: Vec2, w: f32, h: f32, r: f32, tilt: f32, c: Color) {
        let photos = self.assets.photos.borrow();
        if let Some((tex, since)) = photos.get(path) {
            let k = prog((get_time() - since) as f32, 0.0, 0.5);
            self.panel(at, vec2(w, h), r, tilt, fade(c, k), Some(tex));
        }
    }

    fn panel(&self, at: Vec2, size: Vec2, r: f32, tilt: f32, c: Color, tex: Option<&Texture2D>) {
        if c.a <= 0.003 || size.min_element() <= 0.0 {
            return;
        }
        // The share of the picture that shows, centred.
        let crop = tex.map_or(Vec2::ONE, |t| {
            let k = (size.x / size.y) / (t.width() / t.height());
            vec2(k.min(1.0), (1.0 / k).min(1.0))
        });
        let spin = Vec2::from_angle(tilt);
        let v = |q: Vec2| {
            let p = self.p(at.x, at.y) + spin.rotate(q) * self.u;
            let uv = q / size * crop + 0.5;
            Vertex::new(p.x, p.y, 0.0, uv.x, uv.y, c)
        };
        let half = size / 2.0 - r;
        let n = if r > 0.0 { self.segments(r) / 4 + 1 } else { 0 };
        let mut vertices = vec![v(Vec2::ZERO)];
        for (sx, sy, a0) in [(1.0, -1.0, -FRAC_PI_2), (1.0, 1.0, 0.0), (-1.0, 1.0, FRAC_PI_2), (-1.0, -1.0, PI)] {
            for i in 0..=n {
                let a = a0 + FRAC_PI_2 * i as f32 / n.max(1) as f32;
                vertices.push(v(half * vec2(sx, sy) + Vec2::from_angle(a) * r));
            }
        }
        let n = vertices.len() as u16 - 1;
        let indices = (0..n).flat_map(|i| [0, i + 1, (i + 1) % n + 1]).collect();
        draw_mesh(&Mesh { vertices, indices, texture: tex.cloned() });
    }

    fn segments(&self, r: f32) -> usize {
        ((r * self.u).sqrt() * 5.0).clamp(12.0, 120.0) as usize
    }

    pub fn circle(&self, x: f32, y: f32, r: f32, c: Color) {
        if r <= 0.0 {
            return;
        }
        let n = self.segments(r);
        self.fan(vec2(x, y), (0..n).map(|i| vec2(x, y) + Vec2::from_angle(TAU * i as f32 / n as f32) * r), c);
    }

    /// A thick line with round ends.
    pub fn stroke(&self, a: Vec2, b: Vec2, w: f32, c: Color) {
        let d = (b - a).normalize_or_zero();
        let a0 = d.y.atan2(d.x);
        let rim = (0..=8)
            .map(move |i| b + Vec2::from_angle(a0 - FRAC_PI_2 + PI * i as f32 / 8.0) * w / 2.0)
            .chain((0..=8).map(move |i| a + Vec2::from_angle(a0 + FRAC_PI_2 + PI * i as f32 / 8.0) * w / 2.0));
        self.fan((a + b) / 2.0, rim, c);
    }

    /// A ring whose colour runs around it, like an unseen story's.
    pub fn ring(&self, x: f32, y: f32, r: f32, w: f32, stops: &[Color], turn: f32) {
        if r <= w {
            return;
        }
        let n = self.segments(r) as u16;
        let mut vertices = vec![];
        for i in 0..=n {
            let f = i as f32 / n as f32;
            let dir = Vec2::from_angle(TAU * f + turn);
            // There and back again, so the ends meet.
            let c = ramp(stops, 1.0 - (2.0 * f - 1.0).abs());
            for q in [vec2(x, y) + dir * r, vec2(x, y) + dir * (r - w)] {
                let q = self.p(q.x, q.y);
                vertices.push(Vertex::new(q.x, q.y, 0.0, 0.0, 0.0, c));
            }
        }
        let indices = (0..n).flat_map(|i| [2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 1, 2 * i + 3, 2 * i + 2]).collect();
        draw_mesh(&Mesh { vertices, indices, texture: None });
    }

    /// A convex polygon.
    pub fn poly(&self, points: &[Vec2], c: Color) {
        let mid = points.iter().copied().sum::<Vec2>() / points.len().max(1) as f32;
        self.fan(mid, points.iter().copied(), c);
    }

    /// Play triangle centred on its visual middle.
    pub fn play(&self, x: f32, y: f32, r: f32, c: Color) {
        let o = vec2(x, y);
        self.fan(o, [vec2(1.05, 0.0), vec2(-0.6, 0.95), vec2(-0.6, -0.95)].into_iter().map(|p| o + p * r), c);
    }

    pub fn thumb(&self, x: f32, y: f32, r: f32, c: Color) {
        let o = vec2(x, y);
        self.rrect(x - r, y - r * 0.12, r * 0.42, r * 1.02, r * 0.1, c);
        let hand = [(-0.46, 0.9), (-0.46, -0.1), (0.02, -1.0), (0.3, -0.92), (0.34, -0.66), (0.2, -0.18), (0.82, -0.18), (0.98, 0.02), (0.78, 0.74), (0.58, 0.9)];
        self.fan(o + vec2(0.05, 0.3) * r, hand.into_iter().map(|(a, b)| o + vec2(a, b) * r), c);
    }

    pub fn heart(&self, x: f32, y: f32, r: f32, rot: f32, c: Color) {
        if r <= 0.0 {
            return;
        }
        let spin = Vec2::from_angle(rot);
        let rim = (0..40).map(|i| {
            let t = TAU * i as f32 / 40.0;
            let hx = 16.0 * t.sin().powi(3);
            let hy = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            vec2(x, y) + spin.rotate(vec2(hx, -hy - 2.0) * r / 16.0)
        });
        self.fan(vec2(x, y), rim, c);
    }

    /// Fills below a moving wave crest at height `y`.
    pub fn liquid(&self, y: f32, amp: f32, phase: f32, c: Color, screen_w: f32) {
        let top = |px: f32| {
            let x = px / self.u;
            self.oy + (y + amp * (x * 0.021 + phase).sin() + amp * 0.5 * (x * 0.037 - phase * 1.4).sin()) * self.u
        };
        let floor = self.oy + self.h * self.u;
        let n = 64u16;
        let mut vertices = vec![];
        for i in 0..=n {
            let x = screen_w * i as f32 / n as f32;
            vertices.push(Vertex::new(x, top(x).min(floor), 0.0, 0.0, 0.0, c));
            vertices.push(Vertex::new(x, floor, 0.0, 0.0, 0.0, c));
        }
        let indices = (0..n).flat_map(|i| [2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 1, 2 * i + 3, 2 * i + 2]).collect();
        draw_mesh(&Mesh { vertices, indices, texture: None });
    }
}

/// 1234567 -> "1,234,567"
pub fn commas(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "1 video", "2,000 videos"
pub fn plural(n: usize, one: &str) -> String {
    format!("{} {one}{}", commas(n as u64), if n == 1 { "" } else { "s" })
}

pub fn hour_name(h: usize) -> String {
    match h % 24 {
        0 => "midnight".into(),
        12 => "noon".into(),
        h if h < 12 => format!("{h} am"),
        h => format!("{} pm", h - 12),
    }
}

/// Draws two full-window frames as neighbouring faces of a turning cube.
/// `f` runs from 0 (all `a`) to 1 (all `b`).
pub fn cube(assets: &Assets, a: &Texture2D, b: &Texture2D, f: f32) {
    assets.split.set_uniform("offset", Vec2::ZERO);
    gl_use_material(&assets.split);
    let (w, h) = (screen_width(), screen_height());
    // The cube's side is the window's width, seen from this many widths away.
    const EYE: f32 = 1.9;
    let turn = f * FRAC_PI_2;
    let n = 40u16;
    // Each visible face as (texture, tint, columns of (x, half height, u)).
    let mut faces = vec![];
    for (tex, angle, shade) in [(a, -turn, f), (b, FRAC_PI_2 - turn, 1.0 - f)] {
        let (sin, cos) = angle.sin_cos();
        if shade >= 0.999 || !facing(cos, EYE) {
            continue;
        }
        let light = 1.0 - 0.55 * shade;
        let columns: Vec<_> = (0..=n)
            .map(|i| {
                let u = i as f32 / n as f32;
                // x across, z toward the viewer, both from the cube's centre.
                let side = u - 0.5;
                let (x, z) = (side * cos + 0.5 * sin, 0.5 * cos - side * sin);
                let k = EYE / (EYE + 0.5 - z);
                (0.5 + x * k, 0.5 * k, u)
            })
            .collect();
        faces.push((tex, Color::new(light, light, light, 1.0), columns));
    }
    // Stretched to the window's width, so the edges never pull in and leave
    // a gap, as a front face alone would near the end of a turn.
    let xs = faces.iter().flat_map(|f| f.2.iter().map(|c| c.0));
    let (lo, hi) = xs.fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
    let span = (hi - lo).max(1e-3);
    for (tex, tint, columns) in faces {
        let mut vertices = vec![];
        for (x, half, u) in columns {
            let sx = (x - lo) / span * w;
            // Render targets are stored bottom row first.
            vertices.push(Vertex::new(sx, h / 2.0 - half * h, 0.0, u, 1.0, tint));
            vertices.push(Vertex::new(sx, h / 2.0 + half * h, 0.0, u, 0.0, tint));
        }
        let indices = (0..n).flat_map(|i| [2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 1, 2 * i + 3, 2 * i + 2]).collect();
        draw_mesh(&Mesh { vertices, indices, texture: Some(tex.clone()) });
    }
    gl_use_default_material();
}

/// Whether a cube face turned `cos` away from straight on can be seen from
/// `eye` widths in front: past that, the eye is behind its plane and it would
/// be drawn mirrored over the other face.
fn facing(cos: f32, eye: f32) -> bool {
    // The face's centre sits half a side out along its normal; the eye sits
    // eye + 0.5 from the cube's centre.
    (eye + 0.5) * cos > 0.5
}

/// Off-screen frames: the main one, and two faces for the cube.
#[derive(Default)]
pub struct Targets([Option<RenderTarget>; 3]);

impl Targets {
    /// Starts drawing into frame `i`, cleared to black.
    pub fn begin(&mut self, i: usize) -> RenderTarget {
        let dpi = screen_dpi_scale();
        let size = ((screen_width() * dpi).max(1.0) as u32, (screen_height() * dpi).max(1.0) as u32);
        let fits = |t: &RenderTarget| (t.texture.width() as u32, t.texture.height() as u32) == size;
        if !self.0[i].as_ref().is_some_and(fits) {
            let t = render_target_msaa(size.0, size.1);
            t.texture.set_filter(FilterMode::Linear);
            self.0[i] = Some(t);
        }
        let t = self.0[i].clone().unwrap();
        set_camera(&Camera2D {
            render_target: Some(t.clone()),
            ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, screen_width(), screen_height()))
        });
        clear_background(BLACK);
        t
    }

    pub fn main(&self) -> Option<&Texture2D> {
        self.0[0].as_ref().map(|t| &t.texture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_hides_faces_turned_away() {
        assert!(facing(1.0, 1.9));
        assert!(facing(60f32.to_radians().cos(), 1.9));
        // Nearly edge-on, at the end of a turn: behind the other face.
        assert!(!facing(85f32.to_radians().cos(), 1.9));
        assert!(!facing(0.0, 1.9));
    }
}
