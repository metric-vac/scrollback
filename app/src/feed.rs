//! Moving between pages, and the controls on top.
//!
//! Each platform moves the way its own app does. TikTok is a vertical feed.
//! Instagram is a run of stories on a turning cube, with taps to go back and
//! forward. YouTube is a player whose chapters wipe past a red playhead.

use crate::gfx::{Align::*, Face::*, *};
use crate::data::Platform;
use crate::gfx::{BLACK, RED, WHITE};
use crate::slides::{self, Act, Page, Pointer, Slide};
use crate::stats::{Period, Stats};
use macroquad::prelude::*;

/// What the pointer is doing, decided when it goes down (or first moves).
#[derive(PartialEq)]
enum Drag {
    None,
    /// Pressed but not moved far enough to tell.
    Undecided,
    Feed,
    Page,
    Scrub,
}

struct Heart {
    p: Vec2,
    v: Vec2,
    r: f32,
    rot: f32,
    age: f32,
    life: f32,
    color: Color,
}

/// One frame of pointer and keys in window pixels, so export can run without a user.
#[derive(Default, Clone, Copy)]
pub struct Input {
    pub pos: Vec2,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub wheel: f32,
    pub step: i32,
    pub space: bool,
    pub jump: Option<bool>,
    pub like: bool,
    pub save: bool,
}

pub enum Out {
    Period(Period),
    /// Save the current page as an image.
    Save,
    /// Hand the current page to the system share sheet, or save it where there's none.
    Share,
}

pub struct Feed {
    pub stats: Stats,
    pub pages: Vec<Page>,
    years: Vec<i32>,
    pos: f32,
    vel: f32,
    target: usize,
    drag: Drag,
    press_at: Vec2,
    press_time: f32,
    grab_pos: f32,
    /// Recent pointer speed in pages per second, for flicks.
    flick: f32,
    last: Vec2,
    last_tap: (f32, Vec2),
    wheel_wait: f32,
    hearts: Vec<Heart>,
    kick: f32,
    lean: Vec2,
    time: f32,
    toast: Option<(String, f32)>,
    calm: bool,
    /// How far the current page's timer has run, 0..1.
    played: f32,
    playing: bool,
    /// The icon that flashes after play, pause or a seek: (what, where, age).
    flash: Option<(Flash, Vec2, f32)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Flash {
    Play,
    Pause,
    Seek(i32),
}

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Like,
    Save,
    Share,
    Play,
    Next,
}

/// Where the stage sits in the window.
struct Stage {
    ox: f32,
    u: f32,
    h: f32,
}

fn stage() -> Stage {
    let (sw, sh) = (screen_width(), screen_height());
    let w = sw.min(sh * W / MIN_H);
    let u = (w / W).max(0.1);
    Stage { ox: (sw - w) / 2.0, u, h: sh / u }
}

impl Stage {
    /// The window's left and right edges in design units.
    fn edges(&self) -> (f32, f32) {
        (-self.ox / self.u, (screen_width() - self.ox) / self.u)
    }
}

impl Feed {
    fn platform(&self) -> Platform {
        self.stats.platform
    }

    /// Seconds a page plays before moving on. TikTok waits for a swipe.
    fn length(&self, i: usize) -> f32 {
        match self.pages[i].slide {
            Slide::Time | Slide::Binge | Slide::Instead => 13.0,
            Slide::Intro => 7.0,
            Slide::Firsts => 14.0,
            _ => 10.0,
        }
    }

    pub fn new(stats: Stats, years: Vec<i32>, calm: bool) -> Feed {
        Feed {
            pages: slides::build(&stats),
            stats,
            years,
            pos: 0.0,
            vel: 0.0,
            target: 0,
            drag: Drag::None,
            press_at: Vec2::ZERO,
            press_time: 0.0,
            grab_pos: 0.0,
            flick: 0.0,
            last: Vec2::ZERO,
            last_tap: (-9.0, Vec2::ZERO),
            wheel_wait: 0.0,
            hearts: vec![],
            kick: if calm { 0.0 } else { 1.0 },
            lean: Vec2::ZERO,
            time: 0.0,
            toast: None,
            calm,
            played: 0.0,
            playing: !calm,
            flash: None,
        }
    }

