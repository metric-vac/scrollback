//! Instagram spreads an export over dozens of small files.
//!
//! Entry layouts vary by file and by export date, so each list is sorted by its
//! key or path and then read field by field from whichever layout it uses:
//! `string_list_data`, `string_map_data`, or the newer `label_values`.

use super::{Chat, Dataset, Extra, Picture, Platform};
use crate::clock;
use chrono::NaiveDateTime;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Likes,
    /// Counts toward activity only.
    Tap,
    Votes,
    Saved,
    Comments,
    Followers,
    Following,
    Searches,
    Posts,
    /// Often the same posts again.
    Archived,
    Stories,
    Profile,
}

fn classify(name: &str) -> Option<Kind> {
    let n = name.to_lowercase();
    let has = |s: &str| n.contains(s);
    Some(match () {
        // Insights list every story again. Threads has its own followers,
        // likes and posts. Ad feedback is about other people's posts.
        _ if has("insights") || has("text_post_app") || has("interested") || has("filtered") => return None,
        _ if has("archived_post") => Kind::Archived,
        _ if has("liked_comments") || has("comment_likes") => Kind::Tap,
        _ if has("story_likes") || has("liked_posts") || has("media_likes") => Kind::Likes,
        _ if has("polls") || has("quizzes") || has("emoji_sliders") || has("questions") => Kind::Votes,
        _ if has("comments") => Kind::Comments,
        _ if has("searches") => Kind::Searches,
        _ if has("saved_posts") || has("saved_media") => Kind::Saved,
        _ if has("viewed") || has("seen") || has("watched") || has("saved") || has("suggested") || has("unfollowed") => return None,
        _ if has("hashtag") || has("pending") || has("blocked") || has("close_friends") || has("requests") => return None,
        // The file name wins over the folder, which is "followers_and_following".
        _ if has("followers_and") => return None,
        _ if has("followers") => Kind::Followers,
        _ if has("following") => Kind::Following,
        _ if has("stories") => Kind::Stories,
        _ if has("profile_user") || has("personal_information") => Kind::Profile,
        _ if has("posts") || has("reels") || has("igtv") => Kind::Posts,
        _ => return None,
    })
}

fn is_entry(v: &Value) -> bool {
    ["string_list_data", "string_map_data", "label_values", "media_list_data", "creation_timestamp"].iter().any(|k| v.get(k).is_some())
        || v.get("media").is_some_and(Value::is_array)
}

fn is_chat(v: &Value) -> bool {
    v.get("participants").is_some_and(Value::is_array) && v.get("messages").is_some_and(Value::is_array)
}

/// The paths of everything attached to an entry.
fn media(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| media(x, out)),
        Value::Object(m) => {
            let uri = m.get("uri").and_then(Value::as_str).filter(|u| !u.is_empty());
            out.extend(uri.map(String::from));
            m.values().for_each(|x| media(x, out));
        }
        _ => {}
    }
}

/// Posts and their archived copies can sit in different folders.
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The lists in a file with the key each sits under ("" for a top-level list).
fn lists(root: &Value) -> Vec<(&str, &Vec<Value>)> {
    match root {
        Value::Array(a) => vec![("", a)],
        Value::Object(m) => m.iter().filter_map(|(k, v)| Some((k.as_str(), v.as_array()?))).collect(),
        _ => vec![],
    }
}

pub fn is(path: &str, root: &Value) -> bool {
    is_chat(root)
        || lists(root).iter().any(|(_, l)| l.iter().take(5).any(is_entry))
        || (path.contains("your_instagram_activity") || path.contains("connections/followers"))
}

/// Instagram writes UTF-8 bytes as if each were its own character ("cafÃ©").
fn fix(s: &str) -> String {
    let bytes: Option<Vec<u8>> = s.chars().map(|c| u8::try_from(c as u32).ok()).collect();
    bytes.and_then(|b| String::from_utf8(b).ok()).unwrap_or_else(|| s.to_string())
}

