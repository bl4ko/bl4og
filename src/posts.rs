use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::Path;

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::assets::{Asset, load_post_assets};
use crate::render::{escape_attr, escape_html};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    pub level: u8,
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Post {
    pub slug: String,
    pub title: String,
    pub date: String,
    pub author: String,
    pub description: String,
    pub tags: Vec<String>,
    pub reading_minutes: usize,
    pub has_code: bool,
    pub toc: Vec<TocEntry>,
    pub body_html: String,
}

#[derive(Default)]
struct Frontmatter {
    title: String,
    date: String,
    author: String,
    description: String,
    slug: Option<String>,
    tags: Vec<String>,
    draft: bool,
}

pub fn load_posts(posts_dir: &Path) -> io::Result<(Vec<Post>, HashMap<String, Asset>)> {
    if !posts_dir.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("posts directory not found: {}", posts_dir.display()),
        ));
    }

    let mut posts = Vec::new();
    let mut post_assets = HashMap::new();
    let mut seen_slugs = HashSet::new();

    for entry in fs::read_dir(posts_dir)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if ft.is_symlink() || name_str.starts_with('.') {
            continue;
        }

        let path = entry.path();
        let (md_path, default_slug, asset_dir) = if ft.is_dir() && path.join("index.md").is_file() {
            (path.join("index.md"), name_str.to_string(), Some(path))
        } else if ft.is_file() && name_str.ends_with(".md") {
            (path, name_str.trim_end_matches(".md").to_string(), None)
        } else {
            continue;
        };

        let raw = fs::read_to_string(&md_path)?;
        let Some(post) = parse_post(&raw, &default_slug).map_err(|msg| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {msg}", md_path.display()),
            )
        })?
        else {
            continue;
        };

        if !seen_slugs.insert(post.slug.clone()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("duplicate post slug: {}", post.slug),
            ));
        }
        if let Some(dir) = asset_dir {
            post_assets.extend(load_post_assets(&dir, &post.slug)?);
        }
        posts.push(post);
    }

    posts.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.slug.cmp(&b.slug)));
    Ok((posts, post_assets))
}

pub fn parse_post(raw: &str, default_slug: &str) -> Result<Option<Post>, String> {
    let (fm_text, body_md) = split_frontmatter(raw)?;
    let fm = parse_frontmatter(fm_text)?;
    if fm.draft {
        return Ok(None);
    }

    let slug = fm.slug.unwrap_or_else(|| default_slug.to_string());
    if !is_valid_slug(&slug) {
        return Err(format!("invalid slug: {slug}"));
    }
    if parse_ymd(&fm.date).is_none() {
        return Err(format!("invalid date (expected YYYY-MM-DD): {}", fm.date));
    }
    if fm.title.is_empty() {
        return Err("missing title in frontmatter".to_string());
    }

    let rendered = render_markdown(body_md, &slug);
    Ok(Some(Post {
        slug,
        title: fm.title,
        date: fm.date,
        author: if fm.author.is_empty() {
            "bl4ko".to_string()
        } else {
            fm.author
        },
        description: fm.description,
        tags: fm.tags,
        reading_minutes: rendered.word_count.div_ceil(220).max(1),
        has_code: rendered.has_code,
        toc: rendered.toc,
        body_html: rendered.html,
    }))
}

fn split_frontmatter(raw: &str) -> Result<(&str, &str), String> {
    let normalized = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let rest = normalized
        .strip_prefix("---\n")
        .or_else(|| normalized.strip_prefix("---\r\n"))
        .ok_or_else(|| "post must start with YAML frontmatter (---)".to_string())?;

    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            return Ok((&rest[..offset], &rest[offset + line.len()..]));
        }
        offset += line.len();
    }
    if rest[offset..].trim() == "---" {
        return Ok((&rest[..offset], ""));
    }
    Err("unterminated YAML frontmatter".to_string())
}

