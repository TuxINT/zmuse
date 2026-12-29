#!/usr/bin/env bash
# 启动 zmuse：二进制不存在或比源码旧才增量构建，然后直接 exec（没有后台服务、不联网）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
BIN="$ROOT/target/release/zmuse"

needs_build() {
  [[ ! -x "$BIN" ]] && return 0
  local newer
  newer="$(find "$ROOT/src" "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" \
              -newer "$BIN" -print -quit 2>/dev/null || true)"
  [[ -n "$newer" ]]
}

if needs_build; then
  echo "[zmuse] 源码比二进制新，增量构建中…" >&2
  ( cd "$ROOT" && cargo build --release )
fi

exec "$BIN" "$@"
