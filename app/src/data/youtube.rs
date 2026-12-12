//! Google Takeout's watch history and search history, as JSON or HTML.
//!
//! Both hold "My Activity" records. Titles are localised ("Watched X",
//! "X angesehen"), so records are told apart by their link where possible.

use super::{Dataset, View};
use crate::clock;
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use serde_json::Value;

/// One activity record, whichever format it came from.
struct Record {
    at: NaiveDateTime,
    music: bool,
    ad: bool,
    title: String,
    url: String,
    by: String,
}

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
        let Some(at) = DateTime::parse_from_rfc3339(text(v, "time")).ok().and_then(|t| clock::local(t.timestamp())) else {
            continue;
        };
        let details = v.get("details").and_then(Value::as_array);
        let by = v.get("subtitles").and_then(|s| s.get(0)).map(|s| text(s, "name")).unwrap_or_default();
        let r = Record {
            at,
            music: text(v, "header") == "YouTube Music",
            ad: details.is_some_and(|d| d.iter().any(|x| text(x, "name") == "From Google Ads")),
            title: text(v, "title").into(),
            url: text(v, "titleUrl").into(),
            by: by.into(),
        };
        add(r, d);
    }
}

/// Reads the HTML version. Returns false if it isn't a YouTube history, or
/// none of its dates could be read.
pub fn read_html(page: &str, d: &mut Dataset) -> bool {
    let mut any = false;
    for cell in page.split("<div class=\"outer-cell").skip(1) {
        if let Some(r) = html_record(cell) {
            add(r, d);
            any = true;
        }
    }
    any
}

/// A cell is a product name, then lines ending in `<br>`: what happened, the
/// channel or an ad's extra views, and last the time. A caption follows.
fn html_record(cell: &str) -> Option<Record> {
    let header = plain(between(cell, "mdl-typography--title\">", "</p>")?);
    if !header.starts_with("YouTube") {
        return None;
    }
    let body = between(cell, "mdl-typography--body-1\">", "</div>")?;
    let mut lines: Vec<&str> = body.split("<br>").filter(|l| !l.trim().is_empty()).collect();
    let at = html_time(&plain(lines.pop()?))?;
    let link = |line: &str| between(line, "href=\"", "\"").map(unescape).unwrap_or_default();
    let first = lines.first()?;
    let by = lines.get(1).filter(|l| link(l).contains("youtube.com/"));
    Some(Record {
        at,
        music: header == "YouTube Music",
        ad: cell.split_once("mdl-typography--caption\">").is_some_and(|(_, c)| c.contains("From Google Ads")),
        title: plain(first),
        url: link(first),
        by: by.map(|l| plain(l)).unwrap_or_default(),
    })
}

/// Reads "10 Dec 2026, 08:18:32 GST" or "Dec 10, 2026, 8:18:32 AM PST". These
/// are already in the account's own time zone, so the zone is left alone.
fn html_time(s: &str) -> Option<NaiveDateTime> {
    let mut words = s.split([' ', ',', '\u{a0}', '\u{202f}']).filter(|w| !w.is_empty());
    let (a, b) = (words.next()?, words.next()?);
    let (day, month) = if a.starts_with(|c: char| c.is_ascii_digit()) { (a, b) } else { (b, a) };
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let month = month.to_lowercase();
    let month = MONTHS.iter().position(|m| month.starts_with(m))? as u32 + 1;
    let date = NaiveDate::from_ymd_opt(words.next()?.parse().ok()?, month, day.parse().ok()?)?;
    let mut clock = words.next()?.split(':').map(|n| n.parse::<u32>().ok());
    let (h, m, sec) = (clock.next()??, clock.next()??, clock.next()??);
    let h = match words.next().map(str::to_lowercase).as_deref() {
        Some("am") => h % 12,
        Some("pm") => h % 12 + 12,
        _ => h,
    };
    date.and_hms_opt(h, m, sec)
}

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = s.split_once(start)?.1;
    Some(rest.split_once(end)?.0)
}

