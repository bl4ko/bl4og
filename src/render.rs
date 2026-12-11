use crate::posts::{Post, TocEntry};

const SITE_NAME: &str = "bl4ko's blog";
const SITE_DESCRIPTION: &str =
    "Engineering notes on Kubernetes, Linux, Rust, and homelab infrastructure.";

pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn escape_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn escape_xml(s: &str) -> String {
    escape_attr(s)
}

pub fn format_human_date(iso: &str) -> String {
    let Some((y, m, d)) = parse_ymd(iso) else {
        return iso.to_string();
    };
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!("{} {}, {}", MONTHS[(m - 1) as usize], d, y)
}

pub fn format_rfc2822_date(iso: &str) -> String {
    let Some((y, m, d)) = parse_ymd(iso) else {
        return "Thu, 01 Jan 1970 00:00:00 +0000".to_string();
    };
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let dow = day_of_week(y as i32, m as i32, d as i32);
    format!(
        "{}, {:02} {} {:04} 00:00:00 +0000",
        DAYS[dow],
        d,
        MONTHS[(m - 1) as usize],
        y
    )
}

fn parse_ymd(iso: &str) -> Option<(u32, u32, u32)> {
    if iso.len() != 10 {
        return None;
    }
    let y = iso[0..4].parse::<u32>().ok()?;
    let m = iso[5..7].parse::<u32>().ok()?;
    let d = iso[8..10].parse::<u32>().ok()?;
    if (1..=12).contains(&m) && (1..=31).contains(&d) {
        Some((y, m, d))
    } else {
        None
    }
}

fn day_of_week(year: i32, month: i32, day: i32) -> usize {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    ((y + y / 4 - y / 100 + y / 400 + T[(month - 1) as usize] + day) % 7) as usize
}

struct PageMeta<'a> {
    title: &'a str,
    description: &'a str,
    author: Option<&'a str>,
    canonical: String,
    og_type: &'a str,
    load_code: bool,
    nav_posts_current: bool,
}

fn render_shell(meta: &PageMeta<'_>, main_html: &str) -> String {
    let title = escape_html(meta.title);
    let desc = escape_attr(meta.description);
    let author_meta = meta
        .author
        .map(|a| format!("\n  <meta name=\"author\" content=\"{}\">", escape_attr(a)))
        .unwrap_or_default();
    let canonical = escape_attr(&meta.canonical);
    let og_type = escape_attr(meta.og_type);
    let nav_current = if meta.nav_posts_current {
        " aria-current=\"page\""
    } else {
        ""
    };

    let extra_css = if meta.load_code {
        "\n  <link rel=\"stylesheet\" href=\"/vendor/clanker-ui/clanker-ui-chat.min.css\">"
    } else {
        ""
    };
    let extra_js = if meta.load_code {
        "\n  <script type=\"module\" src=\"/vendor/clanker-ui/clanker-ui-chat.min.js\"></script>\n  <script type=\"module\" src=\"/vendor/clanker-ui/clanker-ui-code.min.js\"></script>"
    } else {
        ""
    };

    format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="referrer" content="no-referrer">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="color-scheme" content="light dark">
  <title>{title}</title>
  <meta name="description" content="{desc}">{author_meta}
  <link rel="canonical" href="{canonical}">
  <meta property="og:site_name" content="{site_name}">
  <meta property="og:type" content="{og_type}">
  <meta property="og:title" content="{title}">
  <meta property="og:description" content="{desc}">
  <meta property="og:url" content="{canonical}">
  <link rel="alternate" type="application/rss+xml" title="{site_name}" href="/rss.xml">
  <link rel="icon" type="image/svg+xml" href="/favicon.svg">
  <link rel="icon" type="image/png" sizes="32x32" href="/favicon-32.png">
  <link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png">
  <link rel="stylesheet" href="/vendor/clanker-ui/clanker-ui-core.min.css">
  <link rel="stylesheet" href="/vendor/clanker-ui/clanker-ui-overlays.min.css">{extra_css}
  <link rel="stylesheet" href="/vendor/clanker-ui/clanker-ui-a11y.min.css">
  <link rel="stylesheet" href="/app.css">
  <link rel="modulepreload" href="/vendor/clanker-ui/clanker-ui-core.min.js">
  <script src="/vendor/clanker-ui/clanker-ui-theme.min.js"></script>
  <script type="module" src="/vendor/clanker-ui/clanker-ui-overlays.min.js"></script>{extra_js}
  <script type="module" src="/app.js"></script>
</head>
<body>
  <header data-slot="site-header" data-size="lg">
    <div data-slot="dropdown-menu" data-hide-from="md">
      <button type="button" data-slot="button" data-variant="ghost" data-size="icon" data-dropdown-menu-trigger aria-label="Navigation menu"><svg data-lucide="menu"></svg></button>
      <div data-slot="dropdown-menu-content" data-align="start">
        <a data-slot="dropdown-menu-item" href="/">Posts</a>
        <a data-slot="dropdown-menu-item" href="https://about.bl4ko.com">About</a>
        <a data-slot="dropdown-menu-item" href="https://github.com/bl4ko">GitHub</a>
        <a data-slot="dropdown-menu-item" href="/rss.xml">RSS</a>
      </div>
    </div>
    <a data-slot="brand" href="/"><img data-slot="brand-mark" data-size="sm" src="/icon.svg" alt="" width="24" height="24">bl4ko</a>
    <nav data-slot="site-header-nav" aria-label="Main" data-show-from="md">
      <a href="/"{nav_current}>Posts</a>
      <a href="https://about.bl4ko.com">About</a>
      <a href="https://github.com/bl4ko">GitHub</a>
      <a href="/rss.xml">RSS</a>
    </nav>
    <div data-slot="site-header-actions">
      <button type="button" data-slot="button" data-variant="ghost" data-size="icon" data-theme-set="toggle" aria-label="Toggle color theme"><svg data-lucide="contrast"></svg></button>
    </div>
  </header>
{main_html}
  <footer class="site-footer">
    <div class="site-footer-inner">
      <span>&copy; bl4ko</span>
      <div class="site-footer-links">
        <a href="https://about.bl4ko.com">About</a>
        <a href="https://github.com/bl4ko">GitHub</a>
        <a href="/rss.xml">RSS</a>
      </div>
    </div>
  </footer>
</body>
</html>
"#,
        site_name = escape_attr(SITE_NAME),
    )
}