    pub fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), 0.0));
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn jump(&mut self, i: usize) {
        self.target = i.min(self.pages.len() - 1);
        self.pos = self.target as f32;
        self.vel = 0.0;
        self.played = 0.0;
    }

    pub fn current(&self) -> usize {
        (self.pos.round().max(0.0) as usize).min(self.pages.len() - 1)
    }

    fn go(&mut self, by: i32) {
        self.seek((self.target as i32 + by).clamp(0, self.pages.len() as i32 - 1) as usize);
    }

    fn seek(&mut self, to: usize) {
        if to != self.target {
            self.target = to;
            self.played = 0.0;
            self.playing = !self.calm;
        }
    }

    /// Is the current page's timer running, or would it be if left alone?
    fn moving(&self) -> bool {
        let page = &self.pages[self.target];
        self.playing && !page.engaged && !page.waits()
    }

    fn toggle_play(&mut self, at: Vec2) {
        self.playing = !self.moving();
        if self.playing {
            // Pressing play means "carry on", even on a page they were using or
            // one that's waiting for an answer.
            let t = self.target;
            self.pages[t].engaged = false;
            if self.pages[t].waits() || self.played >= 1.0 {
                self.go(1);
            }
        }
        self.flash = Some((if self.playing { Flash::Play } else { Flash::Pause }, at, 0.0));
    }

    fn burst(&mut self, at: Vec2, n: usize) {
        for i in 0..n {
            let a = -1.57 + rand::gen_range(-0.9f32, 0.9);
            let speed = if i == 0 { 60.0 } else { rand::gen_range(160.0, 420.0) };
            self.hearts.push(Heart {
                p: at,
                v: Vec2::from_angle(if i == 0 { -1.57 } else { a }) * speed,
                r: if i == 0 { 46.0 } else { rand::gen_range(9.0, 22.0) },
                rot: rand::gen_range(-0.4, 0.4),
                age: 0.0,
                life: if i == 0 { 0.9 } else { rand::gen_range(0.7, 1.3) },
                color: if i == 0 { RED } else { [RED, CYAN, RED, WHITE][i % 4] },
            });
        }
    }

    /// How far apart to pull the colours in the final pass, in UV units.
    pub fn split(&self) -> Vec2 {
        if self.calm || self.platform() != Platform::TikTok {
            return Vec2::ZERO;
        }
        let v = (self.vel * 0.0034).clamp(-0.022, 0.022);
        vec2(v.abs() * 0.35 + self.kick * 0.011, v + self.kick * 0.003)
    }

    /// Advances and draws one frame into `targets`' main one. `clean` leaves out
    /// everything but the page.
    pub fn frame(&mut self, assets: &Assets, targets: &mut Targets, input: Input, dt: f32, clean: bool) -> Option<Out> {
        self.time += dt;
        let st = stage();
        let n = self.pages.len();
        let local = (input.pos - vec2(st.ox, 0.0)) / st.u;
        let centre = vec2(W / 2.0, st.h / 2.0);
        let lean = ((local - centre) / centre).clamp(Vec2::splat(-1.0), Vec2::ONE);
        if !self.calm {
            self.lean += (lean - self.lean) * (1.0 - (-6.0 * dt).exp());
        }
        self.kick *= (-5.0 * dt).exp();

        let mut out = None;
        let tap = self.gesture(input, local, &st, dt, &mut out);
        self.scroll(dt);

        // Only the settled page reacts; the neighbour just slides in.
        let cur = self.current();
        let settled = (self.pos - cur as f32).abs() < 0.12;
        let extra = (st.h - MIN_H) / 2.0;
        self.autoplay(cur, settled && !clean, dt);

        let (sw, sh) = (screen_width(), screen_height());
        let gram = self.platform() == Platform::Instagram;
        let turning = gram && self.pos.clamp(0.0, n as f32 - 1.0).fract() > 0.0005;
        let mut faces = vec![];
        targets.begin(0);
        let mut act = None;
        for i in 0..n {
            let off = i as f32 - self.pos;
            if off.abs() >= 1.0 {
                if self.pages[i].age > 0.0 {
                    self.pages[i].restart();
                }
                continue;
            }
            if off.abs() < 0.55 {
                self.pages[i].age += dt;
            }
            let mut c = self.canvas(assets, &st);
            match self.platform() {
                Platform::TikTok => {
                    c.oy = off * sh;
                    let top = c.oy.max(0.0);
                    clip(Some(Rect::new(0.0, top, sw, (c.oy + sh).min(sh) - top)));
                }
                Platform::Instagram if turning => faces.push(targets.begin(1 + faces.len())),
                Platform::Instagram => c.ox -= off * sw,
                Platform::YouTube => {
                    // Both pages hold still; the edge between them moves.
                    let edge = (1.0 - self.pos.max(0.0).fract()) * sw;
                    let turned = self.pos.max(0.0).fract() > 0.0;
                    let band = match turned {
                        true if i as f32 > self.pos => Rect::new(edge, 0.0, sw - edge, sh),
                        true => Rect::new(0.0, 0.0, edge, sh),
                        false => Rect::new(0.0, 0.0, sw, sh),
                    };
                    if band.w < 1.0 {
                        continue;
                    }
                    clip(Some(band));
                }
            }
            let theme = self.pages[i].theme();
            c.backdrop(&theme, sw);
            let me = i == cur && settled;
            let ptr = Pointer {
                p: local - vec2(0.0, extra),
                over: me && !clean && self.drag != Drag::Scrub && self.button_at(local, &st).is_none(),
                grab: me && self.drag == Drag::Page,
                tap: me && tap,
                dt,
            };
            let page = &mut self.pages[i];
            let a = page.body(&c.shifted(extra), &self.stats, ptr, &self.years, clean);
            act = act.or(a);
            if !clean {
                self.chrome(&c, i, &theme);
            }
            clip(None);
        }
        if turning {
            targets.begin(0);
            if let [a, b] = &faces[..] {
                cube(assets, &a.texture, &b.texture, self.pos.fract());
            }
        }
        match act {
            Some(Act::Period(p)) => out = Some(Out::Period(p)),
            Some(Act::Hearts(p)) => self.burst(p + vec2(0.0, extra), 7),
            Some(Act::Kick) if !self.calm => self.kick = 1.0,
            Some(Act::Kick) | None => {}
            Some(Act::Share) => out = Some(Out::Share),
            Some(Act::Replay) => self.seek(0),
        }

        let c = self.canvas(assets, &st);
        self.hearts.retain_mut(|h| {
            h.age += dt;
            h.v *= (-1.6 * dt).exp();
            h.v.y -= 130.0 * dt;
            h.p += h.v * dt;
            h.age < h.life
        });
        if clean {
            return out;
        }
        for h in &self.hearts {
            let f = h.age / h.life;
            let r = h.r * pop((f * 2.5).min(1.0));
            let color = fade(h.color, (1.0 - f) * 3.0);
            if self.platform() == Platform::YouTube {
                c.thumb(h.p.x, h.p.y, r * 0.8, color);
            } else {
                c.heart(h.p.x, h.p.y, r, h.rot * (1.0 - f), color);
            }
        }
        match self.platform() {
            Platform::TikTok => self.scrubber(&c),
            Platform::Instagram => self.story_bars(&c, &st),
            Platform::YouTube => self.player(&c, &st),
        }
        self.flash(&c, dt);
        if let Some((msg, age)) = &mut self.toast {
            *age += dt;
            let k = expo(prog(*age, 0.0, 0.4)) * (1.0 - prog(*age, 3.4, 0.3));
            let lines = c.wrap(msg, 15.0, Bold, W - 80.0);
            let h = 22.0 + lines.len() as f32 * 20.0;
            let y = 60.0 - (1.0 - k) * 130.0;
            c.rrect(20.0, y, W - 40.0, h, 12.0, hex(0x2B2B31));
            for (i, l) in lines.iter().enumerate() {
                c.text(l, 36.0, y + 26.0 + i as f32 * 20.0, 15.0, Bold, Left, WHITE);
            }
            if *age > 3.8 {
                self.toast = None;
            }
        }
        out
    }

    fn canvas<'a>(&self, assets: &'a Assets, st: &Stage) -> Canvas<'a> {
        Canvas {
            assets,
            platform: self.platform(),
            ox: st.ox,
            oy: 0.0,
            u: st.u,
            h: st.h,
            time: if self.calm { 0.0 } else { self.time },
            lean: self.lean,
            warm: false,
        }
    }

    /// Draws every page once, unseen, so no glyph has to be made mid-animation.
    pub fn warm(&mut self, assets: &Assets, targets: &mut Targets) {
        targets.begin(0);
        let c = Canvas { warm: true, ..self.canvas(assets, &stage()) };
        let ptr = Pointer { p: Vec2::splat(-1e4), over: false, grab: false, tap: false, dt: 0.016 };
        for i in 0..self.pages.len() {
            // Once as it opens and once with its questions answered.
            for pass in 0..2 {
                let page = &mut self.pages[i];
                page.age = 9.0;
                if pass == 1 {
                    page.answer(&self.stats);
                }
                page.body(&c, &self.stats, ptr, &self.years, false);
                self.chrome(&c, i, &self.pages[i].theme());
            }
            self.pages[i] = Page::new(self.pages[i].slide, self.stats.platform);
        }
        set_default_camera();
    }

    /// Stories and videos move on by themselves unless someone's busy with them.
    fn autoplay(&mut self, cur: usize, settled: bool, dt: f32) {
        if self.platform() == Platform::TikTok || !settled || cur != self.target {
            return;
        }
        let last = cur + 1 == self.pages.len();
        if !self.moving() || self.drag != Drag::None {
            return;
        }
        self.played = (self.played + dt / self.length(cur)).min(1.0);
        if self.played >= 1.0 {
            if last { self.playing = false } else { self.go(1) }
        }
    }

    /// Sorts pointer input into feed drags, page drags, scrubbing and taps.
    fn gesture(&mut self, input: Input, p: Vec2, st: &Stage, dt: f32, out: &mut Option<Out>) -> bool {
        let n = self.pages.len();
        let extra = vec2(0.0, (st.h - MIN_H) / 2.0);
        if input.pressed {
            let cur = self.current();
            let button = self.button_at(p, st).is_some();
            self.press_at = p;
            self.press_time = self.time;
            self.grab_pos = self.pos;
            self.flick = 0.0;
            self.last = p;
            self.drag = if self.on_scrubber(p, st) && !button {
                Drag::Scrub
            } else if !button && self.vel.abs() < 0.5 && self.pages[cur].claims(p - extra) {
                Drag::Page
            } else {
                Drag::Undecided
            };
        }
        let moved = p - self.press_at;
        if input.down {
            if self.drag == Drag::Undecided && moved.length() > 8.0 {
                let flat = moved.x.abs() > moved.y.abs();
                let across = flat == (self.platform() == Platform::TikTok) && self.pages[self.current()].claims_across(self.press_at - extra);
                self.drag = if across { Drag::Page } else { Drag::Feed };
                self.press_at = p;
                self.grab_pos = self.pos;
            }
            match self.drag {
                Drag::Feed => {
                    // Distance across the window is distance between pages.
                    let wide = screen_width() / st.u;
                    let along = |v: Vec2| if self.platform() == Platform::TikTok { v.y / st.h } else { v.x / wide };
                    let mut want = self.grab_pos - along(p - self.press_at) * self.reach(wide);
                    // Rubber band past either end.
                    let end = n as f32 - 1.0;
                    if want < 0.0 {
                        want *= 0.3;
                    } else if want > end {
                        want = end + (want - end) * 0.3;
                    }
                    let v = -along(p - self.last) * self.reach(wide) / dt.max(0.001);
                    approach(&mut self.flick, v, 22.0, dt);
                    self.vel = self.flick;
                    self.pos = want;
                }
                Drag::Scrub => {
                    if self.platform() == Platform::YouTube {
                        let (a, b) = self.bar(st);
                        let f = ((p.x - a) / (b - a)).clamp(0.0, 0.9999) * n as f32;
                        self.seek(f as usize);
                        self.played = f.fract();
                    } else {
                        let f = ((p.x - SCRUB.0) / (SCRUB.1 - SCRUB.0)).clamp(0.0, 1.0);
                        self.seek((f * (n - 1) as f32).round() as usize);
                    }
                }
                Drag::Page => {
                    let cur = self.current();
                    self.pages[cur].engaged = true;
                }
                _ => {}
            }
            self.last = p;
        }
        let mut tap = false;
        if input.released {
            match self.drag {
                Drag::Feed => {
                    let off = self.pos - self.target as f32;
                    if off.abs() > 0.16 || self.flick.abs() > 0.7 {
                        let dir = if self.flick.abs() > 0.7 { self.flick } else { off };
                        // A flick back toward the page cancels the swipe.
                        if dir * off > 0.0 {
                            self.go(dir.signum() as i32);
                        }
                    }
                }
                Drag::Undecided | Drag::Page => {
                    tap = moved.length() < 8.0 && self.time - self.press_time < 0.45;
                }
                _ => {}
            }
            self.drag = Drag::None;
        }
        if tap {
            match self.button_at(p, st) {
                Some(b) => {
                    match b {
                        Button::Save => *out = Some(Out::Save),
                        Button::Share => *out = Some(Out::Share),
                        Button::Like => self.toggle_like(st),
                        Button::Play => self.toggle_play(vec2(W / 2.0, st.h / 2.0)),
                        Button::Next => self.go(1),
                    }
                    tap = false;
                }
                None => tap = self.tapped(p, st, extra),
            }
        }

        // One notch or one trackpad flick moves one page.
        self.wheel_wait -= dt;
        if input.wheel != 0.0 {
            if self.wheel_wait <= 0.0 {
                self.go(if input.wheel < 0.0 { 1 } else { -1 });
                self.wheel_wait = 0.32;
            } else {
                self.wheel_wait = self.wheel_wait.max(0.09);
            }
        }
        if input.step != 0 {
            self.go(input.step);
        }
        if input.space {
            if self.platform() == Platform::TikTok { self.go(1) } else { self.toggle_play(vec2(W / 2.0, st.h / 2.0)) }
        }
        if let Some(end) = input.jump {
            self.seek(if end { n - 1 } else { 0 });
        }
        if input.like {
            self.toggle_like(st);
        }
        if input.save {
            *out = Some(Out::Save);
        }
        tap
    }

    /// How many window widths a full turn takes; less on wide windows, where
    /// nobody drags edge to edge.
    fn reach(&self, wide: f32) -> f32 {
        if self.platform() == Platform::TikTok { 1.0 } else { (wide / W).clamp(1.0, 2.2) }
    }

    /// Handles a tap that missed the buttons. Returns whether the page should see it.
    fn tapped(&mut self, p: Vec2, st: &Stage, extra: Vec2) -> bool {
        let cur = self.current();
        let on_page = self.pages[cur].consumes(p - extra, &self.stats, self.years.len());
        let (when, at) = self.last_tap;
        let double = self.time - when < 0.32 && at.distance(p) < 40.0;
        self.last_tap = if double { (-9.0, p) } else { (self.time, p) };
        if on_page {
            self.pages[cur].engaged = true;
        }
        match self.platform() {
            Platform::TikTok => {
                if double {
                    self.pages[cur].liked = true;
                    self.burst(p, 9);
                }
                true
            }
            Platform::Instagram if !on_page => {
                self.go(if p.x < W * 0.3 { -1 } else { 1 });
                false
            }
            Platform::YouTube if !on_page => {
                // The first tap of a double toggled playback; this undoes it.
                self.toggle_play(vec2(W / 2.0, st.h / 2.0));
                if double {
                    let by = if p.x < W / 2.0 { -1 } else { 1 };
                    self.go(by);
                    self.flash = Some((Flash::Seek(by), p, 0.0));
                }
                false
            }
            _ => true,
        }
    }

    fn toggle_like(&mut self, st: &Stage) {
        let cur = self.current();
        let page = &mut self.pages[cur];
        page.liked = !page.liked;
        if page.liked {
            let at = self.buttons(st).into_iter().find(|b| b.0 == Button::Like).map_or(vec2(W / 2.0, st.h / 2.0), |b| b.1);
            self.burst(at, 6);
        }
    }

    /// Critically damped spring toward the target page, solved exactly so it
    /// feels the same at any frame rate.
    fn scroll(&mut self, dt: f32) {
        if self.drag == Drag::Feed {
            return;
        }
        // The cube has further to turn than the feed has to slide.
        let w = [13.0, 10.0, 11.0][self.platform() as usize];
        let x = self.pos - self.target as f32;
        let e = (-w * dt).exp();
        let k = self.vel + w * x;
        self.pos = self.target as f32 + (x + k * dt) * e;
        self.vel = (self.vel - w * k * dt) * e;
        if x.abs() < 0.0004 && self.vel.abs() < 0.004 {
            self.pos = self.target as f32;
            self.vel = 0.0;
        }
    }

    fn scrubber(&self, c: &Canvas) {
        let n = (self.pages.len() - 1).max(1) as f32;
        let cur = self.pos.clamp(0.0, n);
        let i = cur.floor() as usize;
        // Takes the colour of the page under it, switching as the edge passes.
        let under = if cur.fract() > 0.03 { (i + 1).min(self.pages.len() - 1) } else { i };
        let dark_ink = self.pages[under].theme().ink.r < 0.5;
        let ink = if dark_ink { BLACK } else { WHITE };
        let y = c.h - 12.0;
        let grow = if self.drag == Drag::Scrub { 3.0 } else { 0.0 };
        let x = SCRUB.0 + (SCRUB.1 - SCRUB.0) * cur / n;
        if !dark_ink {
            c.stroke(vec2(SCRUB.0, y), vec2(SCRUB.1, y), 6.0 + grow, fade(BLACK, 0.45));
        }
        c.stroke(vec2(SCRUB.0, y), vec2(SCRUB.1, y), 3.0 + grow, fade(ink, 0.3));
        c.stroke(vec2(SCRUB.0, y), vec2(x + 0.01, y), 3.0 + grow, ink);
        c.circle(x, y, 4.5 + grow, ink);
    }
}