fn stamp(v: &Value) -> Option<i64> {
    let n = v.as_i64().filter(|n| *n > 0)?;
    Some(if n > 100_000_000_000 { n / 1000 } else { n })
}

fn when(v: &Value) -> Option<NaiveDateTime> {
    let direct = || ["timestamp", "creation_timestamp", "timestamp_ms"].iter().find_map(|k| stamp(v.get(k)?));
    let list = || stamp(v.get("string_list_data")?.get(0)?.get("timestamp")?);
    let map = || v.get("string_map_data")?.as_object()?.values().find_map(|x| stamp(x.get("timestamp")?));
    let media = || stamp(v.get("media")?.get(0)?.get("creation_timestamp")?);
    let labels = || v.get("label_values")?.as_array()?.iter().find_map(|x| stamp(x.get("timestamp_value")?));
    direct().or_else(list).or_else(map).or_else(media).or_else(labels).and_then(clock::local)
}

fn filled(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(fix)
}

/// A value by its label, in either labelled layout, at any depth.
fn labelled(v: &Value, label: &str) -> Option<String> {
    let map = v.get("string_map_data").and_then(|m| m.get(label)).and_then(|x| filled(x.get("value")));
    map.or_else(|| nested(v.get("label_values")?, label))
}

fn nested(v: &Value, label: &str) -> Option<String> {
    match v {
        Value::Array(a) => a.iter().find_map(|x| nested(x, label)),
        Value::Object(m) if m.get("label").and_then(Value::as_str) == Some(label) => filled(m.get("value")),
        Value::Object(m) => m.values().filter(|x| x.is_array() || x.is_object()).find_map(|x| nested(x, label)),
        _ => None,
    }
}

fn account(v: &Value) -> String {
    filled(v.get("title"))
        .or_else(|| labelled(v, "Media Owner"))
        .or_else(|| labelled(v, "Username"))
        .or_else(|| labelled(v, "Author"))
        .unwrap_or_default()
}

/// What was typed. Labels are localised, so the longest value is the fallback.
fn typed(v: &Value, label: &str) -> Option<String> {
    labelled(v, label)
        .or_else(|| filled(v.get("string_list_data")?.get(0)?.get("value")))
        .or_else(|| {
            let m = v.get("string_map_data")?.as_object()?;
            m.values().filter_map(|x| filled(x.get("value"))).max_by_key(String::len)
        })
}

/// When, from whom, what it carried besides text, and words typed.
type Message = (NaiveDateTime, String, Option<(Extra, u32)>, u32);

/// Words typed into a message. Shares, media and calls carry text Instagram
/// wrote, as do reactions, likes and group changes, so those count nothing.
/// A word needs a letter or digit, so an emoji alone isn't one.
fn typed_words(m: &Value) -> u32 {
    let Value::Object(o) = m else { return 0 };
    let made = ["share", "photos", "videos", "audio_files", "call_duration", "sticker", "gifs", "files"];
    let Some(text) = o.get("content").and_then(Value::as_str) else { return 0 };
    if made.iter().any(|k| o.contains_key(*k)) {
        return 0;
    }
    let t = text.trim();
    let auto = t.ends_with("sent an attachment.")
        || t == "Liked a message"
        || (t.starts_with("Reacted ") && t.ends_with(" to your message"))
        || ["the group", "the theme", "the nickname", "your nickname", "a video chat", "an audio call", "unsent a message"].iter().any(|p| t.contains(p));
    if auto {
        return 0;
    }
    t.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() as u32
}

fn carried(m: &Value) -> Option<(Extra, u32)> {
    if let Some(secs) = m.get("call_duration").and_then(Value::as_u64) {
        return Some((Extra::Call, secs as u32));
    }
    let has = |k: &str| m.get(k).is_some();
    // A shared profile or link has no original owner.
    let post = m.get("share").is_some_and(|s| s.get("original_content_owner").is_some());
    if post { Some((Extra::Sent, 1)) } else { has("audio_files").then_some((Extra::Voice, 1)) }
}

