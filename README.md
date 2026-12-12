# Scrollback

A website that plays your TikTok, Instagram or YouTube data export back as an interactive show. Open a file and the site works out which app it came from, then takes on that app's look and the way it moves.

Written in Rust: the parsing, statistics, animation and drawing are compiled to WebAssembly, and the server is a single Rust binary with the whole site inside.

## Run it

```sh
rustup target add wasm32-unknown-unknown   # once
cargo run --release                        # http://localhost:8080
```

## What each one does

| | Moves like | Controls |
|---|---|---|
| TikTok | a vertical feed, red and cyan splitting with speed | swipe or scroll; double-tap to like |
| Instagram | stories on a turning cube | tap right or left; hold to pause |
| YouTube | a player with chapters and a red playhead | tap to pause; double-tap a side to skip; drag the bar |

Everywhere: arrow keys move, `Space` plays or pauses (next page on TikTok), `L` likes, `S` saves the slide as a PNG, `Esc` leaves. The share button (an arrow, or Instagram's paper plane) and "Share image" on the last card open the phone's share sheet with the slide as a PNG; where the browser can't share files, the image is saved instead. Most pages can also be played with: spin the clock, throw the search bubbles, guess your busiest day, guess your top channel or most-messaged person before it's shown. Near the end, a scroll bingo card lights up the squares you've earned (up past 3 am, 100 videos in a day, 30 days in a row…), with a free square in the middle.

## Which files it reads

Zips, unzipped folders and loose files, any mix at once.

- **TikTok**: `user_data_tiktok.json` (choose JSON, not TXT, when requesting it). Watches, likes, favourites, reposts, shares, searches, comments, comments in LIVEs, saved sounds, messages, group chats, posts and followers
- **Instagram**: likes, comments, messages, searches, posts, stories, saved posts, polls and followers files, plus the photos and videos you posted yourself. Pictures from messages are never opened
- **YouTube**: `watch-history` and `search-history` from Google Takeout, as JSON or the default HTML. HTML needs an account in English, since its dates are written out in words; JSON works in any language. Comments, live chats, uploads and playlists are read from the CSVs beside them.

## Privacy

Files are read in the visitor's browser. The server has no route that accepts data, and its content security policy blocks the page from contacting any other site. Reloading the page forgets everything.

## How the numbers work

- **Hours are an estimate.** Exports say when a video started, not how long it was watched. Gaps of up to 5 minutes (TikTok) or 30 minutes (YouTube) count as watching; the last video of a sitting counts as 15 seconds or 4 minutes.
- **"You could have" uses typical hours**, not promises, taken from the course or guide behind each one: the US Foreign Service Institute's class hours for languages, Yoga Alliance's 200-hour teacher training, NOLS's 80-hour Wilderness First Responder, the Red Cross lifeguard course, CS50's own workload estimate, and so on. Each has its source in a comment beside it in `SKILLS` in `app/src/slides.rs`. Each show picks a new random mix of two to four things that together fill the hours, leaving 5 to 15 to spare. Walks, rides, books and builds can repeat ("read the whole Harry Potter series 3 times"), at most 3 times, or more only when the hours are so many nothing else could fill them. TikTok and YouTube only: Instagram's export has no watch times.
- **Watch later** counts a video as watched only if it was played after it was added. Only an English Takeout's `Watch later videos.csv` is recognised. **Longest break** is the longest stretch between two days with any activity; it's left out under 2 days.
- **How far your feed moved** (TikTok) counts one full phone screen, about 15 cm, per video watched, and stacks it against the Eiffel Tower (330 m), the Burj Khalifa (828 m) or Mount Everest (8,849 m). It measures the feed, not your thumb, which moves less.
- **This year vs last** counts the same stretch of the calendar in both years: an export made on 10 December compares 1 January to 10 December with the same dates a year earlier. A number is only compared if that history reaches back to the start of last year (TikTok's watch history doesn't, so TikTok rarely gets this page), and only when both years have at least 10. The page needs 30 active days in each year.
- **Instagram's message pages** leave out group chats. A conversation starts after 6 hours without a message; reply times are medians. Words typed leave out shares, media, reactions and lines Instagram writes itself. Book lengths are rounded, and typing time assumes 36 words a minute, a typical phone speed.
- **TikTok forgets.** Its export keeps only recent watch history (about six months), likes, searches and shares, but comments, posts, favourites and messages go back years. Older years show what's left, and the watch count says where it starts.
- **Instagram "moments"** are likes, comments, messages sent, poll answers, posts and stories. Its export has no full viewing history.
- **Times** are shown in the visitor's time zone.
- **Emoji and scripts the fonts lack** (Chinese, Japanese, Korean, Arabic and others) are dropped from names, titles and words.

## Put it online

`target/release/scrollback --public --port 80` serves it from any machine; `$PORT` works too. For a static host, `scrollback --dist DIR` writes plain files instead. `index.html` carries the same content security policy as a `<meta>` tag, so the browser still enforces the privacy rule above; only `frame-ancestors`, which a tag can't set, is lost. `.github/workflows/pages.yml` does this on every push to `master` and publishes the result on GitHub Pages. Use HTTPS in public.

## Code

- `app/src/data/`: one parser per platform
- `app/src/stats.rs`: the maths
- `app/src/slides.rs`, `feed.rs`, `gfx.rs`: pages, navigation, drawing and shaders
- `app/src/web.rs` and `web/site.js`: the two ends of the bridge
- `server/`: the web server; its build script compiles the app

Tests: `cargo test --workspace`. To save every page as an image without a browser: `cargo run --release -p app -- --demo youtube --export shots`.

`web/gl.js` is miniquad's loader (MIT or Apache-2.0) with a pixel-density cap added. TikTok Sans, Rubik, Roboto Flex and Familjen Grotesk are bundled under the SIL Open Font License; see `app/assets`. Not affiliated with TikTok, Instagram or YouTube.
