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
    pub toc: Vec<TocEntry>,
    pub body_html: String,
}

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
    let mut posts = Vec::new();
    let mut post_assets = HashMap::new();
    let mut seen_slugs = HashSet::new();

    if !posts_dir.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("posts directory not found: {}", posts_dir.display()),
        ));
    }

    for entry in fs::read_dir(posts_dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if name_str.starts_with('.') {
            continue;
        }

        let path = entry.path();
        let (md_path, default_slug, asset_dir) = if file_type.is_dir() {
            let index = path.join("index.md");
            if !index.is_file() {
                continue;
            }
            (index, name_str.to_string(), Some(path))
        } else if file_type.is_file() && name_str.ends_with(".md") {
            let stem = name_str.trim_end_matches(".md").to_string();
            (path, stem, None)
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
    if !is_valid_date(&fm.date) {
        return Err(format!("invalid date (expected YYYY-MM-DD): {}", fm.date));
    }
    if fm.title.is_empty() {
        return Err("missing title in frontmatter".to_string());
    }

    let rendered = render_markdown(body_md, &slug);
    let reading_minutes = rendered.word_count.div_ceil(220).max(1);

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
        reading_minutes,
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
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed == "---" {
            let fm = &rest[..offset];
            let body = &rest[offset + line.len()..];
            return Ok((fm, body));
        }
        offset += line.len();
    }
    if rest[offset..].trim() == "---" {
        return Ok((&rest[..offset], ""));
    }
    Err("unterminated YAML frontmatter".to_string())
}

fn parse_frontmatter(fm: &str) -> Result<Frontmatter, String> {
    let mut title = String::new();
    let mut date = String::new();
    let mut author = String::new();
    let mut description = String::new();
    let mut slug = None;
    let mut tags = Vec::new();
    let mut draft = false;
    let mut current_list: Option<&str> = None;

    for raw_line in fm.lines() {
        let line = raw_line.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(item) = trimmed.strip_prefix("- ") {
            if current_list == Some("tags") {
                let tag = unquote(item.trim()).to_ascii_lowercase();
                if !tag.is_empty() && !tags.contains(&tag) {
                    tags.push(tag);
                }
            }
            continue;
        }
        let Some((key, val)) = trimmed.split_once(':') else {
            return Err(format!("malformed frontmatter line: {trimmed}"));
        };
        let key = key.trim();
        let val = val.trim();
        current_list = None;

        match key {
            "title" => title = unquote(val),
            "date" => date = unquote(val),
            "author" => author = unquote(val),
            "description" => description = unquote(val),
            "slug" => {
                let s = unquote(val);
                if !s.is_empty() {
                    slug = Some(s);
                }
            }
            "draft" => {
                draft = match val {
                    "true" => true,
                    "false" => false,
                    _ => return Err(format!("invalid boolean for draft: {val}")),
                };
            }
            "tags" => {
                if val.is_empty() {
                    current_list = Some("tags");
                } else if let Some(inner) = val.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
                {
                    for part in inner.split(',') {
                        let tag = unquote(part.trim()).to_ascii_lowercase();
                        if !tag.is_empty() && !tags.contains(&tag) {
                            tags.push(tag);
                        }
                    }
                } else {
                    return Err(format!("invalid tags value: {val}"));
                }
            }
            _ => {
                if val.is_empty() {
                    current_list = Some("_ignored");
                }
            }
        }
    }

    Ok(Frontmatter {
        title,
        date,
        author,
        description,
        slug,
        tags,
        draft,
    })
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

pub fn is_valid_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let Ok(year) = date[0..4].parse::<u32>() else {
        return false;
    };
    let Ok(month) = date[5..7].parse::<u32>() else {
        return false;
    };
    let Ok(day) = date[8..10].parse::<u32>() else {
        return false;
    };
    (1970..=2100).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day)
}

pub struct RenderedMarkdown {
    pub html: String,
    pub toc: Vec<TocEntry>,
    pub word_count: usize,
}