pub fn render_home(
    site_url: &str,
    posts: &[Post],
    tags: &[(String, usize)],
    active_tag: Option<&str>,
) -> String {
    let base = site_url.trim_end_matches('/');
    let canonical = match active_tag {
        Some(tag) => format!("{base}/?tag={}", escape_attr(tag)),
        None => format!("{base}/"),
    };
    let page_title = match active_tag {
        Some(tag) => format!("Tag: {tag} - {SITE_NAME}"),
        None => SITE_NAME.to_string(),
    };

    let mut matching_count = 0usize;
    let mut cards_html = String::new();
    for post in posts {
        let matches = active_tag.is_none_or(|t| post.tags.iter().any(|pt| pt == t));
        if matches {
            matching_count += 1;
        }
        let hidden_attr = if matches { "" } else { " hidden" };
        let tags_csv = escape_attr(&post.tags.join(","));
        let search_text = escape_attr(
            &format!(
                "{} {} {}",
                post.title,
                post.description,
                post.tags.join(" ")
            )
            .to_ascii_lowercase(),
        );
        let human_date = format_human_date(&post.date);
        let slug = escape_attr(&post.slug);
        let title = escape_html(&post.title);
        let desc = escape_html(&post.description);

        let mut tag_badges = String::new();
        for tag in &post.tags {
            let t_esc = escape_html(tag);
            let t_attr = escape_attr(tag);
            tag_badges.push_str(&format!(
                "<a data-slot=\"badge\" data-variant=\"secondary\" href=\"/?tag={t_attr}\">#{t_esc}</a>"
            ));
        }

        cards_html.push_str(&format!(
            r#"      <article data-slot="card" data-post-card data-tags="{tags_csv}" data-search="{search_text}"{hidden_attr}>
        <div data-slot="card-header">
          <h2 data-slot="card-title"><a class="post-card-link" href="/posts/{slug}">{title}</a></h2>
          <p data-slot="card-description">{desc}</p>
        </div>
        <div data-slot="card-footer">
          <div class="post-card-meta">
            <span class="post-card-meta-item"><svg data-lucide="calendar"></svg><time datetime="{iso}">{human_date}</time></span>
            <span class="post-card-meta-item"><svg data-lucide="clock"></svg>{mins} min read</span>
          </div>
          <div class="post-card-tags">{tag_badges}</div>
        </div>
      </article>
"#,
            iso = escape_attr(&post.date),
            mins = post.reading_minutes,
        ));
    }

    let all_active = active_tag.is_none();
    let mut tags_html = format!(
        "<a data-slot=\"button\" data-variant=\"{}\" href=\"/\" data-tag-filter=\"\" aria-pressed=\"{}\">All ({})</a>",
        if all_active { "default" } else { "outline" },
        if all_active { "true" } else { "false" },
        posts.len()
    );
    for (tag, count) in tags {
        let selected = active_tag == Some(tag.as_str());
        let t_attr = escape_attr(tag);
        let t_esc = escape_html(tag);
        tags_html.push_str(&format!(
            "<a data-slot=\"button\" data-variant=\"{}\" href=\"/?tag={t_attr}\" data-tag-filter=\"{t_attr}\" aria-pressed=\"{}\">#{t_esc} ({count})</a>",
            if selected { "default" } else { "outline" },
            if selected { "true" } else { "false" }
        ));
    }

    let count_noun = if matching_count == 1 { "post" } else { "posts" };
    let count_text = if active_tag.is_some() {
        format!("{matching_count} matching {count_noun}")
    } else {
        format!("{matching_count} {count_noun}")
    };
    let empty_hidden = if matching_count > 0 { " hidden" } else { "" };

    let main_html = format!(
        r#"  <main data-slot="page" data-size="lg">
    <div data-slot="page-header">
      <h1 data-slot="page-title">Writing</h1>
      <p data-slot="page-description">{site_desc}</p>
      <div data-slot="page-meta">
        <span id="posts-count">{count_text}</span>
      </div>
    </div>
    <div class="filter-bar">
      <div class="filter-search">
        <input data-slot="input" type="search" id="post-search" placeholder="Filter posts..." aria-label="Filter posts">
      </div>
      <div class="filter-tags" role="group" aria-label="Filter by tag">
        {tags_html}
      </div>
    </div>
    <div class="post-list">
{cards_html}    </div>
    <div data-slot="empty" data-variant="outline" id="posts-empty"{empty_hidden}>
      <div data-slot="empty-header">
        <div data-slot="empty-icon" data-variant="icon"><svg data-lucide="search"></svg></div>
        <div data-slot="empty-title">No matching posts</div>
        <div data-slot="empty-description">Try another keyword or clear the active tag filter.</div>
      </div>
      <div data-slot="empty-content">
        <button type="button" data-slot="button" data-variant="outline" id="clear-filters">Clear filters</button>
      </div>
    </div>
  </main>"#,
        site_desc = escape_html(SITE_DESCRIPTION),
    );

    render_shell(
        &PageMeta {
            title: &page_title,
            description: SITE_DESCRIPTION,
            author: None,
            canonical,
            og_type: "website",
            load_code: false,
            nav_posts_current: true,
        },
        &main_html,
    )
}

