// The page around the canvas: picking files, unpacking zips, and handing both
// over to the Rust app. Nothing here makes a network request with your data,
// and the server's content security policy wouldn't let it.
"use strict";

const PLATFORMS = ["tiktok", "instagram", "youtube"];
const NAMES = { tiktok: "TikTok", instagram: "Instagram", youtube: "YouTube" };
const MAX_JSON = 400e6;
const $ = (s) => document.querySelector(s);
const body = document.body;
const status = $("#status");
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const band = (p) => $(`.band[data-platform="${p}"]`);

/* ---- talking to Rust ---------------------------------------------------- */

let ready;
const app = new Promise((resolve) => { ready = resolve; });
let reply = null;
let started = null;
let imageName = "scrollback.png";
let shareNext = false;

const bytesAt = (ptr, len) => new Uint8Array(wasm_memory.buffer, ptr, len);

miniquad_add_plugin({
  name: "scrollback",
  version: 1,
  register_plugin(imports) {
    imports.env.sb_tz_offset = (unix) => -new Date(unix * 1000).getTimezoneOffset();
    imports.env.sb_event = (ptr, len) => onEvent(JSON.parse(new TextDecoder().decode(bytesAt(ptr, len).slice())));
    imports.env.sb_image = (ptr, len, w, h) => saveImage(new Uint8ClampedArray(bytesAt(ptr, len)), w, h);
  },
});

function onEvent(e) {
  if (e.type === "ready") ready(wasm_exports);
  if (e.type === "loaded") reply = e.found;
  if (e.type === "started") started?.();
  if (e.type === "pictures") sendPictures(e.want);
  if (e.type === "image") { imageName = e.name; shareNext = e.share; }
  if (e.type === "slide") {
    $("#live").textContent = e.text;
    $('meta[name="theme-color"]').content = e.bg;
  }
  if (e.type === "crash") {
    console.error(e.text);
    stop();
    say("Something broke while playing that. Reload the page to try again.", true);
  }
}

/** Copies bytes into Rust's memory. Rust frees them. */
function give(rust, bytes) {
  const ptr = rust.sb_alloc(bytes.length);
  bytesAt(ptr, bytes.length).set(bytes);
  return [ptr, bytes.length];
}

async function saveImage(pixels, w, h) {
  const canvas = Object.assign(document.createElement("canvas"), { width: w, height: h });
  canvas.getContext("2d").putImageData(new ImageData(pixels, w, h), 0, 0);
  const blob = await new Promise((done) => canvas.toBlob(done, "image/png"));
  const share = shareNext;
  shareNext = false;
  if (share) {
    const file = new File([blob], imageName, { type: "image/png" });
    if (navigator.canShare?.({ files: [file] })) {
      try {
        await navigator.share({ files: [file] });
        return;
      } catch (e) {
        // Closing the share sheet isn't a failure.
        if (e.name === "AbortError") return;
      }
    }
    note("Sharing isn't available here, so it's saved to your downloads");
  }
  const link = Object.assign(document.createElement("a"), { href: URL.createObjectURL(blob), download: imageName });
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10000);
}

/** A short note over the show. */
async function note(text) {
  const rust = await app;
  rust.sb_toast(...give(rust, new TextEncoder().encode(text)));
}

/* ---- your own pictures --------------------------------------------------- */

// Posts and stories only. Photos from messages are never opened.
const PICTURE = /(^|\/)media\/(posts|stories|archived_posts|reels|igtv)\/.*\.(jpe?g|png|webp|heic|avif|gif|mp4|mov|webm)$/i;
const pictureKey = (path) => path.slice(path.lastIndexOf("media/"));
let pictures = new Map();
let pictureRun = 0;

/** A still from just inside a video. */
async function still(blob) {
  const video = Object.assign(document.createElement("video"), { muted: true, playsInline: true, preload: "auto" });
  const url = URL.createObjectURL(blob);
  const on = (name) => new Promise((ok, no) => {
    video.addEventListener(name, ok, { once: true });
    video.addEventListener("error", () => no(new Error("can't play it")), { once: true });
    setTimeout(() => no(new Error("took too long")), 6000);
  });
  try {
    const loaded = on("loadeddata");
    video.src = url;
    await loaded;
    const seeked = on("seeked");
    video.currentTime = Math.min(0.5, (video.duration || 0) / 3);
    await seeked;
    return await createImageBitmap(video);
  } finally {
    video.removeAttribute("src");
    video.load();
    URL.revokeObjectURL(url);
  }
}

