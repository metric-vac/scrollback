//! One full-screen page per stat. Pages are laid out on a 390-wide stage; the
//! body is designed for a 693-tall one and centred when there's more room.

use crate::gfx::{Align::*, Face::*, *};
use crate::data::{Extra, Platform};
use crate::gfx::{BLACK, RED, WHITE};
use crate::stats::{Kind, Moment, MomentKind, Period, Stats};
use chrono::{Datelike, NaiveDate, Timelike};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

const L: f32 = 24.0;
/// How many of the viewer's pictures the moving grid draws from.
pub const GRID_PICTURES: usize = 36;
/// The card on the page of firsts.
const CARD: Rect = Rect::new(82.0, 124.0, 226.0, 336.0);
/// Seconds each card stays up by itself.
const CARD_TIME: f32 = 2.6;
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slide {
    Intro,
    Total,
    Firsts,
    Guess,
    Time,
    Instead,
    Clock,
    Weekday,
    Calendar,
    BigDay,
    Break,
    Binge,
    Likes,
    Creators,
    Rewatch,
    Graveyard,
    Songs,
    Searches,
    Comments,
    Chats,
    Starters,
    Replies,
    Words,
    Posts,
    Extras,
    Fake,
    Vs,
    Bingo,
    Type,
    Summary,
}

pub enum Act {
    Period(Period),
    /// Throw hearts from this body position.
    Hearts(Vec2),
    /// Pull the colours apart for a moment.
    Kick,
    Share,
    Replay,
}

/// Pointer as a page sees it, in body coordinates.
#[derive(Clone, Copy)]
pub struct Pointer {
    pub p: Vec2,
    /// Over this page at all.
    pub over: bool,
    /// Held down, after this page claimed the press.
    pub grab: bool,
    pub tap: bool,
    pub dt: f32,
}

struct Bubble {
    p: Vec2,
    prev: Vec2,
    r: f32,
    held: bool,
}

pub struct Page {
    pub slide: Slide,
    pub platform: Platform,
    /// Seconds on screen; restarts each time the page comes back.
    pub age: f32,
    pub liked: bool,
    /// The viewer has started playing with this page, so it shouldn't move on by itself.
    pub engaged: bool,
    pick: Option<usize>,
    pick_age: f32,
    /// Random for each show, for pages that pick something new every time.
    seed: u64,
    a: f32,
    b: f32,
    bubbles: Vec<Bubble>,
}

pub fn build(s: &Stats) -> Vec<Page> {
    use Slide::*;
    let ig = s.platform == Platform::Instagram;
    let show = [
        (Intro, true),
        (Total, s.total > 0),
        (Firsts, s.firsts.len() >= 2),
        (Guess, guess_list(s).is_some_and(|g| !g.0)),
        (Creators, s.top_creators.len() >= 3),
        (Time, s.seconds > 3600),
        (Instead, !ig && plan(s.est_hours(), 0).is_some()),
        (Clock, s.total > 0),
        (Weekday, s.total >= 20),
        (Calendar, s.total > 0),
        (BigDay, s.biggest.as_ref().is_some_and(|b| b.count >= 10) && s.active_days >= 7),
        (Break, s.break_.is_some()),
        (Binge, s.binge_seconds() >= 600),
        (Rewatch, s.rewatch.is_some()),
        (Graveyard, s.graveyard.is_some()),
        (Songs, s.top_songs.len() >= 3),
        (Likes, s.likes > 0 && !ig),
        (Searches, s.top_searches.len() >= 2 && s.top_searches[0].1 > 1),
        (Comments, s.top_words.len() >= 2),
        (Guess, guess_list(s).is_some_and(|g| g.0)),
        (Chats, !s.top_chats.is_empty()),
        (Starters, ig && s.starters.len() >= 2),
        (Replies, ig && s.replies.is_some()),
        (Words, ig && book(s.words).is_some()),
        (Posts, !put_in(s).is_empty()),
        (Extras, extras(s).len() >= 2),
        (Fake, facts(s, 0).is_some()),
        (Vs, s.vs.is_some()),
        (Bingo, s.total >= 50),
        (Type, s.total >= 50),
        (Summary, true),
    ];
    show.iter().filter(|x| x.1).map(|x| Page::new(x.0, s.platform)).collect()
}

/// Rows for the "what you put back in" page: a number and what it counts.
fn put_in(s: &Stats) -> Vec<(u64, &'static str)> {
    let n = |n: u64, one, many| (n, if n == 1 { one } else { many });
    let mut rows = match s.platform {
        Platform::YouTube => vec![
            n(s.posts as u64, "video uploaded", "videos uploaded"),
            n(s.comments as u64, "comment left", "comments left"),
            n(s.extra(Extra::LiveChat), "live chat message", "live chat messages"),
            n(s.extra(Extra::Saved), "video saved to a playlist", "videos saved to playlists"),
        ],
        p => vec![
            if p == Platform::Instagram { n(s.posts as u64, "post shared", "posts shared") } else { n(s.posts as u64, "video posted", "videos posted") },
            n(s.stories as u64, "story shared", "stories shared"),
            n(s.post_likes, "like on them", "likes on them"),
            n(s.shares as u64, "video shared with someone", "videos shared with someone"),
            n(s.followers as u64, "new follower", "new followers"),
            n(s.following as u64, "account followed", "accounts followed"),
        ],
    };
    rows.retain(|r| r.0 > 0);
    rows.truncate(4);
    rows
}

/// Rows for Instagram's and TikTok's small habits.
fn extras(s: &Stats) -> Vec<(u64, &'static str)> {
    let n = |e, one, many| (s.extra(e), if s.extra(e) == 1 { one } else { many });
    if s.platform == Platform::TikTok {
        let mut rows = vec![
            n(Extra::Saved, "video saved to favourites", "videos saved to favourites"),
            n(Extra::Repost, "video reposted", "videos reposted"),
            n(Extra::LiveChat, "comment in a LIVE", "comments in LIVEs"),
            n(Extra::Sound, "sound saved", "sounds saved"),
        ];
        rows.retain(|r| r.0 > 0);
        return rows;
    }
    if s.platform != Platform::Instagram {
        return vec![];
    }
    let minutes = s.extra(Extra::Call) / 60;
    let mut rows = vec![
        n(Extra::Sent, "post sent to friends", "posts sent to friends"),
        match minutes {
            1 => (1, "minute on calls"),
            m if m < 120 => (m, "minutes on calls"),
            m => ((m + 30) / 60, "hours on calls"),
        },
        n(Extra::Saved, "post saved for later", "posts saved for later"),
        n(Extra::Vote, "poll or quiz answered", "polls and quizzes answered"),
        n(Extra::Voice, "voice note sent", "voice notes sent"),
    ];
    rows.retain(|r| r.0 > 0);
    rows.truncate(4);
    rows
}

/// "9:05 pm".
fn clock_time(t: chrono::NaiveDateTime) -> String {
    let h = t.hour() as usize;
    let (n, half) = (if h.is_multiple_of(12) { 12 } else { h % 12 }, if h < 12 { "am" } else { "pm" });
    format!("{n}:{:02} {half}", t.minute())
}

/// "8 December", with the year when the period spans several.
fn day_name(d: NaiveDate, s: &Stats) -> String {
    let base = format!("{} {}", d.day(), MONTHS[d.month0() as usize]);
    if matches!(s.period, Period::AllTime) { format!("{base} {}", d.year()) } else { base }
}

/// What the break went without.
fn without(p: Platform) -> &'static str {
    match p {
        Platform::Instagram => "without a like, comment or message",
        Platform::TikTok => "without a single TikTok",
        Platform::YouTube => "without a single YouTube video",
    }
}

fn things(p: Platform, n: u64) -> String {
    let one = if p == Platform::Instagram { "like, comment or message" } else { "video" };
    if n == 1 { format!("1 {one}") } else if p == Platform::Instagram { format!("{} likes, comments and messages", commas(n)) } else { format!("{} videos", commas(n)) }
}

/// What the guessing page asks about: whether it's chats (or else channels),
/// and the ranked list. Needs a clear winner and three names to tell apart.
fn guess_list(s: &Stats) -> Option<(bool, &[(String, u32)])> {
    let (chats, v) = if s.platform == Platform::YouTube { (false, &s.top_creators) } else { (true, &s.top_chats) };
    let names: std::collections::HashSet<_> = v.iter().take(5).map(|x| &x.0).collect();
    (v.len() >= 3 && v[0].1 > v[1].1 && names.len() == v.len().min(5)).then_some((chats, &v[..]))
}

/// Three places in the ranked list to offer, in a shuffled order: the top one
/// and two others from the top five.
fn guess_options(n: usize, seed: u64) -> [usize; 3] {
    let m = n.min(5) as u64 - 1;
    let a = 1 + (seed % m) as usize;
    let mut b = 1 + (seed / 7 % (m - 1)) as usize;
    if b >= a {
        b += 1;
    }
    let mut o = [0, a, b];
    o.rotate_left((seed / 31 % 3) as usize);
    o
}

/// The bingo card: what each square asks for and whether it's earned. The
/// middle one is free.
fn bingo(s: &Stats) -> [(&'static str, bool); 9] {
    let night = s.hours[3] + s.hours[4] > 0;
    let big = s.biggest.as_ref().map_or(0, |b| b.count);
    let week_off = s.break_.as_ref().is_some_and(|b| b.days() >= 7);
    let same_search = s.top_searches.first().is_some_and(|x| x.1 >= 5);
    let sitting = s.binge_seconds() >= 3 * 3600;
    let free = ("FREE\nDownloaded your data", true);
    match s.platform {
        Platform::TikTok => [
            ("Up past 3 am", night),
            ("100 videos in one day", big >= 100),
            ("A 3-hour sitting", sitting),
            ("30 days in a row", s.streak >= 30),
            free,
            ("100 hours watched", s.est_hours() >= 100.0),
            ("1,000 likes given", s.likes >= 1000),
            ("Same search 5 times", same_search),
            ("A week off", week_off),
        ],
        Platform::YouTube => [
            ("Up past 3 am", night),
            ("100 videos in one day", big >= 100),
            ("A 3-hour sitting", sitting),
            ("30 days in a row", s.streak >= 30),
            free,
            ("100 hours watched", s.est_hours() >= 100.0),
            ("One video played 3 times", s.rewatch.is_some()),
            ("Same search 5 times", same_search),
            ("50 left in Watch later", s.graveyard.as_ref().is_some_and(|g| g.saved - g.watched >= 50)),
        ],
        Platform::Instagram => [
            ("Up past 3 am", night),
            ("100 in one day", big >= 100),
            ("1,000 messages sent", s.sent >= 1000),
            ("30 days in a row", s.streak >= 30),
            free,
            ("Replies in under a minute", s.replies.as_ref().is_some_and(|r| r.you < 60)),
            ("Posted a story", s.stories > 0),
            ("100 likes given", s.likes >= 100),
            ("A week off", week_off),
        ],
    }
}

/// Rows, columns and diagonals of the bingo card that are all earned.
fn bingo_lines(card: &[(&str, bool); 9]) -> Vec<[usize; 3]> {
    const LINES: [[usize; 3]; 8] = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];
    LINES.into_iter().filter(|l| l.iter().all(|&i| card[i].1)).collect()
}

/// Shortens a name or search for a sentence.
fn clip(s: &str) -> String {
    if s.chars().count() <= 28 { s.into() } else { format!("{}…", s.chars().take(26).collect::<String>().trim_end()) }
}

/// Three statements for "Spot the fake", and which one is made up. Each kind
/// of fact has a true wording and a false one that's sure to be false.
fn facts(s: &Stats, seed: u64) -> Option<([String; 3], usize)> {
    let mut pool: Vec<(String, String)> = vec![];
    let doing = match s.platform {
        Platform::Instagram => "on Instagram",
        _ => "watching",
    };
    if s.total >= 20 {
        let quiet = argmin(&s.weekdays);
        if s.weekdays[quiet] < s.weekdays[s.peak_weekday()] {
            let day = |d: usize| format!("{} is your busiest day of the week.", DAYS[d]);
            pool.push((day(s.peak_weekday()), day(quiet)));
        }
        let quiet = argmin(&s.hours);
        if s.hours[quiet] < s.hours[s.peak_hour()] {
            let hour = |h: usize| format!("You're {doing} most around {}.", hour_name(h));
            pool.push((hour(s.peak_hour()), hour(quiet)));
        }
    }
    let yt = s.platform == Platform::YouTube;
    let list = if yt { &s.top_creators } else { &s.top_chats };
    let line = |n: &str| if yt { format!("{n} is the channel you watched most.") } else { format!("You message {n} more than anyone.") };
    if list.len() >= 3 && list[0].1 > list[2].1 && list[0].0 != list[2].0 {
        pool.push((line(&clip(&list[0].0)), line(&clip(&list[2].0))));
    }
    let q = &s.top_searches;
    if q.len() >= 3 && q[0].1 > q[q.len() - 1].1 {
        let search = |x: &str| format!("Your top search was \"{}\".", clip(x));
        pool.push((search(&q[0].0), search(&q[q.len() - 1].0)));
    }
    if let Some(b) = &s.biggest && b.count >= 10 && s.days.len() >= 10 {
        let other = s.days[(seed as usize / 5) % s.days.len()];
        let other = if other == b.date { s.days[0].max(s.days[s.days.len() - 1]) } else { other };
        if other != b.date {
            let day = |d: NaiveDate| format!("Your biggest day was {}.", day_name(d, s));
            pool.push((day(b.date), day(other)));
        }
    }
    if s.top_songs.len() >= 3 && s.top_songs[0].2 > s.top_songs[2].2 && s.top_songs[0].0 != s.top_songs[2].0 {
        let song = |t: &str| format!("\"{}\" was your most played song.", clip(t));
        pool.push((song(&s.top_songs[0].0), song(&s.top_songs[2].0)));
    }
    if let Some(r) = &s.replies && r.you != r.them {
        let (yes, no) = ("You reply faster than they reply to you.".to_string(), "They reply faster than you do.".to_string());
        pool.push(if r.you < r.them { (yes, no) } else { (no, yes) });
    }
    if pool.len() < 3 {
        return None;
    }
    let mut pick: Vec<usize> = (0..pool.len()).collect();
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for i in (1..pick.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        pick.swap(i, (x % (i as u64 + 1)) as usize);
    }
    let fake = (x >> 5) as usize % 3;
    let lines = [0, 1, 2].map(|i| if i == fake { pool[pick[i]].1.clone() } else { pool[pick[i]].0.clone() });
    Some((lines, fake))
}

fn argmin(v: &[u32]) -> usize {
    (0..v.len()).min_by_key(|&i| (v[i], i)).unwrap_or(0)
}

/// "+40%", "–12%", "×3" or "the same".
fn change(now: u64, then: u64) -> String {
    let r = now as f64 / then.max(1) as f64;
    match r {
        r if r >= 3.0 => format!("×{:.0}", r),
        r if (r - 1.0).abs() < 0.01 => "the same".into(),
        r if r > 1.0 => format!("+{:.0}%", (r - 1.0) * 100.0),
        r => format!("\u{2013}{:.0}%", (1.0 - r) * 100.0),
    }
}

fn vs_line(s: &Stats) -> String {
    let Some(v) = &s.vs else { return String::new() };
    match &v.top {
        Some((what, now, then)) if now == then => format!("{now} was your top {what} both years."),
        Some((what, now, then)) => format!("Your top {what} went from {then} to {now}."),
        None => String::new(),
    }
}

fn date(d: NaiveDate) -> String {
    format!("{} {} {}", d.day(), MONTHS[d.month0() as usize], d.year())
}

