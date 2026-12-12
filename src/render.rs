use crate::posts::{Post, TocEntry, parse_ymd};

const SITE_NAME: &str = "bl4ko's blog";
const SITE_DESCRIPTION: &str =
    "Engineering notes on Kubernetes, Linux, Rust, and homelab infrastructure.";
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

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

pub fn format_human_date(iso: &str) -> String {
    match parse_ymd(iso) {
        Some((y, m, d)) => format!("{} {}, {}", MONTHS[(m - 1) as usize], d, y),
        None => iso.to_string(),
    }
}

pub fn format_rfc2822_date(iso: &str) -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let Some((y, m, d)) = parse_ymd(iso) else {
        return "Thu, 01 Jan 1970 00:00:00 +0000".to_string();
    };
    let yr = if m < 3 { y as i32 - 1 } else { y as i32 };
    let dow = ((yr + yr / 4 - yr / 100 + yr / 400 + T[(m - 1) as usize] + d as i32) % 7) as usize;
    format!(
        "{}, {:02} {} {:04} 00:00:00 +0000",
        DAYS[dow],
        d,
        MONTHS[(m - 1) as usize],
        y
    )
}

fn render_tag_badges(tags: &[String]) -> String {
    tags.iter()
        .map(|t| {
            format!(
                "<a data-slot=\"badge\" data-variant=\"secondary\" href=\"/?tag={}\">#{}</a>",
                escape_attr(t),
                escape_html(t)
            )
        })
        .collect()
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
    let (extra_css, extra_js) = if meta.load_code {
        (
            "\n  <link rel=\"stylesheet\" href=\"/vendor/clanker-ui/clanker-ui-chat.min.css\">",
            "\n  <script type=\"module\" src=\"/vendor/clanker-ui/clanker-ui-chat.min.js\"></script>\n  <script type=\"module\" src=\"/vendor/clanker-ui/clanker-ui-code.min.js\"></script>",
        )
    } else {
        ("", "")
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
  <link rel="stylesheet" href="/vendor/clanker-ui/clanker-ui-core.min.css">{extra_css}
  <link rel="stylesheet" href="/vendor/clanker-ui/clanker-ui-a11y.min.css">
  <link rel="stylesheet" href="/app.css">
  <link rel="modulepreload" href="/vendor/clanker-ui/clanker-ui-core.min.js">
  <script src="/vendor/clanker-ui/clanker-ui-theme.min.js"></script>
  <script type="module" src="/vendor/clanker-ui/clanker-ui-core.min.js"></script>{extra_js}
  <script type="module" src="/app.js"></script>
</head>
<body>
  <header data-slot="site-header" data-size="lg">
    <a data-slot="brand" href="/"><img data-slot="brand-mark" data-size="sm" src="/icon.svg" alt="" width="24" height="24">bl4ko</a>
    <nav data-slot="site-header-nav" aria-label="Main">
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
        let search = format!(
            "{} {} {}",
            post.title,
            post.description,
            post.tags.join(" ")
        )
        .to_ascii_lowercase();

        cards_html.push_str(&format!(
            r#"      <article data-slot="card" data-post-card data-tags="{tags_csv}" data-search="{search}"{hidden}>
        <div data-slot="card-header">
          <h2 data-slot="card-title"><a class="post-card-link" href="/posts/{slug}">{title}</a></h2>
          <p data-slot="card-description">{desc}</p>
        </div>
        <div data-slot="card-footer">
          <div class="post-card-meta">
            <span class="post-card-meta-item"><svg data-lucide="calendar"></svg><time datetime="{iso}">{date}</time></span>
            <span class="post-card-meta-item"><svg data-lucide="clock"></svg>{mins} min read</span>
          </div>
          <div class="post-card-tags">{badges}</div>
        </div>
      </article>
"#,
            tags_csv = escape_attr(&post.tags.join(",")),
            search = escape_attr(&search),
            hidden = if matches { "" } else { " hidden" },
            slug = escape_attr(&post.slug),
            title = escape_html(&post.title),
            desc = escape_html(&post.description),
            iso = escape_attr(&post.date),
            date = format_human_date(&post.date),
            mins = post.reading_minutes,
            badges = render_tag_badges(&post.tags),
        ));
    }

    let all_active = active_tag.is_none();
    let mut tags_html = format!(
        "<a data-slot=\"button\" data-variant=\"{}\" href=\"/\" data-tag-filter=\"\" aria-pressed=\"{}\">All ({})</a>",
        if all_active { "default" } else { "outline" },
        all_active,
        posts.len()
    );
    for (tag, count) in tags {
        let selected = active_tag == Some(tag.as_str());
        tags_html.push_str(&format!(
            "<a data-slot=\"button\" data-variant=\"{}\" href=\"/?tag={t_attr}\" data-tag-filter=\"{t_attr}\" aria-pressed=\"{selected}\">#{t_esc} ({count})</a>",
            if selected { "default" } else { "outline" },
            t_attr = escape_attr(tag),
            t_esc = escape_html(tag),
        ));
    }

    let noun = if matching_count == 1 { "post" } else { "posts" };
    let count_text = if active_tag.is_some() {
        format!("{matching_count} matching {noun}")
    } else {
        format!("{matching_count} {noun}")
    };

    let main_html = format!(
        r#"  <main data-slot="page" data-size="lg">
    <div data-slot="page-header">
      <h1 data-slot="page-title">Writing</h1>
      <p data-slot="page-description">{site_desc}</p>
      <div data-slot="page-meta"><span id="posts-count">{count_text}</span></div>
    </div>
    <div class="filter-bar">
      <div class="filter-search">
        <input data-slot="input" type="search" id="post-search" placeholder="Filter posts..." aria-label="Filter posts">
      </div>
      <div class="filter-tags" role="group" aria-label="Filter by tag">{tags_html}</div>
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
        empty_hidden = if matching_count > 0 { " hidden" } else { "" },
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
    let page_title = format!("{} - {SITE_NAME}", post.title);
    let (mobile_toc, desktop_toc) = render_toc(&post.toc);
    let nav_html = render_adjacent(newer, older);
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
        <button type="button" data-slot="button" data-variant="outline" id="copy-link"><svg data-lucide="link"></svg><span class="copy-link-label">Copy link</span></button>
      </div>
      <div data-slot="page-meta">
        <span class="post-card-meta-item"><svg data-lucide="calendar"></svg><time datetime="{iso}">{date}</time></span>
        <span class="post-card-meta-item"><svg data-lucide="clock"></svg>{mins} min read</span>
        {tags}
      </div>
    </div>
    <div data-slot="page-body">
      <div class="post-main">
{mobile_toc}        <article class="prose">
{body}        </article>
{nav_html}      </div>
{desktop_toc}    </div>
  </main>"#,
        title = escape_html(&post.title),
        iso = escape_attr(&post.date),
        date = format_human_date(&post.date),
        mins = post.reading_minutes,
        tags = render_tag_badges(&post.tags),
        body = post.body_html,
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
            canonical: format!("{base}/posts/{}", post.slug),
            og_type: "article",
            load_code: post.has_code,
            nav_posts_current: false,
        },
        &main_html,
    )
}

