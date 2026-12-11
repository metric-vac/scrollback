# Scrollback

A website that plays a TikTok, Instagram or YouTube data export back as an interactive, animated "wrapped". It detects the platform from the file and takes on that app's look and motion. The folder is still called `tiktok_wrapped` because it began as a TikTok-only desktop app. "Scrollback" is a name Claude picked; the user hasn't objected, but it isn't settled.

`README.md` covers features, controls, privacy, how the numbers are worked out, and deployment. This file is for picking the work back up.

## Where things stand (11 December 2026)

- The site works and the user loves it.
- Everything is committed on `master`. The user says when to commit.
- The user chose to publish it as a **public** GitHub repo, `metric-vac/scrollback`, with the site on GitHub Pages, built by `.github/workflows/pages.yml` on each push to `master`. Commits use the GitHub noreply email, set in this repo's git config; the history was rewritten to use it. Ask before each push.
- Their real YouTube export is in `youtube/` (6.4 GB of zips, git-ignored, mostly their own uploaded videos). It loads and plays. Its history came as HTML, so the YouTube parser now reads that as well as JSON.
- Their real Instagram export is in `Instagram/` (one zip, git-ignored). It loads and plays, its totals matched an independent count, and all 333 of its post and story pictures decode.
- Added on 11 December 2026: the viewer's own pictures, a page of firsts, "And the little things" (Instagram), and YouTube's comments, live chats, uploads and playlists.
- The user has requested their TikTok export and is waiting for it.

## Next

1. Get the user's verdict on the pages Claude hasn't seen with real data: anything with names, titles, searches, words, chats or their pictures. Claude only looked at number pages, and checked the rest with made-up data. "All time" and 2023 are the fullest periods on Instagram; 2026 has few stories and no posts.
2. When the TikTok export arrives, compare its file and key names with `data/tiktok.rs` first, then count independently and compare, as was done for the other two. Expect surprises: both real exports broke assumptions.
3. An idea offered but not answered: more designed letter tiles for YouTube channels, or real channel pictures as an off-by-default option that says what it sends.
4. Before every push, check that no export files are tracked. `.gitignore` covers zips, history and `user_data` files, and the `youtube/`, `Instagram/` and `TikTok/` folders, but **not** an export unzipped anywhere else.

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
- `Extra` in `data/mod.rs` holds small habits (posts sent, calls, saves, polls, voice notes, live chats). Instagram shows them on their own page, YouTube on "What you put back in".
- `data/takeout_csv.rs` recognises YouTube's CSVs by their English column names. Subscriptions are skipped because they have no dates.
- The viewer's own posts and stories appear on the total, firsts and posts pages. Rust sends a `pictures` event with the paths it wants for that period; `site.js` decodes and shrinks them (a still for videos) and returns pixels through `sb_photo`. Never include pictures from messages. Native `--export` has no pictures, so check those pages in a browser.
- Neither export has profile pictures, and fetching them would break the promise that the site contacts nobody, so channels and accounts are letters on purpose.
- Instagram repeats itself: `archived_posts.json` can list the same posts as `posts.json` (matched by media file name), and `past_instagram_insights/stories.json` lists every story again. Threads files and ad feedback are skipped on purpose.
- TikTok is the least certain parser now. Its older layout was confirmed from published code; the newer one was not. YouTube's field names match Google's schema reference.
- YouTube HTML dates are already in the account's time zone and are used as printed. Only English month names are understood.
- GitHub Pages can't send headers, so `web/index.html` repeats the server's CSP as a `<meta>` tag (without `frame-ancestors`). Change both together.
- `site.js` is a plain script: a top-level `const` named like a browser global (`history`, `open`) hides it.
- Each new drop replaces that platform's earlier data, so several zips from one export must be selected together.
- macroquad is pinned because `web/gl.js` must match its miniquad version. That file also has one local edit, a 2x cap on pixel density.
- Shader noise must not use the usual `sin(dot(...))` hash: it broke at large coordinates and left a black wedge across the page.
- `Feed::warm` draws every page once before a show starts, so glyphs aren't created mid-animation.
- Tested in headless Chromium only, at desktop and phone sizes. Not tested: Firefox, Safari, a real phone, dragging files onto the page.

## Privacy

Exports contain private messages. The user keeps theirs in the git-ignored folders above; never commit them or send their contents anywhere.

To debug a parser, look at file names, key names and counts, not text or pictures. Print only fields known to be safe: a script that tried to mask text with a regex once let real comments through. Delete unpacked copies when done.

## Getting the data

Menu names vary a little by app version. Times are typical, not guaranteed.

**Instagram** (under an hour to a day or two)
1. Profile, menu, Accounts Center, Your information and permissions, Export your information.
2. Create export, pick the account, Export to device.
3. Format **JSON** (not HTML), date range **All time**, media quality Medium or better, since the site shows posts and stories.
4. Optional, for a faster export: keep only likes, comments, messages, searches, followers and following, posts and stories, saved posts, story interactions, and personal information.
5. Download the zip from the same page when the email arrives. The link expires after a few days.

**YouTube** (minutes to a few hours, the fastest)
1. takeout.google.com, Deselect all, tick YouTube and YouTube Music.
2. Under "All YouTube data included", keep history, comments, live chats and playlists. Leave out videos, which can be gigabytes.
3. Export as a zip. HTML (the default) and JSON history both work; for an account not in English, pick JSON under "Multiple formats".

**TikTok** (a day to several days)
1. Settings and privacy, Account, Download your data.
2. Choose **JSON**, not TXT. Check back daily, since the download is only available for a few days.

Then open the site, click Choose files, and select the zip.
