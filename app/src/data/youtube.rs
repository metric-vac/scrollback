//! Google Takeout's watch-history.json and search-history.json.
//!
//! Both are arrays of "My Activity" records. Titles are localised ("Watched X",
//! "X angesehen"), so records are told apart by their link where possible.

use super::{Dataset, View};
use crate::clock;
use chrono::DateTime;
use serde_json::Value;

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn is_record(v: &Value) -> bool {
    let youtube = text(v, "header").starts_with("YouTube") || text(v, "titleUrl").contains("youtube.com/");
    youtube && !text(v, "time").is_empty()
}

pub fn is(root: &Value) -> bool {
    root.as_array().is_some_and(|a| a.iter().take(50).any(is_record))
}

pub fn read(root: &Value, d: &mut Dataset) {
    for v in root.as_array().into_iter().flatten().filter(|v| is_record(v)) {
        let ad = v.get("details").and_then(Value::as_array);
        if ad.is_some_and(|d| d.iter().any(|x| text(x, "name") == "From Google Ads")) {
            continue;
        }
        let Some(at) = DateTime::parse_from_rfc3339(text(v, "time")).ok().and_then(|t| clock::local(t.timestamp())) else {
            continue;
        };
        let (url, title) = (text(v, "titleUrl"), text(v, "title"));
        if let Some((_, q)) = url.split_once("search_query=") {
            d.searches.push((at, decode(q.split('&').next().unwrap_or_default())));
            continue;
        }
        if let Some(q) = title.strip_prefix("Searched for ") {
            d.searches.push((at, q.into()));
            continue;
        }
        let by = v.get("subtitles").and_then(|s| s.get(0)).map(|s| text(s, "name")).unwrap_or_default();
        let watched = title.strip_prefix("Watched ");
        // Community posts, surveys and the like share the file.
        if watched.is_none() && by.is_empty() || url.contains("/post/") || url.contains("/channel/") {
            continue;
        }
        let title = watched.unwrap_or(title);
        // Private and deleted videos show a bare link instead of a title.
        let named = !title.starts_with("http") && !by.is_empty();
        let view = View { at, title: title.into(), by: by.trim_end_matches(" - Topic").into() };
        if text(v, "header") == "YouTube Music" || url.contains("music.youtube.com") {
            if named {
                d.songs.push(view);
            }
            continue;
        }
        d.watches.push(at);
        if named {
            d.views.push(view);
        }
    }
}

/// Decodes a URL query value.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 2;
            }
            (b'+', _) => out.push(b' '),
            (c, _) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use serde_json::json;

    #[test]
    fn sorts_watches_searches_songs_and_ads() {
        let mut l = Loader::default();
        let watch = json!([
            {"header": "YouTube", "title": "Watched Bread 101", "titleUrl": "https://www.youtube.com/watch?v=a",
             "subtitles": [{"name": "Crumb", "url": "x"}], "time": "2026-01-02T10:00:00.123Z", "products": ["YouTube"]},
            {"header": "YouTube", "title": "Bread 102 angesehen", "titleUrl": "https://www.youtube.com/watch?v=b",
             "subtitles": [{"name": "Crumb"}], "time": "2026-01-02T10:20:00Z"},
            {"header": "YouTube", "title": "Watched a video that has been removed", "time": "2026-01-02T10:30:00Z"},
            {"header": "YouTube", "title": "Watched An ad", "titleUrl": "https://www.youtube.com/watch?v=c",
             "time": "2026-01-02T10:31:00Z", "details": [{"name": "From Google Ads"}]},
            {"header": "YouTube Music", "title": "Watched Song", "titleUrl": "https://music.youtube.com/watch?v=d",
             "subtitles": [{"name": "Band - Topic"}], "time": "2026-01-02T11:00:00Z"}
        ]);
        let search = json!([
            {"header": "YouTube", "title": "Nach x gesucht", "titleUrl": "https://www.youtube.com/results?search_query=caf%C3%A9+jazz",
             "time": "2026-01-02T10:00:00Z"}
        ]);
        assert_eq!(l.add_value("watch-history.json", &watch), Ok(Platform::YouTube));
        assert_eq!(l.add_value("search-history.json", &search), Ok(Platform::YouTube));
        let d = l.finish().remove(0);
        assert_eq!((d.watches.len(), d.views.len(), d.songs.len()), (3, 2, 1));
        assert_eq!((d.songs[0].by.as_str(), d.searches[0].1.as_str()), ("Band", "café jazz"));
        assert_eq!(d.activity.len(), 3);
    }
}
