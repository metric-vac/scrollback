//! The bridge to web/site.js.
//!
//! The page hands over files one at a time (`sb_add`), asks what they added up
//! to (`sb_finish`), then starts one platform's show (`sb_play`). Messages go
//! the other way as JSON through `sb_event`.

use crate::data::{Dataset, Loader, Platform, Reject};
use crate::feed::{Feed, Out};
use crate::gfx::{Assets, Targets};
use crate::stats::{self, MomentKind, Period, Stats};
use crate::slides::GRID_PICTURES;
use crate::{file_name, read_input, snapshot};
use macroquad::prelude::*;
use serde_json::json;
use std::cell::RefCell;
use std::collections::VecDeque;

unsafe extern "C" {
    fn sb_event(ptr: *const u8, len: usize);
    fn sb_image(ptr: *const u8, len: usize, width: u32, height: u32);
}

fn event(v: serde_json::Value) {
    let s = v.to_string();
    // SAFETY: the page copies the string before returning.
    unsafe { sb_event(s.as_ptr(), s.len()) }
}

enum Command {
    Play(Platform),
    Stop,
}

#[derive(Default)]
struct State {
    loader: Loader,
    sets: [Option<Dataset>; 3],
    command: Option<Command>,
    calm: bool,
    /// A note from the page to show over the show.
    toast: Option<String>,
    /// Decoded pictures waiting to become textures: path, width, height, pixels.
    photos: VecDeque<(String, u16, u16, Box<[u8]>)>,
}

thread_local!(static STATE: RefCell<State> = RefCell::default());

#[unsafe(no_mangle)]
extern "C" fn sb_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// Takes back a buffer from `sb_alloc`.
///
/// # Safety
/// `ptr` and `len` must come from one `sb_alloc` call and not be used again.
unsafe fn take(ptr: *mut u8, len: usize) -> Box<[u8]> {
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) }
}

/// Reads one file. Returns its platform's index, -1 if it isn't valid JSON,
/// or -2 if it isn't from a platform we know.
///
/// # Safety
/// Both buffers must come from `sb_alloc`; they're freed here.
#[unsafe(no_mangle)]
unsafe extern "C" fn sb_add(path: *mut u8, path_len: usize, data: *mut u8, len: usize) -> i32 {
    let (path, data) = unsafe { (take(path, path_len), take(data, len)) };
    let path = String::from_utf8_lossy(&path);
    match STATE.with_borrow_mut(|s| s.loader.add(&path, &data)) {
        Ok(p) => p as i32,
        Err(Reject::NotJson) => -1,
        Err(Reject::Unknown) => -2,
    }
}

/// Closes the batch and reports what each platform's files held.
#[unsafe(no_mangle)]
extern "C" fn sb_finish() {
    let found = STATE.with_borrow_mut(|s| {
        let sets = std::mem::take(&mut s.loader).finish();
        let found: Vec<_> = sets
            .iter()
            .map(|d| json!({"platform": d.platform.slug(), "label": stats::years(d).1.label(), "count": d.activity.len()}))
            .collect();
        for d in sets {
            let slot = d.platform as usize;
            s.sets[slot] = Some(d);
        }
        found
    });
    event(json!({"type": "loaded", "found": found}));
}

#[unsafe(no_mangle)]
extern "C" fn sb_play(platform: usize, calm: bool) {
    STATE.with_borrow_mut(|s| {
        s.calm = calm;
        s.command = Platform::ALL.get(platform).map(|p| Command::Play(*p));
    });
}

/// Shows a short note, such as how a share went.
///
/// # Safety
/// The buffer must come from `sb_alloc`; it's freed here.
#[unsafe(no_mangle)]
unsafe extern "C" fn sb_toast(ptr: *mut u8, len: usize) {
    let text = String::from_utf8_lossy(&unsafe { take(ptr, len) }).into_owned();
    STATE.with_borrow_mut(|s| s.toast = Some(text));
}

#[unsafe(no_mangle)]
extern "C" fn sb_stop() {
    STATE.with_borrow_mut(|s| s.command = Some(Command::Stop));
}

