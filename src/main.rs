mod assets;
mod http;
mod posts;
mod render;

use std::collections::{BTreeMap, HashMap};
use std::env;
use std::io::{self, BufReader};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use crate::assets::{Asset, CACHE_DYNAMIC, load_ui_assets};
use crate::http::{ReadError, Request, Response, has_traversal, read_head, write_response};
use crate::posts::load_posts;

const WORKER_COUNT: usize = 16;
const QUEUE_BOUND: usize = 64;
const IO_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Site {
    home: Asset,
    tag_pages: HashMap<String, Asset>,
    empty_tag_home: Asset,
    post_pages: HashMap<String, Asset>,
    not_found: Asset,
    rss: Asset,
    sitemap: Asset,
    robots: Asset,
    static_assets: HashMap<String, Asset>,
}

impl Site {
    pub fn load(posts_dir: &Path, ui_dir: &Path, site_url: &str) -> io::Result<Self> {
        let (posts, post_assets) = load_posts(posts_dir)?;
        let mut static_assets = load_ui_assets(ui_dir)?;
        static_assets.extend(post_assets);

        let mut tag_counts: BTreeMap<String, usize> = BTreeMap::new();
        for post in &posts {
            for tag in &post.tags {
                *tag_counts.entry(tag.clone()).or_insert(0) += 1;
            }
        }
        let tags: Vec<(String, usize)> = tag_counts.into_iter().collect();

        let home_html = render::render_home(site_url, &posts, &tags, None);
        let home = Asset::new(
            home_html.into_bytes(),
            "text/html; charset=utf-8",
            CACHE_DYNAMIC,
        );

        let mut tag_pages = HashMap::with_capacity(tags.len());
        for (tag, _) in &tags {
            let html = render::render_home(site_url, &posts, &tags, Some(tag));
            tag_pages.insert(
                tag.clone(),
                Asset::new(html.into_bytes(), "text/html; charset=utf-8", CACHE_DYNAMIC),
            );
        }

        let empty_tag_home = Asset::new(
            render::render_home(site_url, &posts, &tags, Some("__none__")).into_bytes(),
            "text/html; charset=utf-8",
            CACHE_DYNAMIC,
        );

        let mut post_pages = HashMap::with_capacity(posts.len());
        for (idx, post) in posts.iter().enumerate() {
            let newer = idx.checked_sub(1).and_then(|i| posts.get(i));
            let older = posts.get(idx + 1);
            let html = render::render_post(site_url, post, newer, older);
            post_pages.insert(
                post.slug.clone(),
                Asset::new(html.into_bytes(), "text/html; charset=utf-8", CACHE_DYNAMIC),
            );
        }

        let not_found = Asset::new(
            render::render_not_found(site_url).into_bytes(),
            "text/html; charset=utf-8",
            CACHE_DYNAMIC,
        );
        let rss = Asset::new(
            render::render_rss(site_url, &posts).into_bytes(),
            "application/rss+xml; charset=utf-8",
            CACHE_DYNAMIC,
        );
        let sitemap = Asset::new(
            render::render_sitemap(site_url, &posts).into_bytes(),
            "application/xml; charset=utf-8",
            CACHE_DYNAMIC,
        );
        let robots = Asset::new(
            render::render_robots(site_url).into_bytes(),
            "text/plain; charset=utf-8",
            CACHE_DYNAMIC,
        );

        Ok(Self {
            home,
            tag_pages,
            empty_tag_home,
            post_pages,
            not_found,
            rss,
            sitemap,
            robots,
            static_assets,
        })
    }

    pub fn route(&self, req: &Request) -> Response {
        if req.method != "GET" && req.method != "HEAD" {
            return Response::new(
                405,
                "text/plain; charset=utf-8",
                b"method not allowed\n".to_vec(),
            )
            .with("Allow", "GET, HEAD");
        }

        if has_traversal(&req.path) {
            return self.not_found_response();
        }

        let inm = req.header("if-none-match");

        match req.path.as_str() {
            "/healthz" => Response::new(200, "text/plain; charset=utf-8", b"ok\n".to_vec())
                .with("Cache-Control", "no-store"),
            "/" => {
                if let Some(tag) = req.param("tag") {
                    let clean = tag.trim().to_ascii_lowercase();
                    if !clean.is_empty() {
                        return self
                            .tag_pages
                            .get(&clean)
                            .unwrap_or(&self.empty_tag_home)
                            .to_response(inm);
                    }
                }
                self.home.to_response(inm)
            }
            "/rss.xml" => self.rss.to_response(inm),
            "/index.xml" => Response::redirect("/rss.xml"),
            "/sitemap.xml" => self.sitemap.to_response(inm),
            "/robots.txt" => self.robots.to_response(inm),
            path => {
                if let Some(rest) = path.strip_prefix("/posts/") {
                    if let Some(slug) = rest.strip_suffix('/')
                        && !slug.contains('/')
                        && self.post_pages.contains_key(slug)
                    {
                        return Response::redirect(&format!("/posts/{slug}"));
                    }
                    if !rest.contains('/')
                        && let Some(page) = self.post_pages.get(rest)
                    {
                        return page.to_response(inm);
                    }
                }
                if let Some(asset) = self.static_assets.get(path) {
                    return asset.to_response(inm);
                }
                self.not_found_response()
            }
        }
    }

