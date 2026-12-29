#!/usr/bin/env bash
# 安装 zmuse 到本机：编译 release、装启动器到 ~/.local/bin、装桌面入口。
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "$0")" && pwd)"
BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"

echo "==> 编译 zmuse (release)"
cargo build --release --manifest-path "$PROJECT_DIR/Cargo.toml"

echo "==> 安装 zmuse 命令 -> $BIN_DIR/zmuse"
mkdir -p "$BIN_DIR"
cat > "$BIN_DIR/zmuse" <<EOF
#!/usr/bin/env bash
exec "$PROJECT_DIR/run.sh" "\$@"
EOF
chmod +x "$BIN_DIR/zmuse"

echo "==> 安装桌面启动器 -> $APP_DIR/zmuse.desktop"
mkdir -p "$APP_DIR"
cat > "$APP_DIR/zmuse.desktop" <<EOF
[Desktop Entry]
Name=zmuse
Name[zh_CN]=zmuse 本地音乐播放器
Comment=Low-footprint local Hi-Fi music player (TUI + ALSA)
Comment[zh_CN]=低占用本地 Hi-Fi 音乐播放器（终端界面 + ALSA 直出）
Exec=$BIN_DIR/zmuse
Terminal=true
Type=Application
Categories=AudioVideo;Audio;Player;Music;
Keywords=music;local;flac;alsa;hifi;
EOF

echo "==> 完成"
if command -v zmuse >/dev/null 2>&1; then
    echo "   已在 PATH 中, 直接输入 zmuse 即可启动"
else
    echo "   请确保 $BIN_DIR 在 PATH 中"
    echo "   可执行: echo 'export PATH=\"\$HOME/.local/bin:\$PATH\"' >> ~/.bashrc"
fi