#[derive(Default)]
pub struct Parts {
    username: String,
    /// Chats use display names, not usernames.
    display: String,
    data: Option<Dataset>,
    post_media: HashSet<String>,
    archived: Vec<(NaiveDateTime, Vec<String>)>,
    /// Long conversations are split over several files with the same title.
    chats: HashMap<String, Vec<Message>>,
    groups: HashSet<String>,
    seen_in: HashMap<String, u32>,
}

impl Parts {
    pub fn read(&mut self, path: &str, root: &Value) {
        if is_chat(root) {
            self.chat(path, root);
            return;
        }
        if path.contains("/threads/") {
            return;
        }
        let file = path.rsplit('/').next().unwrap_or(path);
        for (key, list) in lists(root) {
            if key.contains("text_post_app") || key.contains("insights") {
                continue;
            }
            if let Some(kind) = classify(key).or_else(|| classify(file)) {
                self.list(kind, list);
            }
        }
    }

    fn chat(&mut self, path: &str, root: &Value) {
        let mut people: Vec<_> = root["participants"].as_array().into_iter().flatten().filter_map(|p| filled(p.get("name"))).collect();
        people.sort();
        people.dedup();
        for p in &people {
            *self.seen_in.entry(p.clone()).or_default() += 1;
        }
        let title = filled(root.get("title")).unwrap_or_else(|| people.join(", "));
        // Two friends can share a display name, but not a folder.
        let folder = path.rsplit_once('/').map_or("", |p| p.0);
        let msgs = root["messages"].as_array().into_iter().flatten();
        let msgs = msgs.filter_map(|m| Some((when(m)?, filled(m.get("sender_name"))?, carried(m), typed_words(m))));
        let key = format!("{folder}\n{title}");
        if people.len() > 2 {
            self.groups.insert(key.clone());
        }
        self.chats.entry(key).or_default().extend(msgs);
    }

    fn list(&mut self, kind: Kind, list: &[Value]) {
        if kind == Kind::Profile {
            for v in list {
                self.username = labelled(v, "Username").unwrap_or(std::mem::take(&mut self.username));
                self.display = labelled(v, "Name").unwrap_or(std::mem::take(&mut self.display));
            }
            return;
        }
        let d = self.data.get_or_insert_with(|| Dataset::new(Platform::Instagram));
        for v in list {
            let Some(at) = when(v) else { continue };
            match kind {
                Kind::Likes => d.likes.push((at, account(v))),
                Kind::Tap => d.activity.push(at),
                Kind::Votes => {
                    d.activity.push(at);
                    d.extras.push((at, Extra::Vote, 1));
                }
                Kind::Saved => d.extras.push((at, Extra::Saved, 1)),
                Kind::Comments => d.comments.extend(typed(v, "Comment").map(|c| (at, c))),
                Kind::Searches => d.searches.extend(typed(v, "Search").or_else(|| filled(v.get("title"))).map(|c| (at, c))),
                Kind::Followers => d.followers.push(at),
                Kind::Following => d.following.push(at),
                Kind::Posts => {
                    let mut files = vec![];
                    media(v, &mut files);
                    self.post_media.extend(files.iter().map(|f| file_name(f).to_string()));
                    d.posts.push((at, 0));
                    d.pictures.push(Picture { at, path: files.into_iter().next().unwrap_or_default(), story: false });
                }
                Kind::Archived => {
                    let mut files = vec![];
                    media(v, &mut files);
                    self.archived.push((at, files));
                }
                Kind::Stories => {
                    let mut files = vec![];
                    media(v, &mut files);
                    d.stories.push(at);
                    d.pictures.push(Picture { at, path: files.into_iter().next().unwrap_or_default(), story: true });
                }
                Kind::Profile => {}
            }
        }
    }

