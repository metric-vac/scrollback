//! The YouTube CSVs that sit beside the histories in a Takeout: comments, live
//! chats, uploads and playlists. They're told apart by their column names.

use super::{Dataset, Extra};
use crate::clock;
use chrono::DateTime;
use serde_json::Value;

/// Returns false if it isn't one of the files used. `path` tells the Watch
/// later playlist from the others; only the English name is known.
pub fn read(path: &str, text: &str, d: &mut Dataset) -> bool {
    let later = path.rsplit('/').next().unwrap_or(path).to_lowercase().starts_with("watch later");
    let mut rows = rows(text).into_iter();
    let Some(head) = rows.next() else { return false };
    let col = |name: &str| head.iter().position(|h| h == name);
    let found = ["Comment create timestamp", "Live chat create timestamp", "Video create timestamp", "Playlist video creation timestamp"]
        .iter()
        .enumerate()
        .find_map(|(i, name)| Some((i, col(name)?)));
    let Some((kind, time)) = found else { return false };
    let body = col("Comment text");
    let id = col("Video ID");
    for row in rows {
        let at = row.get(time).and_then(|t| DateTime::parse_from_rfc3339(t).ok()).and_then(|t| clock::local(t.timestamp()));
        let Some(at) = at else { continue };
        match kind {
            0 => d.comments.push((at, body.and_then(|b| row.get(b)).map(|s| said(s)).unwrap_or_default())),
            1 => d.extras.push((at, Extra::LiveChat, 1)),
            2 => d.posts.push((at, 0)),
            _ if later => {
                if let Some(v) = id.and_then(|i| row.get(i)).map(|v| v.trim()).filter(|v| !v.is_empty()) {
                    d.watch_later.push((at, v.to_string()));
                }
            }
            _ => d.extras.push((at, Extra::Saved, 1)),
        }
    }
    true
}

/// Comment text is a run of JSON objects: `{"text":"@x","mention":{..}},{"text":" hi"}`.
/// Mentions are names, not words, so they're left out.
fn said(s: &str) -> String {
    let Ok(Value::Array(parts)) = serde_json::from_str(&format!("[{s}]")) else { return s.to_string() };
    parts.iter().filter(|p| p.get("mention").is_none()).filter_map(|p| p.get("text")?.as_str()).collect()
}

/// Splits CSV into rows. Quoted fields may hold commas, newlines and doubled quotes.
fn rows(text: &str) -> Vec<Vec<String>> {
    let (mut out, mut row, mut field, mut quoted) = (vec![], vec![], String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' => quoted = !quoted,
            ',' if !quoted => row.push(std::mem::take(&mut field)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                out.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        out.push(row);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn reads_takeout_csvs() {
        let mut l = Loader::default();
        let files = [
            ("comments.csv", "Comment ID,Comment create timestamp,Comment text\r\n\
              a,2026-01-02T10:00:00.12+00:00,\"{\"\"text\"\":\"\"@bo\"\",\"\"mention\"\":{\"\"id\"\":\"\"x\"\"}},{\"\"text\"\":\"\" so, good\"\"}\"\r\n"),
            ("live chats.csv", "Live chat ID,Live chat create timestamp,Live chat text\na,2026-01-02T10:00:00+00:00,x\n"),
            ("videos.csv", "Video ID,Privacy,Video create timestamp\na,Private,2026-01-02T10:00:00+00:00\n"),
            ("Faves.csv", "Video ID,Playlist video creation timestamp\na,2026-01-02T10:00:00+00:00\nb,2026-01-03T10:00:00+00:00"),
            ("Takeout/playlists/Watch later videos.csv", "Video ID,Playlist video creation timestamp\nzz,2026-01-02T10:00:00+00:00\n"),
        ];
        for (p, text) in files {
            assert_eq!(l.add(p, text.as_bytes()), Ok(Platform::YouTube), "{p}");
        }
        assert_eq!(l.add("subscriptions.csv", b"Channel ID,Channel title\na,b\n"), Err(Reject::Unknown));
        let d = l.finish().remove(0);
        assert_eq!((d.comments.len(), d.posts.len(), d.extras.len()), (1, 1, 3));
        assert_eq!(d.comments[0].1, " so, good");
        assert_eq!(d.watch_later.iter().map(|w| w.1.as_str()).collect::<Vec<_>>(), ["zz"]);
    }
}