fn parse_frontmatter(fm_text: &str) -> Result<Frontmatter, String> {
    let mut fm = Frontmatter::default();
    let mut in_tags = false;

    for raw_line in fm_text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(item) = trimmed.strip_prefix("- ") {
            if in_tags {
                push_tag(&mut fm.tags, item);
            }
            continue;
        }
        let Some((key, val)) = trimmed.split_once(':') else {
            return Err(format!("malformed frontmatter line: {trimmed}"));
        };
        let (key, val) = (key.trim(), val.trim());
        in_tags = false;

        match key {
            "title" => fm.title = unquote(val),
            "date" => fm.date = unquote(val),
            "author" => fm.author = unquote(val),
            "description" | "summary" => fm.description = unquote(val),
            "slug" => {
                let s = unquote(val);
                if !s.is_empty() {
                    fm.slug = Some(s);
                }
            }
            "draft" => {
                fm.draft = match val {
                    "true" => true,
                    "false" => false,
                    _ => return Err(format!("invalid boolean for draft: {val}")),
                };
            }
            "tags" if val.is_empty() => in_tags = true,
            "tags" => {
                let inner = val
                    .strip_prefix('[')
                    .and_then(|s| s.strip_suffix(']'))
                    .ok_or_else(|| format!("invalid tags value: {val}"))?;
                for part in inner.split(',') {
                    push_tag(&mut fm.tags, part);
                }
            }
            _ => {}
        }
    }
    Ok(fm)
}

fn push_tag(tags: &mut Vec<String>, raw: &str) {
    let tag = unquote(raw.trim()).to_ascii_lowercase();
    if !tag.is_empty() && !tags.contains(&tag) {
        tags.push(tag);
    }
}

fn unquote(val: &str) -> String {
    if let Some(inner) = val.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return inner.replace("\\\"", "\"").replace("\\\\", "\\");
    }
    if let Some(inner) = val.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return inner.replace("''", "'");
    }
    val.to_string()
}

pub fn is_valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn parse_ymd(iso: &str) -> Option<(u32, u32, u32)> {
    let b = iso.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y = iso[0..4].parse::<u32>().ok()?;
    let m = iso[5..7].parse::<u32>().ok()?;
    let d = iso[8..10].parse::<u32>().ok()?;
    ((1970..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d))
        .then_some((y, m, d))
}

pub struct RenderedMarkdown {
    pub html: String,
    pub toc: Vec<TocEntry>,
    pub word_count: usize,
    pub has_code: bool,
}

