//! Made-up accounts in each platform's own export format, so they run through the same parsers.

use crate::clock;
use crate::data::Platform;
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime};
use serde_json::{Value, json};

struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn n(&mut self, n: usize) -> usize {
        (self.f() * n as f32) as usize
    }
    /// Skewed toward the front of the list.
    fn pick<'a>(&mut self, v: &[&'a str]) -> &'a str {
        let r = self.f();
        v[(r * r * v.len() as f32) as usize]
    }
}

/// Local wall-clock time to the Unix seconds an export would hold.
fn unix(t: NaiveDateTime) -> i64 {
    let guess = t.and_utc().timestamp();
    guess - clock::local(guess).map_or(0, |l| (l - t).num_seconds())
}

fn stamp(t: NaiveDateTime) -> String {
    DateTime::from_timestamp(unix(t), 0).unwrap().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn rfc(t: NaiveDateTime) -> String {
    DateTime::from_timestamp(unix(t), 0).unwrap().format("%Y-%m-%dT%H:%M:%S.000Z").to_string()
}

/// The days the sample covers: this year so far, or last year in early spring.
fn span() -> (i32, NaiveDate, NaiveDate) {
    let today = clock::local(clock::now()).unwrap_or_default().date();
    let year = if today.ordinal() > 60 { today.year() } else { today.year() - 1 };
    let end = NaiveDate::from_ymd_opt(year, 12, 31).unwrap().min(today - Duration::days(1));
    (year, NaiveDate::from_ymd_opt(year, 1, 1).unwrap(), end)
}

/// Sample files as (path, contents).
pub fn files(p: Platform) -> Vec<(&'static str, Value)> {
    match p {
        Platform::TikTok => vec![("user_data_tiktok.json", tiktok())],
        Platform::Instagram => instagram(),
        Platform::YouTube => youtube(),
    }
}

const EVENING: [u32; 15] = [7, 8, 12, 13, 17, 19, 20, 21, 21, 22, 22, 22, 23, 23, 0];

/// Mostly new episodes, with the odd old favourite.
fn title(r: &mut Rng, titles: &[&str]) -> String {
    let t = r.pick(titles);
    if r.f() < 0.06 { format!("Watched {t}") } else { format!("Watched {t}, part {}", 2 + r.n(90)) }
}

fn youtube() -> Vec<(&'static str, Value)> {
    let mut r = Rng(0xA5A5_1234_9876_0F0F);
    let channels: [(&str, &[&str]); 10] = [
        ("Slow Kitchen", &["One pot, five dinners", "The only bread you need", "Why your rice sticks"]),
        ("Orbit Weekly", &["What landed on the Moon this week", "The strangest orbit we know"]),
        ("Tiny Engines", &["Rebuilding a 1962 scooter", "Cold start after 30 years"]),
        ("Map Fan", &["The border that moves every year", "Why this city has no streets"]),
        ("Desk Synths", &["Making a beat with one knob", "Ambient jam, two hours"]),
        ("Deep Field Docs", &["The ship that came back empty"]),
        ("Chess After Dark", &["He sacrificed everything", "The quiet move that won"]),
        ("Trail Notes", &["Four days across Iceland"]),
        ("Fix It Sunday", &["Never throw out a toaster again"]),
        ("Pixel Archaeology", &["The level nobody was meant to find"]),
    ];
    let songs = [
        ("Paper Lanterns", "Mira Vale"), ("Second Sunrise", "The Harbour Lights"), ("Low Tide", "Mira Vale"),
        ("Copper Wire", "Nine Volt Choir"), ("Glass Bicycle", "Odd Weather"), ("Night Bus", "Juno Park"),
    ];
    let terms = ["how to fix a dripping tap", "bread scoring patterns", "chess endgames", "iceland in april", "lofi", "scooter carburetor"];
    let (mut watch, mut search) = (vec![], vec![]);
    // Last year too, more lightly, for the year-on-year page.
    let (year, start, end) = span();
    let mut day = start.with_year(year - 1).unwrap();
    while day <= end {
        let weekend = day.weekday().num_days_from_monday() >= 5;
        if r.f() > if day.year() < year { 0.35 } else { 0.1 } {
            for _ in 0..1 + r.n(if weekend { 4 } else { 2 }) {
                let mut t = day.and_hms_opt(EVENING[r.n(15)], r.n(60) as u32, r.n(60) as u32).unwrap();
                for _ in 0..1 + r.n(6) {
                    let skew = r.f().powf(1.4);
                    let (channel, titles) = channels[(skew * 10.0) as usize];
                    watch.push(json!({"header": "YouTube", "title": title(&mut r, titles),
                        "titleUrl": "https://www.youtube.com/watch?v=0", "subtitles": [{"name": channel, "url": ""}], "time": rfc(t)}));
                    if r.f() < 0.25 {
                        let (song, artist) = songs[(r.f() * r.f() * 6.0) as usize];
                        watch.push(json!({"header": "YouTube Music", "title": format!("Watched {song}"),
                            "titleUrl": "https://music.youtube.com/watch?v=0", "subtitles": [{"name": format!("{artist} - Topic")}], "time": rfc(t)}));
                    }
                    if r.f() < 0.12 {
                        search.push(json!({"header": "YouTube", "title": format!("Searched for {}", r.pick(&terms)),
                            "titleUrl": "", "time": rfc(t)}));
                    }
                    t += Duration::seconds(120 + (1500.0 * r.f() * r.f()) as i64);
                }
            }
        }
        day += Duration::days(1);
    }
    vec![("watch-history.json", Value::Array(watch)), ("search-history.json", Value::Array(search))]
}

fn instagram() -> Vec<(&'static str, Value)> {
    let mut r = Rng(0x0DDB_A11C_AFE5_EED5);
    let accounts = [
        "noor.films", "ceramics.by.ines", "cabin.weekly", "theo_runs", "junipermakes", "citybikeclub", "old.maps",
        "smallplates", "kai.draws", "analog.mondays", "rooftop.garden",
    ];
    let lines = ["so good", "obsessed with this", "where is this", "the light in this one", "need this in my life", "obsessed", "this light though"];
    let terms = ["film labs", "ceramics class", "cabin rental", "old maps", "ramen"];
    let people = ["Noor", "Theo", "Ines", "Kai", "Book club"];
    let inbox = ["inbox/noor_1/message_1.json", "inbox/theo_2/message_1.json", "inbox/ines_3/message_1.json", "inbox/kai_4/message_1.json", "inbox/bookclub_5/message_1.json"];
    let (mut likes, mut comments, mut searches, mut posts, mut stories, mut fans) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    let mut saved = vec![];
    let mut chats: Vec<Vec<Value>> = vec![vec![]; people.len()];
    let (_, mut day, end) = span();
    while day <= end {
        if r.f() < 0.08 {
            day += Duration::days(1);
            continue;
        }
        let busy = 0.4 + r.f() + if day.weekday().num_days_from_monday() == 6 { 0.8 } else { 0.0 };
        for _ in 0..(busy * 5.0) as usize {
            let t = unix(day.and_hms_opt(EVENING[r.n(15)], r.n(60) as u32, r.n(60) as u32).unwrap());
            for _ in 0..1 + r.n(4) {
                likes.push(json!({"title": r.pick(&accounts), "string_list_data": [{"href": "", "value": "", "timestamp": t}]}));
            }
            let who = (r.f() * r.f() * people.len() as f32) as usize;
            for k in 0..r.n(7) as i64 {
                let from = if r.f() < 0.5 { "Sam Sample" } else { people[who] };
                chats[who].push(json!({"sender_name": from, "timestamp_ms": (t + k * 40) * 1000, "content": "..."}));
                if r.f() < 0.06 {
                    chats[who].push(json!({"sender_name": from, "timestamp_ms": (t + k * 40 + 5) * 1000, "share": {"link": "", "original_content_owner": "x"}}));
                }
            }
            if r.f() < 0.1 {
                saved.push(json!({"title": "x", "string_map_data": {"Saved on": {"timestamp": t}}}));
            }
            if r.f() < 0.02 {
                chats[who].push(json!({"sender_name": people[who], "timestamp_ms": (t + 900) * 1000, "call_duration": 120 + r.n(1500)}));
            }
            if r.f() < 0.12 {
                comments.push(json!({"string_map_data": {"Comment": {"value": r.pick(&lines)}, "Time": {"timestamp": t}}}));
            }
            if r.f() < 0.08 {
                searches.push(json!({"string_map_data": {"Search": {"value": r.pick(&terms)}, "Time": {"timestamp": t}}}));
            }
            if r.f() < 0.02 {
                posts.push(json!({"media": [{"uri": "", "creation_timestamp": t}]}));
            }
            if r.f() < 0.07 {
                stories.push(json!({"uri": "", "creation_timestamp": t}));
            }
            if r.f() < 0.05 {
                fans.push(json!({"title": "", "string_list_data": [{"value": "x", "timestamp": t}]}));
            }
        }
        day += Duration::days(1);
    }
    let mut out = vec![
        ("liked_posts.json", json!({"likes_media_likes": likes})),
        ("post_comments_1.json", Value::Array(comments)),
        ("word_or_phrase_searches.json", json!({"searches_keyword": searches})),
        ("saved_posts.json", json!({"saved_saved_media": saved})),
        ("posts_1.json", Value::Array(posts)),
        ("stories.json", json!({"ig_stories": stories})),
        ("followers_1.json", Value::Array(fans)),
        ("personal_information.json", json!({"profile_user": [{"string_map_data": {
            "Username": {"value": "sample.account"}, "Name": {"value": "Sam Sample"}}}]})),
    ];
    for ((path, who), messages) in inbox.into_iter().zip(people).zip(chats) {
        out.push((path, json!({"participants": [{"name": who}, {"name": "Sam Sample"}], "title": who, "messages": messages})));
    }
    out
}

fn tiktok() -> Value {
    let mut r = Rng(0x9E3779B97F4A7C15);
    let (year, mut day, end) = span();

    let (mut watch, mut likes, mut searches, mut comments, mut shares) = (vec![], vec![], vec![], vec![], vec![]);
    let (mut saved, mut sounds, mut reposts) = (vec![], vec![], vec![]);
    let terms = [
        "ramen near me", "how to fold a fitted sheet", "capybara", "lisbon travel", "sourdough starter", "f1 edits",
        "small kitchen ideas", "apartment tour", "bass tabs", "film cameras", "marathon plan", "thrift flip",
    ];
    let lines = [
        "crying at this", "wait this is so good", "need the recipe", "the ending though", "crying again", "wait what",
        "the cat knows everything", "need this energy today", "literally me", "recipe please", "wait go back",
    ];
    while day <= end {
        let weekend = day.weekday().num_days_from_monday() >= 5;
        if r.f() > 0.07 {
            let mood = 0.5 + r.f() + 0.5 * (day.ordinal() as f32 / 40.0).sin();
            for _ in 0..(1 + r.n(if weekend { 5 } else { 4 })) {
                let hour = *[7, 8, 12, 13, 17, 19, 20, 21, 21, 22, 22, 22, 23, 23, 0].get(r.n(15)).unwrap();
                let mut t = day.and_hms_opt(hour, r.n(60) as u32, r.n(60) as u32).unwrap();
                let long_night = day.ordinal() == 45 && hour >= 19;
                let n = if long_night { 620 } else { (mood * (12.0 + 60.0 * r.f() * r.f())) as usize };
                for _ in 0..n {
                    watch.push(json!({"Date": stamp(t), "Link": "https://www.tiktokv.com/share/video/0/"}));
                    if r.f() < 0.07 {
                        likes.push(json!({"date": stamp(t), "link": "https://www.tiktokv.com/share/video/0/"}));
                    }
                    if r.f() < 0.008 {
                        comments.push(json!({"date": stamp(t), "comment": r.pick(&lines)}));
                    }
                    if r.f() < 0.012 {
                        shares.push(json!({"Date": stamp(t), "SharedContent": "video", "Method": "chat_head"}));
                    }
                    let link = json!({"Date": stamp(t), "Link": "https://www.tiktokv.com/share/video/0/"});
                    if r.f() < 0.03 {
                        saved.push(link.clone());
                    }
                    if r.f() < 0.006 {
                        reposts.push(link.clone());
                    }
                    if r.f() < 0.002 {
                        sounds.push(link);
                    }
                    if r.f() < 0.015 {
                        searches.push(json!({"Date": stamp(t), "SearchTerm": r.pick(&terms)}));
                    }
                    t += Duration::seconds(4 + (70.0 * r.f() * r.f()) as i64);
                }
            }
        }
        day += Duration::days(1);
    }
    let mut chats = serde_json::Map::new();
    let days = (end - NaiveDate::from_ymd_opt(year, 1, 1).unwrap()).num_days() as usize;
    for (who, n) in [("noor.films", 1240), ("bigsistheo", 810), ("juniper", 432), ("kitchen_kai", 190), ("mo", 74)] {
        let msgs: Vec<_> = (0..n)
            .map(|_| {
                let t = NaiveDate::from_ymd_opt(year, 1, 1).unwrap() + Duration::days(r.n(days.max(1)) as i64);
                let from = if r.f() < 0.55 { "sample.account" } else { who };
                json!({"Date": stamp(t.and_hms_opt(18, 0, 0).unwrap()), "From": from, "Content": "..."})
            })
            .collect();
        chats.insert(format!("Chat History with {who}:"), Value::Array(msgs));
    }
    // Groups are keyed by an id, and the export has one key per group.
    let group: Vec<_> = (0..140)
        .map(|i| {
            let t = NaiveDate::from_ymd_opt(year, 2, 1).unwrap() + Duration::days(i % 60);
            let from = ["sample.account", "juniper", "mo"][i as usize % 3];
            json!({"Date": stamp(t.and_hms_opt(20, 0, 0).unwrap()), "From": from, "Content": "..."})
        })
        .collect();
    let lives: serde_json::Map<_, _> = (0..12)
        .map(|i| {
            let t = stamp(NaiveDate::from_ymd_opt(year, 3, 1).unwrap().and_hms_opt(21, 0, 0).unwrap() + Duration::days(i * 9));
            let said: Vec<_> = (0..1 + i % 4).map(|_| json!({"CommentTime": t, "CommentContent": "...", "RawTime": 0})).collect();
            (format!("75{i:017}"), json!({"Comments": said, "Questions": null, "WatchTime": t, "Link": ""}))
        })
        .collect();
    let posts: Vec<_> = (0..9)
        .map(|i| {
            let t = NaiveDate::from_ymd_opt(year, 1, 9).unwrap() + Duration::days(i * 5);
            json!({"Date": stamp(t.and_hms_opt(18, 0, 0).unwrap()), "Likes": (40 + r.n(900)).to_string()})
        })
        .collect();
    let fans: Vec<_> = posts.iter().cycle().take(61).map(|p| json!({"Date": p["Date"], "UserName": "x"})).collect();
    json!({
        "Comment": {"Comments": {"CommentsList": comments}},
        "Direct Message": {
            "Direct Messages": {"ChatHistory": chats},
            "Group Chat": {"GroupChat": {"Group Chat with Group_Chat_7000000000000000000:": group}}},
        "Likes and Favorites": {
            "Favorite Sounds": {"FavoriteSoundList": sounds},
            "Favorite Videos": {"App": 1, "FavoriteVideoList": saved},
            "Like List": {"App": 1, "ItemFavoriteList": likes}},
        "Post": {"Posts": {"VideoList": posts}},
        "Profile And Settings": {
            "Follower": {"FansList": fans},
            "Profile Info": {"ProfileMap": {"userName": "sample.account"}}},
        "TikTok Live": {"Watch Live History": {"WatchLiveMap": lives}},
        "Your Activity": {
            "Reposts": {"RepostList": reposts},
            "Searches": {"SearchList": searches},
            "Share History": {"ShareHistoryList": shares},
            "Watch History": {"VideoList": watch}},
    })
}