fn human(secs: i64) -> String {
    match (secs / 3600, secs % 3600 / 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

fn hours_text(h: f32) -> String {
    if h < 10.0 { format!("{h:.1}") } else { commas(h.round() as u64) }
}

/// Estimated share of waking time (16 h a day) over the days the history spans.
fn waking_share(s: &Stats) -> f32 {
    (s.est_hours() / (16.0 * s.span_days.max(1) as f32)).min(1.0)
}

/// Distance from a big number's baseline to its label's, clearing any comma.
fn under(number: &str, size: f32) -> f32 {
    if number.contains(',') { 24.0 + size * 0.22 } else { 38.0 }
}

/// Things the hours could have gone on instead: typical hours, what it is, and
/// a group so one set doesn't, say, learn two languages or two kinds of first aid.
const SKILLS: [(f32, &str, u8); 38] = [
    // The US Foreign Service Institute's class hours to professional proficiency.
    (2200.0, "learned Korean well enough to work in it", 0),
    (600.0, "learned Italian well enough to work in it", 0),
    // About 2,190 miles at 2 miles an hour.
    (1100.0, "hiked the whole Appalachian Trail", 1),
    // About 32 days of 6 hours' walking.
    (190.0, "walked the Camino de Santiago, all 800 km", 1),
    // Yoga Alliance's RYT 200.
    (200.0, "qualified as a yoga teacher", 2),
    // US EMT-Basic courses run from about 144 to 330 clock hours.
    (170.0, "trained as an emergency medical technician", 3),
    // NOLS and the Red Cross both run it as 80 hours.
    (80.0, "become a Wilderness First Responder", 3),
    // The Red Cross course is about 27.5 hours.
    (28.0, "qualified as a lifeguard", 3),
    // Guides give 150 to 175 hours.
    (160.0, "built your own cedar-strip canoe", 4),
    // CS50's FAQ: 10 to 20 hours a week of problem sets, over about 11 weeks.
    (150.0, "finished Harvard's CS50 coding course", 5),
    // Signature's Level 1 Award: 64 guided hours and 26 of study.
    (90.0, "passed a first course in British Sign Language", 6),
    // At 1,000 words an hour.
    (50.0, "written the first draft of a novel", 7),
    // A Ludum Dare compo gives one person 48 hours, from scratch.
    (48.0, "made a video game from scratch", 8),
    // RYA Competent Crew: five days aboard.
    (40.0, "learned to crew a sailing yacht", 9),
    // PADI: 5 to 10 hours online, then 3 to 4 days in the water.
    (30.0, "become a certified scuba diver", 10),
    // About 480,000 words at 250 a minute.
    (32.0, "read all of The Lord of the Rings", 12),
    // Guides give 3 to 15 hours of practice.
    (10.0, "learned to solve a Rubik's cube", 13),
    // A logged attempt took about 6 hours to reach 100 catches.
    (6.0, "learned to juggle three balls", 11),
    // More of the Foreign Service Institute's class hours.
    (750.0, "learned French well enough to work in it", 0),
    (900.0, "learned German well enough to work in it", 0),
    (1100.0, "learned Russian well enough to work in it", 0),
    // The NHS plan: 27 runs over 9 weeks, about half an hour each.
    (14.0, "gone from the couch to running 5K", 14),
    // First-marathon plans run 16 to 18 weeks at about 5 hours a week.
    (90.0, "trained for your first marathon", 14),
    // Usually 7 days on the Machame route, 4 to 8 hours of hiking a day.
    (40.0, "climbed Kilimanjaro", 1),
    // About 12 days and 62 hours of trekking, there and back.
    (62.0, "trekked to Everest Base Camp and back", 1),
    // 96 miles at about 2.5 miles an hour.
    (40.0, "walked Scotland's West Highland Way", 1),
    // Land's End to John o' Groats: about 1,000 miles at 12 miles an hour.
    (85.0, "cycled the length of Britain", 15),
    // WSET's Level 2 Award in Wines: 28 hours of total study.
    (28.0, "earned a WSET Level 2 wine qualification", 16),
    // The FAA's minimum is 40 flight hours; it gives about 75 as the average.
    (75.0, "earned a private pilot's licence", 17),
    // The widely quoted UK average: 45 hours of lessons and 22 of practice.
    (67.0, "learned to drive", 18),
    // About 1,084,000 words at 250 a minute.
    (72.0, "read the whole Harry Potter series", 12),
    // Build reports for set 10294 cluster around 20 to 25 hours.
    (22.0, "built the 9,090-piece LEGO Titanic", 19),
    // About 6 months at 10 hours a week, by Coursera's estimate; 180 to 240 in all.
    (200.0, "earned Google's Data Analytics certificate", 5),
    // DeepLearning.AI lists about 94 hours of content.
    (94.0, "finished Stanford's Machine Learning Specialization", 5),
    // Knitting guides give an eager beginner about 80 hours for an adult jumper.
    (80.0, "knitted your first sweater", 20),
    // Most guides give 20 to 30 hours of study for the US Technician exam.
    (25.0, "earned a ham radio licence", 21),
    // The Red Cross's Adult First Aid/CPR/AED class is about 5 hours.
    (5.0, "learned first aid and CPR", 3),
    // JustinGuitar's first grade takes learners 3 to 5 months; at 20 minutes a day, about 40 hours.
    (40.0, "worked through a beginner guitar course", 22),
];

/// A random set of [`SKILLS`] (by index) that fit in `h` hours together, two
/// to four of them, biggest first. Nothing takes more than 60% of the time,
/// so the set is a mix rather than one huge thing. `seed` picks the mix.
/// Things that read well done more than once: "read the whole Harry Potter series 3 times".
const AGAIN: [&str; 9] = [
    "hiked the whole Appalachian Trail",
    "climbed Kilimanjaro",
    "trekked to Everest Base Camp and back",
    "walked Scotland's West Highland Way",
    "cycled the length of Britain",
    "read all of The Lord of the Rings",
    "read the whole Harry Potter series",
    "built the 9,090-piece LEGO Titanic",
    "made a video game from scratch",
];

/// Hours that may be left over: the things should fill the rest.
const SPARE: (f32, f32) = (5.0, 15.0);

/// "read it" or "read it 3 times".
fn times(i: usize, n: u32) -> String {
    match n {
        1 => SKILLS[i].1.to_string(),
        2 => format!("{} twice", SKILLS[i].1),
        n => format!("{} {n} times", SKILLS[i].1),
    }
}

/// Two to four things, each with how many times, that fill `h` hours with
/// 5 to 15 to spare, biggest first. A new mix for each seed.
fn plan(h: f32, seed: u64) -> Option<Vec<(usize, u32)>> {
    let mut seed = seed.wrapping_mul(2).wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let again = |i: usize| AGAIN.contains(&SKILLS[i].1);
    // Repeats are for filling up, not the point: three at most, unless the
    // hours are so many that nothing else could fill them.
    let most = (h / 1000.0).ceil().max(3.0) as u32;
    let fits = |left: f32| (SPARE.0..=SPARE.1).contains(&left);
    for attempt in 0..600 {
        let mut order: Vec<usize> = (0..SKILLS.len()).collect();
        for i in (1..order.len()).rev() {
            order.swap(i, (next() % (i as u64 + 1)) as usize);
        }
        // Bigger things first, in shuffled order, so a few of them use up the hours.
        order.sort_by_key(|&i| SKILLS[i].0 < h * 0.1);
        // Three or four things where they fit; two only if nothing else will.
        let want = if attempt < 400 { 3 + (next() % 2) as usize } else { 2 };
        let (mut left, mut set): (f32, Vec<(usize, u32)>) = (h, vec![]);
        let used = |set: &[(usize, u32)], i: usize| set.iter().any(|&(j, _)| SKILLS[j].2 == SKILLS[i].2);
        // All but the last, leaving room to finish.
        for &i in &order {
            if set.len() + 1 == want {
                break;
            }
            let need = SKILLS[i].0;
            if used(&set, i) || need > h * 0.6 || need > left - 2.0 * SPARE.0 {
                continue;
            }
            let n = if again(i) && h > need * 6.0 { 1 + (next() % most as u64) as u32 } else { 1 };
            let n = n.min(((left - 2.0 * SPARE.0) / need) as u32).max(1);
            left -= need * n as f32;
            set.push((i, n));
        }
        if set.len() + 1 != want {
            continue;
        }
        // The last one fills the rest.
        let last = order.iter().find_map(|&i| {
            let need = SKILLS[i].0;
            let n = if again(i) { ((left - SPARE.0) / need).floor() as u32 } else { 1 };
            (!used(&set, i) && (1..=most).contains(&n) && fits(left - need * n as f32)).then_some((i, n))
        });
        if let Some(l) = last {
            set.push(l);
            set.sort_by(|a, b| (SKILLS[b.0].0 * b.1 as f32).total_cmp(&(SKILLS[a.0].0 * a.1 as f32)));
            return Some(set);
        }
    }
    None
}

/// Rough word counts of well-known books, shortest first.
const BOOKS: [(&str, u64); 11] = [
    ("the Declaration of Independence", 1_320),
    ("The Cat in the Hat", 1_626),
    ("Macbeth", 17_000),
    ("The Old Man and the Sea", 26_600),
    ("Animal Farm", 30_000),
    ("The Great Gatsby", 47_000),
    ("the first Harry Potter book", 77_000),
    ("The Hobbit", 95_000),
    ("Pride and Prejudice", 122_000),
    ("Moby-Dick", 206_000),
    ("War and Peace", 587_000),
];

/// The longest book `words` beats, and how many times over.
fn book(words: u64) -> Option<(&'static str, u64)> {
    BOOKS.iter().rev().find(|b| words >= b.1).map(|b| (b.0, words / b.1))
}

fn book_line(words: u64) -> String {
    match book(words) {
        Some((title, 1)) => format!("That's longer than {title}."),
        Some((title, n)) => format!("That's {title}, {n} times over."),
        None => String::new(),
    }
}

/// A reply time as a number and its unit.
fn wait(secs: i64) -> (String, &'static str) {
    match secs {
        s if s < 90 => (s.max(1).to_string(), if s <= 1 { "second" } else { "seconds" }),
        s if s < 90 * 60 => ((s / 60).to_string(), "minutes"),
        s => (format!("{:.1}", s as f32 / 3600.0).replace(".0", ""), "hours"),
    }
}

fn wait_text(secs: i64) -> String {
    let (n, unit) = wait(secs);
    format!("{n} {unit}")
}

/// Who leans which way in the chat furthest from even.
fn starter_line(s: &Stats) -> String {
    let Some((name, them, all)) = s.starters.iter().max_by_key(|c| (c.1 as i64 * 2 - c.2 as i64).abs() * 1000 / c.2 as i64) else {
        return String::new();
    };
    let share = *them as f32 / *all as f32;
    if share >= 0.7 {
        format!("{name} reaches out first {:.0}% of the time.", share * 100.0)
    } else if share <= 0.3 {
        format!("You start {:.0}% of your chats with {name}.", (1.0 - share) * 100.0)
    } else {
        "Pretty even, all round.".into()
    }
}

fn one_in(s: &Stats) -> usize {
    (s.total as f32 / s.likes.max(1) as f32).round().max(1.0) as usize
}

/// What the clock, weekday and calendar count on this platform.
fn unit(p: Platform) -> &'static str {
    if p == Platform::Instagram { "moment" } else { "video" }
}

/// The colour that marks the winner, and buttons.
pub fn accent(p: Platform) -> Color {
    [RED, hex(0xD62976), YT_RED][p as usize]
}

impl Page {
    pub fn new(slide: Slide, platform: Platform) -> Page {
        let seed = macroquad::rand::rand() as u64;
        Page { slide, platform, engaged: false, age: 0.0, liked: false, pick: None, pick_age: 0.0, seed, a: 0.0, b: 0.0, bubbles: vec![] }
    }

    pub fn restart(&mut self) {
        // A guess or a flipped card stays as the viewer left it.
        let keep = matches!(self.slide, Slide::Weekday | Slide::Type | Slide::Guess | Slide::Fake) && self.pick.is_some();
        let (pick, a) = if keep { (self.pick, self.a) } else { (None, 0.0) };
        *self = Page { liked: self.liked, pick, a, pick_age: 9.0, engaged: keep, seed: self.seed, ..Page::new(self.slide, self.platform) };
    }

    pub fn theme(&self) -> Theme {
        use Slide::*;
        let t = |bg, a, b, overlap, ink, ghosts| Theme { bg, a, b, overlap, ink, ghosts, tuck: Vec2::ZERO };
        match self.platform {
            Platform::TikTok => {
                let red = t(RED, hex(0xE6143F), hex(0xFF4A6D), hex(0xF21F4A), WHITE, [BLACK, CYAN]);
                let cyan = t(CYAN, hex(0x0FDDD7), hex(0x74FAF6), hex(0x43F3EE), BLACK, [RED, WHITE]);
                let white = t(WHITE, hex(0xDDFBFA), hex(0xFFE3E9), hex(0xF3EEF6), BLACK, [CYAN, RED]);
                let dark = t(INK, hex(0x1F2233), hex(0x0E0F17), hex(0x191B28), WHITE, [CYAN, RED]);
                let black = t(BLACK, hex(0x0C1C1E), hex(0x1F0A10), hex(0x17171C), WHITE, [CYAN, RED]);
                let logo = Theme { tuck: vec2(34.0, 44.0), ..t(BLACK, CYAN, RED, WHITE, WHITE, [CYAN, RED]) };
                match self.slide {
                    Intro | Summary => logo,
                    Total | Binge | Chats | Rewatch | Firsts | Starters | Replies | Words => red,
                    Time | Searches | Type | Creators | BigDay => cyan,
                    Weekday | Likes | Posts | Songs | Extras | Instead | Guess | Fake => white,
                    Clock | Comments | Break | Graveyard | Vs | Bingo => dark,
                    Calendar => black,
                }
            }
            // bg is the far corner; overlap, b and a lead up to it from the near one.
            Platform::Instagram => {
                let g = |far, a, b, near| t(far, a, b, near, WHITE, [WHITE, WHITE]);
                let sunset = g(hex(0x7A2BBE), hex(0xD62976), hex(0xF0561D), hex(0xFFB92E));
                let dusk = g(hex(0x3F3BC4), hex(0x8A2FC0), hex(0xC92A86), hex(0xF5713D));
                let rose = g(hex(0xB3257F), hex(0xDB2B62), hex(0xEE5A2A), hex(0xFFC23F));
                let night = g(hex(0x000000), hex(0x08040C), hex(0x5A1456), hex(0xD62976));
                let paper = t(WHITE, hex(0xFFF3F7), hex(0xFFD9E4), hex(0xFFD08A), BLACK, [BLACK, BLACK]);
                match self.slide {
                    Intro | Summary => sunset,
                    Total | Searches | Posts | Starters => dusk,
                    Creators | Calendar | Songs | Replies | Vs | Bingo => night,
                    Weekday | Comments | Time | Extras | Instead | Words | Break | Graveyard | Guess | Fake => paper,
                    Clock | Chats | Binge => sunset,
                    Likes | Type | Rewatch | Firsts | BigDay => rose,
                }
            }
            Platform::YouTube => {
                let dark = t(YT_INK, hex(0x1B1B1B), hex(0x191919), hex(0x232323), WHITE, [WHITE, WHITE]);
                let red = t(YT_RED, hex(0xE8002E), hex(0xE8002E), hex(0xF30030), WHITE, [WHITE, WHITE]);
                let white = t(WHITE, hex(0xF2F2F2), hex(0xF2F2F2), hex(0xE9E9E9), YT_INK, [BLACK, BLACK]);
                match self.slide {
                    Total | Binge | Songs | BigDay => red,
                    Creators | Weekday | Searches | Posts | Likes | Instead | Break | Guess | Fake => white,
                    _ => dark,
                }
            }
        }
    }

    /// The note under the account name, TikTok-caption style.
    pub fn caption(&self, s: &Stats) -> String {
        use Slide::*;
        let gap = crate::stats::Pace::of(s.platform).gap / 60;
        match self.slide {
            Intro | Summary => String::new(),
            Total if s.platform == Platform::Instagram => "Likes, comments, messages you sent, posts and stories.".into(),
            Total => match s.watch_from {
                Some(d) => format!("TikTok only keeps recent watch history, so this count starts on {}.", date(d)),
                None => "Counted from your watch history. Tap to send the feed flying.".into(),
            },
            Time => format!(
                "Estimated from the gaps between videos. The water line is your share of waking hours: {:.0}%.",
                (waking_share(s) * 100.0).max(1.0)
            ),
            Instead => "Typical hours from course guides. A new mix every time.".into(),
            BigDay if s.platform == Platform::Instagram => "Likes, comments, messages, posts and stories, by hour.".into(),
            BigDay => "Videos started each hour that day.".into(),
            Break => "The longest stretch between two days with any activity.".into(),
            Graveyard => "A video counts as watched if you played it after saving it.".into(),
            Firsts => "The earliest in your export. Tap the card for the next one.".into(),
            Clock => "Drag around the dial to check any hour.".into(),
            Weekday | Guess if self.pick.is_none() => "Tap your guess.".into(),
            Fake if self.pick.is_none() => "Two are true. Tap the one that isn't.".into(),
            Fake => "The true ones come straight from your data.".into(),
            Bingo => "Lines count across, down and corner to corner.".into(),
            Guess if s.platform == Platform::YouTube => "Videos watched from each channel.".into(),
            Guess => "Messages in both directions.".into(),
            Vs => match s.vs.as_ref().and_then(|v| v.until) {
                Some((m, d)) => format!("Both years counted from 1 January to {d} {}, so they match.", MONTHS[m as usize - 1]),
                None => "Counted the same way for both years.".into(),
            },
            Weekday => "Totals for each day of the week.".into(),
            Calendar => format!("Brighter days had more {}s. Hover or tap to read one.", unit(s.platform)),
            Binge => format!("A sitting ends after {gap} minutes without a new video. Drag the marker to replay it."),
            Likes => "Tap anywhere to hand out a few more.".into(),
            Creators if s.platform == Platform::Instagram => "By likes you gave their posts and stories. Tap one.".into(),
            Creators => "By videos watched. Tap one to see its share.".into(),
            Rewatch => "Plays counted across your watch history.".into(),
            Songs => "From YouTube Music.".into(),
            Searches => "Bigger bubbles came up more often. Throw them around.".into(),
            Comments => "Your most used words, with filler like \"the\" left out.".into(),
            Chats => "Messages in both directions.".into(),
            Starters => "A new conversation starts after 6 quiet hours. Group chats are left out.".into(),
            Replies => "The middle of all your reply times, so one slow answer doesn't count for much. Group chats are left out.".into(),
            Words => "Only what you typed: shares, reactions and media don't count. Book lengths are rough.".into(),
            Posts if s.platform == Platform::Instagram => "Counted from your posts, stories and followers files.".into(),
            Posts if s.platform == Platform::YouTube => "From the comments, uploads and playlists in your export.".into(),
            Extras if s.platform == Platform::TikTok => "From your favourites, reposts and LIVEs you watched.".into(),
            Extras => "From your messages, saved posts and story replies.".into(),
            Posts => "Likes are the totals at the time of your export.".into(),
            Type => "Based on the habit that stands out most in your data.".into(),
        }
    }

    /// One sentence for people who can't see the canvas.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn describe(&self, s: &Stats) -> String {
        use Slide::*;
        let n = |x: usize| commas(x as u64);
        let list = |v: &[(String, u32)]| v.iter().map(|(a, b)| format!("{a}, {b}")).collect::<Vec<_>>().join("; ");
        match self.slide {
            Intro => format!("Your {} on {}.", s.period.label(), s.platform.name()),
            Total if s.platform == Platform::Instagram => format!("You tapped, typed or posted {} times.", n(s.total)),
            Total => format!("You watched {}, about {} a day.", plural(s.total, "video"), n(s.per_day())),
            Time => format!("That took about {} hours.", hours_text(s.est_hours())),
            Instead => {
                let set = plan(s.est_hours(), self.seed).unwrap_or_default();
                format!("In that time you could have {}.", set.iter().map(|&(i, n)| times(i, n)).collect::<Vec<_>>().join("; "))
            }
            Firsts => s.firsts.iter().map(|m| format!("{}: {}.", m.title, date(m.at.date()))).collect::<Vec<_>>().join(" "),
            Clock => format!("Your busiest hour is {}.", hour_name(s.peak_hour())),
            Weekday => format!("Your busiest day is {}.", DAYS[s.peak_weekday()]),
            Fake => facts(s, self.seed).map_or(String::new(), |(lines, fake)| format!("Spot the fake: {} The fake one: {}", lines.join(" "), lines[fake])),
            Bingo => {
                let card = bingo(s);
                let got: Vec<_> = card.iter().filter(|x| x.1).map(|x| x.0.replace('\n', " ")).collect();
                format!("Scroll bingo: {} of 9 squares, {}. You got: {}.", got.len(), plural(bingo_lines(&card).len(), "line"), got.join(", "))
            }
            Guess => guess_list(s).map_or(String::new(), |(_, v)| format!("Your number one: {}, {}.", v[0].0, commas(v[0].1 as u64))),
            Vs => s.vs.as_ref().map_or(String::new(), |v| {
                let rows = v.rows.iter().map(|(what, now, then)| format!("{what}: {} ({}), {} in {}", commas(*now), change(*now, *then), commas(*then), v.last));
                format!("{} vs {}. {}. {}", s.period.label(), v.last, rows.collect::<Vec<_>>().join("; "), vs_line(s))
            }),
            Calendar => "A calendar of your year, day by day.".into(),
            BigDay => s.biggest.as_ref().map_or(String::new(), |b| {
                format!("Your biggest day was {}, a {}: {}.", date(b.date), DAYS[b.date.weekday().num_days_from_monday() as usize], things(s.platform, b.count as u64))
            }),
            Break => s.break_.as_ref().map_or(String::new(), |b| format!("Your longest break was {} days, {}.", b.days(), without(s.platform))),
            Graveyard => s.graveyard.as_ref().map_or(String::new(), |g| {
                format!("You saved {} videos to Watch later and watched {}.", commas(g.saved as u64), commas(g.watched as u64))
            }),
            Binge => format!("Your longest sitting lasted {}, {}.", human(s.binge_seconds()), plural(s.binge.len(), "video")),
            Likes => format!("You gave {}.", plural(s.likes, "like")),
            Creators => format!("Your favourites: {}.", list(&s.top_creators)),
            Rewatch => s.rewatch.as_ref().map_or(String::new(), |r| format!("You played {} by {} {} times.", r.0, r.1, r.2)),
            Songs => format!("Your top song was {} by {}.", s.top_songs[0].0, s.top_songs[0].1),
            Searches => format!("Your top searches: {}.", list(&s.top_searches)),
            Comments => format!("Your most used words in comments: {}.", list(&s.top_words)),
            Chats => format!("The people you messaged most: {}.", list(&s.top_chats)),
            Starters => {
                let rows = s.starters.iter().map(|(name, them, all)| format!("{name} started {them} of {all}"));
                format!("Who starts your conversations: {}. {}", rows.collect::<Vec<_>>().join("; "), starter_line(s))
            }
            Replies => s.replies.as_ref().map_or(String::new(), |r| {
                format!("You usually reply in {}, and they take {}.", wait_text(r.you), wait_text(r.them))
            }),
            Words => format!("You typed {} words in messages. {}", commas(s.words), book_line(s.words)),
            Posts | Extras => {
                let rows = if self.slide == Posts { put_in(s) } else { extras(s) };
                rows.iter().map(|(n, what)| format!("{} {what}", commas(*n))).collect::<Vec<_>>().join(", ") + "."
            }
            Type => format!("Your scroll type: {}. {}", s.kind.name(s.platform).join(" "), reason(s)),
            Summary => "The whole year on one card. Press S to save it.".into(),
        }
    }

    /// Should the story wait here until the viewer does something?
    pub fn waits(&self) -> bool {
        matches!(self.slide, Slide::Weekday | Slide::Type | Slide::Guess | Slide::Fake) && self.pick.is_none()
    }

    /// Does a tap here do something on the page, rather than turn it?
    pub fn consumes(&self, p: Vec2, s: &Stats, years: usize) -> bool {
        let stage = (0.0..W).contains(&p.x);
        let middle = (60.0..W - 60.0).contains(&p.x);
        match self.slide {
            Slide::Intro => years > 1 && stage && (CHIP_Y - 6.0..CHIP_Y + 40.0).contains(&p.y),
            Slide::Total => s.platform != Platform::Instagram && middle,
            Slide::Time => middle,
            Slide::Likes => middle,
            Slide::Clock => p.distance(DIAL) < 178.0,
            Slide::Weekday => self.pick.is_none() && stage && (168.0..540.0).contains(&p.y),
            Slide::Calendar => self.claims_across(p) && stage,
            Slide::Type => self.pick.is_none() && stage && (110.0..540.0).contains(&p.y),
            Slide::Fake => self.pick.is_none() && stage && (FAKE_Y..FAKE_Y + 3.0 * FAKE_PITCH).contains(&p.y),
            Slide::Guess => self.pick.is_none() && stage && (GUESS_Y..GUESS_Y + 3.0 * GUESS_PITCH).contains(&p.y),
            Slide::Creators => self.creator_at(p, s).is_some(),
            Slide::Firsts => CARD.contains(p),
            Slide::Summary => stage && (580.0..642.0).contains(&p.y),
            _ => self.claims(p),
        }
    }

    /// Should a press here belong to the page instead of scrolling the feed?
    pub fn claims(&self, p: Vec2) -> bool {
        match self.slide {
            Slide::Clock => (60.0..178.0).contains(&p.distance(DIAL)),
            Slide::Binge => p.x < 330.0 && (TRACK.0 - 20.0..TRACK.1 + 20.0).contains(&p.y),
            Slide::Searches => self.bubbles.iter().any(|b| b.p.distance(p) < b.r),
            _ => false,
        }
    }
    /// Should a drag across the direction of travel belong to the page here?
    pub fn claims_across(&self, p: Vec2) -> bool {
        self.slide == Slide::Calendar && (GRID_Y..GRID_Y + 12.0 * ROW).contains(&p.y)
    }

    /// Fills in the interactive answers.
    pub fn answer(&mut self, s: &Stats) {
        match self.slide {
            Slide::Weekday if self.pick.is_none() => self.pick = Some(s.peak_weekday()),
            Slide::Type if self.pick.is_none() => self.pick = Some(1),
            Slide::Fake if self.pick.is_none() => self.pick = facts(s, self.seed).map(|f| f.1),
            Slide::Guess if self.pick.is_none() => self.pick = guess_list(s).and_then(|(_, v)| guess_options(v.len(), self.seed).iter().position(|&i| i == 0)),
            _ => {}
        }
    }

    fn choose(&mut self, i: usize) {
        self.pick = Some(i);
        self.pick_age = 0.0;
    }

    /// Advances and draws the page body. `clean` hides controls for saved images.
    pub fn body(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, years: &[i32], clean: bool) -> Option<Act> {
        self.pick_age += ptr.dt;
        let t = self.theme();
        match self.slide {
            Slide::Intro => self.intro(c, s, ptr, years, clean),
            Slide::Total => self.total(c, s, ptr, &t),
            Slide::Firsts => self.firsts(c, s, ptr, &t),
            Slide::Creators => self.creators(c, s, ptr, &t),
            Slide::Rewatch => self.rewatch(c, s, &t),
            Slide::Songs => self.songs(c, s, &t),
            Slide::Time => self.time(c, s, ptr, clean, &t),
            Slide::Instead => self.instead(c, s, &t),
            Slide::Clock => self.clock(c, s, ptr, &t),
            Slide::Weekday => self.weekday(c, s, ptr, &t),
            Slide::Guess => self.guess(c, s, ptr, &t),
            Slide::Vs => self.vs(c, s, &t),
            Slide::Fake => self.fake(c, s, ptr, &t),
            Slide::Bingo => self.bingo(c, s, &t),
            Slide::Calendar => self.calendar(c, s, ptr, &t),
            Slide::BigDay => self.big_day(c, s, &t),
            Slide::Break => self.long_break(c, s, &t),
            Slide::Graveyard => self.graveyard(c, s, &t),
            Slide::Binge => self.binge(c, s, ptr, &t),
            Slide::Likes => self.likes(c, s, ptr, &t),
            Slide::Searches => self.searches(c, s, ptr, &t),
            Slide::Comments => self.comments(c, s, &t),
            Slide::Chats => self.chats(c, s, &t),
            Slide::Starters => self.starters(c, s, &t),
            Slide::Replies => self.replies(c, s, &t),
            Slide::Words => self.words(c, s, &t),
            Slide::Posts => {
                self.prints(c, s);
                self.rows(c, ["What you put", "back in"], &put_in(s), &t)
            }
            Slide::Extras => self.rows(c, ["And the", "little things"], &extras(s), &t),
            Slide::Type => self.kind(c, s, ptr, &t),
            Slide::Summary => self.summary(c, s, ptr, clean),
        }
    }

    fn intro(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, years: &[i32], clean: bool) -> Option<Act> {
        let age = self.age;
        let label = s.period.label();
        let lines = match s.period {
            Period::Year(_) => [label[..2].to_string(), label[2..].to_string()],
            Period::AllTime => ["All".into(), "time".into()],
        };
        let who = if s.name.is_empty() { format!("Your {},", s.platform.name()) } else { format!("@{}", s.name) };
        c.para(&who, L, 118.0, c.fit(&who, Bold, 300.0, 28.0), Bold, Left, 340.0, WHITE, age - 0.1);

        let on_yt = c.platform == Platform::YouTube;
        let room = if on_yt { W - 2.0 * L - 48.0 } else { W - 2.0 * L };
        let size = lines.iter().map(|l| c.fit(l, Big, room, 225.0)).fold(f32::MAX, f32::min).min([225.0, 196.0, 176.0][c.platform as usize]);
        let line = size * 0.80;
        if on_yt {
            // The year as a video: thumbnail, play button, progress.
            let k = expo(prog(age, 0.05, 0.9));
            let box_h = line * 2.0 + 46.0;
            let (x, y) = (L + c.lean.x * 3.0, 138.0 + (1.0 - k) * 60.0);
            c.rrect(x, y, W - 2.0 * L, box_h, 22.0, fade(YT_RED, k));
            let tri = vec2(W - L - 52.0, y + box_h - 56.0) + c.lean * 6.0;
            c.circle(tri.x, tri.y, 34.0 * pop(prog(age, 0.7, 0.8)), WHITE);
            c.play(tri.x, tri.y, 15.0 * pop(prog(age, 0.8, 0.8)), YT_RED);
            c.rrect(x + 22.0, y + box_h - 14.0, W - 2.0 * L - 44.0, 4.0, 2.0, fade(BLACK, 0.3 * k));
            c.rrect(x + 22.0, y + box_h - 14.0, (W - 2.0 * L - 44.0) * smooth(prog(age, 0.8, 2.2)), 4.0, 2.0, WHITE);
        }
        for (i, l) in lines.iter().enumerate() {
            let a = age - 0.15 - i as f32 * 0.12;
            let k = expo(prog(a, 0.0, 1.1));
            if k <= 0.0 {
                continue;
            }
            let y = 138.0 + line * (i + 1) as f32 + if on_yt { 14.0 } else { 0.0 };
            let x = L - size * 0.03;
            match c.platform {
                // The digits never quite settle into register: the split follows the pointer.
                Platform::TikTok => {
                    let d = vec2(5.0, 3.5) + c.lean * 8.0 + vec2((1.0 - k) * 120.0, 0.0);
                    c.text(l, x - d.x, y - d.y, size, Big, Left, CYAN);
                    c.text(l, x + d.x, y + d.y, size, Big, Left, RED);
                    c.text(l, x, y, size, Big, Left, fade(WHITE, prog(k, 0.3, 0.5)));
                }
                // Stickers that bob on their own and lean away from the pointer.
                Platform::Instagram => {
                    let mut x = x;
                    for (j, ch) in l.chars().enumerate() {
                        let ch = ch.to_string();
                        let a = a - j as f32 * 0.09;
                        let bob = (c.time * 1.5 + (i * 2 + j) as f32 * 1.3).sin() * 3.0;
                        let z = pop(prog(a, 0.0, 0.9));
                        let at = vec2(x, y + bob) - c.lean * (3.0 + j as f32 * 2.0);
                        c.text_scaled(&ch, at.x + 5.0, at.y + 7.0, size, Big, Left, fade(hex(0x5B1A8F), 0.45 * z), z);
                        c.text_scaled(&ch, at.x, at.y, size, Big, Left, fade(WHITE, prog(a, 0.0, 0.1)), z);
                        x += c.width(&ch, size, Big);
                    }
                }
                Platform::YouTube => c.reveal(l, x + 22.0, y, size, Big, Left, &Theme { bg: YT_RED, ..self.theme() }, a - 0.2),
            }
        }
        // Chips sit at a fixed height, so the copy hangs from them.
        let y = CHIP_Y - 50.0;
        let sum = match s.platform {
            Platform::TikTok => "Everything you watched, liked and looked up.",
            Platform::Instagram => "Everything you liked, sent and shared.",
            Platform::YouTube => "Everything you watched, replayed and looked up.",
        };
        c.para(sum, L, y, 20.0, Bold, Left, 300.0, WHITE, age - 0.6);

        if clean {
            return None;
        }
        // Period chips, only when there's a choice to make.
        if years.len() > 1 {
            let mut x = L;
            let recent = years.iter().rev().take(4).map(|y| Period::Year(*y));
            for (i, p) in recent.chain([Period::AllTime]).enumerate() {
                let k = expo(prog(age, 0.8 + i as f32 * 0.06, 0.6));
                let name = p.label();
                let w = c.width(&name, 15.0, Bold) + 24.0;
                let (cy, on) = (CHIP_Y, p == s.period);
                let hot = ptr.over && Rect::new(x, cy, w, 34.0).contains(ptr.p);
                let fill = if on { WHITE } else if hot { fade(BLACK, 0.75) } else { fade(BLACK, 0.5) };
                let fill = if !on && c.platform != Platform::Instagram { if hot { hex(0x4A4A52) } else { hex(0x2B2B31) } } else { fill };
                c.rrect(x, cy, w, 34.0, 8.0, fade(fill, k));
                c.text(&name, x + 12.0, cy + 22.5, 15.0, Bold, Left, fade(if on { BLACK } else { WHITE }, k));
                if hot && ptr.tap && !on {
                    return Some(Act::Period(p));
                }
                x += w + 8.0;
            }
        }
        if c.platform == Platform::TikTok {
            let k = prog(age, 1.6, 0.6);
            let bob = (age * 3.2).sin().max(-0.2) * 6.0;
            let (x, y) = (W / 2.0, 640.0 - bob);
            c.stroke(vec2(x - 11.0, y), vec2(x, y - 10.0), 4.0, fade(WHITE, k));
            c.stroke(vec2(x, y - 10.0), vec2(x + 11.0, y), 4.0, fade(WHITE, k));
            c.text("Swipe up", x, 666.0, 16.0, Bold, Center, fade(WHITE, k));
        } else if c.platform == Platform::Instagram {
            c.text("Tap to start, hold to pause", W / 2.0, 666.0, 16.0, Bold, Center, fade(WHITE, prog(age, 1.6, 0.6)));
        }
        None
    }

    fn total(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        // A feed seen from far away. `a` is its speed, `b` how far it has run.
        if self.age <= ptr.dt {
            self.a = 3200.0;
        }
        if ptr.tap {
            self.a += 2600.0;
        }
        approach(&mut self.a, 34.0, 1.7, ptr.dt);
        self.b += self.a * ptr.dt;
        let (cw, ch, gap) = match c.platform {
            Platform::TikTok => (118.0, 208.0, 12.0),
            Platform::Instagram => (127.0, 159.0, 3.0),
            Platform::YouTube => (186.0, 105.0, 12.0),
        };
        let pitch = ch + gap;
        let pictures: Vec<&str> = s.some_pictures(GRID_PICTURES).collect();
        let stretch = (self.a / 3200.0).min(1.0);
        for col in -3i32..6 {
            let run = self.b * (0.8 + 0.17 * (col.rem_euclid(3)) as f32) + col as f32 * 83.0;
            let first = (run / pitch).floor() as i32;
            for row in 0..(c.h / pitch) as i32 + 3 {
                let y = (row as f32 - 0.5) * pitch - (run - first as f32 * pitch) - 100.0;
                let x = -6.0 + col as f32 * (cw + gap);
                let id = (first + row + col).rem_euclid(3) as usize;
                let (y, h) = (y - stretch * 30.0, ch + stretch * 60.0);
                match c.platform {
                    Platform::TikTok => c.rrect(x, y, cw, h, 12.0, hex([0xE6143F, 0xEE1D48, 0xDC0F38][id])),
                    Platform::Instagram => {
                        c.rrect(x, y, cw, h, 0.0, fade(BLACK, [0.07, 0.13, 0.19][id]));
                        // With only a few, leave gaps rather than repeat them side by side.
                        let cell = (first + row) * 7 + col * 3;
                        let every = if pictures.len() < 12 { 2 } else { 1 };
                        if !pictures.is_empty() && (first + row + col).rem_euclid(every) == 0 {
                            let path = pictures[cell.rem_euclid(pictures.len() as i32) as usize];
                            // Dimmed and tinted, so the type on top stays readable.
                            c.photo(path, vec2(x + cw / 2.0, y + h / 2.0), cw, h, 0.0, 0.0, hex(0x6A5C9C));
                        }
                    }
                    Platform::YouTube => {
                        c.rrect(x, y, cw, h, 10.0, hex([0xD6002B, 0xE0002D, 0xCB0029][id]));
                        let seen = 0.25 + 0.7 * ((first + row) as f32 * 0.37 + col as f32 * 0.61).rem_euclid(1.0);
                        c.rrect(x + 8.0, y + h - 9.0, (cw - 16.0) * seen, 3.0, 1.5, hex(0xA80022));
                    }
                }
            }
        }
        let age = self.age;
        let gram = c.platform == Platform::Instagram;
        c.reveal(if gram { "You showed up" } else { "You watched" }, L, 206.0, 30.0, Bold, Left, t, age - 0.1);
        let total = commas(s.total as u64);
        let size = c.fit(&total, Big, W - 2.0 * L, 130.0);
        let k = expo(prog(age, 0.2, 2.2));
        let now = commas((s.total as f32 * k).round() as u64);
        let y = 222.0 + size * 0.74;
        let d = (self.a - 34.0).max(0.0) / 3200.0 * 26.0;
        if d > 0.3 {
            c.text(&now, L, y - d, size, Big, Left, fade(t.ghosts[0], 0.6));
            c.text(&now, L, y + d, size, Big, Left, fade(t.ghosts[1], 0.6));
        }
        c.text(&now, L, y, size, Big, Left, fade(WHITE, prog(age, 0.15, 0.2)));
        let what = if gram { "times" } else if s.total == 1 { "video" } else { "videos" };
        c.reveal(what, L, y + under(&total, size), 30.0, Bold, Left, t, age - 0.3);
        let day = if c.platform == Platform::YouTube { "you pressed play" } else { "you were active" };
        let mut line = format!("That's {} a day on the {} {day}.", commas(s.per_day() as u64), plural(s.active_days, "day"));
        if s.streak > 2 {
            line += &format!(" Your longest run was {} in a row.", plural(s.streak, "day"));
        }
        c.para(&line, L, y + under(&total, size) + 46.0, 20.0, Bold, Left, 300.0, WHITE, age - 1.2);
        None
    }

    fn time(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, clean: bool, t: &Theme) -> Option<Act> {
        let (age, h) = (self.age, s.est_hours());
        let top = c.shifted(-(c.h - MIN_H) / 2.0);
        let rise = smooth(prog(age, 0.0, 1.6));
        // Splashes when tapped.
        let amp = 4.0 + 12.0 * (-self.pick_age * 1.6).exp() + (1.0 - rise) * 14.0;
        let level = c.h * (1.0 - waking_share(s) * rise);
        let water = if c.platform == Platform::YouTube { YT_RED } else { WHITE };
        top.liquid(level - 6.0, amp, c.time * 1.5 + 1.3, fade(water, 0.45), screen_width());
        top.liquid(level, amp, c.time * 2.0, water, screen_width());

        c.reveal("That took you about", L, 100.0, 30.0, Bold, Left, t, age - 0.1);
        let total = hours_text(h);
        let size = c.fit(&total, Big, W - 2.0 * L, 150.0);
        let y = 116.0 + size * 0.74;
        c.reveal(&hours_text(h * expo(prog(age, 0.2, 1.8))), L, y, size, Big, Left, t, age - 0.2);
        c.reveal("hours", L, y + under(&total, size), 30.0, Bold, Left, t, age - 0.35);

        let options: Vec<(f32, &str)> = [
            (h / 24.0, "full days with no sleep"),
            (h / 3.23, "viewings of Titanic, back to back"),
            (h / 14.0, "flights from New York to Tokyo"),
            (h / 40.0, "weeks of a full-time job"),
            (h / 4.5, "marathons at an average pace"),
            (if s.platform == Platform::TikTok { s.total as f32 * 0.00007 } else { 0.0 }, "kilometres of thumb travel, at 7 cm a swipe"),
        ]
        .into_iter()
        .filter(|o| o.0 >= 1.05)
        .collect();
        if options.is_empty() || age < 1.5 {
            return None;
        }
        if self.pick.is_none() {
            self.choose(0);
        } else if ptr.tap {
            self.choose((self.pick.unwrap() + 1) % options.len());
        }
        let i = self.pick.unwrap() % options.len();
        let (n, what) = options[i];
        let y = y + under(&total, size) + 92.0;
        c.reveal(&hours_text(n), L, y, 64.0, Big, Left, t, self.pick_age);
        c.para(what, L, y + 32.0, 22.0, Bold, Left, 300.0, t.ink, self.pick_age - 0.08);
        if !clean && options.len() > 1 {
            for j in 0..options.len() {
                c.circle(L + 4.0 + j as f32 * 14.0, y + 92.0, 4.0, fade(t.ink, if i == j { 1.0 } else { 0.3 }));
            }
            c.text("Tap for another", L + 12.0 + options.len() as f32 * 14.0, y + 97.0, 15.0, Bold, Left, t.ink);
        }
        None
    }

    fn instead(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let h = s.est_hours();
        let set = plan(h, self.seed)?;
        let (age, first) = (self.age, self.age);
        let lead = format!("In those {} hours,", hours_text(h));
        c.reveal(&lead, L, 92.0, c.fit(&lead, Bold, W - 2.0 * L, 30.0), Bold, Left, t, first - 0.1);
        c.reveal("you could have", L, 128.0, 30.0, Bold, Left, t, first - 0.2);

        let mark = accent(c.platform);
        let mut y = 190.0;
        for (n, &(i, count)) in set.iter().enumerate() {
            let need = SKILLS[i].0;
            let what = times(i, count);
            let a = age - 0.4 - n as f32 * 0.35;
            let k = pop(prog(a, 0.0, 0.5));
            c.circle(L + 14.0, y - 6.0, 15.0 * k, mark);
            if k > 0.5 {
                let tick = smooth(prog(a, 0.15, 0.25));
                let (p, q, r) = (vec2(L + 7.0, y - 6.0), vec2(L + 12.0, y), vec2(L + 22.0, y - 13.0));
                c.stroke(p, p.lerp(q, (tick * 2.0).min(1.0)), 3.5, WHITE);
                if tick > 0.5 {
                    c.stroke(q, q.lerp(r, tick * 2.0 - 1.0), 3.5, WHITE);
                }
            }
            let end = c.para(&what, L + 42.0, y, 19.0, Bold, Left, W - 2.0 * L - 42.0, t.ink, a);
            let hours = if count == 1 { format!("about {} hours", commas(need as u64)) } else { format!("about {} hours, {} each", commas((need * count as f32) as u64), commas(need as u64)) };
            c.para(&hours, L + 42.0, end - 3.0, 14.0, Bold, Left, 280.0, fade(t.ink, 0.6), a - 0.1);
            y = end + 34.0;
        }

        // The hours as one bar, filling up thing by thing. It sits under the
        // list and stays clear of the caption and account name below.
        let (bw, by) = (W - 2.0 * L, (y - 8.0).min(510.0));
        c.rrect(L, by, bw, 14.0, 7.0, fade(t.ink, 0.12));
        let mut x = L;
        for (n, &(i, count)) in set.iter().enumerate() {
            let k = smooth(prog(age - 0.4 - n as f32 * 0.35, 0.1, 0.5));
            let w = bw * (SKILLS[i].0 * count as f32 / h).min(1.0) * k;
            c.rrect(x, by, w, 14.0, 7.0, fade(mark, 1.0 - n as f32 * 0.2));
            x += w;
        }
        let used: f32 = set.iter().map(|&(i, n)| SKILLS[i].0 * n as f32).sum();
        let rest = format!("and still had {} hours left over.", hours_text(h - used));
        let a = age - 0.6 - set.len() as f32 * 0.35;
        c.para(&rest, L, by + 36.0, 18.0, Bold, Left, bw, t.ink, a);
        None
    }

    fn clock(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let (age, peak) = (self.age, s.peak_hour());
        let d = ptr.p - DIAL;
        if ptr.grab || (ptr.tap && self.claims(ptr.p)) {
            let h = ((d.y.atan2(d.x) / TAU + 0.25).rem_euclid(1.0) * 24.0).round() as usize % 24;
            if self.pick != Some(h) {
                self.choose(h);
            }
        }
        let sel = self.pick.unwrap_or(peak);
        c.reveal("Your hour is", L, 92.0, 30.0, Bold, Left, t, age - 0.1);
        c.reveal(&hour_name(peak), L, 148.0, 58.0, Big, Left, t, age - 0.2);

        let max = s.hours[peak].max(1) as f32;
        // `a` chases the selection the short way round the dial.
        if age <= ptr.dt {
            self.a = sel as f32 - 10.0;
        }
        let gap = (sel as f32 - self.a + 12.0).rem_euclid(24.0) - 12.0;
        self.a += gap * (1.0 - (-14.0 * ptr.dt).exp());
        for h in 0..24 {
            let dir = Vec2::from_angle((h as f32 / 24.0 - 0.25) * TAU);
            let k = pop(prog(age, 0.35 + h as f32 * 0.025, 0.9));
            let near = (1.0 - ((h as f32 - self.a + 12.0).rem_euclid(24.0) - 12.0).abs()).max(0.0);
            let len = (4.0 + 66.0 * s.hours[h] as f32 / max) * k + near * 5.0;
            let (best, hot, idle) = match c.platform {
                Platform::TikTok => (RED, CYAN, hex(0x6B7086)),
                Platform::Instagram => (hex(0xFFD35C), WHITE, hex(0xE79AC4)),
                Platform::YouTube => (YT_RED, WHITE, hex(0x717171)),
            };
            let base = if h == peak { best } else { idle };
            c.stroke(DIAL + dir * 72.0, DIAL + dir * (72.0 + len), 11.0 + near * 3.0, fade(mix(base, if h == peak { best } else { hot }, near), k));
        }
        for (h, name, dx, dy) in [(0, "midnight", 0.0, -154.0), (6, "6 am", 164.0, 5.0), (12, "noon", 0.0, 164.0), (18, "6 pm", -164.0, 5.0)] {
            c.text(name, DIAL.x + dx, DIAL.y + dy, 13.0, Bold, Center, fade(WHITE, 0.8 * prog(age, 0.6 + h as f32 * 0.02, 0.4)));
        }
        let k = prog(age, 0.7, 0.4);
        c.text(&hour_name(sel), DIAL.x, DIAL.y - 2.0, 22.0, Bold, Center, fade(WHITE, k));
        c.text(&plural(s.hours[sel] as usize, unit(c.platform)), DIAL.x, DIAL.y + 20.0, 14.0, Bold, Center, fade(WHITE, 0.75 * k));
        let night = (s.night_share() * 100.0).round();
        let line = if night >= 1.0 {
            format!("{night:.0}% of your {}s came between midnight and 5 am.", unit(c.platform))
        } else {
            "You were almost never on between midnight and 5 am.".into()
        };
        c.para(&line, L, 544.0, 18.0, Bold, Left, 300.0, WHITE, age - 1.0);
        None
    }

    fn weekday(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let (age, peak) = (self.age, s.peak_weekday());
        let title = match self.pick {
            None => match c.platform {
                Platform::TikTok => "Which day do you scroll the most?",
                Platform::Instagram => "Which day are you on Instagram most?",
                Platform::YouTube => "Which day do you watch the most?",
            }
            .to_string(),
            Some(g) if g == peak => format!("{}. You know yourself.", DAYS[peak]),
            Some(g) => format!("It's {}, not {}.", DAYS[peak], DAYS[g]),
        };
        let title_age = if self.pick.is_some() { self.pick_age } else { age - 0.1 };
        for (i, l) in c.wrap(&title, 36.0, Bold, 330.0).iter().enumerate() {
            c.reveal(l, L, 92.0 + i as f32 * 42.0, 36.0, Bold, Left, t, title_age - i as f32 * 0.08);
        }
        let max = s.weekdays[peak].max(1) as f32;
        let mut act = None;
        for (i, day) in DAYS.iter().enumerate() {
            let y = 168.0 + i as f32 * 53.0;
            let k = expo(prog(age, 0.25 + i as f32 * 0.05, 0.7));
            let full = 308.0;
            let hot = ptr.over && Rect::new(L, y, full, 45.0).contains(ptr.p);
            let idle = if hot && self.pick.is_none() { hex(0xD3D5DC) } else { hex(0xE9EAEE) };
            c.rrect(L - (1.0 - k) * 60.0, y, full, 45.0, 10.0, fade(idle, k));
            if self.pick.is_some() {
                let g = pop(prog(self.pick_age, 0.1 + i as f32 * 0.04, 0.9));
                let w = (full * s.weekdays[i] as f32 / max * g).min(full + 8.0);
                c.rrect(L, y, w, 45.0, 10.0, if i == peak { accent(c.platform) } else { hex([0xBDF6F4, 0xFFCFDF, 0xD2D2D2][c.platform as usize]) });
                let n = commas((s.weekdays[i] as f32 * expo(prog(self.pick_age, 0.1, 1.0))) as u64);
                let on_red = i == peak && g > 0.9;
                c.text(&n, L + full - 14.0, y + 29.0, 18.0, Bold, Right, if on_red { WHITE } else { BLACK });
                if self.pick == Some(i) && i != peak {
                    let x = L + 14.0 + c.width(day, 20.0, Bold) + 12.0;
                    c.text("your guess", x, y + 29.0, 14.0, Bold, Left, hex(0x55585F));
                }
            } else if hot && ptr.tap {
                self.choose(i);
                act = Some(Act::Kick);
            }
            let ink = if self.pick.is_some() && i == peak { WHITE } else { BLACK };
            c.text(day, L + 14.0 - (1.0 - k) * 60.0, y + 29.5, 20.0, Bold, Left, fade(ink, k));
        }
        act
    }

    fn guess(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let (chats, list) = guess_list(s)?;
        let opts = guess_options(list.len(), self.seed);
        let top = &list[0].0;
        let title = match self.pick {
            None if chats => "Who did you message the most?".to_string(),
            None => "Which channel did you watch the most?".to_string(),
            Some(g) if opts[g] == 0 => format!("{top}. You called it."),
            Some(g) => format!("It's {top}, not {}.", list[opts[g]].0),
        };
        let title_age = if self.pick.is_some() { self.pick_age } else { self.age - 0.1 };
        for (i, l) in c.wrap(&title, 34.0, Bold, 330.0).iter().take(3).enumerate() {
            c.reveal(l, L, 92.0 + i as f32 * 40.0, 34.0, Bold, Left, t, title_age - i as f32 * 0.08);
        }
        let max = list[0].1.max(1) as f32;
        let full = W - 2.0 * L;
        let what = if chats { "message" } else { "video" };
        let mut act = None;
        for (i, &rank) in opts.iter().enumerate() {
            let (name, n) = &list[rank];
            let y = GUESS_Y + i as f32 * GUESS_PITCH;
            let h = GUESS_PITCH - 16.0;
            let k = expo(prog(self.age, 0.25 + i as f32 * 0.07, 0.7));
            let hot = ptr.over && Rect::new(L, y, full, h).contains(ptr.p);
            let idle = if hot && self.pick.is_none() { hex(0xD3D5DC) } else { hex(0xE9EAEE) };
            c.rrect(L - (1.0 - k) * 60.0, y, full, h, 12.0, fade(idle, k));
            let won = self.pick.is_some() && rank == 0;
            if self.pick.is_some() {
                let g = pop(prog(self.pick_age, 0.1 + i as f32 * 0.05, 0.9));
                let w = (full * *n as f32 / max * g).min(full + 8.0);
                c.rrect(L, y, w, h, 12.0, if won { accent(c.platform) } else { hex([0xBDF6F4, 0xFFCFDF, 0xD2D2D2][c.platform as usize]) });
                let count = plural((*n as f32 * expo(prog(self.pick_age, 0.1, 1.0))) as usize, what);
                let ink = if won && g > 0.9 { WHITE } else { hex(0x3A3D44) };
                c.text(&count, L + 16.0, y + h - 14.0, 15.0, Bold, Left, ink);
                if self.pick == Some(i) && !won {
                    c.text("your guess", L + full - 14.0, y + h - 14.0, 14.0, Bold, Right, hex(0x55585F));
                }
            } else if hot && ptr.tap {
                self.choose(i);
                act = Some(Act::Kick);
            }
            let ink = if won { WHITE } else { BLACK };
            let size = c.fit(name, Bold, full - 32.0, 22.0);
            let ny = if self.pick.is_some() { y + 30.0 } else { y + h / 2.0 + 8.0 };
            c.text(name, L + 16.0 - (1.0 - k) * 60.0, ny, size, Bold, Left, fade(ink, k));
        }
        act
    }

    fn fake(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let (lines, fake) = facts(s, self.seed)?;
        let title = match self.pick {
            None => "Spot the fake",
            Some(g) if g == fake => "Spotted it. That one's made up.",
            Some(_) => "Nope, that one's true.",
        };
        let title_age = if self.pick.is_some() { self.pick_age } else { self.age - 0.1 };
        for (i, l) in c.wrap(title, 34.0, Bold, 330.0).iter().enumerate() {
            c.reveal(l, L, 92.0 + i as f32 * 40.0, 34.0, Bold, Left, t, title_age - i as f32 * 0.08);
        }
        let full = W - 2.0 * L;
        let mut act = None;
        for (i, line) in lines.iter().enumerate() {
            let y = FAKE_Y + i as f32 * FAKE_PITCH;
            let h = FAKE_PITCH - 14.0;
            let k = expo(prog(self.age, 0.25 + i as f32 * 0.08, 0.7));
            let hot = ptr.over && Rect::new(L, y, full, h).contains(ptr.p);
            let shown = self.pick.is_some();
            let g = pop(prog(self.pick_age, 0.1 + i as f32 * 0.08, 0.8));
            let is_fake = i == fake;
            let fill = match (shown && g > 0.3, is_fake) {
                (true, true) => accent(c.platform),
                (true, false) => hex(0xDDF5E6),
                _ if hot && !shown => hex(0xD3D5DC),
                _ => hex(0xE9EAEE),
            };
            let x = L - (1.0 - k) * 60.0;
            c.rrect(x, y, full, h, 14.0, fade(fill, k));
            if shown && self.pick == Some(i) {
                // A ring round the one the viewer picked.
                let ring = if is_fake { BLACK } else { hex(0x55585F) };
                c.rrect(x - 3.0, y - 3.0, full + 6.0, 3.0, 2.0, ring);
                c.rrect(x - 3.0, y + h, full + 6.0, 3.0, 2.0, ring);
                c.rrect(x - 3.0, y - 3.0, 3.0, h + 6.0, 2.0, ring);
                c.rrect(x + full, y - 3.0, 3.0, h + 6.0, 2.0, ring);
            }
            let ink = if shown && is_fake && g > 0.3 { WHITE } else { BLACK };
            let rows = c.wrap(line, 18.0, Bold, full - 32.0);
            let top = y + h / 2.0 - (rows.len().min(3) as f32 - 1.0) * 11.0 + 6.0 - if shown { 8.0 } else { 0.0 };
            for (j, r) in rows.iter().take(3).enumerate() {
                c.text(r, x + 16.0, top + j as f32 * 22.0, 18.0, Bold, Left, fade(ink, k));
            }
            if shown {
                let (word, col) = if is_fake { ("FAKE", WHITE) } else { ("TRUE", hex(0x1E7B45)) };
                c.text(word, x + full - 14.0, y + h - 10.0, 13.0, Bold, Right, fade(col, g));
                if self.pick == Some(i) {
                    c.text("your pick", x + 16.0, y + h - 10.0, 13.0, Bold, Left, fade(if is_fake { WHITE } else { hex(0x55585F) }, g));
                }
                if is_fake && g > 0.3 {
                    // Struck through.
                    let w = (c.width(&rows[0], 18.0, Bold) * smooth(prog(self.pick_age, 0.4, 0.4))).min(full - 32.0);
                    c.stroke(vec2(x + 16.0, top - 6.0), vec2(x + 16.0 + w, top - 6.0), 2.5, WHITE);
                }
            } else if hot && ptr.tap {
                self.choose(i);
                act = Some(Act::Kick);
            }
        }
        act
    }

    fn bingo(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let age = self.age;
        let card = bingo(s);
        let lines = bingo_lines(&card);
        c.reveal("Scroll bingo", L, 92.0, 36.0, Big, Left, t, age - 0.1);
        let (gap, top) = (9.0, 120.0);
        let size = (W - 2.0 * L - 2.0 * gap) / 3.0;
        let centre = |i: usize| vec2(L + (i % 3) as f32 * (size + gap) + size / 2.0, top + (i / 3) as f32 * (size + gap) + size / 2.0);
        let mark = accent(c.platform);
        // Earned squares are stamped one after another once the card is down.
        let stamped = |i: usize| 1.1 + card[..i].iter().filter(|x| x.1).count() as f32 * 0.22;
        let done = (0..9).filter(|&i| card[i].1).map(|i| stamped(i) + 0.5).fold(0.0, f32::max);
        let grow = |i: usize| pop(prog(age, 0.2 + i as f32 * 0.05, 0.6));
        let on = |i: usize| if card[i].1 { pop(prog(age, stamped(i), 0.5)) } else { 0.0 };
        for (i, (_, got)) in card.iter().enumerate() {
            let (m, s2) = (centre(i), size * grow(i));
            c.rrect(m.x - s2 / 2.0, m.y - s2 / 2.0, s2, s2, 14.0, fade(t.ink, 0.1));
            if *got {
                let r = s2 * (0.8 + 0.2 * on(i));
                c.rrect(m.x - r / 2.0, m.y - r / 2.0, r, r, 14.0, fade(mark, on(i).min(1.0)));
            }
        }
        // Lines go under the words, so every square stays readable.
        for (n, l) in lines.iter().enumerate() {
            let k = smooth(prog(age, done + n as f32 * 0.3, 0.5));
            let (a, b) = (centre(l[0]), centre(l[2]));
            let stretch = (b - a).normalize() * size * 0.42;
            let (a, b) = (a - stretch, b + stretch);
            c.stroke(a, a.lerp(b, k), 12.0, fade(WHITE, 0.35));
        }
        for (i, (what, _)) in card.iter().enumerate() {
            let (m, k) = (centre(i), grow(i));
            let ink = if on(i) > 0.5 { WHITE } else { fade(t.ink, 0.6) };
            let (head, rest) = what.split_once('\n').unwrap_or(("", what));
            let rows = c.wrap(rest, 14.0, Bold, size - 16.0);
            let extra = if head.is_empty() { 0.0 } else { 26.0 };
            let y0 = m.y - (rows.len() as f32 * 17.0 + extra) / 2.0 + 12.0;
            if !head.is_empty() {
                c.text_scaled(head, m.x, y0 + 8.0, 24.0, Big, Center, ink, k);
            }
            for (j, r) in rows.iter().enumerate() {
                c.text_scaled(r, m.x, y0 + extra + j as f32 * 17.0, 14.0, Bold, Center, ink, k);
            }
        }
        let got = card.iter().filter(|x| x.1).count();
        let verdict = match lines.len() {
            _ if got == 9 => "FULL CARD!".to_string(),
            0 => format!("{got} of 9. No line this time."),
            1 => "BINGO!".to_string(),
            n => format!("BINGO \u{00d7}{n}!"),
        };
        let a = age - done - lines.len() as f32 * 0.3;
        let y = top + 3.0 * size + 2.0 * gap + 50.0;
        c.reveal(&verdict, L, y, c.fit(&verdict, Big, W - 2.0 * L, 40.0), Big, Left, t, a);
        if !lines.is_empty() {
            let note = if got == 9 { "Every square, every line.".to_string() } else { format!("{got} of 9 squares.") };
            c.para(&note, L, y + 30.0, 18.0, Bold, Left, W - 2.0 * L, t.ink, a - 0.15);
        }
        None
    }

    fn vs(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let v = s.vs.as_ref()?;
        let age = self.age;
        let title = format!("{} vs {}", s.period.label(), v.last);
        c.reveal(&title, L, 100.0, c.fit(&title, Big, W - 2.0 * L, 52.0), Big, Left, t, age - 0.1);
        let dim = mix(t.bg, t.ink, 0.6);
        for (i, (what, now, then)) in v.rows.iter().enumerate() {
            let a = age - 0.35 - i as f32 * 0.15;
            let y = 136.0 + i as f32 * 86.0;
            c.text(what, L, y + 18.0, 16.0, Bold, Left, fade(dim, prog(a, 0.0, 0.3)));
            let n = commas((*now as f32 * expo(prog(a, 0.0, 1.2))).round() as u64);
            c.reveal(&n, L, y + 60.0, 40.0, Big, Left, t, a);
            let before = format!("{}: {}", v.last, commas(*then));
            c.text(&before, L + c.width(&commas(*now), 40.0, Big) + 14.0, y + 58.0, 15.0, Bold, Left, fade(dim, prog(a, 0.4, 0.3)));
            // The change, in a pill on the right.
            let label = change(*now, *then);
            let up = now > then;
            let k = pop(prog(a, 0.5, 0.6));
            let pw = c.width(&label, 18.0, Bold) + 24.0;
            let px = W - L - pw;
            let fill = if up { accent(c.platform) } else { mix(t.bg, t.ink, 0.18) };
            c.rrect(px, y + 30.0 - 18.0 * k + 18.0, pw, 36.0 * k, 18.0 * k, fill);
            if k > 0.6 {
                c.text(&label, px + pw / 2.0, y + 55.0, 18.0, Bold, Center, if up { WHITE } else { t.ink });
            }
        }
        let line = vs_line(s);
        if !line.is_empty() {
            let y = 136.0 + v.rows.len() as f32 * 86.0 + 26.0;
            c.para(&line, L, y.min(500.0), 20.0, Bold, Left, W - 2.0 * L, t.ink, age - 0.4 - v.rows.len() as f32 * 0.15);
        }
        None
    }

    fn calendar(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let age = self.age;
        c.reveal("Day by day", L, 92.0, 36.0, Bold, Left, t, age - 0.1);
        let year = match s.period {
            Period::Year(y) => Some(y),
            Period::AllTime => None,
        };
        let valid = |m: usize, d: usize| NaiveDate::from_ymd_opt(year.unwrap_or(2024), m as u32 + 1, d as u32 + 1).is_some();
        let max = s.calendar.iter().flatten().copied().max().unwrap_or(1).max(1);
        let peak = (0..372).max_by_key(|i| s.calendar[i / 31][i % 31]).unwrap_or(0);
        let x0 = L + 34.0;
        let col = (W - L - x0) / 31.0;
        let cell = ((ptr.p.x - x0) / col, (ptr.p.y - GRID_Y) / ROW);
        if ptr.over && (0.0..31.0).contains(&cell.0) && (0.0..12.0).contains(&cell.1) && valid(cell.1 as usize, cell.0 as usize) {
            self.pick = Some(cell.1 as usize * 31 + cell.0 as usize);
        }
        let sel = self.pick.unwrap_or(peak);
        for (m, month) in MONTHS.iter().enumerate() {
            let y = GRID_Y + m as f32 * ROW;
            c.text(&month[..3], L, y + 17.0, 13.0, Bold, Left, fade(WHITE, if sel / 31 == m { 1.0 } else { 0.6 } * prog(age, 0.2 + m as f32 * 0.04, 0.4)));
            for d in (0..31).filter(|d| valid(m, *d)) {
                let k = expo(prog(age, 0.25 + (m as f32 * 1.6 + d as f32) * 0.022, 0.6));
                let v = (s.calendar[m][d] as f32 / max as f32).sqrt();
                let color = if s.calendar[m][d] == 0 { hex(0x202127) } else { match c.platform {
                    Platform::Instagram => ramp(&[hex(0x3B1460), hex(0x8A2FC0), hex(0xD62976), hex(0xF56A1E), hex(0xFFC93C)], v),
                    p => mix(hex([0x4A1524, 0, 0x4D0A18][p as usize]), accent(p), v),
                } };
                let (mut y, mut h) = (y + (1.0 - k) * 10.0, 21.0 * k);
                let mut x = x0 + d as f32 * col;
                let mut w = col - 1.8;
                let on = sel == m * 31 + d && age > 1.6;
                if on {
                    (x, y, w, h) = (x - 2.0, y - 3.0, w + 4.0, h + 6.0);
                }
                c.rrect(x, y, w, h, 2.5, fade(if on { WHITE } else { color }, k));
            }
        }
        let (m, d) = (sel / 31, sel % 31);
        let k = age - 1.3;
        let name = match year.and_then(|y| NaiveDate::from_ymd_opt(y, m as u32 + 1, d as u32 + 1)) {
            Some(date) => format!("{}, {} {}", DAYS[date.weekday().num_days_from_monday() as usize], d + 1, MONTHS[m]),
            None => format!("{} {}, all years", d + 1, MONTHS[m]),
        };
        let n = plural(s.calendar[m][d] as usize, unit(c.platform));
        c.text(&n, L, 516.0, c.fit(&n, Big, 290.0, 34.0), Big, Left, fade(WHITE, prog(k, 0.0, 0.4)));
        let tail = if sel == peak { ", your biggest day" } else { "" };
        c.para(&format!("{name}{tail}"), L, 542.0, 18.0, Bold, Left, 300.0, WHITE, k);
        None
    }

    fn binge(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let (age, w) = (self.age, &s.binge);
        let (start, end, secs) = (w[0], w[w.len() - 1], s.binge_seconds());
        c.reveal("Your longest sitting", L, 92.0, 30.0, Bold, Left, t, age - 0.1);
        let big = human(secs);
        let size = c.fit(&big, Big, W - 2.0 * L, 90.0);
        let y = 108.0 + size * 0.76;
        c.reveal(&big, L, y, size, Big, Left, t, age - 0.2);
        let day = DAYS[start.weekday().num_days_from_monday() as usize];
        let date = format!("{day}, {} {}. {} without leaving.", start.day(), MONTHS[start.month0() as usize], plural(w.len(), "video"));
        c.para(&date, L, y + 34.0, 19.0, Bold, Left, 330.0, WHITE, age - 0.5);

        // Plays through once, then follows the marker.
        if ptr.grab || (ptr.tap && self.claims(ptr.p)) {
            self.pick = Some(0);
            let to = ((ptr.p.y - TRACK.0) / (TRACK.1 - TRACK.0)).clamp(0.0, 1.0);
            approach(&mut self.a, to, 24.0, ptr.dt);
        } else if self.pick.is_none() {
            self.a = smooth(prog(age, 0.9, 3.2));
        }
        const N: usize = 36;
        let mut density = [0u32; N];
        for t in w {
            density[(((*t - start).num_seconds() as f32 / secs as f32) * (N as f32 - 0.01)) as usize] += 1;
        }
        let max = *density.iter().max().unwrap() as f32;
        let span = TRACK.1 - TRACK.0;
        let k = prog(age, 0.6, 0.5);
        for (i, n) in density.iter().enumerate() {
            let f = (i as f32 + 0.5) / N as f32;
            let y = TRACK.0 + f * span;
            let len = 4.0 + 92.0 * *n as f32 / max * expo(prog(age, 0.6 + i as f32 * 0.02, 0.6));
            let lit = f <= self.a;
            c.stroke(vec2(L + 4.0, y), vec2(L + 4.0 + len, y), 4.6, if lit { fade(WHITE, k) } else { fade(BLACK, 0.28 * k) });
        }
        let y = TRACK.0 + self.a * span;
        c.stroke(vec2(L, y), vec2(144.0, y), 3.0, fade(BLACK, k));
        c.circle(144.0, y, 11.0, fade(BLACK, k));
        c.circle(144.0, y, 4.0, fade(WHITE, k));
        let now = start + chrono::Duration::seconds((secs as f32 * self.a) as i64);
        let seen = w.partition_point(|t| *t <= now);
        c.text(&now.format("%H:%M").to_string(), 168.0, y + 8.0, 40.0, Big, Left, fade(WHITE, k));
        let note = if self.a > 0.995 { format!("{} in all", plural(seen, "video")) } else { format!("{} in", plural(seen, "video")) };
        c.text(&note, 168.0, y + 30.0, 16.0, Bold, Left, fade(WHITE, k));
        debug_assert!(end >= now || self.a >= 1.0);
        None
    }

    fn likes(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let age = self.age;
        c.reveal("You handed out", L, 100.0, 30.0, Bold, Left, t, age - 0.1);
        let total = commas(s.likes as u64);
        let size = c.fit(&total, Big, W - 2.0 * L, 120.0);
        let y = 116.0 + size * 0.74;
        c.reveal(&commas((s.likes as f32 * expo(prog(age, 0.2, 1.6))).round() as u64), L, y, size, Big, Left, t, age - 0.2);
        c.reveal(if s.likes == 1 { "like" } else { "likes" }, L, y + under(&total, size), 30.0, Bold, Left, t, age - 0.35);

        let n = one_in(s);
        if s.total > s.likes && n >= 2 {
            // The ratio, drawn literally: n videos, one heart.
            let shown = n.min(60);
            let cols = if shown > 30 { 12 } else { 6 };
            let pitch = 300.0 / cols as f32;
            let top = y + 78.0;
            for i in 0..shown {
                let k = pop(prog(age, 0.9 + i as f32 * (0.9 / shown as f32), 0.7));
                let x = L + (i % cols) as f32 * pitch + pitch * 0.42;
                let yy = top + (i / cols) as f32 * pitch * 0.94;
                if i + 1 == shown {
                    let beat = 1.0 + 0.10 * (c.time * 4.0).sin().max(0.0).powi(6);
                    c.heart(x, yy, pitch * 0.46 * k * beat, 0.0, RED);
                } else {
                    c.rrect(x - pitch * 0.26 * k, yy - pitch * 0.38 * k, pitch * 0.52 * k, pitch * 0.76 * k, pitch * 0.1, hex(0xC9CCD6));
                }
            }
            let rows = shown.div_ceil(cols) as f32;
            let yy = top + rows * pitch * 0.94 + 8.0;
            c.para(&format!("One for every {} videos you watched.", commas(n as u64)), L, yy, 20.0, Bold, Left, 300.0, BLACK, age - 1.8);
        }
        ptr.tap.then_some(Act::Hearts(ptr.p))
    }

    fn searches(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let age = self.age;
        c.reveal("What you went", L, 84.0, 34.0, Bold, Left, t, age - 0.1);
        c.reveal("looking for", L, 122.0, 34.0, Bold, Left, t, age - 0.18);

        let items = &s.top_searches[..s.top_searches.len().min(9)];
        let (lo, hi) = (vec2(8.0, 136.0), vec2(W - 8.0, 484.0));
        if self.bubbles.is_empty() {
            let max = items[0].1 as f32;
            let raw: Vec<f32> = items.iter().map(|i| 34.0 + 34.0 * (i.1 as f32 / max).sqrt()).collect();
            // Keep the pile loose enough to play with.
            let area: f32 = raw.iter().map(|r| PI * r * r).sum();
            let scale = (0.56 * (hi.x - lo.x) * (hi.y - lo.y) / area).sqrt().min(1.35);
            for (i, r) in raw.iter().enumerate() {
                let p = vec2(W / 2.0 + 120.0 * (i as f32 * 2.4).sin(), -60.0 - i as f32 * 90.0);
                self.bubbles.push(Bubble { p, prev: p - vec2(0.0, 2.0), r: r * scale, held: false });
            }
        }
        // Verlet with a few relaxation passes: stable however hard they're thrown.
        let was_held = self.bubbles.iter().position(|b| b.held);
        let held = if ptr.grab { was_held.or_else(|| self.bubbles.iter().position(|b| b.p.distance(ptr.p) < b.r)) } else { None };
        self.a = (self.a + ptr.dt).min(0.05);
        const STEP: f32 = 1.0 / 120.0;
        while self.a >= STEP {
            self.a -= STEP;
            for (i, b) in self.bubbles.iter_mut().enumerate() {
                b.held = held == Some(i);
                let v = (b.p - b.prev).clamp_length_max(26.0) * 0.994;
                b.prev = b.p;
                b.p += if b.held { (ptr.p - b.p) * 0.3 } else { v + vec2((W / 2.0 - b.p.x) * 5.0, 900.0) * STEP * STEP };
            }
            for _ in 0..8 {
                for i in 0..self.bubbles.len() {
                    for j in i + 1..self.bubbles.len() {
                        let d = self.bubbles[j].p - self.bubbles[i].p;
                        let need = self.bubbles[i].r + self.bubbles[j].r + 2.0;
                        let dist = d.length().max(0.01);
                        if dist < need {
                            let push = d / dist * (need - dist) * 0.5;
                            self.bubbles[i].p -= push;
                            self.bubbles[j].p += push;
                        }
                    }
                }
                for b in &mut self.bubbles {
                    b.p.x = b.p.x.clamp(lo.x + b.r, hi.x - b.r);
                    b.p.y = b.p.y.min(hi.y - b.r);
                }
            }
        }
        for (b, (term, n)) in self.bubbles.iter().zip(items).rev() {
            let i = items.iter().position(|x| x.0 == *term).unwrap_or(0);
            let (fill, ink) = match c.platform {
                Platform::TikTok => [(BLACK, WHITE), (WHITE, BLACK), (RED, WHITE)],
                Platform::Instagram => [(WHITE, BLACK), (hex(0xFFD35C), BLACK), (hex(0xE0337A), WHITE)],
                Platform::YouTube => [(YT_RED, WHITE), (YT_INK, WHITE), (hex(0xDADADA), BLACK)],
            }[i % 3];
            c.circle(b.p.x, b.p.y, b.r + if b.held { 3.0 } else { 0.0 }, fill);
            let w = b.r * 1.55;
            let mut size = b.r * 0.52;
            let mut lines = c.wrap(term, size, Slim, w);
            while size > 10.0 && (lines.len() as f32 * size > b.r * 1.15 || lines.iter().any(|l| c.width(l, size, Slim) > w)) {
                size -= 1.0;
                lines = c.wrap(term, size, Slim, w);
            }
            lines.truncate(4);
            let top = b.p.y - lines.len() as f32 * size * 0.5 + size * 0.62;
            for (k, l) in lines.iter().enumerate() {
                c.text(l, b.p.x, top + k as f32 * size, size, Slim, Center, ink);
            }
            c.text(&n.to_string(), b.p.x, b.p.y + b.r * 0.78, (b.r * 0.26).max(12.0), Bold, Center, ink);
        }
        let line = format!("{} searches, and \"{}\" was the one you kept coming back to.", commas(s.searches as u64), items[0].0);
        c.para(&line, L, 508.0, 18.0, Bold, Left, 300.0, t.ink, age - 1.2);
        None
    }

    fn comments(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let age = self.age;
        c.reveal(&format!("{}, and you", plural(s.comments, "comment")), L, 84.0, 30.0, Bold, Left, t, age - 0.1);
        c.reveal("kept saying", L, 120.0, 30.0, Bold, Left, t, age - 0.18);
        let n = s.top_words.len();
        let max = s.top_words[0].1 as f32;
        let mut y = 134.0;
        for (i, (word, count)) in s.top_words.iter().enumerate() {
            // Type size carries the count.
            let room = if i + 2 > n { 250.0 } else { 280.0 };
            let size = c.fit(word, Slim, room, 44.0 + 66.0 * (*count as f32 / max).powf(1.2));
            y += size * 0.92;
            let a = age - 0.4 - i as f32 * 0.13;
            let first = [CYAN, accent(c.platform), YT_RED][c.platform as usize];
            let theme = Theme { ink: if i == 0 { first } else { t.ink }, ghosts: if i == 0 { [WHITE, RED] } else { t.ghosts }, ..*t };
            c.reveal(word, L, y, size, Slim, Left, &theme, a);
            c.text(&commas(*count as u64), L + c.width(word, size, Slim) + 10.0, y, 18.0, Bold, Left, fade(t.ink, 0.7 * prog(a, 0.4, 0.4)));
        }
        None
    }

    fn chats(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let age = self.age;
        c.reveal("Who filled", L, 88.0, 36.0, Bold, Left, t, age - 0.1);
        c.reveal("your inbox", L, 128.0, 36.0, Bold, Left, t, age - 0.18);
        let max = s.top_chats[0].1 as f32;
        for (i, (name, n)) in s.top_chats.iter().enumerate() {
            let a = age - 0.4 - i as f32 * 0.14;
            let k = pop(prog(a, 0.0, 0.8));
            let y = 152.0 + i as f32 * 64.0;
            let size = c.fit(name, Slim, 230.0, 30.0);
            let count = commas(*n as u64);
            let need = c.width(name, size, Slim) + c.width(&count, 18.0, Bold) + 48.0;
            let w = (342.0 * *n as f32 / max).max(need).min(342.0) * k;
            let right = i % 2 == 1;
            let x = if right { W - L - w } else { L };
            let (fill, ink) = if right { (BLACK, WHITE) } else { (WHITE, BLACK) };
            c.rrect(x, y, w, 52.0, 24.0, fill);
            // Square off the corner on the sender's side, like a chat bubble.
            c.rrect(if right { x + w - 26.0 } else { x }, y + 26.0, 26.0f32.min(w), 26.0, 5.0, fill);
            let ink = fade(ink, prog(a, 0.15, 0.3));
            c.text(name, x + 18.0, y + 35.5, size, Slim, Left, ink);
            c.text(&count, x + w - 18.0, y + 33.0, 18.0, Bold, Right, ink);
        }
        let y = 152.0 + s.top_chats.len() as f32 * 64.0 + 28.0;
        let line = format!("You sent {} and got {} back.", plural(s.sent, "message"), commas(s.received as u64));
        c.para(&line, L, y, 20.0, Bold, Left, 300.0, WHITE, age - 1.2);
        None
    }

    /// A few of the viewer's own pictures, scattered beside the numbers.
    fn starters(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let age = self.age;
        c.reveal("Who texts", L, 92.0, 36.0, Bold, Left, t, age - 0.1);
        c.reveal("first?", L, 132.0, 36.0, Bold, Left, t, age - 0.18);
        let w = W - 2.0 * L;
        for (i, (name, them, all)) in s.starters.iter().enumerate() {
            let a = age - 0.4 - i as f32 * 0.2;
            let y = 196.0 + i as f32 * 88.0;
            let k = smooth(prog(a, 0.2, 0.9));
            let mine = 1.0 - *them as f32 / *all as f32;
            let name = c.wrap(name, 19.0, Bold, w - 60.0).into_iter().next().unwrap_or_default();
            c.para(&name, L, y, 19.0, Bold, Left, w - 60.0, t.ink, a);
            c.para("You", L + w, y, 19.0, Bold, Right, 60.0, t.ink, a);
            // Theirs fills from the left, yours from the right, meeting where they split.
            c.rrect(L, y + 12.0, w, 18.0, 9.0, fade(WHITE, 0.25 * prog(a, 0.0, 0.3)));
            c.rrect(L, y + 12.0, w * (1.0 - mine) * k, 18.0, 9.0, fade(WHITE, 0.55));
            let mw = w * mine * k;
            c.rrect(L + w - mw, y + 12.0, mw, 18.0, 9.0, WHITE);
            let pct = |x: f32| format!("{:.0}%", x * 100.0 * k);
            c.para(&pct(1.0 - mine), L, y + 52.0, 16.0, Bold, Left, 100.0, t.ink, a - 0.3);
            c.para(&pct(mine), L + w, y + 52.0, 16.0, Bold, Right, 100.0, t.ink, a - 0.3);
        }
        let a = age - 0.9 - s.starters.len() as f32 * 0.2;
        c.para(&starter_line(s), L, 196.0 + s.starters.len() as f32 * 88.0 + 20.0, 22.0, Bold, Left, w, t.ink, a);
        None
    }

    fn replies(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let r = s.replies.as_ref()?;
        let age = self.age;
        c.reveal("You usually reply in", L, 92.0, 30.0, Bold, Left, t, age - 0.1);
        let (n, unit) = wait(r.you);
        let size = c.fit(&n, Big, W - 2.0 * L, 130.0);
        let y = 108.0 + size * 0.74;
        c.reveal(&n, L, y, size, Big, Left, t, age - 0.2);
        c.reveal(unit, L, y + under(&n, size), 30.0, Bold, Left, t, age - 0.35);
        let them = format!("Your friends take {}.", wait_text(r.them));
        let y = c.para(&them, L, y + under(&n, size) + 44.0, 20.0, Bold, Left, W - 2.0 * L, t.ink, age - 0.7) - 20.0;

        // Bars on a log scale, so seconds and hours fit on one page.
        let longest = r.chats.iter().map(|c| c.1.max(c.2)).max().unwrap_or(1).max(60) as f32;
        let len = |x: i64| (1.0 + x as f32).ln() / (1.0 + longest).ln();
        let you_ink = accent(c.platform);
        let (bx, bw) = (L, W - 2.0 * L - 112.0);
        for (i, (name, you, they)) in r.chats.iter().enumerate() {
            let a = age - 1.0 - i as f32 * 0.18;
            let k = expo(prog(a, 0.15, 1.0));
            let y = y + 52.0 + i as f32 * 78.0;
            let name = c.wrap(name, 18.0, Bold, W - 2.0 * L).into_iter().next().unwrap_or_default();
            c.para(&name, L, y, 18.0, Bold, Left, W - 2.0 * L, t.ink, a);
            for (j, (x, ink, who)) in [(*you, you_ink, "you"), (*they, fade(WHITE, 0.6), "them")].into_iter().enumerate() {
                let yy = y + 12.0 + j as f32 * 18.0;
                c.rrect(bx, yy, (bw * len(x) * k).max(6.0), 11.0, 5.5, fade(ink, prog(a, 0.0, 0.3)));
                let (n, unit) = wait(x);
                let label = format!("{who} {n} {}", &unit[..if unit == "seconds" || unit == "second" { 1 } else if unit == "minutes" { 3 } else { 1 }]);
                c.text(&label, W - L, yy + 11.0, 14.0, Bold, Right, fade(t.ink, prog(a, 0.3, 0.3)));
            }
        }
        None
    }

    fn words(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let (title, times) = book(s.words)?;
        let age = self.age;
        c.reveal("You typed", L, 92.0, 30.0, Bold, Left, t, age - 0.1);
        let total = commas(s.words);
        let size = c.fit(&total, Big, W - 2.0 * L, 130.0);
        let y = 108.0 + size * 0.74;
        c.reveal(&commas((s.words as f32 * expo(prog(age, 0.2, 1.6))).round() as u64), L, y, size, Big, Left, t, age - 0.2);
        c.reveal("words in messages", L, y + under(&total, size), 30.0, Bold, Left, t, age - 0.35);

        // A pile of the book, one copy per time over, dropping in.
        let n = times.min(6) as usize;
        let base = y + under(&total, size) + 52.0 + n as f32 * 40.0;
        for i in 0..n {
            let a = age - 1.0 - i as f32 * 0.22;
            let k = pop(prog(a, 0.0, 0.6));
            if k <= 0.0 {
                continue;
            }
            let w = 300.0 - ((i * 37) % 5) as f32 * 14.0;
            let x = L + 8.0 + ((i * 53) % 7) as f32 * 4.0;
            let top = base - (i + 1) as f32 * 40.0 - (1.0 - k) * 120.0;
            let ink = ramp(&GRAM, i as f32 / 5.0);
            c.rrect(x, top, w, 36.0, 4.0, fade(ink, prog(a, 0.0, 0.15)));
            c.rrect(x + 14.0, top, 4.0, 36.0, 0.0, fade(WHITE, 0.5 * prog(a, 0.0, 0.15)));
            c.text(title, x + 30.0, top + 24.0, c.fit(title, Bold, w - 44.0, 16.0), Bold, Left, fade(WHITE, prog(a, 0.1, 0.2)));
        }
        let a = age - 1.2 - n as f32 * 0.22;
        let end = c.para(&book_line(s.words), L, base + 40.0, 22.0, Bold, Left, W - 2.0 * L, t.ink, a);
        let hours = s.words as f32 / 36.0 / 60.0;
        if hours >= 1.0 {
            let typing = format!("About {} hours of typing, at 36 words a minute on a phone.", hours_text(hours));
            c.para(&typing, L, end + 6.0, 16.0, Bold, Left, W - 2.0 * L, fade(t.ink, 0.6), a - 0.15);
        }
        None
    }

    fn big_day(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let b = s.biggest.as_ref()?;
        let age = self.age;
        c.reveal("Your biggest day", L, 92.0, 30.0, Bold, Left, t, age - 0.1);
        let day = day_name(b.date, s);
        let size = c.fit(&day, Big, W - 2.0 * L, 84.0);
        let y = 112.0 + size * 0.74;
        c.reveal(&day, L, y, size, Big, Left, t, age - 0.2);
        let weekday = format!("a {}", DAYS[b.date.weekday().num_days_from_monday() as usize]);
        c.reveal(&weekday, L, y + 36.0, 24.0, Bold, Left, t, age - 0.35);

        let n = (b.count as f32 * expo(prog(age, 0.5, 1.6))).round() as u64;
        let y = y + 112.0;
        c.reveal(&commas(n), L, y, c.fit(&commas(b.count as u64), Big, W - 2.0 * L, 72.0), Big, Left, t, age - 0.5);
        let unit = things(s.platform, b.count as u64);
        let unit = unit.split_once(' ').map_or(unit.as_str(), |u| u.1);
        let mut line = format!("{unit}, from {} to {}.", clock_time(b.first), clock_time(b.last));
        if b.seconds >= 3600 {
            line += &format!(" About {} hours of watching.", hours_text(b.seconds as f32 / 3600.0));
        }
        c.para(&line, L, y + 40.0, 19.0, Bold, Left, W - 2.0 * L, t.ink, age - 0.8);

        // That day, hour by hour.
        let (base, tall) = (560.0, 92.0);
        let max = *b.hours.iter().max().unwrap_or(&1) as f32;
        let step = (W - 2.0 * L) / 24.0;
        for (h, &v) in b.hours.iter().enumerate() {
            let k = smooth(prog(age, 1.0 + h as f32 * 0.03, 0.5));
            let hgt = (3.0 + (tall - 3.0) * v as f32 / max.max(1.0)) * k;
            let x = L + h as f32 * step;
            c.rrect(x + 1.5, base - hgt, step - 3.0, hgt, 2.0, fade(t.ink, if v as f32 == max { 1.0 } else { 0.55 }));
        }
        for (h, label) in [(0, "12 am"), (12, "12 pm"), (23, "11 pm")] {
            let x = L + h as f32 * step + if h == 23 { step } else { 0.0 };
            c.text(label, x, base + 20.0, 13.0, Bold, if h == 23 { Right } else { Left }, fade(t.ink, 0.7 * prog(age, 1.2, 0.4)));
        }
        None
    }

    fn long_break(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let b = s.break_.as_ref()?;
        let age = self.age;
        c.reveal("Your longest break", L, 92.0, 30.0, Bold, Left, t, age - 0.1);
        let days = b.days().to_string();
        let size = c.fit(&days, Big, W - 2.0 * L, 150.0);
        let y = 112.0 + size * 0.74;
        c.reveal(&((b.days() as f32 * expo(prog(age, 0.2, 1.4))).round() as i64).to_string(), L, y, size, Big, Left, t, age - 0.2);
        c.reveal("days", L, y + under(&days, size), 30.0, Bold, Left, t, age - 0.35);
        let end = c.para(without(s.platform), L, y + under(&days, size) + 40.0, 20.0, Bold, Left, W - 2.0 * L, t.ink, age - 0.6);
        let (from, to) = (b.from + chrono::Duration::days(1), b.back - chrono::Duration::days(1));
        let span = if from == to {
            format!("All of {}.", day_name(from, s))
        } else if from.year() == to.year() && from.month() == to.month() {
            format!("{} to {}.", from.day(), day_name(to, s))
        } else if from.year() == to.year() {
            format!("{} {} to {}.", from.day(), MONTHS[from.month0() as usize], day_name(to, s))
        } else {
            format!("{} to {}.", day_name(from, s), day_name(to, s))
        };
        let end = c.para(&span, L, end + 4.0, 18.0, Bold, Left, W - 2.0 * L, fade(t.ink, 0.7), age - 0.75);

        // Every active day as a tick along the period, with the gap lit up.
        let (first, last) = (s.days[0], *s.days.last().unwrap());
        let total = (last - first).num_days().max(1) as f32;
        let at = |d: NaiveDate| L + (W - 2.0 * L) * (d - first).num_days() as f32 / total;
        let ty = end + 52.0;
        let k = smooth(prog(age, 0.9, 0.8));
        for d in &s.days {
            let x = at(*d);
            if x <= L + (W - 2.0 * L) * k {
                c.rrect(x - 0.6, ty - 14.0, 1.2, 28.0, 0.0, fade(t.ink, 0.45));
            }
        }
        let gap = (at(b.from), at(b.back));
        let glow = smooth(prog(age, 1.6, 0.5));
        c.rrect(gap.0, ty - 20.0, (gap.1 - gap.0).max(4.0), 40.0, 4.0, fade(accent(c.platform), 0.85 * glow));
        let ends = [(day_name(first, s), Left, L), (day_name(last, s), Right, W - L)];
        for (label, align, x) in ends {
            c.text(&label, x, ty + 40.0, 13.0, Bold, align, fade(t.ink, 0.6 * k));
        }
        let back = format!("You came back on {} with {}.", day_name(b.back, s), things(s.platform, b.back_count as u64));
        c.para(&back, L, ty + 84.0, 19.0, Bold, Left, W - 2.0 * L, t.ink, age - 2.0);
        None
    }

    fn graveyard(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let g = s.graveyard.as_ref()?;
        let age = self.age;
        let waiting = g.saved - g.watched;
        c.reveal("Watch later?", L, 92.0, 34.0, Bold, Left, t, age - 0.1);
        let big = commas(waiting as u64);
        let size = c.fit(&big, Big, W - 2.0 * L, 130.0);
        let y = 112.0 + size * 0.74;
        c.reveal(&commas((waiting as f32 * expo(prog(age, 0.2, 1.4))).round() as u64), L, y, size, Big, Left, t, age - 0.2);
        let label = if waiting == 1 { "video never got watched" } else { "videos never got watched" };
        c.reveal(label, L, y + under(&big, size), 26.0, Bold, Left, t, age - 0.35);
        let mut line = if waiting == 0 {
            format!("You actually watched all {} you saved. Rare.", commas(g.saved as u64))
        } else {
            format!("You saved {} and watched {}.", commas(g.saved as u64), commas(g.watched as u64))
        };
        if let Some(d) = g.oldest {
            line += &format!(" The oldest has waited since {}.", date(d));
        }
        c.para(&line, L, y + under(&big, size) + 42.0, 19.0, Bold, Left, W - 2.0 * L, t.ink, age - 0.6);

        // A row of stones for the unwatched, ghosts for the ones that made it.
        let (cols, rows) = (8usize, 3usize);
        let n = g.saved.min(cols * rows);
        let dead = ((waiting as f32 / g.saved as f32) * n as f32).round() as usize;
        let (sw, sh) = (30.0, 38.0);
        let gap = (W - 2.0 * L - cols as f32 * sw) / (cols as f32 - 1.0);
        for i in 0..n {
            let (row, col) = (i / cols, i % cols);
            let k = smooth(prog(age, 1.0 + i as f32 * 0.04, 0.5));
            let x = L + col as f32 * (sw + gap);
            let base = 460.0 + row as f32 * 58.0;
            let top = base - sh * k;
            let stone = i < dead;
            let ink = mix(t.bg, t.ink, if stone { 0.75 } else { 0.15 });
            c.rrect(x, top, sw, sh * k, 0.0, ink);
            c.circle(x + sw / 2.0, top, sw / 2.0 * k, ink);
            if stone && k > 0.9 {
                c.text("RIP", x + sw / 2.0, top + 12.0, 9.0, Bold, Center, t.bg);
            }
            c.rrect(x - gap / 2.0, base, sw + gap, 2.0, 1.0, fade(t.ink, 0.25 * k));
        }
        None
    }

    fn prints(&self, c: &Canvas, s: &Stats) {
        for (i, path) in s.some_pictures(3).enumerate() {
            let k = pop(prog(self.age, 0.5 + i as f32 * 0.16, 0.8));
            let (x, y, tilt) = [(312.0, 232.0, 0.09), (286.0, 370.0, -0.08), (316.0, 508.0, 0.06)][i];
            let at = vec2(x + (1.0 - k) * 160.0, y) + c.lean * (3.0 + i as f32);
            c.photo(path, at, 108.0, 138.0, 8.0, tilt, WHITE);
        }
    }

    /// Cards to flip through: the first of everything, then the latest story.
    fn firsts(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let n = s.firsts.len();
        let lead = self.age - 0.2;
        let auto = if c.time > 0.0 { ((lead / CARD_TIME).max(0.0) as usize).min(n - 1) } else { 0 };
        if ptr.tap && CARD.contains(ptr.p) {
            self.choose((self.pick.unwrap_or(auto) + 1) % n);
        }
        let cur = self.pick.unwrap_or(auto);
        let age = if self.pick.is_some() { self.pick_age } else { lead - auto as f32 * CARD_TIME };
        // Warming has to see every card's type, not only the one on top.
        let shown = if c.warm { 0..n } else { cur..cur + 1 };
        let mid = CARD.center();
        for i in shown {
            let m = &s.firsts[i];
            c.reveal(&m.title, L, 92.0, c.fit(&m.title, Big, W - 2.0 * L, 34.0), Big, Left, t, age);
            // The next card waits underneath and straightens up when it's its turn.
            let next = &s.firsts[(i + 1) % n];
            let k = pop(prog(age, 0.0, 0.7));
            let deal = prog(self.age, 0.1, 0.4);
            self.moment(c, next, mid + vec2(14.0, 8.0), 0.10, 0.94, 0.55 * deal, false);
            let sway = 0.012 * (c.time * 0.9).sin();
            self.moment(c, m, mid + vec2(14.0, 8.0) * (1.0 - k) + c.lean * 4.0, 0.10 - 0.13 * k + sway, 0.94 + 0.06 * k, deal, true);
            let day = date(m.at.date());
            c.reveal(&day, L, 514.0, c.fit(&day, Big, W - 2.0 * L, 32.0), Big, Left, t, age - 0.25);
            let when = format!("A {} at {}.", DAYS[m.at.weekday().num_days_from_monday() as usize], hour_name(m.at.hour() as usize));
            c.para(&when, L, 542.0, 18.0, Bold, Left, 300.0, t.ink, age - 0.4);
        }
        None
    }

    /// One card: a picture in a white frame, or a name with a symbol.
    #[allow(clippy::too_many_arguments)]
    fn moment(&self, c: &Canvas, m: &Moment, at: Vec2, tilt: f32, scale: f32, alpha: f32, top: bool) {
        let (w, h) = (CARD.w * scale, CARD.h * scale);
        c.card(at + vec2(4.0, 7.0), w, h, 16.0, tilt, fade(BLACK, 0.22 * alpha));
        c.card(at, w, h, 16.0, tilt, fade(WHITE, alpha));
        let fill = match (c.platform, m.kind) {
            // The page behind is red, so the cards keep to TikTok's other colours.
            (Platform::TikTok, MomentKind::Comment) => hex(0x0A8F8B),
            (Platform::TikTok, MomentKind::Search) => hex(0x2B2B31),
            (Platform::TikTok, _) => INK,
            (_, MomentKind::Comment) => hex(0x3F3BC4),
            (_, MomentKind::Picture) => hex(0x2A1B45),
            (_, MomentKind::Like) => hex(0xD62976),
            (_, MomentKind::Message) => hex(0x3F3BC4),
            (_, MomentKind::Video) => YT_RED,
            (_, MomentKind::Search) => YT_INK,
        };
        let (iw, ih) = (w - 18.0, h - 18.0);
        c.card(at, iw, ih, 9.0, tilt, fade(fill, alpha));
        if m.kind == MomentKind::Picture {
            // Shows until the picture loads, or for good if there isn't one.
            let r = 46.0 * scale;
            c.ring(at.x, at.y, r, 6.0, &GRAM.map(|g| fade(g, alpha)), c.time * 0.5);
            c.rrect(at.x - 14.0, at.y - 2.5, 28.0, 5.0, 2.5, fade(WHITE, alpha));
            c.rrect(at.x - 2.5, at.y - 14.0, 5.0, 28.0, 2.5, fade(WHITE, alpha));
            c.photo(&m.what, at, iw, ih, 9.0, tilt, fade(WHITE, alpha));
            return;
        }
        // Type can't be tilted, so it only goes on the card that lies nearly flat.
        if !top {
            return;
        }
        let o = at - vec2(0.0, 58.0);
        match m.kind {
            MomentKind::Like => c.heart(o.x, o.y, 46.0 + 2.0 * (c.time * 3.0).sin(), 0.0, fade(WHITE, alpha)),
            MomentKind::Message | MomentKind::Comment => {
                c.rrect(o.x - 52.0, o.y - 34.0, 104.0, 66.0, 28.0, fade(WHITE, alpha));
                c.rrect(o.x - 52.0, o.y, 32.0, 32.0, 6.0, fade(WHITE, alpha));
                for i in 0..3 {
                    let hop = (c.time * 4.0 - i as f32 * 0.7).sin().max(0.0) * 5.0;
                    c.circle(o.x - 22.0 + i as f32 * 22.0, o.y - 1.0 - hop, 6.0, fade(fill, alpha));
                }
            }
            MomentKind::Video => c.play(o.x, o.y, 44.0, fade(WHITE, alpha)),
            _ => {
                c.circle(o.x - 6.0, o.y - 6.0, 34.0, fade(WHITE, alpha));
                c.circle(o.x - 6.0, o.y - 6.0, 24.0, fade(fill, alpha));
                c.stroke(o + vec2(18.0, 18.0), o + vec2(38.0, 38.0), 11.0, fade(WHITE, alpha));
            }
        }
        let name = match m.kind {
            MomentKind::Like => format!("@{}", m.what),
            MomentKind::Message => format!("to {}", m.what),
            MomentKind::Comment => format!("\u{201C}{}\u{201D}", m.what),
            _ => m.what.clone(),
        };
        let room = iw - 28.0;
        let mut size = 32.0;
        let fits = |size: f32| {
            let lines = c.wrap(&name, size, Slim, room);
            lines.len() <= 4 && lines.iter().all(|l| c.width(l, size, Slim) <= room)
        };
        while size > 14.0 && !fits(size) {
            size -= 2.0;
        }
        let mut lines = c.wrap(&name, size, Slim, room);
        lines.truncate(5);
        for (i, l) in lines.iter().enumerate() {
            c.text(l, at.x, at.y + 40.0 + i as f32 * size * 1.08, size, Slim, Center, fade(WHITE, alpha));
        }
    }

    /// Up to four big numbers, counting up.
    fn rows(&mut self, c: &Canvas, title: [&str; 2], rows: &[(u64, &str)], t: &Theme) -> Option<Act> {
        let age = self.age;
        c.reveal(title[0], L, 92.0, 36.0, Bold, Left, t, age - 0.1);
        c.reveal(title[1], L, 132.0, 36.0, Bold, Left, t, age - 0.18);
        for (i, (n, what)) in rows.iter().enumerate() {
            let a = age - 0.35 - i as f32 * 0.15;
            let y = 204.0 + i as f32 * 100.0;
            let size = c.fit(&commas(*n), Big, 300.0, 64.0);
            c.reveal(&commas((*n as f32 * expo(prog(a, 0.0, 1.4))).round() as u64), L, y, size, Big, Left, t, a);
            c.para(what, L, y + 36.0, 19.0, Bold, Left, 300.0, t.ink, a - 0.15);
        }
        None
    }

    fn kind(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let age = self.age;
        let flipped = self.pick.is_some();
        c.reveal(if flipped { "Your scroll type" } else { "One card left" }, L, 92.0, 34.0, Bold, Left, t, if flipped { self.pick_age } else { age - 0.1 });
        let (w, h) = (W - 2.0 * L, 400.0);
        let card = Rect::new(L, 120.0, w, h);
        let mut act = None;
        if ptr.tap && card.contains(ptr.p) && !flipped {
            self.choose(1);
            act = Some(Act::Kick);
        }
        approach(&mut self.a, if flipped { 1.0 } else { 0.0 }, 5.5, ptr.dt);
        let turn = (self.a * PI).cos();
        let rise = pop(prog(age, 0.2, 0.9));
        let lift = (self.a * PI).sin() * 14.0;
        let hover = if flipped { 0.0 } else { (c.time * 2.2).sin() * 5.0 };
        let cw = w * turn.abs() + lift * 0.5;
        let y = 120.0 + (1.0 - rise) * 500.0 - lift + hover;
        let x = W / 2.0 - cw / 2.0 + c.lean.x * 4.0;
        let front = turn < 0.0;
        // The card's own misregistration.
        let d = vec2(5.0, 4.0) + c.lean * 4.0;
        match c.platform {
            Platform::TikTok => {
                c.rrect(x - d.x, y - d.y, cw, h, 22.0, WHITE);
                c.rrect(x + d.x, y + d.y, cw, h, 22.0, RED);
            }
            Platform::Instagram => c.rrect(x - 5.0, y - 5.0, cw + 10.0, h + 10.0, 27.0, WHITE),
            Platform::YouTube => {}
        }
        c.rrect(x, y, cw, h, 22.0, if c.platform == Platform::YouTube { YT_RED } else { BLACK });
        let vis = prog(turn.abs(), 0.8, 0.2);
        let white = Theme { bg: if c.platform == Platform::YouTube { YT_RED } else { BLACK }, ink: WHITE, ghosts: [CYAN, RED], ..*t };
        if !front {
            let m = vec2(W / 2.0 + c.lean.x * 4.0, y + h / 2.0);
            if c.platform == Platform::TikTok {
                c.text("?", m.x - 6.0, m.y + 62.0, 190.0, Big, Center, fade(CYAN, vis));
                c.text("?", m.x + 6.0, m.y + 70.0, 190.0, Big, Center, fade(RED, vis));
            }
            if c.platform == Platform::Instagram && vis > 0.0 {
                c.ring(m.x, m.y, 112.0, 10.0, &GRAM, c.time * 0.6);
            }
            c.text("?", m.x, m.y + 66.0, if c.platform == Platform::Instagram { 150.0 } else { 190.0 }, Big, Center, fade(WHITE, vis));
            c.text("Tap to flip", m.x, y + h - 34.0, 18.0, Bold, Center, fade(WHITE, vis));
            return act;
        }
        let [one, two] = s.kind.name(s.platform);
        let a = self.pick_age - 0.35;
        let x = L + 24.0;
        let size = c.fit(one, Big, w - 48.0, 90.0).min(c.fit(two, Big, w - 48.0, 90.0));
        c.reveal(one, x, y + 34.0 + size * 0.8, size, Big, Left, &white, a);
        c.reveal(two, x, y + 34.0 + size * 1.78, size, Big, Left, &white, a - 0.1);
        self.emblem(c, s.kind, vec2(W / 2.0, y + 252.0), a - 0.2);
        c.para(&reason(s), x, y + h - 58.0, 18.0, Bold, Left, w - 48.0, WHITE, a - 0.5);
        act
    }

    /// Where each favourite sits. Instagram: a cluster of avatars. YouTube: a list.
    fn creator_at(&self, p: Vec2, s: &Stats) -> Option<usize> {
        let n = s.top_creators.len();
        if s.platform == Platform::YouTube {
            let i = ((p.y - ROWS_Y) / ROW_H).floor();
            return ((0.0..n.min(5) as f32).contains(&i) && (L..W - 60.0).contains(&p.x)).then_some(i as usize);
        }
        (0..n.min(7)).find(|&i| p.distance(AVATARS[i].0) < AVATARS[i].1 + 4.0)
    }

    fn creators(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, t: &Theme) -> Option<Act> {
        let age = self.age;
        let hover = if ptr.over { self.creator_at(ptr.p, s) } else { None };
        if ptr.tap && let Some(i) = hover {
            self.choose(i);
        }
        let all = if c.platform == Platform::YouTube { s.total } else { s.likes };
        let share = |n: u32| {
            let p = 100.0 * n as f32 / all.max(1) as f32;
            if p < 1.0 { "under 1%".to_string() } else { format!("{p:.0}%") }
        };
        if c.platform == Platform::YouTube {
            c.reveal("The channels", L, 80.0, 34.0, Big, Left, t, age - 0.1);
            c.reveal("you came back to", L, 116.0, 34.0, Big, Left, t, age - 0.25);
            let max = s.top_creators[0].1 as f32;
            for (i, (name, n)) in s.top_creators.iter().take(5).enumerate() {
                let a = age - 0.4 - i as f32 * 0.11;
                let k = expo(prog(a, 0.0, 0.7));
                let y = ROWS_Y + i as f32 * ROW_H;
                let x = L - (1.0 - k) * 80.0;
                let grow = if hover == Some(i) { 2.0 } else { 0.0 };
                // A thumbnail, watched as far as its share of the top channel's.
                let (tw, th) = (124.0, 70.0);
                let tint = hex([0x7A0019, 0x1F3A5F, 0x2F5D3A, 0x5B3A1F, 0x45305E][i]);
                c.rrect(x - grow, y - grow, tw + 2.0 * grow, th + 2.0 * grow, 10.0, fade(tint, k));
                let letter = name.chars().next().unwrap_or(' ').to_uppercase().to_string();
                c.text(&letter, x + tw / 2.0, y + 50.0, 46.0, Big, Center, fade(WHITE, 0.92 * k));
                let bar = expo(prog(a, 0.3, 1.2)) * *n as f32 / max;
                c.rrect(x + 6.0, y + th - 8.0, tw - 12.0, 4.0, 2.0, fade(WHITE, 0.35 * k));
                c.rrect(x + 6.0, y + th - 8.0, (tw - 12.0) * bar, 4.0, 2.0, fade(YT_RED, k));
                let tx = x + tw + 14.0;
                c.text(name, tx, y + 32.0, c.fit(name, Slim, 190.0, 25.0), Slim, Left, fade(t.ink, k));
                let note = if self.pick == Some(i) { format!("{} of everything", share(*n)) } else { plural(*n as usize, "video") };
                c.text(&note, tx, y + 54.0, 15.0, Bold, Left, fade(if self.pick == Some(i) { YT_RED } else { hex(0x606060) }, k));
            }
            return None;
        }
        c.reveal("Your hearts", L, 100.0, 36.0, Big, Left, t, age - 0.1);
        c.reveal("went to", L, 138.0, 36.0, Big, Left, t, age - 0.2);
        let sel = self.pick.unwrap_or(0);
        for (i, (name, _)) in s.top_creators.iter().take(7).enumerate().rev() {
            let (o, r) = AVATARS[i];
            let k = pop(prog(age, 0.3 + i as f32 * 0.09, 0.9));
            let bob = vec2((c.time * 0.7 + i as f32 * 1.9).sin(), (c.time * 0.9 + i as f32 * 2.3).cos()) * 3.0 + c.lean * (r * 0.07);
            let on = i == sel;
            let r = (r + if on { 4.0 } else { 0.0 } + if hover == Some(i) { 2.0 } else { 0.0 }) * k;
            let p = o + bob;
            // Tapped rings spin up, like a story loading.
            let spin = c.time * 0.5 + if on { 8.0 * expo(prog(self.pick_age, 0.0, 1.2)) } else { 0.0 };
            c.ring(p.x, p.y, r, r * 0.09 + 1.5, &GRAM, spin);
            c.circle(p.x, p.y, r * 0.83, if on { WHITE } else { hex(0x26182E) });
            let letter = name.chars().next().unwrap_or(' ').to_uppercase().to_string();
            c.text_scaled(&letter, p.x, p.y + r * 0.30, AVATARS[i].1 * 0.84, Big, Center, if on { BLACK } else { WHITE }, k.max(0.0));
        }
        let (name, n) = &s.top_creators[sel];
        let a = if self.pick.is_some() { self.pick_age } else { age - 1.1 };
        let at = format!("@{name}");
        c.reveal(&at, L, 516.0, c.fit(&at, Big, 300.0, 32.0), Big, Left, t, a);
        let line = format!("{}, {} of all you gave.", plural(*n as usize, "like"), share(*n));
        c.para(&line, L, 544.0, 18.0, Bold, Left, 300.0, WHITE, a - 0.1);
        None
    }

    fn rewatch(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let Some((title, by, n)) = &s.rewatch else { return None };
        let age = self.age;
        c.reveal("You couldn't stop replaying", L, 92.0, c.fit("You couldn't stop replaying", Bold, 342.0, 30.0), Bold, Left, t, age - 0.1);
        // The player: the bar loops once per second while the counter climbs.
        let k = expo(prog(age, 0.3, 0.8));
        let (x, y, w, h) = (L, 116.0 + (1.0 - k) * 40.0, W - 2.0 * L, 193.0);
        c.rrect(x, y, w, h, 14.0, fade(hex(0x2A2A2A), k));
        let plays = (*n as f32 * smooth(prog(age, 0.9, 2.2))).round().max(1.0) as u64;
        let count = format!("{plays}x");
        c.text(&count, x + w / 2.0, y + 130.0, 110.0, Big, Center, fade(WHITE, k));
        let loops = if age < 3.1 { (age * 2.4).fract() } else { smooth(prog(age, 3.1, 0.5)) };
        c.rrect(x + 12.0, y + h - 16.0, w - 24.0, 5.0, 2.5, fade(WHITE, 0.3 * k));
        c.rrect(x + 12.0, y + h - 16.0, (w - 24.0) * loops, 5.0, 2.5, fade(YT_RED, k));
        c.circle(x + 12.0 + (w - 24.0) * loops, y + h - 13.5, 7.0, fade(YT_RED, k));
        let mut size = 34.0;
        while size > 18.0 && c.wrap(title, size, Big, 330.0).len() > 3 {
            size -= 2.0;
        }
        let mut lines = c.wrap(title, size, Big, 330.0);
        lines.truncate(4);
        let y = 330.0 + size;
        for (i, l) in lines.iter().enumerate() {
            c.reveal(l, L, y + i as f32 * size * 1.12, size, Big, Left, t, age - 0.8 - i as f32 * 0.15);
        }
        let y = y + (lines.len() as f32 - 1.0) * size * 1.12 + 36.0;
        c.para(&format!("by {by}"), L, y, 20.0, Bold, Left, 310.0, hex(0xAAAAAA), age - 1.4);
        None
    }

    fn songs(&mut self, c: &Canvas, s: &Stats, t: &Theme) -> Option<Act> {
        let age = self.age;
        c.reveal("And on repeat", L, 92.0, 38.0, Big, Left, t, age - 0.1);
        c.para(&format!("{} in all.", plural(s.songs, "song play")), L, 122.0, 18.0, Bold, Left, 330.0, t.ink, age - 0.4);
        for (i, (song, artist, n)) in s.top_songs.iter().enumerate() {
            let a = age - 0.5 - i as f32 * 0.12;
            let k = expo(prog(a, 0.0, 0.7));
            let y = 152.0 + i as f32 * 76.0 + (1.0 - k) * 20.0;
            // Equaliser in place of cover art; livelier for more plays.
            let drive = *n as f32 / s.top_songs[0].2 as f32;
            c.rrect(L, y, 58.0, 58.0, 10.0, fade(WHITE, k));
            for j in 0..4 {
                let beat = (c.time * (4.0 + j as f32 * 1.3) + i as f32 * 1.7 + j as f32).sin() * 0.5 + 0.5;
                let h = 8.0 + 30.0 * drive * beat;
                let bx = L + 14.0 + j as f32 * 10.0;
                c.rrect(bx, y + 46.0 - h, 6.0, h, 3.0, fade(YT_RED, k));
            }
            c.text(song, L + 74.0, y + 27.0, c.fit(song, Slim, 210.0, 26.0), Slim, Left, fade(t.ink, k));
            c.text(artist, L + 74.0, y + 48.0, c.fit(artist, Bold, 210.0, 15.0), Bold, Left, fade(t.ink, k));
            c.text(&format!("{n}"), W - L - 6.0, y + 37.0, 24.0, Big, Right, fade(t.ink, k));
        }
        None
    }

    /// A small moving drawing of the habit itself.
    fn emblem(&self, c: &Canvas, kind: Kind, o: Vec2, age: f32) {
        let k = pop(prog(age, 0.0, 0.9));
        let t = c.time;
        // Two accents and the card they sit on.
        let (one, two, card) = match c.platform {
            Platform::TikTok => (CYAN, RED, BLACK),
            Platform::Instagram => (hex(0xFFC93C), hex(0xE0337A), BLACK),
            Platform::YouTube => (WHITE, YT_INK, YT_RED),
        };
        match kind {
            Kind::Night => {
                c.circle(o.x, o.y, 46.0 * k, one);
                c.circle(o.x + 20.0 + 3.0 * (t * 0.8).sin(), o.y - 10.0, 40.0 * k, card);
                for (i, (x, y)) in [(62.0, -30.0), (84.0, 14.0), (40.0, 34.0)].iter().enumerate() {
                    c.circle(o.x + x, o.y + y, (2.5 + (t * 2.0 + i as f32 * 2.0).sin()) * k, WHITE);
                }
            }
            Kind::Rabbit => {
                for i in 0..7 {
                    let f = ((i as f32 + t * 0.7) % 7.0) / 7.0;
                    let r = 62.0 * (1.0 - f).powf(1.3) * k;
                    c.circle(o.x + f * 14.0, o.y + f * 6.0, r, [one, card, two, card, WHITE, card, one][6 - i]);
                }
            }
            Kind::Liker => {
                for i in 0..5 {
                    let f = (t * 0.35 + i as f32 / 5.0).fract();
                    let x = o.x + (i as f32 - 2.0) * 48.0 + (f * 6.0 + i as f32).sin() * 8.0;
                    c.heart(x, o.y + 50.0 - f * 100.0, 22.0 * k * (f * PI).sin(), 0.0, if i % 2 == 0 { two } else { one });
                }
            }
            Kind::Lurker => {
                let blink = if (t * 0.45).fract() > 0.95 { 0.12 } else { 1.0 };
                for (sx, look) in [(-46.0, one), (46.0, two)] {
                    let h = 60.0 * k * blink;
                    c.rrect(o.x + sx - 34.0, o.y - h / 2.0, 68.0, h, 34.0, WHITE);
                    if blink == 1.0 {
                        let at = c.lean * vec2(13.0, 9.0);
                        c.circle(o.x + sx + at.x, o.y + at.y, 17.0 * k, look);
                        c.circle(o.x + sx + at.x, o.y + at.y, 9.0 * k, card);
                    }
                }
            }
            Kind::Courier => {
                for i in 0..3 {
                    let f = (t * 0.5 + i as f32 / 3.0).fract();
                    let x = o.x - 130.0 + f * 260.0;
                    let y = o.y - (f * PI).sin() * 40.0 + 18.0;
                    let col = fade([one, WHITE, two][i], (f * PI).sin() * 2.0 * k);
                    c.rrect(x - 24.0, y - 15.0, 48.0, 30.0, 14.0, col);
                    c.rrect(x + 10.0, y, 14.0, 15.0, 3.0, col);
                }
            }
            Kind::Poster => {
                // A spotlight that follows the pointer.
                c.circle(o.x + c.lean.x * 40.0, o.y, 58.0 * k, one);
                c.circle(o.x + c.lean.x * 40.0, o.y - 12.0, 17.0 * k, card);
                c.rrect(o.x + c.lean.x * 40.0 - 27.0 * k, o.y + 10.0, 54.0 * k, 34.0 * k, 17.0, card);
            }
            Kind::Superfan => {
                for i in 0..5 {
                    let wave = (t * 3.0 + i as f32 * 0.9).sin() * 12.0;
                    c.thumb(o.x + (i as f32 - 2.0) * 56.0, o.y + wave, 22.0 * k, [one, two, WHITE][i % 3]);
                }
            }
            Kind::Surfer => {
                for i in 0..4 {
                    let f = (t * 0.22 + i as f32 / 4.0).fract();
                    let x = o.x - 190.0 + f * 380.0;
                    let a = ((f * PI).sin() * 2.4 - 0.5).clamp(0.0, 1.0) * k;
                    c.rrect(x - 40.0, o.y - 26.0, 80.0, 50.0, 8.0, fade([one, two][i % 2], a));
                    c.play(x, o.y - 1.0, 11.0, fade(card, a));
                }
            }
            Kind::Regular => {
                for i in 0..7 {
                    let h = 34.0 + 22.0 * (t * 1.6 + i as f32 * 0.8).sin();
                    let x = o.x + (i as f32 - 3.0) * 34.0;
                    c.stroke(vec2(x, o.y + 48.0), vec2(x, o.y + 47.0 - h * k), 20.0, [one, WHITE, two][i % 3]);
                }
            }
        }
    }

    fn summary(&mut self, c: &Canvas, s: &Stats, ptr: Pointer, clean: bool) -> Option<Act> {
        let age = self.age;
        let k = pop(prog(age, 0.05, 1.0));
        let y0 = 64.0 + (1.0 - k) * 420.0;
        let (x, w) = (L, W - 2.0 * L);
        c.rrect(x, y0, w, 506.0, 22.0, WHITE);
        let x = x + 22.0;
        let paper = Theme { bg: WHITE, ink: BLACK, ghosts: [CYAN, RED], ..self.theme() };
        let title = s.period.label();
        let size = c.fit(&title, Big, w - 44.0, 120.0);
        let d = vec2(3.5, 2.5) + c.lean * 4.0;
        let y = y0 + 26.0 + size * 0.74;
        match c.platform {
            Platform::TikTok => {
                c.text(&title, x - 2.0 - d.x, y - d.y, size, Big, Left, CYAN);
                c.text(&title, x - 2.0 + d.x, y + d.y, size, Big, Left, RED);
                c.text(&title, x - 2.0, y, size, Big, Left, BLACK);
            }
            Platform::Instagram => {
                let (mut cx, n) = (x - 2.0, title.chars().count().max(2) as f32 - 1.0);
                for (i, ch) in title.chars().enumerate() {
                    let drift = 0.06 * (c.time * 0.8 + i as f32).sin();
                    let ink = ramp(&[hex(0xF0561D), hex(0xD62976), hex(0x8A2FC0)], i as f32 / n + drift);
                    c.text(&ch.to_string(), cx, y, size, Big, Left, ink);
                    cx += c.width(&ch.to_string(), size, Big);
                }
            }
            Platform::YouTube => {
                c.text(&title, x - 2.0, y, size, Big, Left, YT_INK);
                let full = w - 44.0;
                c.rrect(x, y + 9.0, full, 4.0, 2.0, hex(0xDDDDDD));
                c.rrect(x, y + 9.0, full * smooth(prog(age, 0.4, 2.4)), 4.0, 2.0, YT_RED);
            }
        }
        let site = s.platform.name();
        let who = if s.name.is_empty() { format!("on {site}") } else { format!("@{} on {site}", s.name) };
        c.text(&who, x, y + 30.0, c.fit(&who, Bold, w - 44.0, 19.0), Bold, Left, BLACK);

        let mut rows: Vec<(&str, String)> = vec![];
        let gram = s.platform == Platform::Instagram;
        if s.total > 0 {
            rows.push((if gram { "Moments" } else { "Videos watched" }, commas(s.total as u64)));
            if s.seconds > 3600 {
                rows.push(("Hours, roughly", hours_text(s.est_hours())));
            }
            rows.push(("Favourite hour", hour_name(s.peak_hour())));
            rows.push(("Favourite day", DAYS[s.peak_weekday()].into()));
        }
        if s.binge_seconds() >= 600 {
            rows.push(("Longest sitting", human(s.binge_seconds())));
        }
        if let (Platform::YouTube, Some(top)) = (s.platform, s.top_creators.first()) {
            rows.push(("Top channel", top.0.clone()));
        }
        if s.likes > 0 {
            rows.push(("Likes given", commas(s.likes as u64)));
        }
        if s.sent > 0 && gram {
            rows.push(("Messages sent", commas(s.sent as u64)));
        }
        if s.total >= 50 {
            rows.push(("Scroll type", s.kind.name(s.platform).join(" ")));
        }
        // Fills a thin card with whatever else there is, leaving out zeros that
        // might only mean the export doesn't go back that far.
        let tt = s.platform == Platform::TikTok;
        let more = [
            ("Comments", s.comments as u64),
            ("Searches", s.searches as u64),
            ("Messages sent", if gram { 0 } else { s.sent as u64 }),
            (if tt { "Videos posted" } else { "Videos uploaded" }, if gram { 0 } else { s.posts as u64 }),
            ("Videos saved", if tt { s.extra(Extra::Saved) } else { 0 }),
        ];
        for (label, n) in more {
            if rows.len() < 4 && n > 0 {
                rows.push((label, commas(n)));
            }
        }
        let top = y + 74.0;
        let pitch = ((y0 + 506.0 - top) / rows.len() as f32).min(52.0);
        for (i, (label, value)) in rows.iter().enumerate() {
            let a = age - 0.5 - i as f32 * 0.08;
            let yy = top + i as f32 * pitch;
            c.text(label, x, yy, 16.0, Bold, Left, fade(hex(0x55585F), prog(a, 0.0, 0.3)));
            c.reveal(value, x + w - 44.0, yy + 1.0, c.fit(value, Slim, 170.0, 28.0), Slim, Right, &paper, a);
        }
        if clean {
            return None;
        }
        let mut act = None;
        let k = prog(age, 1.2, 0.4);
        for (i, name) in ["Share image", "Watch again"].iter().enumerate() {
            let bw = (w - 10.0) / 2.0;
            let r = Rect::new(L + i as f32 * (bw + 10.0), 586.0, bw, 50.0);
            let hot = ptr.over && r.contains(ptr.p);
            let (fill, ink) = if i == 0 { (accent(c.platform), WHITE) } else { (hex(0x2B2B31), WHITE) };
            // A dark edge keeps the buttons readable where the liquid passes behind.
            let edge = if c.platform == Platform::Instagram { WHITE } else { BLACK };
            c.rrect(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, 13.0, fade(edge, k));
            c.rrect(r.x, r.y, r.w, r.h, 10.0, fade(if hot { mix(fill, WHITE, 0.18) } else { fill }, k));
            c.text(name, r.x + r.w / 2.0, r.y + 31.0, 18.0, Bold, Center, fade(ink, k));
            if hot && ptr.tap {
                act = Some(if i == 0 { Act::Share } else { Act::Replay });
            }
        }
        act
    }
}