pub fn render_markdown(md: &str, slug: &str) -> RenderedMarkdown {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_SMART_PUNCTUATION;
    let events: Vec<Event<'_>> = Parser::new_ext(md, options).collect();

    let mut out = String::with_capacity(md.len() * 2);
    let mut toc = Vec::new();
    let mut used_ids: HashMap<String, usize> = HashMap::new();
    let mut word_count = 0usize;
    let mut has_code = false;

    let mut heading: Option<(u8, String, String)> = None;
    let mut code: Option<(String, String)> = None;
    let mut table_aligns: Vec<Alignment> = Vec::new();
    let mut table_col = 0usize;
    let mut in_thead = false;

    let mut i = 0;
    while i < events.len() {
        if code.is_none()
            && heading.is_none()
            && matches!(events[i], Event::Start(Tag::Paragraph))
            && let Some((end_idx, url, title, alt)) = standalone_image(&events, i)
        {
            emit_figure(&mut out, &url, &title, &alt, slug);
            i = end_idx + 1;
            continue;
        }

        let target = match &mut heading {
            Some((_, h_html, _)) => h_html,
            None => &mut out,
        };

        match &events[i] {
            Event::Start(Tag::Heading { level, .. }) => {
                let n = match level {
                    HeadingLevel::H1 | HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                };
                heading = Some((n, String::new(), String::new()));
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((level, h_html, h_text)) = heading.take() {
                    emit_heading(&mut out, &mut toc, &mut used_ids, level, &h_html, &h_text);
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                has_code = true;
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase(),
                    CodeBlockKind::Indented => String::new(),
                };
                code = Some((lang, String::new()));
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((lang, buf)) = code.take() {
                    word_count += emit_code_block(&mut out, &lang, &buf);
                }
            }
            Event::Start(Tag::Paragraph) => target.push_str("<p>"),
            Event::End(TagEnd::Paragraph) => target.push_str("</p>\n"),
            Event::Start(Tag::BlockQuote(_)) => target.push_str("<blockquote>\n"),
            Event::End(TagEnd::BlockQuote(_)) => target.push_str("</blockquote>\n"),
            Event::Start(Tag::List(None)) => target.push_str("<ul>\n"),
            Event::Start(Tag::List(Some(1))) => target.push_str("<ol>\n"),
            Event::Start(Tag::List(Some(s))) => target.push_str(&format!("<ol start=\"{s}\">\n")),
            Event::End(TagEnd::List(ord)) => {
                target.push_str(if *ord { "</ol>\n" } else { "</ul>\n" })
            }
            Event::Start(Tag::Item) => target.push_str("<li>"),
            Event::End(TagEnd::Item) => target.push_str("</li>\n"),
            Event::Start(Tag::Emphasis) => target.push_str("<em>"),
            Event::End(TagEnd::Emphasis) => target.push_str("</em>"),
            Event::Start(Tag::Strong) => target.push_str("<strong>"),
            Event::End(TagEnd::Strong) => target.push_str("</strong>"),
            Event::Start(Tag::Strikethrough) => target.push_str("<del>"),
            Event::End(TagEnd::Strikethrough) => target.push_str("</del>"),
            Event::Start(Tag::Link {
                dest_url, title, ..
            }) => emit_link(target, dest_url, title),
            Event::End(TagEnd::Link) => target.push_str("</a>"),
            Event::Start(Tag::Image {
                dest_url, title, ..
            }) => {
                let (end_idx, alt) = collect_image_alt(&events, i);
                emit_img(target, dest_url, title, &alt, slug);
                i = end_idx + 1;
                continue;
            }
            Event::Start(Tag::Table(aligns)) => {
                table_aligns = aligns.clone();
                target.push_str(
                    "<div data-slot=\"table-container\" class=\"scroll-fade-x\"><table data-slot=\"table\">\n",
                );
            }
            Event::End(TagEnd::Table) => {
                table_aligns.clear();
                target.push_str("</tbody></table></div>\n");
            }
            Event::Start(Tag::TableHead) => {
                in_thead = true;
                table_col = 0;
                target.push_str("<thead data-slot=\"table-header\"><tr data-slot=\"table-row\">");
            }
            Event::End(TagEnd::TableHead) => {
                in_thead = false;
                target.push_str("</tr></thead>\n<tbody data-slot=\"table-body\">\n");
            }
            Event::Start(Tag::TableRow) => {
                table_col = 0;
                target.push_str("<tr data-slot=\"table-row\">");
            }
            Event::End(TagEnd::TableRow) => target.push_str("</tr>\n"),
            Event::Start(Tag::TableCell) => {
                emit_table_cell(target, in_thead, table_aligns.get(table_col));
            }
            Event::End(TagEnd::TableCell) => {
                target.push_str(if in_thead { "</th>" } else { "</td>" });
                table_col += 1;
            }
            Event::Text(text) => {
                if let Some((_, buf)) = &mut code {
                    buf.push_str(text);
                } else {
                    word_count += text.split_whitespace().count();
                    if let Some((_, _, h_text)) = &mut heading {
                        h_text.push_str(text);
                    }
                    let target = match &mut heading {
                        Some((_, h_html, _)) => h_html,
                        None => &mut out,
                    };
                    target.push_str(&escape_html(text));
                }
            }
            Event::Code(inline) => {
                word_count += inline.split_whitespace().count().max(1);
                if let Some((_, _, h_text)) = &mut heading {
                    h_text.push_str(inline);
                }
                let target = match &mut heading {
                    Some((_, h_html, _)) => h_html,
                    None => &mut out,
                };
                target.push_str(&format!("<code>{}</code>", escape_html(inline)));
            }
            Event::SoftBreak => {
                if let Some((_, buf)) = &mut code {
                    buf.push('\n');
                } else {
                    if let Some((_, _, h_text)) = &mut heading {
                        h_text.push(' ');
                    }
                    let target = match &mut heading {
                        Some((_, h_html, _)) => h_html,
                        None => &mut out,
                    };
                    target.push('\n');
                }
            }
            Event::HardBreak => target.push_str("<br>\n"),
            Event::Rule => target.push_str("<hr>\n"),
            Event::TaskListMarker(checked) => target.push_str(if *checked {
                "<input type=\"checkbox\" checked disabled aria-label=\"Completed task\"> "
            } else {
                "<input type=\"checkbox\" disabled aria-label=\"Incomplete task\"> "
            }),
            Event::Html(raw) | Event::InlineHtml(raw) => sanitize_raw_html(raw, target),
            Event::FootnoteReference(name) => {
                target.push_str(&format!("<sup>[{}]</sup>", escape_html(name)));
            }
            _ => {}
        }
        i += 1;
    }

    RenderedMarkdown {
        html: out,
        toc,
        word_count,
        has_code,
    }
}