const RAIL_X: f32 = 361.0;
const LIKE_UP: f32 = 178.0;
const SAVE_UP: f32 = 118.0;
const SHARE_UP: f32 = 58.0;
const SCRUB: (f32, f32) = (24.0, W - 24.0);

fn has_rail(s: Slide) -> bool {
    !matches!(s, Slide::Intro | Slide::Summary)
}

fn pause_icon(c: &Canvas, x: f32, y: f32, r: f32, ink: Color) {
    c.rrect(x - r * 0.8, y - r, r * 0.55, r * 2.0, r * 0.12, ink);
    c.rrect(x + r * 0.25, y - r, r * 0.55, r * 2.0, r * 0.12, ink);
}

/// An arrow leaving to the right, as TikTok and YouTube draw sharing.
fn share_icon(c: &Canvas, x: f32, y: f32, k: f32, ink: Color) {
    let v = |a: f32, b: f32| vec2(x + a * k, y + b * k);
    c.stroke(v(-11.0, 10.0), v(-6.0, -1.0), 4.0 * k, ink);
    c.stroke(v(-6.0, -1.0), v(10.0, -1.0), 4.0 * k, ink);
    c.stroke(v(3.0, -9.0), v(11.0, -1.0), 4.0 * k, ink);
    c.stroke(v(3.0, 7.0), v(11.0, -1.0), 4.0 * k, ink);
}