/// The text of some HTML, on one line.
fn plain(html: &str) -> String {
    let mut out = String::new();
    for (i, part) in html.split('<').enumerate() {
        out.push_str(if i == 0 { part } else { part.split_once('>').map_or("", |p| p.1) });
    }
    unescape(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn unescape(s: &str) -> String {
    // Ampersands go last, so "&amp;lt;" stays "&lt;".
    [("&nbsp;", " "), ("&emsp;", " "), ("&#39;", "'"), ("&quot;", "\""), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")]
        .iter()
        .fold(s.to_string(), |s, (from, to)| s.replace(from, to))
}

/// Files a record under watches, songs or searches, or drops it.
fn add(r: Record, d: &mut Dataset) {
    let Record { at, url, title, by, .. } = r;
    if r.ad {
        return;
    }
    if let Some((_, q)) = url.split_once("search_query=") {
        d.searches.push((at, decode(q.split('&').next().unwrap_or_default())));
        return;
    }
    if let Some(q) = title.strip_prefix("Searched for ") {
        d.searches.push((at, q.into()));
        return;
    }
    let watched = title.strip_prefix("Watched ");
    // Community posts, surveys and the like share the file.
    if watched.is_none() && by.is_empty() || url.contains("/post/") || url.contains("/channel/") {
        return;
    }
    let title = watched.unwrap_or(&title);
    // Private and deleted videos show a bare link instead of a title.
    let named = !title.starts_with("http") && !by.is_empty();
    let view = View { at, title: title.into(), by: by.trim_end_matches(" - Topic").into() };
    if r.music || url.contains("music.youtube.com") {
        if named {
            d.songs.push(view);
        }
        return;
    }
    d.watches.push(at);
    if let Some(id) = video_id(&url) {
        d.played.push((at, id));
    }
    if named {
        d.views.push(view);
    }
}

/// The id in a `watch?v=` link.
fn video_id(url: &str) -> Option<String> {
    let id = url.split_once("v=")?.1.split('&').next()?;
    (!id.is_empty()).then(|| id.to_string())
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

    /// One record in Takeout's markup.
    fn cell(lines: &str, caption: &str) -> String {
        format!(
            "<div class=\"outer-cell mdl-cell\"><div class=\"mdl-grid\"><div class=\"header-cell\">\
             <p class=\"mdl-typography--title\">YouTube<br></p></div>\
             <div class=\"content-cell mdl-typography--body-1\">{lines}<br></div>\
             <div class=\"content-cell mdl-typography--body-1 mdl-typography--text-right\"></div>\
             <div class=\"content-cell mdl-typography--caption\"><b>Products:</b><br>&emsp;YouTube<br>{caption}</div></div></div>"
        )
    }

    #[test]
    fn reads_html_history() {
        let video = |id: &str, name: &str| format!("Watched <a href=\"https://www.youtube.com/watch?v={id}\">{name}</a><br>");
        let channel = "<a href=\"https://www.youtube.com/channel/x\">Crumb &amp; Co</a><br>";
        let ad = "<b>Details:</b><br>&emsp;From Google Ads<br>";
        let page = [
            "<html><body>".to_string(),
            cell(&format!("{}{channel}10 Sept 2026, 00:18:32 GST", video("a", "Bread &#39;n\nbutter")), ""),
            cell(&format!("{}{channel}Dec 1, 2026, 12:05:00\u{202f}AM PST", video("b", "From Google Ads")), ""),
            cell(&format!("{}2 June 2026, 13:00:00 GST", video("c", "https://www.youtube.com/watch?v=c")), ""),
            cell(&format!("{}Watched at 3:04 pm<br>2 June 2026, 15:04:00 GST", video("d", "An ad")), ad),
            cell("Answered survey question<br>Answer: Yes<br>2 June 2026, 15:04:00 GST", ""),
            cell("Searched for <a href=\"https://www.youtube.com/results?search_query=caf%C3%A9+jazz\">café jazz</a><br>3 May 2026, 09:00:00 GST", ""),
        ]
        .concat();
        let mut l = Loader::default();
        assert_eq!(l.add("watch-history.html", page.as_bytes()), Ok(Platform::YouTube));
        assert_eq!(l.add("other.html", b"<html><body>Hello</body></html>"), Err(Reject::Unknown));
        let d = l.finish().remove(0);
        assert_eq!((d.watches.len(), d.views.len(), d.searches.len()), (3, 2, 1));
        assert_eq!((d.views[0].title.as_str(), d.views[0].by.as_str()), ("Bread 'n butter", "Crumb & Co"));
        assert_eq!(d.views[0].at.to_string(), "2026-09-10 00:18:32");
        assert_eq!(d.views[1].at.to_string(), "2026-12-01 00:05:00");
        assert_eq!(d.searches[0].1, "café jazz");
    }
}