pub fn render_post(
    site_url: &str,
    post: &Post,
    newer: Option<&Post>,
    older: Option<&Post>,
) -> String {
    let base = site_url.trim_end_matches('/');
    let canonical = format!("{base}/posts/{}", post.slug);
    let page_title = format!("{} - {SITE_NAME}", post.title);
    let human_date = format_human_date(&post.date);

    let mut tags_html = String::new();
    for tag in &post.tags {
        let t_attr = escape_attr(tag);
        let t_esc = escape_html(tag);
        tags_html.push_str(&format!(
            "<a data-slot=\"badge\" data-variant=\"secondary\" href=\"/?tag={t_attr}\">#{t_esc}</a>"
        ));
    }

    let (mobile_toc_html, desktop_toc_html) = if post.toc.is_empty() {
        (String::new(), String::new())
    } else {
        let list = render_toc_items(&post.toc);
        let mobile = format!(
            r#"        <details class="toc-mobile" data-hide-from="lg">
          <summary class="toc-mobile-summary">
            <span class="toc-mobile-summary-label"><svg data-lucide="list"></svg>On this page</span>
            <svg class="toc-mobile-chevron" data-lucide="chevron-down"></svg>
          </summary>
          <ul class="toc-list">
{list}          </ul>
        </details>
"#
        );
        let desktop = format!(
            r#"      <aside data-slot="page-aside" data-variant="sticky" data-show-from="lg">
        <nav class="toc-desktop" aria-label="Table of contents">
          <p class="toc-heading">On this page</p>
          <ul class="toc-list">
{list}          </ul>
        </nav>
      </aside>
"#
        );
        (mobile, desktop)
    };

    let nav_html = if newer.is_some() || older.is_some() {
        let mut cards = String::new();
        if let Some(prev) = newer {
            cards.push_str(&format!(
                r#"          <a class="post-nav-card" href="/posts/{slug}">
            <span class="post-nav-label"><svg data-lucide="arrow-left"></svg>Newer post</span>
            <span class="post-nav-title">{title}</span>
          </a>
"#,
                slug = escape_attr(&prev.slug),
                title = escape_html(&prev.title),
            ));
        }
        if let Some(next) = older {
            cards.push_str(&format!(
                r#"          <a class="post-nav-card" href="/posts/{slug}">
            <span class="post-nav-label">Older post<svg data-lucide="arrow-right"></svg></span>
            <span class="post-nav-title">{title}</span>
          </a>
"#,
                slug = escape_attr(&next.slug),
                title = escape_html(&next.title),
            ));
        }
        format!(
            "        <div data-slot=\"separator\"></div>\n        <nav class=\"post-nav\" aria-label=\"Adjacent posts\">\n{cards}        </nav>\n"
        )
    } else {
        String::new()
    };

    let desc_html = if post.description.is_empty() {
        String::new()
    } else {
        format!(
            "\n      <p data-slot=\"page-description\">{}</p>",
            escape_html(&post.description)
        )
    };

    let main_html = format!(
        r#"  <main data-slot="page" data-size="lg">
    <div class="post-back-row">
      <a data-slot="button" data-variant="ghost" data-size="sm" href="/"><svg data-lucide="arrow-left"></svg>All posts</a>
    </div>
    <div data-slot="page-header" data-size="lg">
      <h1 data-slot="page-title">{title}</h1>{desc_html}
      <div data-slot="page-actions">
        <button type="button" data-slot="button" data-variant="outline" id="copy-link"><svg data-lucide="link"></svg>Copy link</button>
      </div>
      <div data-slot="page-meta">
        <span class="post-card-meta-item"><svg data-lucide="calendar"></svg><time datetime="{iso}">{human_date}</time></span>
        <span class="post-card-meta-item"><svg data-lucide="clock"></svg>{mins} min read</span>
        {tags_html}
      </div>
    </div>
    <div data-slot="page-body">
      <div class="post-main">
{mobile_toc_html}        <article class="prose">
{body_html}        </article>
{nav_html}      </div>
{desktop_toc_html}    </div>
  </main>"#,
        title = escape_html(&post.title),
        iso = escape_attr(&post.date),
        mins = post.reading_minutes,
        body_html = post.body_html,
    );

    render_shell(
        &PageMeta {
            title: &page_title,
            description: if post.description.is_empty() {
                SITE_DESCRIPTION
            } else {
                &post.description
            },
            author: Some(&post.author),
            canonical,
            og_type: "article",
            load_code: true,
            nav_posts_current: false,
        },
        &main_html,
    )
}