/// Instagram's paper plane.
fn plane_icon(c: &Canvas, x: f32, y: f32, k: f32, ink: Color) {
    let v = |a: f32, b: f32| vec2(x + a * k, y + b * k);
    let (tail, tip, foot, fold) = (v(-12.0, -9.0), v(12.0, -11.0), v(2.0, 12.0), v(-3.0, -2.0));
    for (a, b) in [(tail, tip), (tip, foot), (foot, fold), (fold, tail), (fold, tip)] {
        c.stroke(a, b, 2.6 * k, ink);
    }
}

fn save_icon(c: &Canvas, x: f32, y: f32, k: f32, ink: Color) {
    let v = |a: f32, b: f32| vec2(x + a * k, y + b * k);
    c.stroke(v(0.0, -13.0), v(0.0, 3.0), 4.0 * k, ink);
    c.stroke(v(-7.0, -3.0), v(0.0, 4.0), 4.0 * k, ink);
    c.stroke(v(7.0, -3.0), v(0.0, 4.0), 4.0 * k, ink);
    c.stroke(v(-11.0, 12.0), v(11.0, 12.0), 4.0 * k, ink);
}

/// Controls and captions.
impl Feed {
    /// Every control on the current page and its centre.
    fn buttons(&self, st: &Stage) -> Vec<(Button, Vec2)> {
        let rail = has_rail(self.pages[self.current()].slide);
        let h = st.h;
        let mut v = vec![];
        match self.platform() {
            Platform::TikTok if rail => {
                v.push((Button::Like, vec2(RAIL_X, h - LIKE_UP)));
                v.push((Button::Save, vec2(RAIL_X, h - SAVE_UP)));
                v.push((Button::Share, vec2(RAIL_X, h - SHARE_UP)));
            }
            Platform::TikTok => {}
            Platform::Instagram => {
                v.push((Button::Play, vec2(W - 64.0, 40.0)));
                if rail {
                    v.push((Button::Like, vec2(W - 110.0, h - 36.0)));
                    v.push((Button::Share, vec2(W - 70.0, h - 36.0)));
                    v.push((Button::Save, vec2(W - 30.0, h - 36.0)));
                }
            }
            Platform::YouTube => {
                let (a, b) = self.bar(st);
                v.push((Button::Play, vec2(a + 10.0, h - 21.0)));
                v.push((Button::Next, vec2(a + 46.0, h - 21.0)));
                if rail {
                    v.push((Button::Share, vec2(b - 92.0, h - 21.0)));
                    v.push((Button::Like, vec2(b - 52.0, h - 21.0)));
                    v.push((Button::Save, vec2(b - 12.0, h - 21.0)));
                }
            }
        }
        v
    }

