# bl4og

Minimal Rust and [clanker-ui](https://github.com/bl4ko/clanker-ui) blog engine serving [blog.bl4ko.com](https://blog.bl4ko.com).

## Architecture

- **Server (`src/`)**: Zero-framework Rust HTTP/1.1 server (`std::net::TcpListener`, bounded worker pool, blocking accept with signal wake-up) + `pulldown-cmark` CommonMark/GFM renderer.
- **In-memory serving**: Loads `POSTS_DIR` and `UI_DIR` once at startup into memory. Runs in `FROM scratch` as `UID 65532` with `readOnlyRootFilesystem: true`.
- **UI (`ui/`)**: Vendored `clanker-ui` `v0.7.0` (`core`, `a11y`, `theme`; `chat` + `code` loaded only on posts containing code blocks) with verified `SHA256SUMS`.
- **Security**: Strict CSP (`require-trusted-types-for 'script'`), `Referrer-Policy: no-referrer`, `X-Content-Type-Options: nosniff`, `Permissions-Policy`, ETag `304`, and path-traversal rejection.

## Adding a Post

Create `posts/<slug>/index.md` (with post-local assets beside it):

```markdown
---
title: "Post title"
date: "2026-12-11"
summary: "Short summary for index, OpenGraph, and RSS."
tags: [rust, linux]
---

## Section

Body text with relative images like `![Diagram](./diagram.png)`.
```

Set `draft: true` to omit a post from the site and feeds.

## Development

```sh
cd ui/vendor/clanker-ui && shasum -a 256 -c SHA256SUMS
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
sh test/smoke.sh
PORT=8080 POSTS_DIR=$PWD/posts UI_DIR=$PWD/ui cargo run --locked
```
