#!/usr/bin/env bash
# 在 homeserver 上编译 zmuse release（以及 ui_perf 基准），把产物拉回本机
# target/release/。本机只负责编辑、增量测试和安装（scripts/install.sh --skip-build）。
#
# 用法：scripts/remote-build.sh
# 环境：ZMUSE_BUILD_HOST（默认 yuanjing@10.42.0.45）
#       ZMUSE_BUILD_KEY（默认 ~/.ssh/id_ed25519_github）
#       ZMUSE_BUILD_DIR（homeserver 上的构建目录，默认 /tmp/zmuse-build）
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
HOST="${ZMUSE_BUILD_HOST:-yuanjing@10.42.0.45}"
KEY="${ZMUSE_BUILD_KEY:-$HOME/.ssh/id_ed25519_github}"
REMOTE_DIR="${ZMUSE_BUILD_DIR:-/tmp/zmuse-build}"
ALSA_DEV="${ZMUSE_BUILD_ALSA_DEV:-/tmp/zmuse-alsa-dev}"

[ -r "$KEY" ] || { echo "缺少 SSH 私钥：$KEY" >&2; exit 1; }
SSH=(ssh -i "$KEY" -o BatchMode=yes -o ConnectTimeout=8 "$HOST")
RSYNC=(rsync -az -e "ssh -i $KEY -o BatchMode=yes -o ConnectTimeout=8")

# homeserver 没有 alsa-lib-devel 且没有免密 sudo：从本机同步 ALSA 头文件 +
# pkg-config 文件，链接 homeserver 自带的 /usr/lib64/libasound.so.2。
if ! "${SSH[@]}" "PKG_CONFIG_PATH='$ALSA_DEV/lib/pkgconfig' pkg-config --exists alsa"; then
    echo "==> 准备 homeserver ALSA 开发 sysroot：$ALSA_DEV"
    "${SSH[@]}" "mkdir -p '$ALSA_DEV/include' '$ALSA_DEV/lib/pkgconfig' && for p in /usr/lib64/libasound.so.2 /lib64/libasound.so.2; do [ -e \"\$p\" ] && ln -sf \"\$p\" '$ALSA_DEV/lib/libasound.so' && break; done"
    "${RSYNC[@]}" --delete /usr/include/alsa/ "$HOST:$ALSA_DEV/include/alsa/"
    "${SSH[@]}" "cat > '$ALSA_DEV/lib/pkgconfig/alsa.pc' <<'EOF'
prefix=$ALSA_DEV
libdir=\${prefix}/lib
includedir=\${prefix}/include

Name: alsa
Description: Advanced Linux Sound Architecture (ALSA) - Library (synced headers)
Version: 1.2.16.1
Libs: -L\${libdir} -lasound
Cflags: -I\${includedir}
EOF"
fi

echo "==> 同步源码到 homeserver：$HOST:$REMOTE_DIR"
"${SSH[@]}" "mkdir -p '$REMOTE_DIR'"
"${RSYNC[@]}" --delete \
    --exclude target \
    --exclude .git \
    --exclude docs \
    "$ROOT/" "$HOST:$REMOTE_DIR/"

echo "==> 在 homeserver 编译 release + ui_perf"
"${SSH[@]}" "export PKG_CONFIG_PATH='$ALSA_DEV/lib/pkgconfig' && cd '$REMOTE_DIR' && cargo build --release --locked && cargo build --release --locked --example ui_perf"

echo "==> 拉回构建产物"
mkdir -p "$ROOT/target/release/examples"
"${RSYNC[@]}" "$HOST:$REMOTE_DIR/target/release/zmuse" "$ROOT/target/release/zmuse"
"${RSYNC[@]}" "$HOST:$REMOTE_DIR/target/release/examples/ui_perf" "$ROOT/target/release/examples/ui_perf"
chmod +x "$ROOT/target/release/zmuse" "$ROOT/target/release/examples/ui_perf"

echo "==> 完成"
sha256sum "$ROOT/target/release/zmuse" "$ROOT/target/release/examples/ui_perf"
ls -l "$ROOT/target/release/zmuse"