fn render_toc(entries: &[TocEntry]) -> (String, String) {
    if entries.is_empty() {
        return (String::new(), String::new());
    }
    let items: String = entries
        .iter()
        .map(|e| {
            format!(
                "            <li{}><a class=\"toc-link\" href=\"#{}\">{}</a></li>\n",
                if e.level == 3 {
                    " class=\"toc-item-h3\""
                } else {
                    ""
                },
                escape_attr(&e.id),
                escape_html(&e.text),
            )
        })
        .collect();
    let mobile = format!(
        "        <details class=\"toc-mobile\" data-hide-from=\"lg\">\n          <summary class=\"toc-mobile-summary\">\n            <span class=\"toc-mobile-summary-label\"><svg data-lucide=\"list\"></svg>On this page</span>\n            <svg class=\"toc-mobile-chevron\" data-lucide=\"chevron-down\"></svg>\n          </summary>\n          <ul class=\"toc-list\">\n{items}          </ul>\n        </details>\n"
    );
    let desktop = format!(
        "      <aside data-slot=\"page-aside\" data-variant=\"sticky\" data-show-from=\"lg\">\n        <nav class=\"toc-desktop\" aria-label=\"Table of contents\">\n          <p class=\"toc-heading\">On this page</p>\n          <ul class=\"toc-list\">\n{items}          </ul>\n        </nav>\n      </aside>\n"
    );
    (mobile, desktop)
}