/** Shrinks each wanted picture and hands its pixels to Rust, a few at a time. */
async function sendPictures(want) {
  const run = ++pictureRun;
  const rust = await app;
  const queue = want.filter(([path]) => pictures.has(pictureKey(path)));
  const worker = async () => {
    while (queue.length && run === pictureRun) {
      const [path, longest] = queue.shift();
      try {
        const bytes = await pictures.get(pictureKey(path)).bytes();
        const video = /\.(mp4|mov|webm)$/i.test(path);
        const blob = new Blob([bytes], { type: video ? "video/mp4" : "" });
        const image = await (video ? still(blob) : createImageBitmap(blob));
        const k = Math.min(1, longest / Math.max(image.width, image.height));
        const [w, h] = [Math.max(1, Math.round(image.width * k)), Math.max(1, Math.round(image.height * k))];
        const canvas = Object.assign(document.createElement("canvas"), { width: w, height: h });
        const pen = canvas.getContext("2d", { willReadFrequently: true });
        pen.imageSmoothingQuality = "high";
        pen.drawImage(image, 0, 0, w, h);
        image.close();
        const { data } = pen.getImageData(0, 0, w, h);
        if (run !== pictureRun) return;
        rust.sb_photo(...give(rust, new TextEncoder().encode(path)), ...give(rust, data), w, h);
      } catch { /* A format this browser can't open. The slide has a plain card instead. */ }
    }
  };
  await Promise.all([worker(), worker(), worker()]);
}

/* ---- finding the data ---------------------------------------------------- */

/** Lists a zip's entries by reading only its index, so huge exports are fine. */
async function zipEntries(file) {
  const read = async (at, len) => new DataView(await file.slice(at, at + len).arrayBuffer());
  const tailAt = Math.max(0, file.size - 65557);
  const tail = await read(tailAt, file.size - tailAt);
  let end = tail.byteLength - 22;
  while (end >= 0 && tail.getUint32(end, true) !== 0x06054b50) end--;
  if (end < 0) throw new Error("not a zip");
  let count = tail.getUint16(end + 10, true);
  let size = tail.getUint32(end + 12, true);
  let at = tail.getUint32(end + 16, true);
  if (at === 0xffffffff || count === 0xffff || size === 0xffffffff) {
    // Zip64 keeps the real numbers in a record the locator points to.
    const locator = await read(tailAt + end - 20, 20);
    const wide = await read(Number(locator.getBigUint64(8, true)), 56);
    count = Number(wide.getBigUint64(32, true));
    size = Number(wide.getBigUint64(40, true));
    at = Number(wide.getBigUint64(48, true));
  }
  const dir = await read(at, size);
  const out = [];
  for (let p = 0, i = 0; i < count && p + 46 <= dir.byteLength && dir.getUint32(p, true) === 0x02014b50; i++) {
    const nameLen = dir.getUint16(p + 28, true);
    const extraLen = dir.getUint16(p + 30, true);
    const e = {
      path: new TextDecoder().decode(new Uint8Array(dir.buffer, p + 46, nameLen)),
      method: dir.getUint16(p + 10, true),
      packed: dir.getUint32(p + 20, true),
      size: dir.getUint32(p + 24, true),
      at: dir.getUint32(p + 42, true),
    };
    for (let x = p + 46 + nameLen, stop = x + extraLen; x + 4 <= stop; x += 4 + dir.getUint16(x + 2, true)) {
      if (dir.getUint16(x, true) !== 1) continue;
      let q = x + 4;
      for (const key of ["size", "packed", "at"]) {
        if (e[key] === 0xffffffff) { e[key] = Number(dir.getBigUint64(q, true)); q += 8; }
      }
    }
    e.bytes = async () => {
      const head = await read(e.at, 30);
      const from = e.at + 30 + head.getUint16(26, true) + head.getUint16(28, true);
      const raw = file.slice(from, from + e.packed);
      const stream = e.method === 8 ? raw.stream().pipeThrough(new DecompressionStream("deflate-raw")) : raw.stream();
      return new Uint8Array(await new Response(stream).arrayBuffer());
    };
    out.push(e);
    p += 46 + nameLen + extraLen + dir.getUint16(p + 32, true);
  }
  return out;
}

/** Dropped folders, flattened to { path, file }. */
async function walk(entry, out) {
  if (entry.isFile) {
    const file = await new Promise((ok, no) => entry.file(ok, no));
    out.push({ path: entry.fullPath.slice(1), file });
    return;
  }
  const reader = entry.createReader();
  for (;;) {
    const batch = await new Promise((ok, no) => reader.readEntries(ok, no));
    if (!batch.length) return;
    for (const e of batch) await walk(e, out);
  }
}

