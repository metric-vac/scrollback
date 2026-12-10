//! Serves the site. It only ever sends files out: there's no route that accepts
//! data, and the content security policy stops the page from posting any.

use axum::Router;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

struct Asset {
    name: &'static str,
    tag: &'static str,
    raw: &'static [u8],
    br: &'static [u8],
}

static ASSETS: &[Asset] = include!(concat!(env!("OUT_DIR"), "/assets.rs"));

const HELP: &str = "\
Serves the Scrollback website.

Usage: scrollback [OPTIONS]

  --port <PORT>   port to listen on (default 8080, or $PORT)
  --public        accept connections from other machines, not just this one
  --dist <DIR>    write the site out as static files for any web host, then quit
  -h, --help      show this";

const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; font-src 'self'; \
    img-src 'self' blob:; media-src blob:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("ttf") => "font/ttf",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

async fn serve(uri: Uri, request: HeaderMap) -> Response {
    let name = match uri.path().trim_start_matches('/') {
        "" => "index.html",
        n => n,
    };
    let Some(asset) = ASSETS.iter().find(|a| a.name == name) else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    let mentions = |h: HeaderName, s: &str| request.get(h).and_then(|v| v.to_str().ok()).is_some_and(|v| v.contains(s));
    let mut headers = HeaderMap::new();
    let mut set = |k, v| headers.insert(k, HeaderValue::from_static(v));
    set(header::CONTENT_TYPE, mime(name));
    set(header::ETAG, asset.tag);
    // Always revalidate: a new build's script must never meet an old wasm.
    set(header::CACHE_CONTROL, "no-cache");
    set(header::VARY, "accept-encoding");
    set(header::CONTENT_SECURITY_POLICY, CSP);
    set(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(header::REFERRER_POLICY, "no-referrer");
    if mentions(header::IF_NONE_MATCH, asset.tag) {
        return (StatusCode::NOT_MODIFIED, headers).into_response();
    }
    if mentions(header::ACCEPT_ENCODING, "br") {
        headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("br"));
        return (headers, asset.br).into_response();
    }
    (headers, asset.raw).into_response()
}

fn fail(msg: String) -> ! {
    eprintln!("{msg}");
    std::process::exit(1)
}

#[tokio::main]
async fn main() {
    let mut port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let mut host = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => port = args.next().and_then(|p| p.parse().ok()).unwrap_or_else(|| fail("--port needs a number".into())),
            "--public" => host = IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            "--dist" => {
                let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| fail("--dist needs a folder".into())));
                let write = || -> std::io::Result<()> {
                    std::fs::create_dir_all(&dir)?;
                    ASSETS.iter().try_for_each(|a| std::fs::write(dir.join(a.name), a.raw))
                };
                write().unwrap_or_else(|e| fail(format!("Couldn't write to {}: {e}", dir.display())));
                println!("Wrote {} files to {}", ASSETS.len(), dir.display());
                return;
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return;
            }
            other => fail(format!("Unknown option {other}\n\n{HELP}")),
        }
    }
    let addr = SocketAddr::new(host, port);
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap_or_else(|e| fail(format!("Couldn't listen on {addr}: {e}. Try --port.")));
    println!("Scrollback is at http://localhost:{port}");
    let app = Router::new().fallback(axum::routing::get(serve));
    let quit = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    axum::serve(listener, app).with_graceful_shutdown(quit).await.unwrap_or_else(|e| fail(e.to_string()));
}