pub fn render_markdown(md: &str, slug: &str) -> RenderedMarkdown {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_SMART_PUNCTUATION;
    let events: Vec<Event<'_>> = Parser::new_ext(md, options).collect();

    let mut html = String::with_capacity(md.len() * 2);
    let mut toc = Vec::new();
    let mut used_ids: HashMap<String, usize> = HashMap::new();
    let mut word_count = 0usize;

    let mut i = 0;
    let mut heading_level: Option<u8> = None;
    let mut heading_html = String::new();
    let mut heading_text = String::new();

    let mut in_code_block = false;
    let mut code_lang = String::new();
    let mut code_buf = String::new();

    let mut table_alignments: Vec<Alignment> = Vec::new();
    let mut table_col = 0usize;
    let mut in_table_head = false;

    while i < events.len() {
        if !in_code_block
            && heading_level.is_none()
            && matches!(events[i], Event::Start(Tag::Paragraph))
            && let Some((end_idx, dest_url, title, alt)) = standalone_image_paragraph(&events, i)
        {
            let resolved = resolve_asset_url(&dest_url, slug);
            html.push_str("<figure><img src=\"");
            html.push_str(&escape_attr(&resolved));
            html.push_str("\" alt=\"");
            html.push_str(&escape_attr(&alt));
            html.push_str("\" loading=\"lazy\"");
            if !title.is_empty() {
                html.push_str(" title=\"");
                html.push_str(&escape_attr(&title));
                html.push('"');
            }
            html.push('>');
            if !title.is_empty() {
                html.push_str("<figcaption>");
                html.push_str(&escape_html(&title));
                html.push_str("</figcaption>");
            }
            html.push_str("</figure>\n");
            i = end_idx + 1;
            continue;
        }

        let target = if heading_level.is_some() {
            &mut heading_html
        } else {
            &mut html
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
                heading_level = Some(n);
                heading_html.clear();
                heading_text.clear();
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(level) = heading_level.take() {
                    let base = slugify(&heading_text);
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
                            text: heading_text.trim().to_string(),
                        });
                    }
                    html.push_str(&format!(
                        "<h{level} id=\"{id}\"><a class=\"heading-link\" href=\"#{id}\">{heading_html}</a></h{level}>\n"
                    ));
                    heading_html.clear();
                    heading_text.clear();
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                in_code_block = true;
                code_buf.clear();
                code_lang = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase(),
                    CodeBlockKind::Indented => String::new(),
                };
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code_block = false;
                let trimmed = code_buf.strip_suffix('\n').unwrap_or(&code_buf);
                word_count += trimmed.split_whitespace().count();
                let label = if code_lang.is_empty() {
                    "text"
                } else {
                    code_lang.as_str()
                };
                let highlight_lang = match code_lang.as_str() {
                    "" | "txt" | "text" | "plain" => None,
                    other => Some(other),
                };
                html.push_str("<div data-slot=\"code-block\"><div data-slot=\"code-block-header\"><div data-slot=\"code-block-title\"><svg data-lucide=\"file-code\"></svg>");
                html.push_str(&escape_html(label));
                html.push_str("</div><div data-slot=\"code-block-actions\"><button type=\"button\" data-slot=\"code-block-copy-button\" aria-label=\"Copy code\"></button></div></div><pre data-slot=\"code-block-content\"");
                if let Some(lang) = highlight_lang {
                    html.push_str(" data-language=\"");
                    html.push_str(&escape_attr(lang));
                    html.push('"');
                }
                html.push_str("><code data-slot=\"code-block-code\">");
                html.push_str(&escape_html(trimmed));
                html.push_str("</code></pre></div>\n");
                code_buf.clear();
                code_lang.clear();
            }
            Event::Start(Tag::Paragraph) => target.push_str("<p>"),
            Event::End(TagEnd::Paragraph) => target.push_str("</p>\n"),
            Event::Start(Tag::BlockQuote(_)) => target.push_str("<blockquote>\n"),
            Event::End(TagEnd::BlockQuote(_)) => target.push_str("</blockquote>\n"),
            Event::Start(Tag::List(None)) => target.push_str("<ul>\n"),
            Event::Start(Tag::List(Some(1))) => target.push_str("<ol>\n"),
            Event::Start(Tag::List(Some(start))) => {
                target.push_str(&format!("<ol start=\"{start}\">\n"));
            }
            Event::End(TagEnd::List(ordered)) => {
                target.push_str(if *ordered { "</ol>\n" } else { "</ul>\n" });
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
            }) => {
                let safe_url = sanitize_link_url(dest_url);
                target.push_str("<a href=\"");
                target.push_str(&escape_attr(&safe_url));
                target.push('"');
                if !title.is_empty() {
                    target.push_str(" title=\"");
                    target.push_str(&escape_attr(title));
                    target.push('"');
                }
                if safe_url.starts_with("http://") || safe_url.starts_with("https://") {
                    target.push_str(" rel=\"noopener noreferrer\"");
                }
                target.push('>');
            }
            Event::End(TagEnd::Link) => target.push_str("</a>"),
            Event::Start(Tag::Image {
                dest_url, title, ..
            }) => {
                let (end_idx, alt) = collect_image_alt(&events, i);
                let resolved = resolve_asset_url(dest_url, slug);
                target.push_str("<img src=\"");
                target.push_str(&escape_attr(&resolved));
                target.push_str("\" alt=\"");
                target.push_str(&escape_attr(&alt));
                target.push_str("\" loading=\"lazy\"");
                if !title.is_empty() {
                    target.push_str(" title=\"");
                    target.push_str(&escape_attr(title));
                    target.push('"');
                }
                target.push('>');
                i = end_idx + 1;
                continue;
            }
            Event::Start(Tag::Table(alignments)) => {
                table_alignments = alignments.clone();
                target.push_str(
                    "<div data-slot=\"table-container\" class=\"scroll-fade-x\"><table data-slot=\"table\">\n",
                );
            }
            Event::End(TagEnd::Table) => {
                table_alignments.clear();
                target.push_str("</tbody></table></div>\n");
            }
            Event::Start(Tag::TableHead) => {
                in_table_head = true;
                table_col = 0;
                target.push_str("<thead data-slot=\"table-header\"><tr data-slot=\"table-row\">");
            }
            Event::End(TagEnd::TableHead) => {
                in_table_head = false;
                target.push_str("</tr></thead>\n<tbody data-slot=\"table-body\">\n");
            }
            Event::Start(Tag::TableRow) => {
                table_col = 0;
                target.push_str("<tr data-slot=\"table-row\">");
            }
            Event::End(TagEnd::TableRow) => target.push_str("</tr>\n"),
            Event::Start(Tag::TableCell) => {
                let align_attr = match table_alignments.get(table_col) {
                    Some(Alignment::Center) => " data-align=\"center\"",
                    Some(Alignment::Right) => " data-align=\"end\"",
                    _ => "",
                };
                if in_table_head {
                    target.push_str(&format!(
                        "<th data-slot=\"table-head\" scope=\"col\"{align_attr}>"
                    ));
                } else {
                    target.push_str(&format!("<td data-slot=\"table-cell\"{align_attr}>"));
                }
            }
            Event::End(TagEnd::TableCell) => {
                target.push_str(if in_table_head { "</th>" } else { "</td>" });
                table_col += 1;
            }
            Event::Text(text) => {
                if in_code_block {
                    code_buf.push_str(text);
                } else {
                    word_count += text.split_whitespace().count();
                    if heading_level.is_some() {
                        heading_text.push_str(text);
                    }
                    target.push_str(&escape_html(text));
                }
            }
            Event::Code(code) => {
                word_count += code.split_whitespace().count().max(1);
                if heading_level.is_some() {
                    heading_text.push_str(code);
                }
                target.push_str("<code>");
                target.push_str(&escape_html(code));
                target.push_str("</code>");
            }
            Event::SoftBreak => {
                if in_code_block {
                    code_buf.push('\n');
                } else {
                    if heading_level.is_some() {
                        heading_text.push(' ');
                    }
                    target.push('\n');
                }
            }
            Event::HardBreak => target.push_str("<br>\n"),
            Event::Rule => target.push_str("<hr>\n"),
            Event::TaskListMarker(checked) => {
                if *checked {
                    target.push_str(
                        "<input type=\"checkbox\" checked disabled aria-label=\"Completed task\"> ",
                    );
                } else {
                    target.push_str(
                        "<input type=\"checkbox\" disabled aria-label=\"Incomplete task\"> ",
                    );
                }
            }
            Event::Html(raw) | Event::InlineHtml(raw) => {
                sanitize_raw_html(raw, target);
            }
            Event::FootnoteReference(name) => {
                target.push_str("<sup>[");
                target.push_str(&escape_html(name));
                target.push_str("]</sup>");
            }
            _ => {}
        }
        i += 1;
    }

    RenderedMarkdown {
        html,
        toc,
        word_count,
    }
}