fn render_adjacent(newer: Option<&Post>, older: Option<&Post>) -> String {
    if newer.is_none() && older.is_none() {
        return String::new();
    }
    let mut cards = String::new();
    if let Some(p) = newer {
        cards.push_str(&format!(
            "          <a class=\"post-nav-card\" href=\"/posts/{}\"><span class=\"post-nav-label\"><svg data-lucide=\"arrow-left\"></svg>Newer post</span><span class=\"post-nav-title\">{}</span></a>\n",
            escape_attr(&p.slug),
            escape_html(&p.title)
        ));
    }
    if let Some(p) = older {
        cards.push_str(&format!(
            "          <a class=\"post-nav-card\" href=\"/posts/{}\"><span class=\"post-nav-label\">Older post<svg data-lucide=\"arrow-right\"></svg></span><span class=\"post-nav-title\">{}</span></a>\n",
            escape_attr(&p.slug),
            escape_html(&p.title)
        ));
    }
    format!(
        "        <div data-slot=\"separator\"></div>\n        <nav class=\"post-nav\" aria-label=\"Adjacent posts\">\n{cards}        </nav>\n"
    )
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

    let items: String = posts
        .iter()
        .map(|post| {
            let link = escape_attr(&format!("{base}/posts/{}", post.slug));
            let cats: String = post
                .tags
                .iter()
                .map(|t| format!("      <category>{}</category>\n", escape_attr(t)))
                .collect();
            format!(
                "    <item>\n      <title>{}</title>\n      <link>{link}</link>\n      <guid isPermaLink=\"true\">{link}</guid>\n      <pubDate>{}</pubDate>\n      <description>{}</description>\n{cats}    </item>\n",
                escape_attr(&post.title),
                format_rfc2822_date(&post.date),
                escape_attr(&post.description),
            )
        })
        .collect();

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\n  <channel>\n    <title>{title}</title>\n    <link>{base}/</link>\n    <description>{desc}</description>\n    <language>en-us</language>\n    <lastBuildDate>{last_build}</lastBuildDate>\n    <atom:link href=\"{base}/rss.xml\" rel=\"self\" type=\"application/rss+xml\"/>\n{items}  </channel>\n</rss>\n",
        title = escape_attr(SITE_NAME),
        base = escape_attr(base),
        desc = escape_attr(SITE_DESCRIPTION),
    )
}

pub fn render_sitemap(site_url: &str, posts: &[Post]) -> String {
    let base = escape_attr(site_url.trim_end_matches('/'));
    let mut urls = format!("  <url>\n    <loc>{base}/</loc>\n  </url>\n");
    for post in posts {
        urls.push_str(&format!(
            "  <url>\n    <loc>{base}/posts/{}</loc>\n    <lastmod>{}</lastmod>\n  </url>\n",
            escape_attr(&post.slug),
            escape_attr(&post.date),
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{urls}</urlset>\n"
    )
}

pub fn render_robots(site_url: &str) -> String {
    format!(
        "User-agent: *\nAllow: /\nSitemap: {}/sitemap.xml\n",
        site_url.trim_end_matches('/')
    )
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
            has_code: false,
            toc: Vec::new(),
            body_html: "<p>Hello</p>".to_string(),
        };
        let rss = render_rss("https://blog.bl4ko.com", std::slice::from_ref(&post));
        assert!(rss.contains("<title>Test &amp; Title</title>"));
        assert!(rss.contains("<description>Desc &lt;1&gt;</description>"));
        assert!(rss.contains("<pubDate>Tue, 24 Oct 2023 00:00:00 +0000</pubDate>"));

        let sitemap = render_sitemap("https://blog.bl4ko.com", &[post]);
        assert!(sitemap.contains("<loc>https://blog.bl4ko.com/posts/test-post</loc>"));
        assert!(sitemap.contains("<lastmod>2023-10-24</lastmod>"));
    }
}