    fn button_at(&self, p: Vec2, st: &Stage) -> Option<Button> {
        let reach = if self.platform() == Platform::TikTok { vec2(26.0, 33.0) } else { vec2(19.0, 18.0) };
        // TikTok's icons have a label under them.
        let low = if self.platform() == Platform::TikTok { 8.0 } else { 0.0 };
        let hit = |c: Vec2| (p.x - c.x).abs() < reach.x && (p.y - c.y - low).abs() < reach.y;
        self.buttons(st).into_iter().find(|b| hit(b.1)).map(|b| b.0)
    }

    fn on_scrubber(&self, p: Vec2, st: &Stage) -> bool {
        match self.platform() {
            Platform::TikTok => p.y > st.h - 24.0,
            Platform::Instagram => false,
            Platform::YouTube => (st.h - 60.0..st.h - 38.0).contains(&p.y),
        }
    }

    /// Ends of YouTube's progress bar, which spans the window.
    fn bar(&self, st: &Stage) -> (f32, f32) {
        let (a, b) = st.edges();
        (a + 16.0, b - 16.0)
    }

    /// What belongs to the page itself and travels with it.
    fn chrome(&self, c: &Canvas, i: usize, t: &Theme) {
        let page = &self.pages[i];
        if !has_rail(page.slide) {
            return;
        }
        let k = prog(page.age, 0.2, 0.5);
        let ink = fade(t.ink, k);
        let note = page.caption(&self.stats);
        match c.platform {
            Platform::TikTok => {
                let y = c.h - LIKE_UP;
                c.heart(RAIL_X, y, 15.0, 0.0, if page.liked && t.bg != RED { fade(RED, k) } else { ink });
                if page.liked && t.bg == RED {
                    c.heart(RAIL_X, y, 10.0, 0.0, fade(RED, k));
                }
                c.text(if page.liked { "Liked" } else { "Like" }, RAIL_X, y + 29.0, 12.0, Bold, Center, ink);
                let y = c.h - SAVE_UP;
                save_icon(c, RAIL_X, y, 1.0, ink);
                c.text("Save", RAIL_X, y + 29.0, 12.0, Bold, Center, ink);
                let y = c.h - SHARE_UP;
                share_icon(c, RAIL_X, y, 1.0, ink);
                c.text("Share", RAIL_X, y + 29.0, 12.0, Bold, Center, ink);
                let lines = c.wrap(&note, 14.0, Text, 296.0);
                let top = c.h - 34.0 - (lines.len() as f32 - 1.0) * 18.0;
                for (i, l) in lines.iter().enumerate() {
                    c.text(l, 24.0, top + i as f32 * 18.0, 14.0, Text, Left, ink);
                }
                if !self.stats.name.is_empty() {
                    let who = format!("@{}", self.stats.name);
                    c.text(&who, 24.0, top - 21.0, c.fit(&who, Bold, 290.0, 16.0), Bold, Left, ink);
                }
            }
            // The note goes where "Send message" would be.
            Platform::Instagram => {
                let lines = c.wrap(&note, 13.0, Text, 196.0);
                let h = 44.0f32.max(16.0 + lines.len() as f32 * 17.0);
                let y = c.h - 58.0 - (h - 44.0);
                let glass = if t.ink == BLACK { hex(0xFFFFFF) } else { BLACK };
                c.rrect(14.0, y, 232.0, h, 22.0, fade(t.ink, 0.55 * k));
                c.rrect(15.3, y + 1.3, 229.4, h - 2.6, 20.7, fade(mix(t.b, glass, 0.82), k));
                for (i, l) in lines.iter().enumerate() {
                    let y = y + h / 2.0 + 4.6 + (i as f32 - (lines.len() as f32 - 1.0) / 2.0) * 17.0;
                    c.text(l, 32.0, y, 13.0, Text, Left, ink);
                }
                let y = c.h - 36.0;
                c.heart(W - 110.0, y, 14.0, 0.0, if page.liked { hex(0xFF2F55) } else { ink });
                plane_icon(c, W - 70.0, y, 0.95, ink);
                save_icon(c, W - 30.0, y, 0.9, ink);
            }
            Platform::YouTube => {
                let lines = c.wrap(&note, 14.0, Text, 342.0);
                for (i, l) in lines.iter().enumerate() {
                    let y = c.h - 70.0 - (lines.len() - 1 - i) as f32 * 18.0;
                    c.text(l, 24.0, y, 14.0, Text, Left, ink);
                }
            }
        }
    }