fn render_toc_items(entries: &[TocEntry]) -> String {
    let mut out = String::new();
    for entry in entries {
        let class_attr = if entry.level == 3 {
            " class=\"toc-item-h3\""
        } else {
            ""
        };
        out.push_str(&format!(
            "            <li{class_attr}><a class=\"toc-link\" href=\"#{id}\">{text}</a></li>\n",
            id = escape_attr(&entry.id),
            text = escape_html(&entry.text),
        ));
    }
    out
}

pub fn render_not_found(site_url: &str) -> String {
    let base = site_url.trim_end_matches('/');
    let main_html = r#"  <main data-slot="page" data-size="lg">
    <div data-slot="empty" data-variant="outline">
      <div data-slot="empty-header">
        <div data-slot="empty-icon" data-variant="icon"><svg data-lucide="file-text"></svg></div>
        <h1 data-slot="empty-title">Page not found</h1>
        <div data-slot="empty-description">The page you requested does not exist or has moved.</div>
      </div>
      <div data-slot="empty-content">
        <a data-slot="button" href="/"><svg data-lucide="arrow-left"></svg>Back to posts</a>
      </div>
    </div>
  </main>"#;

    render_shell(
        &PageMeta {
            title: &format!("Not found - {SITE_NAME}"),
            description: "The requested page could not be found.",
            author: None,
            canonical: format!("{base}/404"),
            og_type: "website",
            load_code: false,
            nav_posts_current: false,
        },
        main_html,
    )
}

