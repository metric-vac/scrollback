//! TikTok's user_data_tiktok.json.
//!
//! TikTok has renamed and re-nested the export's sections several times
//! ("Activity" became "Your Activity", "Video Browsing History" became "Watch
//! History", ...), so sections are looked up by name at any depth instead of by
//! a fixed path.

use super::{Chat, Dataset, Extra, Platform};
use crate::clock;
use chrono::NaiveDateTime;
use serde_json::Value;

/// None when this isn't a TikTok export.
pub fn read(root: &Value) -> Option<Dataset> {
    const SECTIONS: [&str; 8] = [
        "activity", "youractivity", "likesandfavorites", "comment", "directmessage", "directmessages", "profile",
        "profileandsettings",
    ];
    if !root.as_object()?.keys().any(|k| SECTIONS.contains(&norm(k).as_str())) {
        return None;
    }
    let name = find(root, "username", &|v| v.as_str().is_some_and(|s| !s.is_empty()))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut chats = Vec::new();
    collect_chats(root, &name, &mut chats);
    let likes = dates(root, &["ItemFavoriteList", "Like List"]);
    let mut extras: Vec<_> = [
        (["FavoriteVideoList", "Favorite Videos"], Extra::Saved),
        (["FavoriteSoundList", "Favorite Sounds"], Extra::Sound),
        (["RepostList", "Reposts"], Extra::Repost),
    ]
    .into_iter()
    .flat_map(|(names, e)| dates(root, &names).into_iter().map(move |t| (t, e, 1)))
    .collect();
    live_comments(root, &mut extras);
    Some(Dataset {
        watches: dates(root, &["Watch History", "Video Browsing History"]),
        likes: likes.into_iter().map(|t| (t, String::new())).collect(),
        shares: dates(root, &["ShareHistoryList", "Share History"]),
        followers: dates(root, &["FansList", "Follower"]),
        following: dates(root, &["Following"]),
        searches: dated_text(root, &["SearchList", "Searches"], "searchterm"),
        comments: dated_text(root, &["CommentsList"], "comment"),
        posts: section(root, &["Posts", "Videos"])
            .iter()
            .filter_map(|v| Some((date(v)?, field(v, "likes").and_then(number).unwrap_or(0))))
            .collect(),
        chats,
        extras,
        name,
        ..Dataset::new(Platform::TikTok)
    })
}

/// Key comparison ignores case, spaces and punctuation.
fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Depth-first search for a value stored under `key` that satisfies `ok`.
fn find<'a>(v: &'a Value, key: &str, ok: &dyn Fn(&Value) -> bool) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m
            .iter()
            .find(|(k, v)| norm(k) == key && ok(v))
            .map(|(_, v)| v)
            .or_else(|| m.values().find_map(|v| find(v, key, ok))),
        // Lists hold thousands of entries and never contain sections.
        _ => None,
    }
}

fn first_list(v: &Value) -> Option<&Vec<Value>> {
    match v {
        Value::Array(a) => Some(a),
        Value::Object(m) => m.values().find_map(first_list),
        _ => None,
    }
}

fn section<'a>(root: &'a Value, names: &[&str]) -> &'a [Value] {
    names
        .iter()
        .find_map(|n| find(root, &norm(n), &|v| first_list(v).is_some()))
        .and_then(first_list)
        .map_or(&[], Vec::as_slice)
}

fn field<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object()?.iter().find(|(k, _)| norm(k) == key).map(|(_, v)| v)
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// Export timestamps are UTC ("2026-03-01 21:04:11", sometimes with a " UTC" suffix).
fn date(v: &Value) -> Option<NaiveDateTime> {
    date_at(v, "date")
}

fn date_at(v: &Value, key: &str) -> Option<NaiveDateTime> {
    let s = field(v, key)?.as_str()?.get(..19)?.replace('T', " ");
    let utc = NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S").ok()?;
    clock::local(utc.and_utc().timestamp())
}

fn dates(root: &Value, names: &[&str]) -> Vec<NaiveDateTime> {
    section(root, names).iter().filter_map(date).collect()
}