const DIAL: Vec2 = vec2(195.0, 344.0);
const GUESS_Y: f32 = 230.0;
const FAKE_Y: f32 = 190.0;
const FAKE_PITCH: f32 = 112.0;
const GUESS_PITCH: f32 = 92.0;
/// Top and bottom of the sitting timeline.
const TRACK: (f32, f32) = (250.0, 486.0);
const GRID_Y: f32 = 124.0;
const ROW: f32 = 28.0;
const CHIP_Y: f32 = 560.0;
const ROWS_Y: f32 = 140.0;
const ROW_H: f32 = 82.0;
/// Centre and radius of each favourite's avatar, biggest first.
const AVATARS: [(Vec2, f32); 7] = [
    (vec2(150.0, 262.0), 74.0),
    (vec2(278.0, 214.0), 48.0),
    (vec2(270.0, 330.0), 52.0),
    (vec2(70.0, 388.0), 42.0),
    (vec2(176.0, 400.0), 40.0),
    (vec2(336.0, 412.0), 34.0),
    (vec2(258.0, 432.0), 28.0),
];

fn reason(s: &Stats) -> String {
    let top = || s.top_creators.first().map_or("", |c| c.0.as_str());
    match s.kind {
        Kind::Night => format!("{:.0}% of your {}s came between midnight and 5 am.", s.night_share() * 100.0, unit(s.platform)),
        Kind::Rabbit => format!("You once went {} without stopping.", human(s.binge_seconds())),
        Kind::Liker if s.platform == Platform::Instagram => format!("{} out of {} moments were likes.", commas(s.likes as u64), commas(s.total as u64)),
        Kind::Liker if one_in(s) < 2 => "You liked nearly every video you watched.".into(),
        Kind::Liker => format!("You liked one in every {} videos.", one_in(s)),
        Kind::Lurker => format!(
            "{}, only {} likes, comments and shares.",
            plural(s.total, "video"),
            commas((s.likes + s.comments + s.shares) as u64)
        ),
        Kind::Courier if s.platform == Platform::Instagram => format!("You sent {}. The feed came second.", plural(s.sent, "message")),
        Kind::Courier => format!("You sent {} messages and shares.", commas((s.sent + s.shares) as u64)),
        Kind::Poster => format!("{} posts and stories. Someone has to make the feed.", commas((s.posts + s.stories) as u64)),
        Kind::Superfan => format!("{:.0}% of your videos came from {}.", s.top_share() * 100.0, top()),
        Kind::Surfer => format!("You watched {} different channels.", commas(s.creators as u64)),
        Kind::Regular => format!("You showed up on {}, about {} each time.", plural(s.active_days, "day"), plural(s.per_day(), unit(s.platform))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bingo_lines_and_fakes_hold_up() {
        let mut card = [("", false); 9];
        for i in [0, 4, 8, 2] {
            card[i].1 = true;
        }
        assert_eq!(bingo_lines(&card), [[0, 4, 8]]);
        card[6].1 = true;
        assert_eq!(bingo_lines(&card).len(), 2);

        // Busiest on Fridays at 9 pm, with one quiet Monday morning.
        let mut d = crate::data::Dataset::new(Platform::TikTok);
        let day = |m, dd, h| chrono::NaiveDate::from_ymd_opt(2026, m, dd).unwrap().and_hms_opt(h, 0, 0).unwrap();
        for week in 0..20 {
            let friday = chrono::NaiveDate::from_ymd_opt(2026, 1, 2).unwrap() + chrono::Duration::weeks(week);
            for i in 0..5 + week as u32 {
                d.watches.push(friday.and_hms_opt(21, i, 0).unwrap());
            }
        }
        d.watches.push(day(3, 2, 8));
        d.watches.sort();
        d.activity = d.watches.clone();
        let s = Stats::new(&d, Period::Year(2026));
        let truth = ["Friday is your busiest day of the week.", "You're watching most around 9 pm.", "Your biggest day was 15 May."];
        let mut fakes = std::collections::HashSet::new();
        for seed in 0..60 {
            let (lines, fake) = facts(&s, seed).unwrap();
            for (i, l) in lines.iter().enumerate() {
                assert_eq!(truth.contains(&l.as_str()), i != fake, "{seed}: {l}");
            }
            fakes.insert(fake);
        }
        assert_eq!(fakes.len(), 3, "the fake moves around");
        assert_eq!(bingo(&s).iter().filter(|x| x.1).count(), 1, "only the free square");
    }

    #[test]
    fn guesses_offer_the_answer_and_two_others() {
        for n in 3..=7 {
            for seed in 0..200 {
                let o = guess_options(n, seed);
                assert!(o.contains(&0) && o.iter().all(|&i| i < n.min(5)), "{n} {seed} {o:?}");
                assert!(o[0] != o[1] && o[1] != o[2] && o[0] != o[2]);
            }
        }
        let first: std::collections::HashSet<_> = (0..50).map(|s| guess_options(5, s)[0]).collect();
        assert!(first.len() >= 3, "the answer moves around");
        assert_eq!([change(140, 100), change(88, 100), change(100, 100), change(500, 100)], ["+40%", "\u{2013}12%", "the same", "×5"]);
    }

    #[test]
    fn plans_fit_the_hours_and_mix_things_up() {
        assert!(plan(8.0, 0).is_none());
        let mut seen = std::collections::HashSet::new();
        for h in [16.0, 20.0, 33.0, 40.0, 97.0, 527.0, 540.0, 1380.0, 9000.0, 40_000.0] {
            for seed in 0..50 {
                let set = plan(h, seed).unwrap_or_else(|| panic!("{h} {seed}"));
                assert!((2..=4).contains(&set.len()));
                let left = h - set.iter().map(|&(i, n)| SKILLS[i].0 * n as f32).sum::<f32>();
                assert!((SPARE.0..=SPARE.1).contains(&left), "{h} {seed} {left}");
                assert!(set.iter().all(|&(i, n)| n == 1 || AGAIN.contains(&SKILLS[i].1)));
                let mut g: Vec<_> = set.iter().map(|&(i, _)| SKILLS[i].2).collect();
                g.sort();
                g.dedup();
                assert_eq!(g.len(), set.len());
                if h == 527.0 {
                    seen.insert(set);
                }
            }
        }
        // Different shows get different mixes.
        assert!(seen.len() >= 10);
        assert_eq!(book(1_000), None);
        // Someone who watches but never posts, comments or messages.
        let mut d = crate::data::Dataset::new(Platform::TikTok);
        d.watches = (0..400).map(|i| chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap().and_hms_opt(20, 0, 0).unwrap() + chrono::Duration::minutes(i * 97)).collect();
        d.activity = d.watches.clone();
        let s = Stats::new(&d, Period::Year(2026));
        let pages: Vec<_> = build(&s).iter().map(|p| p.slide).collect();
        assert!(!pages.contains(&Slide::Posts) && !pages.contains(&Slide::Firsts) && !pages.contains(&Slide::Extras));
        assert!(pages.contains(&Slide::BigDay) && pages.contains(&Slide::Summary));
        assert_eq!(book(30_182), Some(("Animal Farm", 1)));
        assert_eq!(book(6_145), Some(("The Cat in the Hat", 3)));
        assert_eq!(wait_text(29), "29 seconds");
        assert_eq!(wait_text(600), "10 minutes");
        assert_eq!(wait_text(5400), "1.5 hours");
        assert_eq!(wait_text(7200), "2 hours");
    }
}
