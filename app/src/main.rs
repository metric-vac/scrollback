//! The canvas half of the site. In the browser it's driven by web/site.js
//! (see web.rs); natively it opens a window, which is handy for development.

mod clock;
mod data;
#[cfg(not(target_arch = "wasm32"))]
mod demo;
mod feed;
mod gfx;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod slides;
mod stats;
#[cfg(target_arch = "wasm32")]
mod web;

use feed::{Feed, Input};
use gfx::*;
use macroquad::miniquad::conf::{Platform as Backend, WebGLVersion};
use macroquad::prelude::*;

fn conf() -> Conf {
    Conf {
        window_title: "Scrollback".into(),
        window_width: 468,
        window_height: 832,
        high_dpi: true,
        sample_count: 4,
        // Smooth edges in off-screen frames need WebGL 2.
        platform: Backend { webgl_version: WebGLVersion::WebGL2, ..Default::default() },
        ..Default::default()
    }
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    macroquad::Window::from_config(conf(), web::run());
    #[cfg(not(target_arch = "wasm32"))]
    native::main(conf());
}

fn read_input() -> Input {
    let any = |keys: &[KeyCode]| keys.iter().any(|k| is_key_pressed(*k));
    let back = any(&[KeyCode::Up, KeyCode::Left, KeyCode::PageUp, KeyCode::K]);
    let next = any(&[KeyCode::Down, KeyCode::Right, KeyCode::PageDown, KeyCode::J]);
    let (wx, wy) = mouse_wheel();
    Input {
        pos: mouse_position().into(),
        down: is_mouse_button_down(MouseButton::Left),
        pressed: is_mouse_button_pressed(MouseButton::Left),
        released: is_mouse_button_released(MouseButton::Left),
        wheel: if wy.abs() >= wx.abs() { wy } else { wx },
        step: next as i32 - back as i32,
        space: any(&[KeyCode::Space]),
        jump: if any(&[KeyCode::Home]) { Some(false) } else { any(&[KeyCode::End]).then_some(true) },
        like: any(&[KeyCode::L]),
        save: any(&[KeyCode::S]),
    }
}

fn file_name(feed: &Feed) -> String {
    let period = feed.stats.period.label().to_lowercase().replace(' ', "-");
    let slide = format!("{:?}", feed.pages[feed.current()].slide).to_lowercase();
    format!("{}-{period}-{slide}.png", feed.stats.platform.slug())
}

/// Redraws the current page without controls and returns the stage area,
/// top row first.
async fn snapshot(assets: &Assets, targets: &mut Targets, feed: &mut Feed) -> Image {
    let pos = vec2(screen_width(), screen_height()) / 2.0;
    feed.frame(assets, targets, Input { pos, ..Default::default() }, 0.0, true);
    set_default_camera();
    let frame = targets.main().unwrap().clone();
    assets.present(&frame, Vec2::ZERO);
    next_frame().await;

    let full = frame.get_texture_data();
    let (w, h) = (full.width(), full.height());
    let cw = w.min((h as f32 * W / MIN_H) as usize);
    let x0 = (w - cw) / 2;
    let mut img = Image { width: cw as u16, height: h as u16, bytes: Vec::with_capacity(cw * h * 4) };
    for row in full.bytes.chunks_exact(w * 4).rev() {
        img.bytes.extend_from_slice(&row[x0 * 4..(x0 + cw) * 4]);
    }
    img.bytes.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    img
}
