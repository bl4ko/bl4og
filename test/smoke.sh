#!/bin/sh
set -eu

cargo build --locked
PORT="${SMOKE_PORT:-18429}"
POSTS_DIR="$PWD/posts" UI_DIR="$PWD/ui" PORT="$PORT" ./target/debug/bl4og &
PID=$!

cleanup() {
  if kill -0 "$PID" 2>/dev/null; then
    kill -TERM "$PID" 2>/dev/null || true
    wait "$PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT INT TERM

i=0
while [ "$i" -lt 50 ]; do
  if curl -fsS "http://127.0.0.1:$PORT/healthz" >/dev/null 2>&1; then
    break
  fi
  i=$((i + 1))
  sleep 0.1
done

check_status() {
  path="$1"
  expected="$2"
  got=$(curl -sS -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT$path")
  if [ "$got" != "$expected" ]; then
    echo "FAIL $path: expected $expected, got $got" >&2
    exit 1
  fi
}

check_status "/healthz" 200
check_status "/" 200
check_status "/?tag=git" 200
check_status "/posts/github-rebase-issue" 200
check_status "/posts/github-rebase-issue/" 301
check_status "/posts/github-rebase-issue/github-rebase-button.png" 200
check_status "/rss.xml" 200
check_status "/index.xml" 301
check_status "/sitemap.xml" 200
check_status "/robots.txt" 200
check_status "/vendor/clanker-ui/clanker-ui-core.min.css" 200
check_status "/app.css" 200
check_status "/app.js" 200
check_status "/favicon.svg" 200
check_status "/does-not-exist" 404
check_status "/posts/%2e%2e/Cargo.toml" 404

headers=$(curl -sS -D - -o /dev/null "http://127.0.0.1:$PORT/")
echo "$headers" | grep -qi "Content-Security-Policy:.*require-trusted-types-for 'script'"
echo "$headers" | grep -qi "X-Content-Type-Options: nosniff"
echo "$headers" | grep -qi "Referrer-Policy: no-referrer"
echo "$headers" | grep -qi "Permissions-Policy: camera=(), microphone=(), geolocation=()"

kill -TERM "$PID"
wait "$PID"
echo "smoke test passed"
