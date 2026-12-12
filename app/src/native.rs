//! Desktop window and image export, for development:
//! `cargo run -p app -- --demo youtube --export shots`

use crate::data::{Loader, Platform};
use crate::feed::{Feed, Input, Out};
use crate::gfx::{Assets, Targets};
use crate::stats::{self, Period, Stats};
use crate::{demo, file_name, read_input, snapshot};
use macroquad::prelude::*;
use std::path::{Path, PathBuf};

const HELP: &str = "\
Usage: app (FILES... | --demo PLATFORM) [--year YEAR|all] [--export DIR] [--reduced-motion]

FILES are JSON exports, YouTube HTML and CSV files, or unzipped export folders. PLATFORM is tiktok, instagram or youtube.";

#[derive(Default)]
struct Args {
    files: Vec<PathBuf>,
    demo: Option<Platform>,
    period: Option<Period>,
    export: Option<PathBuf>,
    calm: bool,
}

fn parse_args() -> Option<Args> {
    let mut a = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--reduced-motion" => a.calm = true,
            "--export" => a.export = Some(it.next()?.into()),
            "--demo" => {
                let name = it.next()?;
                a.demo = Some(Platform::ALL.into_iter().find(|p| p.slug() == name)?);
            }
            "--year" => {
                let y = it.next()?;
                a.period = Some(if y == "all" { Period::AllTime } else { Period::Year(y.parse().ok()?) });
            }
            s if s.starts_with('-') => return None,
            s => a.files.push(s.into()),
        }
    }
    (a.demo.is_some() || !a.files.is_empty()).then_some(a)
}

fn add(loader: &mut Loader, path: &Path) {
    if path.is_dir() {
        let mut entries: Vec<_> = std::fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).collect();
        entries.sort();
        entries.iter().filter(|p| p.is_dir() || p.extension().is_some_and(|e| e == "json" || e == "html" || e == "csv")).for_each(|p| add(loader, p));
        return;
    }
    match std::fs::read(path) {
        Ok(b) => {
            if let Err(e) = loader.add(&path.to_string_lossy(), &b) {
                eprintln!("Skipped {}: {e:?}", path.display());
            }
        }
        Err(e) => eprintln!("Skipped {}: {e}", path.display()),
    }
}

pub fn main(conf: Conf) {
    let Some(args) = parse_args() else {
        eprintln!("{HELP}");
        std::process::exit(2);
    };
    macroquad::Window::from_config(conf, run(args));
}

async fn run(args: Args) {
    let mut loader = Loader::default();
    if let Some(p) = args.demo {
        for (path, v) in demo::files(p) {
            let _ = loader.add_value(path, &v);
        }
    }
    args.files.iter().for_each(|f| add(&mut loader, f));
    let sets = loader.finish();
    let Some(d) = sets.first() else {
        eprintln!("No activity found.");
        std::process::exit(1);
    };
    let (years, best) = stats::years(d);
    let period = args.period.filter(|p| *p == Period::AllTime || years.iter().any(|y| Period::Year(*y) == *p)).unwrap_or(best);
    let assets = Assets::load();
    let mut targets = Targets::default();
    let mut feed = Feed::new(Stats::new(d, period), years.clone(), args.calm);
    feed.warm(&assets, &mut targets);

    if let Some(dir) = &args.export {
        std::fs::create_dir_all(dir).expect("export folder");
        next_frame().await;
        for i in 0..feed.pages.len() {
            feed.jump(i);
            feed.pages[i].answer(&feed.stats);
            // Let the entrance play out, off the clock.
            for _ in 0..300 {
                let pos = vec2(screen_width(), screen_height()) / 2.0;
                feed.frame(&assets, &mut targets, Input { pos, ..Default::default() }, 1.0 / 60.0, true);
            }
            let path = dir.join(format!("{:02}-{}", i + 1, file_name(&feed)));
            save(snapshot(&assets, &mut targets, &mut feed).await, &path);
        }
        return;
    }
    loop {
        match feed.frame(&assets, &mut targets, read_input(), get_frame_time().min(0.05), false) {
            Some(Out::Period(p)) => feed = Feed::new(Stats::new(d, p), years.clone(), args.calm),
            Some(Out::Save | Out::Share) => {
                let path = PathBuf::from(file_name(&feed));
                save(snapshot(&assets, &mut targets, &mut feed).await, &path);
                feed.toast(format!("Saved {}", path.display()));
            }
            None => {}
        }
        set_default_camera();
        assets.present(targets.main().unwrap(), feed.split());
        next_frame().await;
    }
}

fn save(mut img: Image, path: &Path) {
    // export_png expects the bottom row first.
    let row = img.width() * 4;
    img.bytes = img.bytes.chunks_exact(row).rev().flatten().copied().collect();
    img.export_png(&path.to_string_lossy());
    println!("{}", path.display());
}

