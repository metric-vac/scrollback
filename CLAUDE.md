# Scrollback

A website that plays a TikTok, Instagram or YouTube data export back as an interactive, animated "wrapped". It detects the platform from the file and takes on that app's look and motion. The folder is still called `tiktok_wrapped` because it began as a TikTok-only desktop app. "Scrollback" is a name Claude picked; the user hasn't objected, but it isn't settled.

`README.md` covers features, controls, privacy, how the numbers are worked out, and deployment. This file is for picking the work back up.

## Where things stand (11 December 2026)

- The site works and the user loves it.
- First commit is `dab4dd4` on `master`, local only. There is no remote.
- **Don't upload anything to GitHub yet.** The user said so explicitly. They want to try real Instagram data first, then decide.
- The user has requested their TikTok export and is waiting for it. They asked how to export from Instagram (steps below).

## Next

1. Run the user's real exports through the site, and fix any slide that is missing or wrong. So far it has only seen made-up data.
2. Then talk about GitHub. Before any push:
   - Confirm with the user, including public or private.
   - The commit carries the name and email from their git config, which a public repo would expose. Ask whether they want a different email first.
   - Check that no export files are tracked. `.gitignore` covers `*.zip`, `user_data*.json` and `*-history.json`, but **not** loose JSON from an unzipped Instagram export.

## Run and check

```sh
cargo run --release                  # http://localhost:8080
cargo run --release -- --port 3000   # if 8080 is taken
cargo run --release -- --public      # reachable from a phone on the same Wi-Fi
cargo test --workspace
cargo clippy --workspace --release

# Save every slide as a PNG, no browser needed (opens a window while it works)
cargo run --release -p app -- --demo instagram --export /tmp/shots
# The same with real files or an unzipped export folder
cargo run --release -p app -- path/to/export --export /tmp/shots
```

Needs `rustup target add wasm32-unknown-unknown` once per machine; already done on this one.

## How it fits together

- `server/build.rs` compiles `app` to WebAssembly and embeds the whole site in the `scrollback` binary. Changes to `app/` or `web/` need a rebuild and restart.
- `app/src/data/`: one parser per platform, all producing a `Dataset`. `stats.rs` turns that into numbers.
- `app/src/slides.rs` draws pages, `feed.rs` handles navigation and controls, `gfx.rs` has fonts, shapes and shaders.
- `app/src/web.rs` and `web/site.js` are the two ends of the browser bridge. Unzipping happens in `site.js`.
- `app/src/demo.rs` writes sample exports in each platform's real format, so samples go through the same parsers.

## Things worth knowing

- Instagram is the least certain parser. Only `liked_posts.json` (`likes_media_likes`, `string_list_data`) was confirmed from published code. The other files and the newer `label_values` layout are from memory, so the parser accepts several shapes. Check it first when real data arrives.
- TikTok's older layout was confirmed from published code; the newer one was not. YouTube's field names match Google's schema reference.
- Each new drop replaces that platform's earlier data, so several zips from one export must be selected together.
- macroquad is pinned because `web/gl.js` must match its miniquad version. That file also has one local edit, a 2x cap on pixel density.
- Shader noise must not use the usual `sin(dot(...))` hash: it broke at large coordinates and left a black wedge across the page.
- `Feed::warm` draws every page once before a show starts, so glyphs aren't created mid-animation.
- Tested in headless Chromium only, at desktop and phone sizes. Not tested: Firefox, Safari, a real phone, dragging files onto the page.

## Privacy

Exports contain private messages. Keep them out of this folder, never commit them, and never send their contents anywhere. To debug a parser, look at file names, key names and counts rather than message text.

## Getting the data

Menu names vary a little by app version. Times are typical, not guaranteed.

**Instagram** (under an hour to a day or two)
1. Profile, menu, Accounts Center, Your information and permissions, Export your information.
2. Create export, pick the account, Export to device.
3. Format **JSON** (not HTML), date range **All time**, media quality Low.
4. Optional, for a faster export: keep only likes, comments, messages, searches, followers and following, posts and stories, and personal information.
5. Download the zip from the same page when the email arrives. The link expires after a few days.

**YouTube** (minutes to a few hours, the fastest)
1. takeout.google.com, Deselect all, tick YouTube and YouTube Music.
2. Under "All YouTube data included", keep only history.
3. Under "Multiple formats", switch History from HTML to **JSON**. Export as a zip.

**TikTok** (a day to several days)
1. Settings and privacy, Account, Download your data.
2. Choose **JSON**, not TXT. Check back daily, since the download is only available for a few days.

Then open the site, click Choose files, and select the zip.
