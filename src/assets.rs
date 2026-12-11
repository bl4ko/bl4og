use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

use crate::http::{self, Response};

pub const CACHE_IMMUTABLE: &str = "public, max-age=31536000, immutable";
pub const CACHE_STATIC: &str = "public, max-age=3600";
pub const CACHE_DYNAMIC: &str = "public, max-age=60, must-revalidate";

#[derive(Clone)]
pub struct Asset {
    pub bytes: Vec<u8>,
    pub content_type: &'static str,
    pub etag: String,
    pub cache_control: &'static str,
}

impl Asset {
    pub fn new(bytes: Vec<u8>, content_type: &'static str, cache_control: &'static str) -> Self {
        let etag = http::etag(&bytes);
        Self {
            bytes,
            content_type,
            etag,
            cache_control,
        }
    }

    pub fn to_response(&self, if_none_match: Option<&str>) -> Response {
        if http::if_none_match_matches(if_none_match, &self.etag) {
            return Response::empty(304)
                .with("ETag", &self.etag)
                .with("Cache-Control", self.cache_control);
        }
        Response::new(200, self.content_type, self.bytes.clone())
            .with("ETag", &self.etag)
            .with("Cache-Control", self.cache_control)
    }
}

pub fn mime_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("json") => "application/json; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub fn load_ui_assets(ui_dir: &Path) -> io::Result<HashMap<String, Asset>> {
    let mut map = HashMap::new();
    walk_ui(ui_dir, ui_dir, &mut map)?;
    Ok(map)
}

fn walk_ui(root: &Path, current: &Path, out: &mut HashMap<String, Asset>) -> io::Result<()> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if name_str.starts_with('.') || file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            walk_ui(root, &path, out)?;
        } else if file_type.is_file() {
            if matches!(name_str, "SHA256SUMS" | "LICENSE" | "THIRD_PARTY_NOTICES") {
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .map_err(|e| io::Error::other(e.to_string()))?;
            let route = format!(
                "/{}",
                rel.components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/")
            );
            let cache_control = if route.starts_with("/vendor/") {
                CACHE_IMMUTABLE
            } else {
                CACHE_STATIC
            };
            let bytes = fs::read(&path)?;
            let ctype = mime_type(&path);
            out.insert(route, Asset::new(bytes, ctype, cache_control));
        }
    }
    Ok(())
}

pub fn load_post_assets(post_dir: &Path, slug: &str) -> io::Result<HashMap<String, Asset>> {
    let mut out = HashMap::new();
    for entry in fs::read_dir(post_dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if !file_type.is_file() || file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if name_str.starts_with('.') || name_str.ends_with(".md") {
            continue;
        }
        let path = entry.path();
        let bytes = fs::read(&path)?;
        let route = format!("/posts/{slug}/{name_str}");
        out.insert(route, Asset::new(bytes, mime_type(&path), CACHE_STATIC));
    }
    Ok(out)
}