// Google puts everything else you export in the same zip. Leave it alone.
const historyPage = /(watch|search)-history\.html$/i;
const relevant = (path) => (/\.(json|csv)$/i.test(path) || historyPage.test(path)) && (!/(^|\/)takeout\//i.test(path) || /youtube/i.test(path));

/** Why a file can't be used, when its name already says so. */
function complaint(path) {
  if (/(liked_posts|start_here|post_comments_1|followers_1)\.html$/i.test(path)) return "That Instagram export is HTML. Request it again with JSON as the format.";
  if (/(watch history|browsing history|user_data.*|comments?)\.txt$/i.test(path)) return "That TikTok export is TXT. Request it again and choose JSON.";
  if (/\.(tgz|tar\.gz)$/i.test(path)) return "That's a .tgz archive. Unpack it first, or export again as a zip.";
  return null;
}

/* ---- reading ------------------------------------------------------------ */

let busy = false;

function say(text, isError = false) {
  status.textContent = text;
  status.classList.toggle("error", isError);
}

const paint = () => new Promise((done) => requestAnimationFrame(() => setTimeout(done)));

async function readAll(items) {
  if (busy || !items.length) return;
  busy = true;
  $("#choose").disabled = true;
  const bar = $("#progress");
  bar.firstElementChild.style.transform = "scaleX(0)";
  bar.hidden = false;
  say("Looking through your files.");
  try {
    const rust = await app;
    const jobs = [];
    let hint = null;
    const found = new Map();
    for (const { path, file } of items) {
      if (/\.zip$/i.test(path)) {
        const entries = await zipEntries(file).catch(() => { hint ??= `${path} isn't a complete zip. Try downloading it again.`; return []; });
        for (const e of entries) {
          hint ??= complaint(e.path);
          if (relevant(e.path)) jobs.push(e);
          if (PICTURE.test(e.path)) found.set(pictureKey(e.path), e);
        }
      } else if (PICTURE.test(path)) {
        found.set(pictureKey(path), { bytes: async () => new Uint8Array(await file.arrayBuffer()) });
      } else if (relevant(path)) {
        jobs.push({ path, size: file.size, bytes: async () => new Uint8Array(await file.arrayBuffer()) });
      } else {
        hint ??= complaint(path);
      }
    }
    let last = 0;
    let opened = null;
    for (const [i, job] of jobs.entries()) {
      if (performance.now() - last > 60 || job.size > 2e6) {
        say(jobs.length > 1 ? `Reading file ${i + 1} of ${jobs.length}.` : "Reading your file.");
        bar.firstElementChild.style.transform = `scaleX(${(i + 0.5) / jobs.length})`;
        await paint();
        last = performance.now();
      }
      if (job.size > MAX_JSON) { hint ??= `${job.path} is too big to open in a browser.`; continue; }
      let data;
      try { data = await job.bytes(); } catch { hint ??= `${job.path} couldn't be read. Try downloading the export again.`; continue; }
      const code = rust.sb_add(...give(rust, new TextEncoder().encode(job.path)), ...give(rust, data));
      if (code >= 0 && opened === null) open(PLATFORMS[opened = code]);
      if (code === -2 && historyPage.test(job.path)) hint ??= "That YouTube history is HTML with dates in a form this site can't read. Export it again and, under Multiple formats, set History to JSON.";
      if (code === -1) hint ??= `${job.path} isn't valid JSON. Try downloading the export again.`;
    }
    bar.firstElementChild.style.transform = "scaleX(1)";
    rust.sb_finish();
    if (reply.some((f) => f.platform === "instagram")) pictures = found;
    finished(reply, hint);
  } catch (e) {
    console.error(e);
    say("That export was too much for this browser tab. Reload and try only the JSON files.", true);
  } finally {
    bar.hidden = true;
    busy = false;
    $("#choose").disabled = false;
  }
}

function finished(found, hint) {
  if (!found.length) {
    say(hint ?? "No TikTok, Instagram or YouTube activity in there. Check the steps below for the right file.", true);
    return;
  }
  for (const f of found) {
    const b = band(f.platform);
    b.dataset.loaded = "yes";
    b.querySelector(".play").hidden = false;
    b.querySelector(".play").textContent = f.label === "All time" ? "Play your history" : `Play your ${f.label}`;
  }
  const names = found.map((f) => NAMES[f.platform]);
  if (found.length === 1) {
    say(`Your ${names[0]} data is loaded. Reloading the page forgets it.`);
    play(found[0].platform);
  } else {
    say(`Loaded ${names.slice(0, -1).join(", ")} and ${names.at(-1)}. Pick one to play. Reloading the page forgets them.`);
    open(found[0].platform);
  }
}

/* ---- the three doors ---------------------------------------------------- */

function open(platform) {
  body.dataset.open = platform;
  for (const p of PLATFORMS) band(p).querySelector("h2 button").setAttribute("aria-expanded", p === platform);
}

let playing = null;

async function play(platform) {
  if (playing) return;
  playing = platform;
  open(platform);
  const rust = await app;
  const index = PLATFORMS.indexOf(platform);
  const wash = $("#wash");
  const r = band(platform).getBoundingClientRect();
  const inset = `inset(${r.top}px ${innerWidth - r.right}px ${Math.max(0, innerHeight - r.bottom)}px ${r.left}px)`;
  wash.dataset.platform = platform;
  wash.style.visibility = "visible";
  const grow = wash.animate([{ clipPath: inset }, { clipPath: "inset(0px 0px 0px 0px)" }], {
    duration: calm.matches ? 1 : 620, easing: "cubic-bezier(.7, 0, .2, 1)", fill: "forwards",
  });
  await grow.finished;
  // The first draw of every page happens behind the wash.
  const drawn = new Promise((done) => { started = done; });
  rust.sb_play(index, calm.matches);
  await drawn;
  $("#home").inert = true;
  body.classList.add("playing");
  $("#glcanvas").focus({ preventScroll: true });
  history.pushState({ playing: true }, "");
  setTimeout(() => { wash.style.visibility = "hidden"; grow.cancel(); }, 400);
}

function stop() {
  if (!playing) return;
  const was = playing;
  playing = null;
  body.classList.remove("playing");
  $("#home").inert = false;
  $('meta[name="theme-color"]').content = "#e4e6eb";
  $("#live").textContent = "";
  // Let the fade finish before the canvas goes blank.
  setTimeout(() => { if (!playing) wasm_exports.sb_stop(); }, 360);
  band(was).querySelector(".play").focus({ preventScroll: true });
}

// The browser's back button leaves the show, not the site.
const leave = () => (history.state?.playing ? history.back() : stop());
addEventListener("popstate", stop);

/* ---- wiring ------------------------------------------------------------- */

for (const p of PLATFORMS) {
  band(p).querySelector("h2 button").addEventListener("click", () => open(p));
  band(p).querySelector(".play").addEventListener("click", () => play(p));
}
$("#choose").addEventListener("click", () => $("#files").click());
$("#files").addEventListener("change", (e) => {
  const items = [...e.target.files].map((file) => ({ path: file.name, file }));
  e.target.value = "";
  readAll(items);
});
$("#close").addEventListener("click", leave);

// Capturing, so these run before the canvas runtime's own handlers. It would
// read whole dropped files into memory, and it swallows Tab.
addEventListener("keydown", (e) => {
  if (!playing) return;
  if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); leave(); }
  if (e.key === "Tab") e.stopPropagation();
}, true);

