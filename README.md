# bl4og

Minimal Rust and [clanker-ui](https://github.com/bl4ko/clanker-ui) blog engine serving [blog.bl4ko.com](https://blog.bl4ko.com).

## Architecture

- **Server (`src/`)**: Zero-framework Rust HTTP/1.1 server (`std::net::TcpListener`, bounded worker pool, graceful `SIGINT`/`SIGTERM` shutdown) with `pulldown-cmark` CommonMark + GFM rendering.
- **In-memory serving**: Reads `POSTS_DIR` and `UI_DIR` once at startup and pre-renders HTML, RSS, sitemap, and `robots.txt` into memory. Compatible with `readOnlyRootFilesystem: true` and `FROM scratch` non-root execution (`UID 65532`).
- **UI (`ui/`)**: Vendored `clanker-ui` `v0.7.0` (`core`, `overlays`, `chat`, `a11y`, `theme`, `code`) under `ui/vendor/clanker-ui/` with verified `SHA256SUMS`, custom editorial styles in `ui/app.css`, and Trusted Types–compliant interactions in `ui/app.js`.
- **Security**: Strict CSP (`require-trusted-types-for 'script'`), `Referrer-Policy: no-referrer`, `X-Content-Type-Options: nosniff`, `Permissions-Policy`, ETag conditional `304`, and path-traversal rejection.

## Adding a Post

Create a directory under `posts/<slug>/index.md` (with any post-local images next to `index.md`):

```markdown
---
title: "Post title"
date: "2026-12-11"
author: "bl4ko"
description: "Short summary shown on the home page, OpenGraph, and RSS."
slug: "post-slug"
tags:
  - rust
  - linux
---

## Section

Body text with relative images like `![Diagram](./diagram.png)`.
```

Set `draft: true` in frontmatter to omit a post from the published site and feeds.

## Local Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
sh test/smoke.sh
```

Run locally:

```sh
PORT=8080 POSTS_DIR=$PWD/posts UI_DIR=$PWD/ui cargo run --locked
```

Verify vendored `clanker-ui` checksums:

```sh
cd ui/vendor/clanker-ui && shasum -a 256 -c SHA256SUMS
```
