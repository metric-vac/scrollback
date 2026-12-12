//! Recognises export files and gathers them into one [`Dataset`] per platform.

mod instagram;
mod takeout_csv;
mod tiktok;
mod youtube;

use chrono::NaiveDateTime;
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Platform {
    TikTok,
    Instagram,
    YouTube,
}

impl Platform {
    pub const ALL: [Platform; 3] = [Platform::TikTok, Platform::Instagram, Platform::YouTube];

    pub fn name(self) -> &'static str {
        ["TikTok", "Instagram", "YouTube"][self as usize]
    }
    pub fn slug(self) -> &'static str {
        ["tiktok", "instagram", "youtube"][self as usize]
    }
}

/// Smaller habits that only some exports record.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Extra {
    /// Posts sent to someone in a message.
    Sent,
    /// Counted in seconds.
    Call,
    Saved,
    /// Polls, quizzes, sliders and questions answered.
    Vote,
    Voice,
    LiveChat,
    /// Sounds kept for later (TikTok).
    Sound,
    /// Someone else's video put on the viewer's own profile (TikTok).
    Repost,
}

impl Extra {
    pub const COUNT: usize = 8;
}

pub struct Chat {
    pub with: String,
    /// More than two people.
    pub group: bool,
    /// When each message was sent, whether the account owner sent it, and how
    /// many words were typed in it (0 where the parser doesn't count them).
    pub messages: Vec<(NaiveDateTime, bool, u32)>,
}

pub struct View {
    pub at: NaiveDateTime,
    pub title: String,
    pub by: String,
}

/// A photo or video the account owner posted.
#[derive(Clone, PartialEq, Debug)]
pub struct Picture {
    pub at: NaiveDateTime,
    /// Where it sits in the export, or empty if the export doesn't say.
    pub path: String,
    pub story: bool,
}

/// Everything the slides need. Fields a platform doesn't export stay empty.
pub struct Dataset {
    pub platform: Platform,
    pub name: String,
    /// What the clock, weekday and calendar count: videos watched, or for
    /// Instagram every like, comment, message sent, post and story.
    pub activity: Vec<NaiveDateTime>,
    pub watches: Vec<NaiveDateTime>,
    /// YouTube: each watch's video id, where the link gives one.
    pub played: Vec<(NaiveDateTime, String)>,
    /// YouTube's Watch later playlist: when each video was added, and its id.
    pub watch_later: Vec<(NaiveDateTime, String)>,
    /// Watches whose title and channel are known.
    pub views: Vec<View>,
    pub songs: Vec<View>,
    /// With the account that posted the liked thing, when known.
    pub likes: Vec<(NaiveDateTime, String)>,
    pub shares: Vec<NaiveDateTime>,
    pub followers: Vec<NaiveDateTime>,
    pub following: Vec<NaiveDateTime>,
    pub searches: Vec<(NaiveDateTime, String)>,
    pub comments: Vec<(NaiveDateTime, String)>,
    /// Things posted and the likes each one received.
    pub posts: Vec<(NaiveDateTime, u64)>,
    pub stories: Vec<NaiveDateTime>,
    pub chats: Vec<Chat>,
    /// Posts and stories, oldest first.
    pub pictures: Vec<Picture>,
    /// With how many, or how long.
    pub extras: Vec<(NaiveDateTime, Extra, u32)>,
}

impl Dataset {
    pub fn new(platform: Platform) -> Dataset {
        Dataset {
            platform,
            name: String::new(),
            activity: vec![],
            watches: vec![],
            played: vec![],
            watch_later: vec![],
            views: vec![],
            songs: vec![],
            likes: vec![],
            shares: vec![],
            followers: vec![],
            following: vec![],
            searches: vec![],
            comments: vec![],
            posts: vec![],
            stories: vec![],
            chats: vec![],
            pictures: vec![],
            extras: vec![],
        }
    }

    /// Sorts everything and works out `activity`. Call once all files are in.
    fn finish(mut self) -> Option<Dataset> {
        self.watches.sort();
        self.played.sort();
        self.watch_later.sort();
        self.views.sort_by_key(|v| v.at);
        self.songs.sort_by_key(|v| v.at);
        self.likes.sort();
        self.searches.sort();
        self.comments.sort();
        self.posts.sort();
        self.pictures.sort_by_key(|p| p.at);
        self.activity = if self.platform == Platform::Instagram {
            let sent = self.chats.iter().flat_map(|c| c.messages.iter().filter(|m| m.1).map(|m| m.0));
            let mut all: Vec<_> = (self.activity.iter().copied())
                .chain(self.likes.iter().map(|l| l.0))
                .chain(self.comments.iter().map(|c| c.0))
                .chain(self.posts.iter().map(|p| p.0))
                .chain(self.stories.iter().copied())
                .chain(sent)
                .collect();
            all.sort();
            all
        } else {
            self.watches.clone()
        };
        let empty = self.activity.is_empty()
            && self.likes.is_empty()
            && self.searches.is_empty()
            && self.comments.is_empty()
            && self.chats.is_empty()
            && self.songs.is_empty()
            && self.posts.is_empty();
        (!empty).then_some(self)
    }
}

#[derive(Debug, PartialEq)]
pub enum Reject {
    NotJson,
    /// Readable, but not from a platform we know.
    Unknown,
}

/// Takes files one at a time, so a big export never has to fit in memory whole.
#[derive(Default)]
pub struct Loader {
    tiktok: Option<Dataset>,
    youtube: Option<Dataset>,
    instagram: Option<instagram::Parts>,
}

impl Loader {
    /// `path` is the file's name, with folders when they're known.
    pub fn add(&mut self, path: &str, bytes: &[u8]) -> Result<Platform, Reject> {
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        if bytes.trim_ascii_start().starts_with(b"<") {
            return self.add_youtube(|d| youtube::read_html(&String::from_utf8_lossy(bytes), d));
        }
        if path.to_lowercase().ends_with(".csv") {
            return self.add_youtube(|d| takeout_csv::read(path, &String::from_utf8_lossy(bytes), d));
        }
        let root: Value = serde_json::from_slice(bytes).map_err(|_| Reject::NotJson)?;
        self.add_value(path, &root)
    }

    /// HTML and CSV only ever come from YouTube. `read` says if it knew the file.
    fn add_youtube(&mut self, read: impl FnOnce(&mut Dataset) -> bool) -> Result<Platform, Reject> {
        // An empty dataset left behind by an unknown file is dropped in `finish`.
        let known = read(self.youtube.get_or_insert_with(|| Dataset::new(Platform::YouTube)));
        if known { Ok(Platform::YouTube) } else { Err(Reject::Unknown) }
    }

    pub fn add_value(&mut self, path: &str, root: &Value) -> Result<Platform, Reject> {
        if youtube::is(root) {
            youtube::read(root, self.youtube.get_or_insert_with(|| Dataset::new(Platform::YouTube)));
            Ok(Platform::YouTube)
        } else if instagram::is(path, root) {
            self.instagram.get_or_insert_default().read(path, root);
            Ok(Platform::Instagram)
        } else if let Some(d) = tiktok::read(root) {
            self.tiktok = Some(d);
            Ok(Platform::TikTok)
        } else {
            Err(Reject::Unknown)
        }
    }

    pub fn finish(self) -> Vec<Dataset> {
        let parts = [self.tiktok, self.instagram.map(instagram::Parts::build), self.youtube];
        parts.into_iter().flatten().filter_map(Dataset::finish).collect()
    }
}