    /// One bar per story, and whose stories they are.
    fn story_bars(&self, c: &Canvas, st: &Stage) {
        let n = self.pages.len();
        let t = self.pages[self.current()].theme();
        let gap = 3.0;
        let w = (W - 24.0 - gap * (n as f32 - 1.0)) / n as f32;
        for i in 0..n {
            let x = 12.0 + i as f32 * (w + gap);
            let f = match i.cmp(&self.target) {
                std::cmp::Ordering::Less => 1.0,
                std::cmp::Ordering::Equal if self.calm => 1.0,
                std::cmp::Ordering::Equal => self.played,
                std::cmp::Ordering::Greater => 0.0,
            };
            c.rrect(x, 12.0, w, 2.6, 1.3, fade(t.ink, 0.32));
            c.rrect(x, 12.0, w * f, 2.6, 1.3, t.ink);
        }
        c.circle(30.0, 40.0, 15.5, if t.ink == WHITE { WHITE } else { hex(0xD62976) });
        c.circle(30.0, 40.0, 13.5, BLACK);
        let name = if self.stats.name.is_empty() { "you".to_string() } else { self.stats.name.clone() };
        let first = name.chars().next().unwrap_or(' ').to_uppercase().to_string();
        c.text(&first, 30.0, 45.5, 15.0, Big, Center, WHITE);
        let size = c.fit(&name, Bold, 190.0, 15.0);
        c.text(&name, 54.0, 45.0, size, Bold, Left, t.ink);
        c.text(&self.stats.period.label(), 62.0 + c.width(&name, size, Bold), 45.0, 14.0, Text, Left, fade(t.ink, 0.8));
        for (b, p) in self.buttons(st) {
            if b == Button::Play {
                if self.moving() { pause_icon(c, p.x, p.y, 7.0, t.ink) } else { c.play(p.x, p.y, 8.0, t.ink) }
            }
        }
    }