    fn not_found_response(&self) -> Response {
        Response::new(
            404,
            self.not_found.content_type,
            self.not_found.bytes.clone(),
        )
        .with("Cache-Control", "no-store")
    }
}

fn handle_connection(mut stream: TcpStream, site: &Site) {
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let deadline = Instant::now() + IO_TIMEOUT;
    let (resp, head_only) = match read_head(&mut reader, deadline) {
        Ok(req) => {
            let head = req.method == "HEAD";
            (site.route(&req), head)
        }
        Err(ReadError::Closed | ReadError::Io) => return,
        Err(ReadError::Bad) => (
            Response::new(400, "text/plain; charset=utf-8", b"bad request\n".to_vec()),
            false,
        ),
        Err(ReadError::TooLarge) => (
            Response::new(
                431,
                "text/plain; charset=utf-8",
                b"request header fields too large\n".to_vec(),
            ),
            false,
        ),
        Err(ReadError::Timeout) => (
            Response::new(
                408,
                "text/plain; charset=utf-8",
                b"request timeout\n".to_vec(),
            ),
            false,
        ),
    };
    let _ = write_response(&mut stream, resp, head_only);
}

fn run() -> io::Result<()> {
    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8080);
    let posts_dir = PathBuf::from(env::var("POSTS_DIR").unwrap_or_else(|_| "/posts".to_string()));
    let ui_dir = PathBuf::from(env::var("UI_DIR").unwrap_or_else(|_| "/ui".to_string()));
    let site_url = env::var("SITE_URL").unwrap_or_else(|_| "https://blog.bl4ko.com".to_string());

    let site = Arc::new(Site::load(&posts_dir, &ui_dir, &site_url)?);
    let listener = TcpListener::bind(("0.0.0.0", port))?;
    listener.set_nonblocking(true)?;

    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_flag = Arc::clone(&shutdown);
    ctrlc::set_handler(move || {
        shutdown_flag.store(true, Ordering::SeqCst);
    })
    .map_err(|e| io::Error::other(format!("failed to install signal handler: {e}")))?;

    let (tx, rx) = mpsc::sync_channel::<TcpStream>(QUEUE_BOUND);
    let rx = Arc::new(Mutex::new(rx));
    let mut workers = Vec::with_capacity(WORKER_COUNT);
    for _ in 0..WORKER_COUNT {
        let rx = Arc::clone(&rx);
        let site = Arc::clone(&site);
        workers.push(thread::spawn(move || {
            loop {
                let stream = {
                    let guard = match rx.lock() {
                        Ok(g) => g,
                        Err(_) => break,
                    };
                    guard.recv()
                };
                match stream {
                    Ok(conn) => handle_connection(conn, &site),
                    Err(_) => break,
                }
            }
        }));
    }

    eprintln!(
        "bl4og listening on 0.0.0.0:{port} ({} posts, {} static assets)",
        site.post_pages.len(),
        site.static_assets.len()
    );

    while !shutdown.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                if stream.set_nonblocking(false).is_ok() {
                    let _ = tx.try_send(stream);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                eprintln!("accept error: {e}");
                thread::sleep(Duration::from_millis(50));
            }
        }
    }

    drop(tx);
    for w in workers {
        let _ = w.join();
    }
    eprintln!("bl4og shut down cleanly");
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("bl4og fatal: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn load_repo_site() -> Site {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        Site::load(
            &root.join("posts"),
            &root.join("ui"),
            "https://blog.bl4ko.com",
        )
        .unwrap()
    }

    fn req(raw: &str) -> Request {
        let mut c = Cursor::new(raw.as_bytes());
        read_head(&mut c, Instant::now() + Duration::from_secs(5)).unwrap()
    }

    #[test]
    fn serves_core_routes_and_migrated_post() {
        let site = load_repo_site();

        let home = site.route(&req("GET / HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n"));
        assert_eq!(home.status, 200);
        let home_body = String::from_utf8(home.body).unwrap();
        assert!(home_body.contains("GitHub rebase and merge issue"));
        assert!(home_body.contains("/posts/github-rebase-issue"));

        let tagged = site.route(&req(
            "GET /?tag=git HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n",
        ));
        assert_eq!(tagged.status, 200);
        assert!(
            String::from_utf8(tagged.body)
                .unwrap()
                .contains("1 matching post")
        );

        let post = site.route(&req(
            "GET /posts/github-rebase-issue HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n",
        ));
        assert_eq!(post.status, 200);
        let post_body = String::from_utf8(post.body).unwrap();
        assert!(post_body.contains("data-slot=\"code-block\""));
        assert!(post_body.contains("data-language=\"bash\""));
        assert!(post_body.contains("/posts/github-rebase-issue/github-rebase-button.png"));
        assert!(post_body.contains("On this page"));

        let redir = site.route(&req(
            "GET /posts/github-rebase-issue/ HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n",
        ));
        assert_eq!(redir.status, 301);
        assert!(
            redir
                .headers
                .iter()
                .any(|(k, v)| *k == "Location" && v == "/posts/github-rebase-issue")
        );

        let img = site.route(&req(
            "GET /posts/github-rebase-issue/github-rebase-button.png HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n",
        ));
        assert_eq!(img.status, 200);
        assert!(
            img.headers
                .iter()
                .any(|(k, v)| *k == "Content-Type" && v == "image/png")
        );
    }

    #[test]
    fn serves_feeds_health_vendor_and_conditional_304() {
        let site = load_repo_site();

        let health = site.route(&req(
            "GET /healthz HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n",
        ));
        assert_eq!(health.status, 200);
        assert_eq!(health.body, b"ok\n");

        let rss = site.route(&req(
            "GET /rss.xml HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n",
        ));
        assert_eq!(rss.status, 200);
        assert!(
            rss.headers
                .iter()
                .any(|(k, v)| *k == "Content-Type" && v == "application/rss+xml; charset=utf-8")
        );
        let rss_etag = rss
            .headers
            .iter()
            .find(|(k, _)| *k == "ETag")
            .unwrap()
            .1
            .clone();

        let not_mod = site.route(&req(&format!(
            "GET /rss.xml HTTP/1.1\r\nHost: blog.bl4ko.com\r\nIf-None-Match: {rss_etag}\r\n\r\n"
        )));
        assert_eq!(not_mod.status, 304);
        assert!(not_mod.body.is_empty());

        let legacy_rss = site.route(&req(
            "GET /index.xml HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n",
        ));
        assert_eq!(legacy_rss.status, 301);
        assert!(
            legacy_rss
                .headers
                .iter()
                .any(|(k, v)| *k == "Location" && v == "/rss.xml")
        );

        let sitemap = site.route(&req(
            "GET /sitemap.xml HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n",
        ));
        assert_eq!(sitemap.status, 200);
        assert!(
            String::from_utf8(sitemap.body)
                .unwrap()
                .contains("https://blog.bl4ko.com/posts/github-rebase-issue")
        );

        let robots = site.route(&req(
            "GET /robots.txt HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n",
        ));
        assert_eq!(robots.status, 200);
        assert!(
            String::from_utf8(robots.body)
                .unwrap()
                .contains("Sitemap: https://blog.bl4ko.com/sitemap.xml")
        );

        let css = site.route(&req(
            "GET /vendor/clanker-ui/clanker-ui-core.min.css HTTP/1.1\r\nHost: blog.bl4ko.com\r\n\r\n",
        ));
        assert_eq!(css.status, 200);
        assert!(
            css.headers
                .iter()
                .any(|(k, v)| *k == "Cache-Control" && v.contains("immutable"))
        );
    }

    #[test]
    fn rejects_traversal_unknown_routes_and_non_get_methods() {
        let site = load_repo_site();

        for path in [
            "/../Cargo.toml",
            "/posts/%2e%2e/Cargo.toml",
            "/posts/github-rebase-issue/%2fetc",
            "/posts/github-rebase-issue/%5cfoo",
            "/does-not-exist",
            "/posts/nonexistent",
        ] {
            let resp = site.route(&req(&format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n")));
            assert_eq!(resp.status, 404, "expected 404 for {path}");
        }

        let post_method = site.route(&req("POST / HTTP/1.1\r\nHost: x\r\n\r\n"));
        assert_eq!(post_method.status, 405);
    }
}
