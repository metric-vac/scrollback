//! Turns a [`Dataset`] into the numbers the slides show.

use crate::data::{Dataset, Extra, Picture, Platform, View};
use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};
use std::collections::{BTreeMap, HashMap, HashSet};

/// How watching is pieced together from start times. Two watches further apart
/// than `gap` belong to different sittings; the end of a sitting's last video is
/// never recorded, so it's assumed to run `last`. Seconds.
pub struct Pace {
    pub gap: i64,
    pub last: i64,
}

impl Pace {
    pub fn of(p: Platform) -> Pace {
        match p {
            // A long video looks just like a long pause, so YouTube gets more slack.
            Platform::YouTube => Pace { gap: 30 * 60, last: 4 * 60 },
            _ => Pace { gap: 5 * 60, last: 15 },
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Period {
    Year(i32),
    AllTime,
}

impl Period {
    fn has(self, d: &NaiveDateTime) -> bool {
        matches!(self, Period::AllTime) || self == Period::Year(d.year())
    }
    pub fn label(self) -> String {
        match self {
            Period::Year(y) => y.to_string(),
            Period::AllTime => "All time".into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MomentKind {
    /// A post or story. `Moment::what` is its path in the export.
    Picture,
    Like,
    Message,
    Video,
    Search,
    Comment,
}

/// One dated thing on the page of firsts.
pub struct Moment {
    pub title: String,
    pub at: NaiveDateTime,
    pub what: String,
    pub kind: MomentKind,
}

/// The earliest of each kind of thing in `period`, and the latest story.
fn firsts(d: &Dataset, period: Period) -> Vec<Moment> {
    let first = |thing: &str| match period {
        Period::Year(y) => format!("First {thing} of {y}"),
        Period::AllTime => format!("Your first {thing}"),
    };
    let mut out: Vec<Moment> = vec![];
    let mut add = |title: String, kind, found: Option<(NaiveDateTime, String)>| {
        if let Some((at, what)) = found && (kind == MomentKind::Picture || !what.is_empty()) {
            out.push(Moment { title, at, what, kind });
        }
    };
    // Skips entries with nothing printable, such as a comment that was only a sticker.
    let text = |v: &[(NaiveDateTime, String)]| v.iter().filter(|x| period.has(&x.0)).map(|x| (x.0, printable(&x.1))).find(|x| !x.1.is_empty());
    let sent = || d.chats.iter().flat_map(|c| c.messages.iter().filter(|m| m.1 && period.has(&m.0)).map(|m| (m.0, &c.with))).min();
    match d.platform {
        Platform::Instagram => {
            let shown = |story| d.pictures.iter().filter(move |p| p.story == story && period.has(&p.at)).map(|p| (p.at, p.path.clone()));
            add(first("story"), MomentKind::Picture, shown(true).next());
            add(first("post"), MomentKind::Picture, shown(false).next());
            add(first("like"), MomentKind::Like, text(&d.likes));
            add(first("message"), MomentKind::Message, sent().map(|(at, with)| (at, printable(with))));
            let last = match period {
                Period::Year(y) => format!("Latest story of {y}"),
                Period::AllTime => "Your latest story".into(),
            };
            add(last, MomentKind::Picture, shown(true).skip(1).last());
        }
        Platform::YouTube => {
            let video = d.views.iter().find(|v| period.has(&v.at)).map(|v| (v.at, printable(&v.title)));
            add(first("video"), MomentKind::Video, video);
            add(first("search"), MomentKind::Search, text(&d.searches));
        }
        Platform::TikTok => {
            add(first("comment"), MomentKind::Comment, text(&d.comments));
            add(first("message"), MomentKind::Message, sent().map(|(at, with)| (at, printable(with))));
            add(first("search"), MomentKind::Search, text(&d.searches));
        }
    }
    out
}

/// The viewer's standout habit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Night,
    Rabbit,
    Liker,
    Lurker,
    Courier,
    Poster,
    Superfan,
    Surfer,
    Regular,
}

impl Kind {
    pub fn name(self, p: Platform) -> [&'static str; 2] {
        match self {
            Kind::Night => ["Night", "shift"],
            Kind::Rabbit => ["Rabbit", "holer"],
            Kind::Liker => ["Heart", "thrower"],
            Kind::Lurker => ["Silent", "watcher"],
            Kind::Courier if p == Platform::Instagram => ["Inbox", "regular"],
            Kind::Courier => ["Link", "dealer"],
            Kind::Poster => ["Main", "character"],
            Kind::Superfan => ["Super", "fan"],
            Kind::Surfer => ["Channel", "surfer"],
            Kind::Regular => ["Daily", "regular"],
        }
    }
}

pub struct Stats {
    pub platform: Platform,
    pub name: String,
    pub period: Period,
    /// Videos watched, or Instagram activity of every kind.
    pub total: usize,
    pub active_days: usize,
    /// Days between the first and last watch, inclusive.
    pub span_days: i64,
    pub seconds: i64,
    pub hours: [u32; 24],
    /// Monday first.
    pub weekdays: [u32; 7],
    /// Videos per (month0, day0); all-time views add the years together.
    pub calendar: [[u32; 31]; 12],
    pub streak: usize,
    /// Every watch in the longest sitting.
    pub binge: Vec<NaiveDateTime>,
    pub likes: usize,
    /// Channels watched or accounts liked most, and how many there were in all.
    pub top_creators: Vec<(String, u32)>,
    pub creators: usize,
    /// The video played most often, if any was played more than twice.
    pub rewatch: Option<(String, String, u32)>,
    pub songs: usize,
    /// (title, artist, plays)
    pub top_songs: Vec<(String, String, u32)>,
    pub stories: usize,
    pub searches: usize,
    pub top_searches: Vec<(String, u32)>,
    pub comments: usize,
    pub top_words: Vec<(String, u32)>,
    pub sent: usize,
    pub received: usize,
    pub top_chats: Vec<(String, u32)>,
    /// Words typed into messages the viewer sent.
    pub words: u64,
    /// One-to-one chats with enough conversations to tell: name, how many
    /// conversations the other person began, and how many there were.
    pub starters: Vec<(String, u32, u32)>,
    pub replies: Option<Replies>,
    pub biggest: Option<BigDay>,
    /// Every day with activity, in order.
    pub days: Vec<NaiveDate>,
    pub break_: Option<Break>,
    pub graveyard: Option<Graveyard>,
    /// This year next to the one before, when both are covered.
    pub vs: Option<VsYear>,
    pub shares: usize,
    pub posts: usize,
    pub post_likes: u64,
    pub followers: usize,
    pub following: usize,
    /// The viewer's own posts and stories, oldest first.
    pub pictures: Vec<Picture>,
    pub firsts: Vec<Moment>,
    /// Totals by [`Extra`].
    pub extras: [u64; Extra::COUNT],
    /// When TikTok's watch history begins, if this period has other things from
    /// well before it: TikTok only keeps the last few months of watching.
    pub watch_from: Option<NaiveDate>,
    pub kind: Kind,
}

/// The day with the most activity.
pub struct BigDay {
    pub date: NaiveDate,
    pub count: u32,
    /// Activity by hour of that day.
    pub hours: [u32; 24],
    pub first: NaiveDateTime,
    pub last: NaiveDateTime,
    /// Estimated watching that day, where watching is recorded.
    pub seconds: i64,
}

/// The longest run of days with no activity, between two days with some.
pub struct Break {
    /// The last active day before it and the day it ended.
    pub from: NaiveDate,
    pub back: NaiveDate,
    /// Activity on the day it ended.
    pub back_count: u32,
}

impl Break {
    pub fn days(&self) -> i64 {
        (self.back - self.from).num_days() - 1
    }
}

/// YouTube's Watch later, for videos added in the period.
pub struct Graveyard {
    pub saved: usize,
    /// Played at some point after being added.
    pub watched: usize,
    /// When the longest-waiting unwatched video was added.
    pub oldest: Option<NaiveDate>,
}

fn biggest(activity: &[NaiveDateTime], daily: &BTreeMap<NaiveDate, u32>, d: &Dataset) -> Option<BigDay> {
    // The latest of any tie.
    let (&date, &count) = daily.iter().max_by_key(|(day, n)| (**n, **day))?;
    let that: Vec<_> = activity.iter().copied().filter(|t| t.date() == date).collect();
    let mut hours = [0; 24];
    that.iter().for_each(|t| hours[t.hour() as usize] += 1);
    let watches: Vec<_> = d.watches.iter().copied().filter(|t| t.date() == date).collect();
    Some(BigDay { date, count, hours, first: *that.first()?, last: *that.last()?, seconds: sittings(&watches, &Pace::of(d.platform)).0 })
}

fn longest_break(daily: &BTreeMap<NaiveDate, u32>) -> Option<Break> {
    let days: Vec<_> = daily.iter().collect();
    let (a, b) = days.windows(2).map(|w| (w[0], w[1])).max_by_key(|(a, b)| ((*b.0 - *a.0).num_days(), *b.0))?;
    let br = Break { from: *a.0, back: *b.0, back_count: *b.1 };
    (br.days() >= 2).then_some(br)
}

fn graveyard(d: &Dataset, period: Period) -> Option<Graveyard> {
    let mut plays: HashMap<&str, Vec<NaiveDateTime>> = HashMap::new();
    for (t, id) in &d.played {
        plays.entry(id).or_default().push(*t);
    }
    let added: Vec<_> = d.watch_later.iter().filter(|w| period.has(&w.0)).collect();
    let seen = |w: &(NaiveDateTime, String)| plays.get(w.1.as_str()).is_some_and(|p| p.iter().any(|t| *t >= w.0));
    let watched = added.iter().filter(|w| seen(w)).count();
    let oldest = added.iter().find(|w| !seen(w)).map(|w| w.0.date());
    (added.len() >= 5).then_some(Graveyard { saved: added.len(), watched, oldest })
}

/// A year set against the one before it, over the same stretch of the
/// calendar, so an export made in June compares January to June with January
/// to June.
pub struct VsYear {
    pub last: i32,
    /// The last day counted in each year, if it isn't 31 December.
    pub until: Option<(u32, u32)>,
    /// What's counted, this year and last.
    pub rows: Vec<(&'static str, u64, u64)>,
    /// The number one this year and last, and what it's the number one of.
    pub top: Option<(&'static str, String, String)>,
}

fn vs_year(d: &Dataset, period: Period) -> Option<VsYear> {
    let Period::Year(y) = period else { return None };
    // Only the year the export ends in is cut short.
    let end = d.activity.iter().max()?.date();
    let until = if end.year() > y { (12, 31) } else { (end.month(), end.day()) };
    let within = |t: &NaiveDateTime, year: i32| t.year() == year && (t.month(), t.day()) <= until;
    // Each kind of thing only counts if its history reaches back before last
    // year began; TikTok, for one, keeps only a few months of watching.
    let start = NaiveDate::from_ymd_opt(y - 1, 1, 8)?.and_hms_opt(0, 0, 0)?;
    let pair = |v: Vec<NaiveDateTime>| -> Option<(Vec<NaiveDateTime>, Vec<NaiveDateTime>)> {
        if *v.iter().min()? > start {
            return None;
        }
        let pick = |year| v.iter().copied().filter(|t| within(t, year)).collect::<Vec<_>>();
        Some((pick(y), pick(y - 1)))
    };
    let days = |v: &[NaiveDateTime]| v.iter().map(|t| t.date()).collect::<HashSet<_>>().len();
    let (now, then) = pair(d.activity.clone())?;
    if days(&now) < 30 || days(&then) < 30 {
        return None;
    }
    let times = |v: &[(NaiveDateTime, String)]| v.iter().map(|x| x.0).collect::<Vec<_>>();
    let sent: Vec<_> = d.chats.iter().flat_map(|c| c.messages.iter().filter(|m| m.1).map(|m| m.0)).collect();
    let mut rows = vec![];
    type Pair = Option<(Vec<NaiveDateTime>, Vec<NaiveDateTime>)>;
    fn add(rows: &mut Vec<(&'static str, u64, u64)>, label: &'static str, v: Pair) {
        if let Some((a, b)) = v {
            rows.push((label, a.len() as u64, b.len() as u64));
        }
    }
    if d.platform == Platform::Instagram {
        add(&mut rows, "Moments", Some((now.clone(), then.clone())));
        add(&mut rows, "Likes given", pair(times(&d.likes)));
        add(&mut rows, "Messages sent", pair(sent));
        add(&mut rows, "Posts and stories", pair(d.posts.iter().map(|p| p.0).chain(d.stories.iter().copied()).collect()));
    } else {
        let watched = pair(d.watches.clone());
        if let Some((a, b)) = &watched {
            let pace = Pace::of(d.platform);
            let hours = |w: &[NaiveDateTime]| (sittings(w, &pace).0 as f64 / 3600.0).round() as u64;
            rows.push(("Videos watched", a.len() as u64, b.len() as u64));
            rows.push(("Hours watched", hours(a), hours(b)));
        }
        add(&mut rows, "Likes given", pair(times(&d.likes)));
        add(&mut rows, "Searches", pair(times(&d.searches)));
        add(&mut rows, "Comments", pair(times(&d.comments)));
        add(&mut rows, "Messages sent", pair(sent));
    }
    // A handful either way makes a silly percentage.
    rows.retain(|r| r.1 >= 10 && r.2 >= 10);
    rows.truncate(4);
    let best = |names: Vec<String>| top(names.into_iter(), 1).pop().map(|x| x.0);
    let top = match d.platform {
        Platform::YouTube => {
            let of = |year| best(d.views.iter().filter(|v| within(&v.at, year)).map(|v| printable(&v.by)).collect());
            pair(d.views.iter().map(|v| v.at).collect()).and(of(y).zip(of(y - 1))).map(|(a, b)| ("channel", a, b))
        }
        Platform::Instagram => {
            let of = |year| {
                let names = d.chats.iter().filter(|c| !c.group).flat_map(|c| c.messages.iter().filter(|m| within(&m.0, year)).map(|_| printable(&c.with)));
                best(names.collect())
            };
            let all: Vec<_> = d.chats.iter().flat_map(|c| c.messages.iter().map(|m| m.0)).collect();
            pair(all).and(of(y).zip(of(y - 1))).map(|(a, b)| ("chat", a, b))
        }
        Platform::TikTok => None,
    };
    (rows.len() >= 2).then_some(VsYear { last: y - 1, until: (until != (12, 31)).then_some(until), rows, top })
}

/// A new conversation starts after this long without a message. Seconds.
const QUIET: i64 = 6 * 3600;

/// Typical time to answer, in seconds: medians, so one reply sent the next
/// morning doesn't swamp a hundred sent within a minute.
pub struct Replies {
    pub you: i64,
    pub them: i64,
    /// Name, your median, theirs.
    pub chats: Vec<(String, i64, i64)>,
}

fn median(mut v: Vec<i64>) -> i64 {
    v.sort_unstable();
    v[v.len() / 2]
}

/// Who opens conversations and how fast each side answers, in the busiest
/// one-to-one chats.
fn conversations(d: &Dataset, period: Period) -> (Vec<(String, u32, u32)>, Option<Replies>) {
    let mut chats: Vec<(String, Vec<(NaiveDateTime, bool)>)> = d
        .chats
        .iter()
        .filter(|c| !c.group)
        .map(|c| {
            let mut m: Vec<_> = c.messages.iter().filter(|m| period.has(&m.0)).map(|m| (m.0, m.1)).collect();
            m.sort();
            (printable(&c.with), m)
        })
        .filter(|c| !c.0.is_empty() && c.1.len() >= 20)
        .collect();
    chats.sort_by_key(|c| std::cmp::Reverse(c.1.len()));
    let (mut starters, mut per_chat) = (vec![], vec![]);
    let (mut you, mut them) = (vec![], vec![]);
    for (name, m) in &chats {
        let (mut theirs, mut all) = (0, 0);
        let (mut a, mut b) = (vec![], vec![]);
        for (i, (t, mine)) in m.iter().enumerate() {
            let prev = i.checked_sub(1).map(|j| m[j]);
            match prev {
                Some((p, _)) if (*t - p).num_seconds() < QUIET => {}
                _ => {
                    all += 1;
                    theirs += !mine as u32;
                    continue;
                }
            }
            let (p, was_mine) = prev.unwrap();
            if was_mine != *mine {
                (if *mine { &mut a } else { &mut b }).push((*t - p).num_seconds());
            }
        }
        if all >= 6 && starters.len() < 4 {
            starters.push((name.clone(), theirs, all));
        }
        if a.len() >= 10 && b.len() >= 10 && per_chat.len() < 4 {
            per_chat.push((name.clone(), median(a.clone()), median(b.clone())));
        }
        you.extend(a);
        them.extend(b);
    }
    let replies = (you.len() >= 20 && them.len() >= 20 && per_chat.len() >= 2).then(|| Replies { you: median(you), them: median(them), chats: per_chat });
    (starters, replies)
}

fn watch_from(d: &Dataset, period: Period) -> Option<NaiveDate> {
    let start = *d.watches.first().filter(|_| d.platform == Platform::TikTok)?;
    let early = |t: &NaiveDateTime| period.has(t) && (start - *t).num_days() > 7;
    let texts = d.searches.iter().chain(&d.comments).map(|x| &x.0);
    let msgs = d.chats.iter().flat_map(|c| c.messages.iter().map(|m| &m.0));
    let rest = d.posts.iter().map(|p| &p.0).chain(d.likes.iter().map(|l| &l.0)).chain(d.extras.iter().map(|e| &e.0));
    let mut all = texts.chain(msgs).chain(rest).chain(&d.followers).chain(&d.following);
    all.any(early).then(|| start.date())
}

/// Years worth offering, oldest first, and the one to open on: the latest year
/// that isn't just a sliver of data (an export made on 2 January, say).
pub fn years(d: &Dataset) -> (Vec<i32>, Period) {
    let mut n: BTreeMap<i32, usize> = BTreeMap::new();
    let texts = d.searches.iter().chain(&d.comments).map(|x| &x.0);
    let msgs = d.chats.iter().flat_map(|c| c.messages.iter().map(|m| &m.0));
    let posts = d.posts.iter().map(|p| &p.0);
    for t in d.activity.iter().chain(d.likes.iter().map(|l| &l.0)).chain(texts).chain(msgs).chain(posts).chain(d.songs.iter().map(|s| &s.at)) {
        *n.entry(t.year()).or_default() += 1;
    }
    let max = n.values().copied().max().unwrap_or(0);
    let best = n.iter().rev().find(|(_, c)| **c * 20 >= max).map(|(y, _)| *y);
    (n.into_keys().collect(), best.map_or(Period::AllTime, Period::Year))
}

impl Stats {
    pub fn new(d: &Dataset, period: Period) -> Stats {
        let count = |v: &[NaiveDateTime]| v.iter().filter(|t| period.has(t)).count();
        let watches: Vec<_> = d.watches.iter().copied().filter(|t| period.has(t)).collect();
        let activity: Vec<_> = d.activity.iter().copied().filter(|t| period.has(t)).collect();

        let mut hours = [0; 24];
        let mut weekdays = [0; 7];
        let mut calendar = [[0; 31]; 12];
        let mut daily: BTreeMap<NaiveDate, u32> = BTreeMap::new();
        for t in &activity {
            hours[t.hour() as usize] += 1;
            weekdays[t.weekday().num_days_from_monday() as usize] += 1;
            calendar[t.month0() as usize][t.day0() as usize] += 1;
            *daily.entry(t.date()).or_default() += 1;
        }

        let (seconds, binge) = sittings(&watches, &Pace::of(d.platform));
        let mut chats: Vec<(String, u32)> = Vec::new();
        let (mut sent, mut received) = (0, 0);
        for c in &d.chats {
            let mut n = 0;
            for (_, mine, _) in c.messages.iter().filter(|m| period.has(&m.0)) {
                n += 1;
                if *mine { sent += 1 } else { received += 1 }
            }
            if n > 0 {
                let name = printable(&c.with);
                chats.push((if name.is_empty() { "a friend".into() } else { name }, n));
            }
        }
        chats.sort_by_key(|c| std::cmp::Reverse(c.1));
        chats.truncate(5);
        let typed: u64 = d.chats.iter().flat_map(|c| &c.messages).filter(|m| m.1 && period.has(&m.0)).map(|m| m.2 as u64).sum();
        let (starters, replies) = conversations(d, period);

        let in_period = |v: &'_ [(NaiveDateTime, String)]| -> Vec<String> {
            v.iter().filter(|x| period.has(&x.0)).map(|x| x.1.clone()).collect()
        };
        let searches = in_period(&d.searches);
        let comments = in_period(&d.comments);
        let posts: Vec<_> = d.posts.iter().filter(|p| period.has(&p.0)).collect();

        let likes: Vec<_> = d.likes.iter().filter(|l| period.has(&l.0)).collect();
        let views: Vec<_> = d.views.iter().filter(|v| period.has(&v.at)).collect();
        let by: Vec<String> = if d.platform == Platform::YouTube {
            views.iter().map(|v| printable(&v.by)).collect()
        } else {
            likes.iter().map(|l| printable(&l.1)).collect()
        };
        let named = || by.iter().filter(|b| !b.is_empty());
        let mut rewatch = plays(views.iter().copied(), 1);
        rewatch.retain(|r| r.2 > 2);
        let songs: Vec<_> = d.songs.iter().filter(|v| period.has(&v.at)).collect();

        let mut extras = [0; Extra::COUNT];
        for (_, e, n) in d.extras.iter().filter(|e| period.has(&e.0)) {
            extras[*e as usize] += *n as u64;
        }

        let mut s = Stats {
            platform: d.platform,
            name: printable(&d.name),
            period,
            total: activity.len(),
            active_days: daily.len(),
            span_days: match (activity.first(), activity.last()) {
                (Some(a), Some(b)) => (b.date() - a.date()).num_days() + 1,
                _ => 0,
            },
            seconds,
            hours,
            weekdays,
            calendar,
            streak: longest_streak(&daily),
            binge,
            likes: likes.len(),
            creators: named().collect::<HashSet<_>>().len(),
            top_creators: top(named().cloned(), 7),
            rewatch: rewatch.pop(),
            songs: songs.len(),
            top_songs: plays(songs.iter().copied(), 5),
            stories: count(&d.stories),
            searches: searches.len(),
            top_searches: top(searches.iter().map(|s| printable(s).to_lowercase()), 11),
            comments: comments.len(),
            top_words: {
                // Said once isn't a habit.
                let mut w = top(comments.iter().flat_map(|c| words(c)), 6);
                w.retain(|w| w.1 > 1);
                w
            },
            sent,
            received,
            top_chats: chats,
            words: typed,
            biggest: biggest(&activity, &daily, d),
            days: daily.keys().copied().collect(),
            break_: longest_break(&daily),
            graveyard: graveyard(d, period),
            vs: vs_year(d, period),
            starters,
            replies,
            shares: count(&d.shares),
            posts: posts.len(),
            post_likes: posts.iter().map(|p| p.1).sum(),
            followers: count(&d.followers),
            following: count(&d.following),
            pictures: d.pictures.iter().filter(|p| period.has(&p.at) && !p.path.is_empty()).cloned().collect(),
            firsts: firsts(d, period),
            extras,
            watch_from: watch_from(d, period),
            kind: Kind::Regular,
        };
        s.kind = s.classify();
        s
    }

    pub fn est_hours(&self) -> f32 {
        self.seconds as f32 / 3600.0
    }
    pub fn per_day(&self) -> usize {
        self.total / self.active_days.max(1)
    }
    pub fn peak_hour(&self) -> usize {
        argmax(&self.hours)
    }
    /// Up to `n` pictures spread evenly over the period.
    pub fn some_pictures(&self, n: usize) -> impl Iterator<Item = &str> {
        let n = n.min(self.pictures.len());
        (0..n).map(move |i| self.pictures[i * self.pictures.len() / n].path.as_str())
    }
    pub fn extra(&self, e: Extra) -> u64 {
        self.extras[e as usize]
    }
    pub fn peak_weekday(&self) -> usize {
        argmax(&self.weekdays)
    }
    /// Share of activity between midnight and 5 am.
    pub fn night_share(&self) -> f32 {
        self.hours[..5].iter().sum::<u32>() as f32 / self.total.max(1) as f32
    }
    pub fn binge_seconds(&self) -> i64 {
        match (self.binge.first(), self.binge.last()) {
            (Some(a), Some(b)) => (*b - *a).num_seconds(),
            _ => 0,
        }
    }

    /// Share of everything that went to the top channel or account.
    pub fn top_share(&self) -> f32 {
        let all = if self.platform == Platform::YouTube { self.total } else { self.likes };
        self.top_creators.first().map_or(0.0, |c| c.1 as f32 / all.max(1) as f32)
    }

    /// Scores each type against a "this is a lot" threshold; the furthest past it wins.
    fn classify(&self) -> Kind {
        let n = self.total.max(1) as f32;
        let binge = self.binge_seconds() as f32 / 3600.0;
        let mut scores = vec![(Kind::Regular, 1.0), (Kind::Night, self.night_share() / 0.22)];
        scores.extend(match self.platform {
            Platform::TikTok => {
                let talk = (self.likes + 5 * self.comments + 5 * self.shares) as f32 / n;
                vec![
                    (Kind::Rabbit, binge / 4.0),
                    (Kind::Liker, self.likes as f32 / n / 0.15),
                    (Kind::Lurker, if self.total > 200 { (0.02 / talk.max(0.005)).min(2.0) } else { 0.0 }),
                    (Kind::Courier, (self.shares + self.sent) as f32 / n / 0.12),
                ]
            }
            Platform::Instagram => vec![
                (Kind::Liker, self.likes as f32 / n / 0.65),
                (Kind::Courier, self.sent as f32 / n / 0.6),
                (Kind::Poster, (self.posts + self.stories) as f32 / self.active_days.max(1) as f32 / 0.5),
            ],
            Platform::YouTube => vec![
                (Kind::Rabbit, binge / 5.0),
                (Kind::Superfan, self.top_share() / 0.12),
                (Kind::Surfer, if self.total > 100 { self.creators as f32 / n / 0.45 } else { 0.0 }),
            ],
        });
        scores.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
    }
}

fn argmax(v: &[u32]) -> usize {
    (0..v.len()).max_by_key(|&i| (v[i], std::cmp::Reverse(i))).unwrap_or(0)
}

/// Estimated seconds watched, and the watches of the longest sitting.
fn sittings(w: &[NaiveDateTime], pace: &Pace) -> (i64, Vec<NaiveDateTime>) {
    let (mut total, mut best, mut start) = (0, 0..0, 0);
    for i in 0..w.len() {
        let gap = w.get(i + 1).map(|n| (*n - w[i]).num_seconds());
        match gap {
            Some(g) if g <= pace.gap => total += g,
            _ => {
                total += pace.last;
                let longer = best.is_empty() || w[i] - w[start] > w[best.end - 1] - w[best.start];
                if longer {
                    best = start..i + 1;
                }
                start = i + 1;
            }
        }
    }
    (total, w[best].to_vec())
}

fn longest_streak(daily: &BTreeMap<NaiveDate, u32>) -> usize {
    let (mut best, mut run, mut prev) = (0, 0, None);
    for d in daily.keys() {
        run = if prev.is_some_and(|p: NaiveDate| p.succ_opt() == Some(*d)) { run + 1 } else { 1 };
        best = best.max(run);
        prev = Some(*d);
    }
    best
}

fn top(items: impl Iterator<Item = String>, n: usize) -> Vec<(String, u32)> {
    let mut m: HashMap<String, u32> = HashMap::new();
    for i in items.filter(|i| !i.is_empty()) {
        *m.entry(i).or_default() += 1;
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(n);
    v
}

/// The most played titles, as (title, by, plays).
fn plays<'a>(v: impl Iterator<Item = &'a View>, n: usize) -> Vec<(String, String, u32)> {
    let mut m: HashMap<(&str, &str), u32> = HashMap::new();
    for x in v {
        *m.entry((&x.title, &x.by)).or_default() += 1;
    }
    let mut out: Vec<_> = m.into_iter().map(|((t, b), n)| (printable(t), printable(b), n)).filter(|x| !x.0.is_empty()).collect();
    out.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    out.truncate(n);
    out
}

/// Drops what the bundled typefaces can't draw (emoji, CJK, Arabic, ...).
pub fn printable(s: &str) -> String {
    let ok = |c: char| matches!(c as u32, 0x20..=0x7e | 0xa1..=0x17f | 0x400..=0x45f | 0x1ea0..=0x1ef9 | 0x2013..=0x2026);
    s.chars().filter(|c| ok(*c)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn words(comment: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "the", "a", "an", "and", "or", "but", "to", "of", "in", "on", "at", "for", "is", "are", "was", "it", "its",
        "it's", "i", "im", "i'm", "you", "your", "he", "she", "they", "we", "my", "me", "this", "that", "with", "be",
        "so", "as", "if", "not", "do", "have", "has", "had", "from", "by", "what", "who", "how", "when", "just", "his",
        "her", "him", "them", "their", "there", "then", "than", "too", "can", "will", "would", "did", "does", "no",
        "up", "out", "all", "one", "though", "where", "like", "about", "were", "been", "u", "s", "t", "sticker",
    ];
    printable(&comment.replace('’', "'"))
        .to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|w| w.trim_matches('\''))
        .filter(|w| w.chars().count() > 1 && w.chars().count() <= 14 && !STOP.contains(w))
        .filter(|w| !w.chars().all(|c| c.is_ascii_digit()))
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACE: Pace = Pace { gap: 300, last: 15 };

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn sittings_split_on_long_gaps() {
        let w = [
            "2026-01-01 10:00:00", "2026-01-01 10:01:00", // 60 s + 15
            "2026-01-01 12:00:00", "2026-01-01 12:04:00", "2026-01-01 12:05:00", // 300 s + 15
            "2026-01-02 09:00:00", // 15
        ]
        .map(at);
        let (total, binge) = sittings(&w, &PACE);
        assert_eq!(total, 60 + 15 + 300 + 15 + 15);
        assert_eq!(binge, w[2..5]);
        assert_eq!(sittings(&[], &PACE), (0, vec![]));
        assert_eq!(sittings(&w[..1], &PACE), (15, vec![w[0]]));
    }

    #[test]
    fn periods_filter_and_default_year_skips_slivers() {
        let mut d = Dataset::new(Platform::TikTok);
        for day in 1..=28 {
            d.activity.push(at(&format!("2025-02-{day:02} 20:00:00")));
        }
        d.activity.push(at("2026-01-01 00:10:00"));
        let (ys, best) = years(&d);
        assert_eq!(ys, [2025, 2026]);
        assert!(best == Period::Year(2025));
        let s = Stats::new(&d, best);
        assert_eq!((s.total, s.streak, s.peak_hour()), (28, 28, 20));
        assert_eq!(Stats::new(&d, Period::AllTime).total, 29);
    }

    #[test]
    fn compares_the_same_stretch_of_last_year() {
        let mut d = Dataset::new(Platform::YouTube);
        // Two videos a day from 1 January 2025 to 30 June 2026, three a day in 2026.
        let mut day = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
        while day <= NaiveDate::from_ymd_opt(2026, 6, 30).unwrap() {
            for i in 0..if day.year() == 2026 { 3 } else { 2 } {
                d.watches.push(day.and_hms_opt(20, i * 2, 0).unwrap());
            }
            day = day.succ_opt().unwrap();
        }
        d.activity = d.watches.clone();
        // Searches only began in 2026, so they can't be compared.
        d.searches = vec![(at("2026-03-01 10:00:00"), "ramen".into())];
        let v = Stats::new(&d, Period::Year(2026)).vs.unwrap();
        assert_eq!((v.last, v.until), (2025, Some((6, 30))));
        assert_eq!(v.rows[0], ("Videos watched", 181 * 3, 181 * 2));
        assert_eq!(v.rows.len(), 2);
        assert!(Stats::new(&d, Period::Year(2025)).vs.is_none());
        assert!(Stats::new(&d, Period::AllTime).vs.is_none());
        // TikTok-style history that starts this year compares nothing.
        d.watches.retain(|t| t.year() == 2026);
        assert!(Stats::new(&d, Period::Year(2026)).vs.is_none());
    }

    #[test]
    fn empty_year_does_not_panic() {
        let s = Stats::new(&Dataset::new(Platform::Instagram), Period::Year(2026));
        assert_eq!((s.total, s.per_day(), s.binge_seconds()), (0, 0, 0));
    }

    #[test]
    fn finds_who_starts_and_how_fast_each_side_replies() {
        use crate::data::Chat;
        let mut d = Dataset::new(Platform::Instagram);
        let mut messages = vec![];
        // Eight conversations a day apart: Bo opens six. Each goes Bo, me in
        // 30 s, Bo in 90 s, then me with 15 more words.
        for day in 1..=8 {
            let t = at(&format!("2026-03-{day:02} 10:00:00"));
            let bo_first = day > 2;
            messages.push((t, !bo_first, 0));
            for (secs, mine) in [(30, bo_first), (120, !bo_first), (150, bo_first)] {
                messages.push((t + chrono::Duration::seconds(secs), mine, 5));
            }
        }
        messages.reverse();
        d.chats.push(Chat { with: "Bo".into(), group: false, messages: messages.clone() });
        d.chats.push(Chat { with: "Bo".into(), group: false, messages: messages.clone() });
        d.chats.push(Chat { with: "Crew".into(), group: true, messages });
        let s = Stats::new(&d, Period::Year(2026));
        assert_eq!(s.starters, [("Bo".to_string(), 6, 8), ("Bo".to_string(), 6, 8)]);
        let r = s.replies.unwrap();
        assert_eq!((r.chats.len(), r.chats[0].1, r.chats[0].2), (2, 30, 90));
        // Group chats count toward words but not toward who starts.
        // 70 words a chat: 10 on each day Bo opens, 5 on each day I do.
        assert_eq!(s.words, 210);
    }

    #[test]
    fn tiktok_notes_short_watch_history_and_finds_firsts() {
        let mut d = Dataset::new(Platform::TikTok);
        d.watches = vec![at("2026-06-11 20:00:00"), at("2026-06-12 20:00:00")];
        d.activity = d.watches.clone();
        d.comments = vec![(at("2021-07-08 10:00:00"), "🔥".into()), (at("2021-07-09 10:00:00"), "so real".into())];
        d.searches = vec![(at("2026-06-20 10:00:00"), "ramen".into())];
        let all = Stats::new(&d, Period::AllTime);
        assert_eq!(all.watch_from, NaiveDate::from_ymd_opt(2026, 6, 11));
        // Nothing else in 2026 comes from before the watch history starts.
        assert_eq!(Stats::new(&d, Period::Year(2026)).watch_from, None);
        let kinds: Vec<_> = all.firsts.iter().map(|m| (m.kind, m.what.as_str())).collect();
        assert_eq!(kinds, [(MomentKind::Comment, "so real"), (MomentKind::Search, "ramen")]);
    }

    #[test]
    fn text_is_cleaned() {
        assert_eq!(printable("ramen 🍜 near  me"), "ramen near me");
        assert_eq!(words("I'm CRYING 😭 the ending, crying"), ["crying", "ending", "crying"]);
    }
}