    /// The player's chaptered progress bar and buttons.
    fn player(&self, c: &Canvas, st: &Stage) {
        let n = self.pages.len();
        let (sw, frac) = (screen_width(), self.pos.max(0.0).fract());
        // The wipe's leading edge is a playhead.
        if frac > 0.0005 && self.pos < n as f32 - 1.0 {
            let x = ((1.0 - frac) * sw - st.ox) / st.u;
            c.rrect(x - 2.0, -2.0, 4.0, c.h + 4.0, 0.0, YT_RED);
            c.circle(x, c.h - 49.0, 9.0, YT_RED);
        }
        // Each end of the bar takes its colour from the page it's over.
        let i = self.pos.max(0.0).floor() as usize;
        let edge = ((1.0 - frac) * sw - st.ox) / st.u;
        let ink_at = |x: f32| {
            let over = if frac > 0.0005 && x > edge { (i + 1).min(n - 1) } else { i.min(n - 1) };
            self.pages[over].theme()
        };
        let (a, b) = self.bar(st);
        let step = (b - a) / n as f32;
        let y = c.h - 50.0;
        let hot = self.drag == Drag::Scrub;
        let head = a + (self.target as f32 + self.played) * step;
        for j in 0..n {
            let (x0, x1) = (a + j as f32 * step, a + (j + 1) as f32 * step - 3.0);
            let t = ink_at((x0 + x1) / 2.0);
            let tall = if j == self.target { if hot { 7.0 } else { 5.0 } } else { 3.5 };
            let on_red = t.bg == YT_RED;
            c.rrect(x0, y - tall / 2.0, x1 - x0, tall, 1.0, fade(if on_red { BLACK } else { t.ink }, 0.28));
            c.rrect(x0, y - tall / 2.0, (head - x0).clamp(0.0, x1 - x0), tall, 1.0, if on_red { WHITE } else { YT_RED });
        }
        c.circle(head, y, if hot { 9.0 } else { 6.5 }, if ink_at(head).bg == YT_RED { WHITE } else { YT_RED });

        let page = &self.pages[self.current()];
        for (button, p) in self.buttons(st) {
            let ink = ink_at(p.x).ink;
            match button {
                Button::Play if self.moving() => pause_icon(c, p.x, p.y, 9.0, ink),
                Button::Play => c.play(p.x, p.y, 10.0, ink),
                Button::Next => {
                    c.play(p.x - 2.0, p.y, 8.5, ink);
                    c.rrect(p.x + 7.0, p.y - 8.0, 3.0, 16.0, 1.0, ink);
                }
                Button::Like => c.thumb(p.x, p.y - 1.0, 10.5, if page.liked { if ink_at(p.x).bg == YT_RED { BLACK } else { YT_RED } } else { ink }),
                Button::Save => save_icon(c, p.x, p.y - 1.0, 0.72, ink),
                Button::Share => share_icon(c, p.x, p.y, 0.8, ink),
            }
        }
        let total: f32 = (0..n).map(|i| self.length(i)).sum();
        let now = (0..self.target).map(|i| self.length(i)).sum::<f32>() + self.played * self.length(self.target);
        let clock = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
        let x = a + 72.0;
        c.text(&format!("{} / {}", clock(now), clock(total)), x, c.h - 16.0, 13.0, Text, Left, ink_at(x + 20.0).ink);
    }