fn standalone_image_paragraph(
    events: &[Event<'_>],
    start: usize,
) -> Option<(usize, String, String, String)> {
    let Event::Start(Tag::Image {
        dest_url, title, ..
    }) = events.get(start + 1)?
    else {
        return None;
    };
    let (img_end, alt) = collect_image_alt(events, start + 1);
    if matches!(events.get(img_end + 1), Some(Event::End(TagEnd::Paragraph))) {
        return Some((img_end + 1, dest_url.to_string(), title.to_string(), alt));
    }
    None
}

fn collect_image_alt(events: &[Event<'_>], img_start: usize) -> (usize, String) {
    let mut alt = String::new();
    let mut j = img_start + 1;
    while j < events.len() {
        match &events[j] {
            Event::End(TagEnd::Image) => return (j, alt),
            Event::Text(t) | Event::Code(t) => alt.push_str(t),
            Event::SoftBreak | Event::HardBreak => alt.push(' '),
            _ => {}
        }
        j += 1;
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
        || trimmed.starts_with('/')
        || trimmed.starts_with('#')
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
        let md = r#"---
title: "Sample Post"
date: "2026-11-10"
description: "Testing markdown rendering."
slug: "sample-post"
tags:
  - rust
  - linux
---

## First Section

Hello [world](https://example.com) and `inline`.

### Nested Detail

```rust
fn main() {
    println!("hi");
}
```

![Diagram](./diagram.png)
"#;
        let post = parse_post(md, "fallback").unwrap().unwrap();
        assert_eq!(post.slug, "sample-post");
        assert_eq!(post.tags, vec!["rust", "linux"]);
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
    fn skips_draft_posts() {
        let md = "---\ntitle: \"WIP\"\ndate: \"2026-11-10\"\ndraft: true\n---\n\nBody\n";
        assert!(parse_post(md, "wip").unwrap().is_none());
    }

    #[test]
    fn escapes_unsafe_html_and_javascript_links() {
        let rendered = render_markdown(
            "<script>alert(1)</script>\n\n[click](javascript:alert(1))\n\n<details><summary>More</summary>Text</details>",
            "test",
        );
        assert!(!rendered.html.contains("<script>"));
        assert!(rendered.html.contains("&lt;script&gt;"));
        assert!(!rendered.html.contains("javascript:"));
        assert!(rendered.html.contains("<details>"));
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