pub fn render_rss(site_url: &str, posts: &[Post]) -> String {
    let base = site_url.trim_end_matches('/');
    let last_build = posts
        .first()
        .map(|p| format_rfc2822_date(&p.date))
        .unwrap_or_else(|| "Thu, 01 Jan 1970 00:00:00 +0000".to_string());

    let mut items = String::new();
    for post in posts {
        let link = format!("{base}/posts/{}", post.slug);
        let pub_date = format_rfc2822_date(&post.date);
        let mut categories = String::new();
        for tag in &post.tags {
            categories.push_str(&format!("      <category>{}</category>\n", escape_xml(tag)));
        }
        items.push_str(&format!(
            "    <item>\n      <title>{title}</title>\n      <link>{link}</link>\n      <guid isPermaLink=\"true\">{link}</guid>\n      <pubDate>{pub_date}</pubDate>\n      <description>{desc}</description>\n{categories}    </item>\n",
            title = escape_xml(&post.title),
            link = escape_xml(&link),
            desc = escape_xml(&post.description),
        ));
    }

    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom">
  <channel>
    <title>{title}</title>
    <link>{base}/</link>
    <description>{desc}</description>
    <language>en-us</language>
    <lastBuildDate>{last_build}</lastBuildDate>
    <atom:link href="{base}/rss.xml" rel="self" type="application/rss+xml"/>
{items}  </channel>
</rss>
"#,
        title = escape_xml(SITE_NAME),
        base = escape_xml(base),
        desc = escape_xml(SITE_DESCRIPTION),
    )
}

pub fn render_sitemap(site_url: &str, posts: &[Post]) -> String {
    let base = site_url.trim_end_matches('/');
    let mut urls = format!("  <url>\n    <loc>{}/</loc>\n  </url>\n", escape_xml(base));
    for post in posts {
        urls.push_str(&format!(
            "  <url>\n    <loc>{}/posts/{}</loc>\n    <lastmod>{}</lastmod>\n  </url>\n",
            escape_xml(base),
            escape_xml(&post.slug),
            escape_xml(&post.date),
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
{urls}</urlset>
"#
    )
}

pub fn render_robots(site_url: &str) -> String {
    let base = site_url.trim_end_matches('/');
    format!("User-agent: *\nAllow: /\nSitemap: {base}/sitemap.xml\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_dates_accurately() {
        assert_eq!(format_human_date("2023-10-24"), "Oct 24, 2023");
        assert_eq!(
            format_rfc2822_date("2023-10-24"),
            "Tue, 24 Oct 2023 00:00:00 +0000"
        );
    }

    #[test]
    fn generates_valid_rss_and_sitemap() {
        let post = Post {
            slug: "test-post".to_string(),
            title: "Test & Title".to_string(),
            date: "2023-10-24".to_string(),
            author: "bl4ko".to_string(),
            description: "Desc <1>".to_string(),
            tags: vec!["git".to_string()],
            reading_minutes: 2,
            toc: Vec::new(),
            body_html: "<p>Hello</p>".to_string(),
        };
        let rss = render_rss("https://blog.bl4ko.com", std::slice::from_ref(&post));
        assert!(rss.contains("<title>Test &amp; Title</title>"));
        assert!(rss.contains("<description>Desc &lt;1&gt;</description>"));
        assert!(rss.contains("<pubDate>Tue, 24 Oct 2023 00:00:00 +0000</pubDate>"));
        assert!(rss.contains("https://blog.bl4ko.com/rss.xml"));

        let sitemap = render_sitemap("https://blog.bl4ko.com", &[post]);
        assert!(sitemap.contains("<loc>https://blog.bl4ko.com/posts/test-post</loc>"));
        assert!(sitemap.contains("<lastmod>2023-10-24</lastmod>"));
    }
}