fn emit_heading(
    out: &mut String,
    toc: &mut Vec<TocEntry>,
    used_ids: &mut HashMap<String, usize>,
    level: u8,
    h_html: &str,
    h_text: &str,
) {
    let base = slugify(h_text);
    let count = used_ids.entry(base.clone()).or_insert(0);
    *count += 1;
    let id = if *count == 1 {
        base
    } else {
        format!("{base}-{count}")
    };
    if level == 2 || level == 3 {
        toc.push(TocEntry {
            level,
            id: id.clone(),
            text: h_text.trim().to_string(),
        });
    }
    out.push_str(&format!(
        "<h{level} id=\"{id}\"><a class=\"heading-link\" href=\"#{id}\">{h_html}</a></h{level}>\n"
    ));
}

fn emit_code_block(out: &mut String, lang: &str, buf: &str) -> usize {
    let trimmed = buf.strip_suffix('\n').unwrap_or(buf);
    let label = if lang.is_empty() { "text" } else { lang };
    let lang_attr = match lang {
        "" | "txt" | "text" | "plain" => String::new(),
        other => format!(" data-language=\"{}\"", escape_attr(other)),
    };
    out.push_str(&format!(
        "<div data-slot=\"code-block\"><div data-slot=\"code-block-header\"><div data-slot=\"code-block-title\"><svg data-lucide=\"file-code\"></svg>{}</div><div data-slot=\"code-block-actions\"><button type=\"button\" data-slot=\"code-block-copy-button\" aria-label=\"Copy code\"></button></div></div><pre data-slot=\"code-block-content\"{lang_attr}><code data-slot=\"code-block-code\">{}</code></pre></div>\n",
        escape_html(label),
        escape_html(trimmed)
    ));
    trimmed.split_whitespace().count()
}

fn emit_link(out: &mut String, dest_url: &str, title: &str) {
    let safe = sanitize_link_url(dest_url);
    out.push_str(&format!("<a href=\"{}\"", escape_attr(&safe)));
    if !title.is_empty() {
        out.push_str(&format!(" title=\"{}\"", escape_attr(title)));
    }
    if safe.starts_with("http://") || safe.starts_with("https://") {
        out.push_str(" rel=\"noopener noreferrer\"");
    }
    out.push('>');
}

fn emit_img(out: &mut String, dest_url: &str, title: &str, alt: &str, slug: &str) {
    let resolved = resolve_asset_url(dest_url, slug);
    out.push_str(&format!(
        "<img src=\"{}\" alt=\"{}\" loading=\"lazy\"",
        escape_attr(&resolved),
        escape_attr(alt)
    ));
    if !title.is_empty() {
        out.push_str(&format!(" title=\"{}\"", escape_attr(title)));
    }
    out.push('>');
}

fn emit_figure(out: &mut String, dest_url: &str, title: &str, alt: &str, slug: &str) {
    out.push_str("<figure>");
    emit_img(out, dest_url, title, alt, slug);
    if !title.is_empty() {
        out.push_str(&format!("<figcaption>{}</figcaption>", escape_html(title)));
    }
    out.push_str("</figure>\n");
}

fn emit_table_cell(out: &mut String, in_thead: bool, align: Option<&Alignment>) {
    let attr = match align {
        Some(Alignment::Center) => " data-align=\"center\"",
        Some(Alignment::Right) => " data-align=\"end\"",
        _ => "",
    };
    if in_thead {
        out.push_str(&format!(
            "<th data-slot=\"table-head\" scope=\"col\"{attr}>"
        ));
    } else {
        out.push_str(&format!("<td data-slot=\"table-cell\"{attr}>"));
    }
}