fn dated_text(root: &Value, names: &[&str], key: &str) -> Vec<(NaiveDateTime, String)> {
    section(root, names)
        .iter()
        .filter_map(|v| Some((date(v)?, field(v, key)?.as_str()?.to_string())))
        .collect()
}

/// Comments typed while watching someone's LIVE, which is keyed by its id.
fn live_comments(root: &Value, out: &mut Vec<(NaiveDateTime, Extra, u32)>) {
    let Some(Value::Object(lives)) = find(root, "watchlivemap", &Value::is_object) else { return };
    let comments = lives.values().filter_map(|l| field(l, "comments")?.as_array()).flatten();
    out.extend(comments.filter_map(|c| date_at(c, "commenttime")).map(|t| (t, Extra::LiveChat, 1)));
}

/// Conversations are keyed "Chat History with <name>:", groups "Group Chat with <id>:".
fn collect_chats(v: &Value, me: &str, out: &mut Vec<Chat>) {
    let Value::Object(m) = v else { return };
    for (k, v) in m {
        let with = k.strip_prefix("Chat History with ").map(|w| w.trim_end_matches(':').trim().to_string());
        // A group's key holds only an id, which means nothing to the viewer.
        let group = k.starts_with("Group Chat with ");
        let groups = out.iter().filter(|c| c.with.starts_with("group chat ") || c.with == "your group chat").count();
        let group_name = || if groups == 0 { "your group chat".to_string() } else { format!("group chat {}", groups + 1) };
        match (with.or_else(|| group.then(group_name)), v) {
            (Some(with), Value::Array(list)) => {
                let messages: Vec<_> = list
                    .iter()
                    .filter_map(|msg| {
                        let from = field(msg, "from").and_then(Value::as_str).unwrap_or_default();
                        // Without the viewer's name, only a one-to-one chat says who is who.
                        let mine = if me.is_empty() { !group && from != with } else { from == me };
                        Some((date(msg)?, mine, 0))
                    })
                    .collect();
                out.push(Chat { with, group, messages });
            }
            _ => collect_chats(v, me, out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use serde_json::json;

    fn load(v: &serde_json::Value) -> Option<Dataset> {
        let mut l = Loader::default();
        l.add_value("user_data_tiktok.json", v).ok()?;
        l.finish().pop()
    }

    #[test]
    fn reads_current_layout() {
        let d = load(&json!({
            "Comment": {"Comments": {"CommentsList": [{"date": "2026-01-02 10:00:00", "comment": "so real"}]}},
            "Direct Message": {"Direct Messages": {"ChatHistory": {
                "Chat History with ana:": [
                    {"Date": "2026-01-02 10:00:00", "From": "me", "Content": "hi"},
                    {"Date": "2026-01-02 10:01:00", "From": "ana", "Content": "yo"}]}}},
            "Likes and Favorites": {"Like List": {"ItemFavoriteList": [{"date": "2026-01-02 10:00:00", "link": "x"}]}},
            "Post": {"Posts": {"VideoList": [{"Date": "2026-01-02 10:00:00", "Likes": "12"}]}},
            "Profile And Settings": {
                "Follower": {"FansList": [{"Date": "2026-01-02 10:00:00", "UserName": "a"}]},
                "Following": {"Following": null},
                "Profile Info": {"ProfileMap": {"userName": "me"}}},
            "TikTok Live": {"Watch Live History": {"WatchLiveMap": null}},
            "Your Activity": {
                "Searches": {"SearchList": [{"Date": "2026-01-02 10:00:00", "SearchTerm": "ramen"}]},
                "Share History": {"ShareHistoryList": null},
                "Watch History": {"VideoList": [
                    {"Date": "2026-01-02 10:05:00", "Link": "b"},
                    {"Date": "2026-01-02 10:00:00", "Link": "a"}]}}
        }))
        .unwrap();
        assert_eq!(d.name, "me");
        assert_eq!(d.watches.len(), 2);
        assert!(d.watches[0] < d.watches[1]);
        assert_eq!((d.likes.len(), d.comments.len(), d.searches.len()), (1, 1, 1));
        assert_eq!(d.posts[0].1, 12);
        assert_eq!((d.followers.len(), d.following.len(), d.shares.len()), (1, 0, 0));
        assert_eq!(d.chats[0].with, "ana");
        assert_eq!(d.chats[0].messages.iter().filter(|m| m.1).count(), 1);
    }

    #[test]
    fn reads_saves_reposts_lives_and_groups() {
        let d = load(&json!({
            "Direct Message": {
                "Direct Messages": {"ChatHistory": {"Chat History with ana:": [{"Date": "2026-01-02 10:00:00", "From": "me"}]}},
                "Group Chat": {"GroupChat": {
                    "Group Chat with Group_Chat_1:": [
                        {"Date": "2026-01-02 10:00:00", "From": "me"},
                        {"Date": "2026-01-02 10:01:00", "From": "ana"}],
                    "Group Chat with Group_Chat_2:": [{"Date": "2026-01-02 10:00:00", "From": "bo"}]}}},
            "Likes and Favorites": {
                "Favorite Sounds": {"FavoriteSoundList": [{"Date": "2026-01-02 10:00:00", "Link": "x"}]},
                "Favorite Videos": {"App": 1, "FavoriteVideoList": [
                    {"Date": "2021-07-10 10:00:00", "Link": "x"}, {"Date": "2026-01-02 10:00:00", "Link": "y"}]},
                "Like List": {"App": 1, "ItemFavoriteList": [{"date": "2026-01-02 10:00:00", "link": "x"}]}},
            "Profile And Settings": {"Profile Info": {"ProfileMap": {"userName": "me"}}},
            "TikTok Live": {"Watch Live History": {"WatchLiveMap": {
                "7500000000000000001": {"Comments": [
                    {"CommentTime": "2026-01-02 10:00:00", "CommentContent": "hi", "RawTime": 1},
                    {"CommentTime": "2026-01-02 10:01:00", "CommentContent": "yo", "RawTime": 2}],
                    "Questions": null, "WatchTime": "2026-01-02 10:00:00", "Link": ""},
                "7500000000000000002": {"Comments": null, "Questions": null, "WatchTime": "2026-01-03 10:00:00", "Link": ""}}}},
            "Your Activity": {"Reposts": {"RepostList": [{"Date": "2026-01-02 10:00:00", "Link": "x"}]}}
        }))
        .unwrap();
        let count = |e| d.extras.iter().filter(|x| x.1 == e).count();
        assert_eq!((count(Extra::Saved), count(Extra::Sound), count(Extra::Repost), count(Extra::LiveChat)), (2, 1, 1, 2));
        assert_eq!(d.likes.len(), 1);
        let names: Vec<_> = d.chats.iter().map(|c| c.with.as_str()).collect();
        assert_eq!(names, ["ana", "your group chat", "group chat 2"]);
        assert_eq!(d.chats[1].messages.iter().filter(|m| m.1).count(), 1);
    }

    #[test]
    fn reads_older_layout() {
        let d = load(&json!({
            "Activity": {
                "Video Browsing History": {"VideoList": [{"Date": "2022-04-20 23:17:46 UTC", "VideoLink": "x"}]},
                "Like List": {"ItemFavoriteList": [{"Date": "2022-04-20 23:17:46", "VideoLink": "x"}]}},
            "Video": {"Videos": {"VideoList": [{"Date": "2022-04-20 23:17:46", "Link": "x", "Likes": 3}]}},
            "Profile": {"Profile Information": {"ProfileMap": {"userName": "old"}}}
        }))
        .unwrap();
        assert_eq!((d.watches.len(), d.likes.len(), d.posts[0].1), (1, 1, 3));
        assert_eq!(d.name, "old");
    }

    #[test]
    fn rejects_other_files() {
        let mut l = Loader::default();
        assert_eq!(l.add("a.json", b"hello"), Err(Reject::NotJson));
        assert_eq!(l.add("a.json", b"{\"a\": [1]}"), Err(Reject::Unknown));
        assert_eq!(l.add("a.json", b"[]"), Err(Reject::Unknown));
        assert!(l.finish().is_empty());
    }
}
