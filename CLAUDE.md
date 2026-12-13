# Scrollback

A website that plays a TikTok, Instagram or YouTube data export back as an interactive, animated "wrapped". It detects the platform from the file and takes on that app's look and motion. It began as a TikTok-only desktop app called `tiktok_wrapped`; the folder is now `scrollback`. After that rename the server's build script kept the old path until `touch server/build.rs`. "Scrollback" is a name Claude picked; the user hasn't objected, but it isn't settled.

`README.md` covers features, controls, privacy, how the numbers are worked out, and deployment. This file is for picking the work back up.

## Where things stand (12 December 2026)

- The site works and the user loves it.
- Everything is committed on `master`. The user says when to commit.
- The user chose to publish it as a **public** GitHub repo, `metric-vac/scrollback`, with the site on GitHub Pages, built by `.github/workflows/pages.yml` on each push to `master`. Commits use the GitHub noreply email, set in this repo's git config; the history was rewritten to use it. Ask before each push.
- Their real YouTube export is in `youtube/` (6.4 GB of zips, git-ignored, mostly their own uploaded videos). It loads and plays. Its history came as HTML, so the YouTube parser now reads that as well as JSON.
- Their real Instagram export is in `Instagram/` (one zip, git-ignored). It loads and plays, its totals matched an independent count, and all 333 of its post and story pictures decode.
- Added on 11 December 2026: the viewer's own pictures, a page of firsts, "And the little things" (Instagram), and YouTube's comments, live chats, uploads and playlists.
- Their real TikTok export is in `tiktok/` (one zip holding `user_data_tiktok.json`, git-ignored). On 12 December 2026 it was checked: every count the parser produces matched an independent count, and the zip plays in headless Chromium without errors.
- Added on 12 December 2026 for TikTok and YouTube: a page after the hours, "In those N hours, you could have", with a random set of things (a language, the Camino de Santiago, a yoga teacher qualification, building a canoe…) that fit in the hours together, picked fresh for each show (the user wanted one random set, not several to tap through). The user asked for these to be varied and not cooking, piano or astrophysics; there are 38 since 12 December 2026. Since 13 December the user wants the set to fill the hours, with only 5 to 15 left over; to manage that, the things in `AGAIN` (walks, rides, books, builds) can repeat, up to 3 times (more past 3,000 hours). The hours come from web sources, noted beside each item. Checked in headless Chromium with the caption and username showing: an earlier version ran into them, which the native `--export` hides, so check this page in a browser.
- Added on 12 December 2026 for Instagram, after "The people you messaged most": "Who texts first?" (who opens each conversation after 6 quiet hours), "You usually reply in" (median reply times, you and them, per chat) and "You typed N words in messages" (compared with a book, plus typing time at 36 words a minute). Group chats are left out of the first two. Words skip shares, media, calls, reactions and Instagram's own lines such as "sent an attachment". Claude saw the words page with real data, the other two only with demo data, since they show names. All three play in headless Chromium with the real export.
- Added on 12 December 2026: a share button on every platform's controls, and "Share image" on the summary card. It uses the Web Share API with the PNG; where that can't share files (desktop Linux, for one), it saves the image and says so. The user confirmed the site works fine on their phone, but the share sheet itself hasn't been seen on a phone yet.
- Added on 12 December 2026, all platforms: "Your biggest day" (the date, count, first and last times, an hour-by-hour chart) and "Your longest break" (the longest gap between active days, on a timeline). The break page is left out when there's no gap of 2 days or more, which is the case for the user's TikTok. YouTube: "Watch later?" counts videos in `Watch later videos.csv` never played after being added (the user's: 684 saved, 216 never watched). Only the English file name is recognised. Watch later no longer counts toward "videos saved to playlists".
- Added on 13 December 2026: "Who did you message the most?" (Instagram, TikTok; before the chats page) and "Which channel did you watch the most?" (YouTube; before the channels page), three choices to tap before the answer; and "2026 vs 2025" (before the scroll type), the same calendar stretch in both years, each number only if its history covers last year and both years have 10 or more. The user's TikTok gets no year page (watch history starts June 2026). With the real exports, numbers only: YouTube 2026 vs 2025 is 7,647 vs 4,968 videos and 540 vs 405 hours. Instagram gets the page for 2023 to 2026. Claude checked both pages in headless Chromium with demo data only, since they show names. The YouTube demo now has a lighter previous year so the page appears. The "scroll type" card the user asked for as idea 10 already existed: Claude had suggested it by mistake.
- Added on 13 December 2026, all platforms: "Scroll bingo" (a 3×3 card with a free middle; the squares are in `bingo()`). Real exports: Instagram 2024 gets 1 line, YouTube 2025 gets 5, heavy years fill the card ("FULL CARD!"). A "Spot the fake" page was added the same day and removed at the user's request.
- Added on 13 December 2026 for TikTok, after "you could have": "Your feed moved 10.4 km" (the user's 2026), one screen of about 15 cm per video, stacked against the Eiffel Tower, Burj Khalifa or Everest. No study measures thumb travel per swipe, so it's worded as the feed's distance; 15.2 cm is a screen height used in published scrolling estimates. Instagram and YouTube have no swipe counts, so they don't get it.
- Added on 12 December 2026 for TikTok: favourites, reposts, LIVE comments and saved sounds on "And the little things", group chats, a page of firsts (comment, message, search), a note on the Total page when watch history starts late, and a summary that leaves out zeros.

## Next

1. Get the user's verdict on the pages Claude hasn't seen with real data: anything with names, titles, searches, words, chats or their pictures. Claude only looked at number pages, and checked the rest with made-up data. "All time" and 2023 are the fullest periods on Instagram; 2026 has few stories and no posts. On TikTok, "All time" and 2026 are full; 2021 to 2025 only have comments, posts, favourites and (from 2024) chats.
2. TikTok sections still unread, by choice so far: hashtags, profile views, mini drama history, gifts and coins, login history, ads. Login history and ads stay out.
3. An idea offered but not answered: more designed letter tiles for YouTube channels, or real channel pictures as an off-by-default option that says what it sends.
4. Instagram has no watch time (`videos_watched.json` covers only the last week), so it has no hours page. The message pages could also work for TikTok chats, which would need words counted from TikTok's `Content` field; not offered yet.
5. Before every push, check that no export files are tracked. `.gitignore` covers zips, history and `user_data` files, and the `youtube/`, `Instagram/` and `TikTok/` folders, but **not** an export unzipped anywhere else.

## Run and check

```sh
cargo run --release                  # http://localhost:8080
cargo run --release -- --port 3000   # if 8080 is taken
cargo run --release -- --public      # reachable from a phone on the same Wi-Fi
cargo test --workspace
cargo clippy --workspace --release
cargo clippy -p app --release --target wasm32-unknown-unknown   # web.rs is only checked here

# Save every slide as a PNG, no browser needed (opens a window while it works)
cargo run --release -p app -- --demo instagram --export /tmp/shots
# The same with real files or an unzipped export folder
cargo run --release -p app -- path/to/export --export /tmp/shots
```

To test the real site, drive `chromium-browser --headless=new` over its debugging port from a Node script: set files on `#files`, wait for `body.playing`, and catch exceptions. That caught a bug the tests missed. ffmpeg on this machine can't write H.264, so a generated test video won't play in Chromium.

Needs `rustup target add wasm32-unknown-unknown` once per machine; already done on this one.

## How it fits together

- `server/build.rs` compiles `app` to WebAssembly and embeds the whole site in the `scrollback` binary. Changes to `app/` or `web/` need a rebuild and restart.
- `app/src/data/`: one parser per platform, all producing a `Dataset`. `stats.rs` turns that into numbers.
- `app/src/slides.rs` draws pages, `feed.rs` handles navigation and controls, `gfx.rs` has fonts, shapes and shaders.
- `app/src/web.rs` and `web/site.js` are the two ends of the browser bridge. Unzipping happens in `site.js`.
- `app/src/demo.rs` writes sample exports in each platform's real format for the native `--demo` command. The website has no samples: the user had those buttons removed.

## Things worth knowing

- Instagram's parser was checked against a real December 2026 export, which mixes `label_values`, `string_list_data` and `string_map_data` files. Other dates and languages may differ.
- Pages only claim what the data supports: "kept saying" and "kept coming back to" need something that happened more than once, otherwise the page is left out.
- `Extra` in `data/mod.rs` holds small habits (posts sent, calls, saves, polls, voice notes, live chats, saved sounds, reposts). Instagram and TikTok show them on their own page, YouTube on "What you put back in".
- `data/takeout_csv.rs` recognises YouTube's CSVs by their English column names. Subscriptions are skipped because they have no dates.
- The viewer's own posts and stories appear on the total, firsts and posts pages. Rust sends a `pictures` event with the paths it wants for that period; `site.js` decodes and shrinks them (a still for videos) and returns pixels through `sb_photo`. Never include pictures from messages. Native `--export` has no pictures, so check those pages in a browser.
- Neither export has profile pictures, and fetching them would break the promise that the site contacts nobody, so channels and accounts are letters on purpose.
- Instagram repeats itself: `archived_posts.json` can list the same posts as `posts.json` (matched by media file name), and `past_instagram_insights/stories.json` lists every story again. Threads files and ad feedback are skipped on purpose.
- TikTok's December 2026 layout is confirmed from the user's export. Its older layout was confirmed from published code. Watch history starts on 11 June 2026, likes on 22 September and searches and shares in 2026, while comments, posts, favourites and followers go back to 2021: TikTok keeps only recent history, so `Stats::watch_from` notes it on the Total page.
- In TikTok's export, "Like List" (`ItemFavoriteList`) is likes and "Favorite Videos" (`FavoriteVideoList`) is saves, despite the names. Group chats are keyed only by an id, so they're called "your group chat". LIVE comments are under `WatchLiveMap`, keyed by LIVE id.
- YouTube's field names match Google's schema reference.
- YouTube HTML dates are already in the account's time zone and are used as printed. Only English month names are understood.
- `server/build.rs` adds `?v=<hash>` to `gl.js`, `site.js`, `site.css` (in `index.html`) and `app.wasm` (in `site.js`), so phones can't run an old build; GitHub Pages caches files for 10 minutes. If those references change in `web/`, the build stops and says which one it can't find. After a push, an open tab still needs a reload.
- GitHub Pages can't send headers, so `web/index.html` repeats the server's CSP as a `<meta>` tag (without `frame-ancestors`). Change both together.
- `site.js` is a plain script: a top-level `const` named like a browser global (`history`, `open`) hides it.
- Each new drop replaces that platform's earlier data, so several zips from one export must be selected together.
- macroquad is pinned because `web/gl.js` must match its miniquad version. That file also has one local edit, a 2x cap on pixel density.
- Shader noise must not use the usual `sin(dot(...))` hash: it broke at large coordinates and left a black wedge across the page.
- Big numbers once drew as black boxes on a friend's Huawei phone (14 December 2026): the headline font's glyph atlas grew to 8192×8192, past what many phone GPUs allow. Macroquad repacks glyphs in random order into rows as tall as their tallest, so mixed sizes waste most of the atlas. `gfx.rs` now loads a separate font object per size band (`band()`, sizes within 25% share one), and `raster()` snaps large type to a ladder 20% apart. All three real exports now stay at 2048 or less at phone and desktop sizes. To check, wrap `texImage2D` in headless Chromium and log the largest size. Not yet confirmed on the Huawei itself.
- `Feed::warm` draws every page once before a show starts, so glyphs aren't created mid-animation.
- YouTube logs "glBindTexture called with an already deleted texture ID 30" once in headless Chromium. It happened before the 12 December changes too and nothing visibly breaks.
- Tested in headless Chromium only, at desktop and phone sizes. Not tested: Firefox, Safari, a real phone, dragging files onto the page.

## Privacy

Exports contain private messages. The user keeps theirs in the git-ignored folders above; never commit them or send their contents anywhere.

To debug a parser, look at file names, key names and counts, not text or pictures. Print only fields known to be safe: a script that tried to mask text with a regex once let real comments through. Delete unpacked copies when done.

## Getting the data

Menu names vary a little by app version. Times are typical, not guaranteed.

**Instagram** (under an hour to a day or two)
1. Profile, the three lines, Meta account, Your information and permissions, Export your information.
2. Create export, choose the account, Export to device.
3. Format **JSON** (not HTML), media quality Medium or better (the site shows posts and stories), date range **All time**.
4. Check that Customize information says **All available information**, then Start export.
5. Download the zip from the same page when the email arrives. The link expires after a few days.

**YouTube** (minutes to a few hours, the fastest)
1. takeout.google.com, Deselect all, tick YouTube and YouTube Music.
2. Under "All YouTube data included", keep history, comments, live chats and playlists. Leave out videos, which can be gigabytes.
3. Export as a zip. HTML (the default) and JSON history both work; for an account not in English, pick JSON under "Multiple formats".

**TikTok** (a day to several days)
1. Settings and privacy, Account, Download your data.
2. Choose **JSON**, not TXT. Check back daily, since the download is only available for a few days.

Then open the site, click Choose files, and select the zip.