fn standalone_image(events: &[Event<'_>], start: usize) -> Option<(usize, String, String, String)> {
    let Event::Start(Tag::Image {
        dest_url, title, ..
    }) = events.get(start + 1)?
    else {
        return None;
    };
    let (img_end, alt) = collect_image_alt(events, start + 1);
    matches!(events.get(img_end + 1), Some(Event::End(TagEnd::Paragraph)))
        .then(|| (img_end + 1, dest_url.to_string(), title.to_string(), alt))
}

fn collect_image_alt(events: &[Event<'_>], img_start: usize) -> (usize, String) {
    let mut alt = String::new();
    for (j, ev) in events.iter().enumerate().skip(img_start + 1) {
        match ev {
            Event::End(TagEnd::Image) => return (j, alt),
            Event::Text(t) | Event::Code(t) => alt.push_str(t),
            Event::SoftBreak | Event::HardBreak => alt.push(' '),
            _ => {}
        }
    }
    (events.len().saturating_sub(1), alt)
}

fn resolve_asset_url(url: &str, slug: &str) -> String {
    let trimmed = url.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") || trimmed.starts_with('/')
    {
        return trimmed.to_string();
    }
    let clean = trimmed.strip_prefix("./").unwrap_or(trimmed);
    if clean.contains("..") || clean.contains('\\') {
        return "#".to_string();
    }
    format!("/posts/{slug}/{clean}")
}

fn sanitize_link_url(url: &str) -> String {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || trimmed.starts_with(['/', '#'])
        || trimmed.starts_with("./")
        || trimmed.starts_with("../")
        || !trimmed.contains(':')
    {
        trimmed.to_string()
    } else {
        "#".to_string()
    }
}

fn sanitize_raw_html(raw: &str, out: &mut String) {
    let mut rest = raw;
    while let Some(lt) = rest.find('<') {
        out.push_str(&escape_html(&rest[..lt]));
        rest = &rest[lt..];
        let Some(gt) = rest.find('>') else {
            out.push_str(&escape_html(rest));
            return;
        };
        let tag = &rest[..=gt];
        if is_allowed_raw_html(tag) {
            out.push_str(tag);
        } else {
            out.push_str(&escape_html(tag));
        }
        rest = &rest[gt + 1..];
    }
    out.push_str(&escape_html(rest));
}

fn is_allowed_raw_html(tag: &str) -> bool {
    matches!(
        tag,
        "<details>"
            | "<details open>"
            | "</details>"
            | "<summary>"
            | "</summary>"
            | "<kbd>"
            | "</kbd>"
            | "<br>"
            | "<br/>"
            | "<br />"
            | "<sub>"
            | "</sub>"
            | "<sup>"
            | "</sup>"
    )
}

pub fn slugify(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_dash = true;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "section".to_string()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frontmatter_and_extracts_toc() {
        let md = "---\ntitle: \"Sample Post\"\ndate: \"2026-11-10\"\nsummary: \"Testing.\"\nslug: \"sample-post\"\ntags:\n  - rust\n  - linux\n---\n\n## First Section\n\nHello [world](https://example.com) and `inline`.\n\n### Nested Detail\n\n```rust\nfn main() {}\n```\n\n![Diagram](./diagram.png)\n";
        let post = parse_post(md, "fallback").unwrap().unwrap();
        assert_eq!(post.slug, "sample-post");
        assert_eq!(post.description, "Testing.");
        assert_eq!(post.tags, vec!["rust", "linux"]);
        assert!(post.has_code);
        assert_eq!(
            post.toc,
            vec![
                TocEntry {
                    level: 2,
                    id: "first-section".to_string(),
                    text: "First Section".to_string(),
                },
                TocEntry {
                    level: 3,
                    id: "nested-detail".to_string(),
                    text: "Nested Detail".to_string(),
                },
            ]
        );
        assert!(post.body_html.contains("data-slot=\"code-block\""));
        assert!(post.body_html.contains("data-language=\"rust\""));
        assert!(
            post.body_html
                .contains("src=\"/posts/sample-post/diagram.png\"")
        );
    }

    #[test]
    fn skips_draft_posts_and_tracks_has_code() {
        let draft = "---\ntitle: \"WIP\"\ndate: \"2026-11-10\"\ndraft: true\n---\n\nBody\n";
        assert!(parse_post(draft, "wip").unwrap().is_none());

        let plain = "---\ntitle: \"Plain\"\ndate: \"2026-11-10\"\n---\n\nJust text.\n";
        let post = parse_post(plain, "plain").unwrap().unwrap();
        assert!(!post.has_code);
    }

    #[test]
    fn escapes_unsafe_html_and_javascript_links() {
        let rendered = render_markdown(
            "<script>alert(1)</script>\n\n[click](javascript:alert(1))\n\n<details open><summary>More</summary>Text</details>",
            "test",
        );
        assert!(!rendered.html.contains("<script>"));
        assert!(rendered.html.contains("&lt;script&gt;"));
        assert!(!rendered.html.contains("javascript:"));
        assert!(rendered.html.contains("<details open>"));
        assert!(rendered.html.contains("<summary>"));
    }

    #[test]
    fn renders_gfm_tables_with_clanker_slots() {
        let rendered = render_markdown("| A | B |\n| :--- | ---: |\n| 1 | 2 |\n", "test");
        assert!(rendered.html.contains("data-slot=\"table-container\""));
        assert!(rendered.html.contains("data-slot=\"table\""));
        assert!(rendered.html.contains("data-align=\"end\""));
    }
}