    pub fn build(self) -> Dataset {
        let mut d = self.data.unwrap_or_else(|| Dataset::new(Platform::Instagram));
        for (at, files) in self.archived {
            if files.iter().any(|f| self.post_media.contains(file_name(f))) {
                continue;
            }
            d.posts.push((at, 0));
            d.pictures.push(Picture { at, path: files.into_iter().next().unwrap_or_default(), story: false });
        }
        // The owner is in every conversation; with a single chat, guess nothing.
        let everywhere = self.seen_in.iter().max_by_key(|(_, n)| **n).filter(|(_, n)| **n > 1).map(|(p, _)| p.clone());
        let me = if self.seen_in.contains_key(&self.display) { self.display } else { everywhere.unwrap_or_default() };
        for (key, msgs) in self.chats {
            let with = key.split_once('\n').map_or("", |k| k.1).to_string();
            let group = self.groups.contains(&key);
            let mut messages = vec![];
            for (t, from, extra, words) in msgs {
                let mine = if me.is_empty() { from != with } else { from == me };
                messages.push((t, mine, words));
                // A call belongs to everyone on it; the rest only to the sender.
                d.extras.extend(extra.filter(|e| mine || e.0 == Extra::Call).map(|(e, n)| (t, e, n)));
            }
            d.chats.push(Chat { with, group, messages });
        }
        d.name = self.username;
        d
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use serde_json::json;

    const T: i64 = 1_767_348_000;

    #[test]
    fn reads_a_spread_out_export() {
        let mut l = Loader::default();
        let files = [
            ("a/likes/liked_posts.json", json!({"likes_media_likes": [
                {"title": "noor", "string_list_data": [{"href": "x", "value": "\u{f0}\u{9f}\u{91}\u{8d}", "timestamp": T}]}]})),
            ("a/likes/liked_comments.json", json!({"likes_comment_likes": [{"title": "noor", "string_list_data": [{"timestamp": T}]}]})),
            ("a/comments/post_comments_1.json", json!([
                {"media_list_data": [{"uri": ""}], "string_map_data": {"Comment": {"value": "caf\u{c3}\u{a9}"}, "Media Owner": {"value": "noor"}, "Time": {"timestamp": T}}}])),
            ("a/followers_and_following/followers_1.json", json!([{"title": "", "string_list_data": [{"value": "b", "timestamp": T}]}])),
            ("a/followers_and_following/following.json", json!({"relationships_following": [{"title": "b", "string_list_data": [{"timestamp": T}]}]})),
            ("a/recent_searches/word_or_phrase_searches.json", json!({"searches_keyword": [{"string_map_data": {"Search": {"value": "ramen"}, "Time": {"timestamp": T}}}]})),
            ("a/media/posts_1.json", json!([{"media": [{"uri": "x", "creation_timestamp": T, "title": ""}]}])),
            ("a/media/stories.json", json!({"ig_stories": [{"uri": "x", "creation_timestamp": T}]})),
            ("a/ads/posts_viewed.json", json!({"impressions_history_posts_seen": [{"string_map_data": {"Author": {"value": "z"}, "Time": {"timestamp": T}}}]})),
            ("a/personal_information.json", json!({"profile_user": [{"string_map_data": {"Username": {"value": "me.ig"}, "Name": {"value": "Me"}}}]})),
            ("a/inbox/b_1/message_1.json", json!({"participants": [{"name": "Bo"}, {"name": "Me"}], "title": "Bo", "messages": [
                {"sender_name": "Me", "timestamp_ms": T * 1000, "content": "hi"}, {"sender_name": "Bo", "timestamp_ms": T * 1000}]})),
            ("a/inbox/b_1/message_2.json", json!({"participants": [{"name": "Bo"}, {"name": "Me"}], "title": "Bo", "messages": [
                {"sender_name": "Me", "timestamp_ms": T * 1000}]})),
        ];
        for (p, v) in &files {
            assert_eq!(l.add_value(p, v), Ok(Platform::Instagram), "{p}");
        }
        let d = l.finish().remove(0);
        assert_eq!(d.name, "me.ig");
        assert_eq!(d.likes[0].1, "noor");
        assert_eq!(d.comments[0].1, "café");
        assert_eq!(d.searches[0].1, "ramen");
        assert_eq!((d.followers.len(), d.following.len(), d.posts.len(), d.stories.len()), (1, 1, 1, 1));
        assert_eq!((d.chats.len(), d.chats[0].messages.len()), (1, 3));
        assert!(!d.chats[0].group);
        assert_eq!(d.chats[0].messages.iter().map(|m| m.2).sum::<u32>(), 1);
        // like + comment like + comment + post + story + 2 sent; views don't count
        assert_eq!(d.activity.len(), 7);
    }

    #[test]
    fn counts_only_typed_words() {
        let n = |v: Value| super::typed_words(&v);
        assert_eq!(n(json!({"content": "see you at 8 😭"})), 4);
        assert_eq!(n(json!({"content": "😭"})), 0);
        assert_eq!(n(json!({"content": "look at this", "share": {"link": "x"}})), 0);
        assert_eq!(n(json!({"content": "Bo sent an attachment."})), 0);
        assert_eq!(n(json!({"content": "Reacted 😂 to your message"})), 0);
        assert_eq!(n(json!({"content": "Liked a message"})), 0);
        assert_eq!(n(json!({"content": "Bo changed the group name to x"})), 0);
    }

    #[test]
    fn reads_label_values_layout() {
        let mut l = Loader::default();
        let v = json!([{"timestamp": T, "media": [], "label_values": [
            {"label": "URL", "value": "x"},
            {"title": "Owner", "dict": [{"dict": [{"label": "Name", "value": "Noor A"}, {"label": "Username", "value": "noor"}]}]}]}]);
        assert_eq!(l.add_value("liked_posts.json", &v), Ok(Platform::Instagram));
        assert_eq!(l.finish()[0].likes[0].1, "noor");
    }

    #[test]
    fn counts_repeated_posts_and_stories_once() {
        let mut l = Loader::default();
        let archived = |uri: &str| json!({"media": [{"uri": uri, "creation_timestamp": T}], "title": "", "creation_timestamp": T + 9});
        let story = json!({"string_map_data": {"Creation Timestamp": {"value": "", "timestamp": T}}});
        let person = json!({"title": "b", "string_list_data": [{"value": "b", "timestamp": T}]});
        let rated = json!({"timestamp": T, "media": [], "label_values": [{"label": "Feedback", "value": "x"}]});
        let files = [
            ("a/media/archived_posts.json", json!({"ig_archived_post_media": [archived("media/archived_posts/1.jpg"), archived("media/archived_posts/2.jpg")]})),
            ("a/media/posts.json", json!([{"timestamp": T, "media": [], "label_values": [{"label": "Media", "media": [{"uri": "media/posts/1.jpg"}]}]}])),
            ("a/media/stories.json", json!({"ig_stories": [{"uri": "s", "creation_timestamp": T}]})),
            ("a/past_instagram_insights/stories.json", json!({"organic_insights_stories": [story]})),
            ("a/followers_and_following/followers_1.json", json!([person])),
            ("a/threads/followers.json", json!({"text_post_app_text_post_app_followers": [person]})),
            ("followers.json", json!({"text_post_app_text_post_app_followers": [person]})),
            ("a/ads/posts_you're_not_interested_in.json", json!([rated])),
        ];
        for (p, v) in &files {
            assert_eq!(l.add_value(p, v), Ok(Platform::Instagram), "{p}");
        }
        let d = l.finish().remove(0);
        assert_eq!((d.posts.len(), d.stories.len(), d.followers.len()), (2, 1, 1));
        let paths: Vec<_> = d.pictures.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(paths, ["media/posts/1.jpg", "s", "media/archived_posts/2.jpg"]);
    }
}