let depth = 0;
const hasFiles = (e) => e.dataTransfer?.types.includes("Files");
addEventListener("dragenter", (e) => { if (hasFiles(e)) { depth++; body.classList.add("dragging"); } });
addEventListener("dragleave", (e) => { if (hasFiles(e) && --depth <= 0) { depth = 0; body.classList.remove("dragging"); } });
addEventListener("dragover", (e) => e.preventDefault());
addEventListener("drop", async (e) => {
  e.preventDefault();
  e.stopImmediatePropagation();
  depth = 0;
  body.classList.remove("dragging");
  // Entries must be taken before the first await; the list empties after.
  const entries = [...e.dataTransfer.items].map((i) => i.webkitGetAsEntry?.()).filter(Boolean);
  const plain = [...e.dataTransfer.files].map((file) => ({ path: file.name, file }));
  let items = [];
  try { for (const entry of entries) await walk(entry, items); } catch { items = []; }
  if (playing) { leave(); await new Promise((done) => setTimeout(done, 450)); }
  readAll(items.length ? items : plain);
}, true);

if (!document.createElement("canvas").getContext("webgl2")) {
  say("This browser can't draw the show: it has no WebGL 2. Try an up-to-date Chrome, Firefox, Safari or Edge.", true);
  $("#choose").disabled = true;
} else {
  load("app.wasm");
}