/// A picture the page was asked for, as RGBA pixels.
///
/// # Safety
/// Both buffers must come from `sb_alloc`; they're freed here.
#[unsafe(no_mangle)]
unsafe extern "C" fn sb_photo(path: *mut u8, path_len: usize, data: *mut u8, len: usize, w: u32, h: u32) {
    let (path, data) = unsafe { (take(path, path_len), take(data, len)) };
    if w == 0 || h == 0 || len != w as usize * h as usize * 4 {
        return;
    }
    let path = String::from_utf8_lossy(&path).into_owned();
    STATE.with_borrow_mut(|s| s.photos.push_back((path, w as u16, h as u16, data)));
}

/// Asks the page for the pictures this show uses, each with its longest side.
fn ask(f: &Feed, assets: &Assets) {
    assets.clear_photos();
    STATE.with_borrow_mut(|s| s.photos.clear());
    let big = f.stats.firsts.iter().filter(|m| m.kind == MomentKind::Picture).map(|m| (m.what.as_str(), 1080));
    let mut want: Vec<(&str, u32)> = vec![];
    for (path, size) in big.chain(f.stats.some_pictures(GRID_PICTURES).map(|p| (p, 480))).chain(f.stats.some_pictures(3).map(|p| (p, 480))) {
        if !path.is_empty() && !want.iter().any(|w| w.0 == path) {
            want.push((path, size));
        }
    }
    event(json!({"type": "pictures", "want": want}));
}

fn css(c: Color) -> String {
    let b = |x: f32| (x * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b))
}

/// A show for `p` in `period`, or in the fullest recent year.
fn open(p: Platform, period: Option<Period>) -> Option<Feed> {
    STATE.with_borrow(|s| {
        let d = s.sets[p as usize].as_ref()?;
        let (years, best) = stats::years(d);
        Some(Feed::new(Stats::new(d, period.unwrap_or(best)), years, s.calm))
    })
}

pub async fn run() {
    std::panic::set_hook(Box::new(|info| event(json!({"type": "crash", "text": info.to_string()}))));
    let assets = Assets::load();
    let mut targets = Targets::default();
    rand::srand(macroquad::miniquad::date::now() as u64);
    let mut feed: Option<Feed> = None;
    let mut announced = None;
    event(json!({"type": "ready"}));

    loop {
        match STATE.with_borrow_mut(|s| s.command.take()) {
            Some(Command::Play(p)) => {
                feed = open(p, None);
                announced = None;
                if let Some(f) = &mut feed {
                    ask(f, &assets);
                    f.warm(&assets, &mut targets);
                }
                event(json!({"type": "started"}));
            }
            Some(Command::Stop) => {
                feed = None;
                assets.clear_photos();
                event(json!({"type": "pictures", "want": []}));
            }
            None => {}
        }
        let Some(f) = &mut feed else {
            // Nothing on: the canvas is hidden behind the page.
            next_frame().await;
            continue;
        };
        if let Some(t) = STATE.with_borrow_mut(|s| s.toast.take()) {
            f.toast(t);
        }
        // One upload a frame keeps the motion smooth.
        if let Some((path, w, h, rgba)) = STATE.with_borrow_mut(|s| s.photos.pop_front()) {
            assets.add_photo(path, w, h, &rgba);
        }
        let out = f.frame(&assets, &mut targets, read_input(), get_frame_time().min(0.05), false);
        set_default_camera();
        assets.present(targets.main().unwrap(), f.split());

        // Screen readers and the browser's own chrome follow along.
        let cur = f.current();
        let page = &f.pages[cur];
        let says = page.describe(&f.stats);
        if announced.as_ref() != Some(&says) {
            let t = page.theme();
            event(json!({"type": "slide", "text": says, "bg": css(t.bg)}));
            announced = Some(says);
        }
        next_frame().await;

        match out {
            Some(Out::Period(p)) => {
                feed = open(f.stats.platform, Some(p));
                if let Some(f) = &mut feed {
                    ask(f, &assets);
                    f.warm(&assets, &mut targets);
                }
            }
            Some(o @ (Out::Save | Out::Share)) => {
                let share = matches!(o, Out::Share);
                let name = file_name(f);
                let img = snapshot(&assets, &mut targets, f).await;
                event(json!({"type": "image", "name": name, "share": share}));
                // SAFETY: the page copies the pixels before returning.
                unsafe { sb_image(img.bytes.as_ptr(), img.bytes.len(), img.width as u32, img.height as u32) };
                if !share {
                    f.toast("Saved to your downloads");
                }
            }
            None => {}
        }
    }
}