    fn flash(&mut self, c: &Canvas, dt: f32) {
        let Some((what, at, age)) = &mut self.flash else { return };
        *age += dt;
        let f = *age / 0.6;
        let a = (1.0 - f) * 1.4;
        let r = 34.0 + 12.0 * expo(f);
        c.circle(at.x, at.y, r, fade(BLACK, 0.55 * a));
        let ink = fade(WHITE, a);
        match what {
            Flash::Play => c.play(at.x + 2.0, at.y, 16.0, ink),
            Flash::Pause => pause_icon(c, at.x, at.y, 15.0, ink),
            Flash::Seek(by) => {
                // Three arrowheads lighting up in the direction of travel.
                for i in 0..3 {
                    let lit = fade(ink, 0.35 + 0.65 * prog(f, i as f32 * 0.15, 0.1));
                    let x = at.x + (i as f32 - 1.0) * 15.0 * *by as f32;
                    let d = *by as f32;
                    c.stroke(vec2(x - 4.0 * d, at.y - 8.0), vec2(x + 4.0 * d, at.y), 4.0, lit);
                    c.stroke(vec2(x + 4.0 * d, at.y), vec2(x - 4.0 * d, at.y + 8.0), 4.0, lit);
                }
            }
        }
        if f >= 1.0 {
            self.flash = None;
        }
    }
}

/// Restricts drawing to part of the frame.
fn clip(area: Option<Rect>) {
    let dpi = screen_dpi_scale();
    let rect = area.map(|r| {
        let (x, y) = ((r.x * dpi).floor(), (r.y * dpi).floor());
        (x as i32, y as i32, (r.w * dpi).ceil() as i32, (r.h * dpi).ceil() as i32)
    });
    // SAFETY: called between draw calls on macroquad's own thread.
    unsafe { get_internal_gl() }.quad_gl.scissor(rect);
}
