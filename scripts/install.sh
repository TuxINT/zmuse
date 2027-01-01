#!/usr/bin/env bash
# 可重复执行的 zmuse 0.2 安装脚本（幂等）。
#
#   1) 从当前工作树重新构建 release（cargo build --release --locked）
#   2) 探测已有 zmuse（路径 / sha256 / 版本）
#   3) 安装二进制本体到 ~/.local/bin/zmuse，可选同时装到 /usr/local/bin/zmuse（--system）
#   4) 覆盖前按需备份旧文件；清理无人监听的陈旧 control.sock
#   5) 校验：安装副本 sha256 == 构建产物、--version、ALSA 依赖、隔离试运行 daemon/播放
#
# 用法：
#   scripts/install.sh                 # 用户级（~/.local/bin）+ 桌面入口
#   scripts/install.sh --system        # 额外装系统级 /usr/local/bin（需要 sudo；非交互不可用时打印命令）
#   scripts/install.sh --no-backup     # 覆盖前不备份旧二进制
#   scripts/install.sh --skip-build    # 复用已有 target/release/zmuse（默认总是重新构建）
#   scripts/install.sh --no-smoke      # 跳过隔离试运行
#
# 不修改仓库源码/测试，不提交 git，不联网（依赖已在本机 Cargo 缓存时）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN_SRC="$ROOT/target/release/zmuse"
USER_BIN="$HOME/.local/bin/zmuse"
SYSTEM_BIN="/usr/local/bin/zmuse"
DESKTOP="$HOME/.local/share/applications/zmuse.desktop"

DO_SYSTEM=0
BACKUP=1
SKIP_BUILD=0
SMOKE=1
do_user=1

while [ $# -gt 0 ]; do
    case "$1" in
        --system)     DO_SYSTEM=1 ;;
        --no-backup)  BACKUP=0 ;;
        --skip-build) SKIP_BUILD=1 ;;
        --no-smoke)   SMOKE=0 ;;
        --user-only)  do_user=1 ;;
        -h|--help)    sed -n '2,22p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "未知参数：$1（--help 查看用法）" >&2; exit 2 ;;
    esac
    shift
done

EXPECTED_VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"

# ---------- 1. 构建 ----------
if [ "$SKIP_BUILD" = 0 ]; then
    echo "==> 构建 release：$BIN_SRC"
    ( cd "$ROOT" && cargo build --release --locked )
else
    echo "==> 跳过构建（--skip-build），使用 $BIN_SRC"
fi
[ -x "$BIN_SRC" ] || { echo "构建失败：$BIN_SRC 不存在或不可执行" >&2; exit 1; }
BUILT_SHA="$(sha256sum "$BIN_SRC" | awk '{print $1}')"
echo "    构建产物 sha256：$BUILT_SHA"

# ---------- 2. 探测已有安装 ----------
echo "==> 探测已有 zmuse"
probe_one() {
    local p="$1"
    [ -n "$p" ] && [ -f "$p" ] || return 0
    local sha version
    sha="$(sha256sum "$p" | awk '{print $1}')"
    version="$("$p" --version 2>&1 | head -1 || true)"
    printf '    %s\n      sha256=%s\n      version=%s\n' "$p" "$sha" "$version"
}
PROBED=0
for p in "$(command -v zmuse 2>/dev/null || true)" "$USER_BIN" "$SYSTEM_BIN"; do
    if [ -n "$p" ] && [ -f "$p" ]; then
        probe_one "$p"
        PROBED=1
    fi
done
[ "$PROBED" = 1 ] || echo "    （未发现已有 zmuse）"

# ---------- 3. 备份（可选） ----------
backup_target() {
    local dest="$1"
    [ -e "$dest" ] || return 0
    if [ "$BACKUP" = 1 ]; then
        # 重复安装同一构建时不产生多余备份，保证脚本真正幂等。
        if [ -f "$dest" ] && [ "$(sha256sum "$dest" | awk '{print $1}')" = "$BUILT_SHA" ]; then
            echo "    已是同一构建（sha256 一致），无需备份：$dest"
            return 0
        fi
        local ts
        ts="$(date +%Y%m%d-%H%M%S)"
        cp -a "$dest" "$dest.bak-pre-$EXPECTED_VERSION-$ts"
        echo "    已备份：$dest -> $dest.bak-pre-$EXPECTED_VERSION-$ts"
    else
        echo "    跳过备份（--no-backup）：$dest 将被直接覆盖"
    fi
}

install_user_bin() {
    mkdir -p "$(dirname "$USER_BIN")"
    backup_target "$USER_BIN"
    # install(1) 先写临时文件再落位，重复执行结果一致。
    install -Dm755 "$BIN_SRC" "$USER_BIN"
    echo "==> 已安装：$USER_BIN"
    mkdir -p "$(dirname "$DESKTOP")"
    cat > "$DESKTOP" <<EOF
[Desktop Entry]
Name=zmuse
Name[zh_CN]=zmuse 本地音乐播放器
Comment=Low-footprint local Hi-Fi music player (TUI + ALSA)
Comment[zh_CN]=低占用本地 Hi-Fi 音乐播放器（终端界面 + ALSA 直出）
Exec=$USER_BIN
Terminal=true
Type=Application
Categories=AudioVideo;Audio;Player;Music;
Keywords=music;local;flac;alsa;hifi;
EOF
    echo "==> 已写入桌面入口：$DESKTOP"
    if command -v desktop-file-validate >/dev/null 2>&1; then
        desktop-file-validate "$DESKTOP" || { echo "    !! 桌面入口未通过 desktop-file-validate：$DESKTOP" >&2; exit 1; }
        echo "    desktop-file-validate：通过"
    fi
}

install_system_bin() {
    if ! command -v sudo >/dev/null 2>&1; then
        echo "!! 未找到 sudo，跳过系统级安装。手动命令：" >&2
        echo "   install -Dm755 '$BIN_SRC' '$SYSTEM_BIN'   # 需 root" >&2
        return 1
    fi
    if sudo -n true 2>/dev/null; then
        # 系统目录的备份（如启用）走 sudo。
        if [ "$BACKUP" = 1 ] && [ -e "$SYSTEM_BIN" ]; then
            local ts
            ts="$(date +%Y%m%d-%H%M%S)"
            sudo -n cp -a "$SYSTEM_BIN" "$SYSTEM_BIN.bak-pre-$EXPECTED_VERSION-$ts"
            echo "    已备份：$SYSTEM_BIN -> $SYSTEM_BIN.bak-pre-$EXPECTED_VERSION-$ts"
        fi
        sudo -n install -Dm755 "$BIN_SRC" "$SYSTEM_BIN"
        echo "==> 已安装：$SYSTEM_BIN"
        return 0
    fi
    echo "!! 需要 sudo 密码，当前非交互 shell 无法输入；系统级安装未完成。" >&2
    echo "   请在你的终端里执行（幂等，可重复）：" >&2
    echo "     sudo install -Dm755 '$BIN_SRC' '$SYSTEM_BIN'" >&2
    if [ "$BACKUP" = 1 ] && [ -e "$SYSTEM_BIN" ]; then
        echo "    如需备份旧系统级二进制：sudo cp -a '$SYSTEM_BIN' '$SYSTEM_BIN.bak-pre-$EXPECTED_VERSION-<时间>'" >&2
    fi
    return 1
}

# ---------- 4. 安装 ----------
INSTALLED=()
if [ "$do_user" = 1 ]; then
    install_user_bin
    INSTALLED+=("$USER_BIN")
fi
SYSTEM_OK=0
if [ "$DO_SYSTEM" = 1 ]; then
    if install_system_bin; then
        INSTALLED+=("$SYSTEM_BIN")
        SYSTEM_OK=1
    fi
fi

# 清理无人监听的陈旧控制 socket（有活跃实例则保留）。
SOCKET="$HOME/.config/zmuse/control.sock"
if [ -S "$SOCKET" ]; then
    if command -v python3 >/dev/null 2>&1 && python3 - "$SOCKET" <<'PY' 2>/dev/null
import socket, sys
s = socket.socket(socket.AF_UNIX)
s.settimeout(0.3)
s.connect(sys.argv[1])
s.close()
PY
    then
        echo "==> control.sock 有活跃实例监听，保留：$SOCKET"
    else
        rm -f "$SOCKET"
        echo "==> 已清理陈旧 control.sock：$SOCKET"
    fi
fi

# ---------- 5. 校验 ----------
echo "==> 校验安装结果"
for dest in "${INSTALLED[@]}"; do
    sha="$(sha256sum "$dest" | awk '{print $1}')"
    version="$("$dest" --version 2>&1 | head -1 || true)"
    echo "    $dest"
    echo "      sha256=$sha"
    echo "      version=$version"
    [ "$sha" = "$BUILT_SHA" ] || { echo "    !! sha256 与构建产物不一致" >&2; exit 1; }
    [ "$version" = "zmuse $EXPECTED_VERSION" ] || { echo "    !! 版本不是 zmuse $EXPECTED_VERSION" >&2; exit 1; }
    if command -v ldd >/dev/null 2>&1; then
        ldd "$dest" | grep -q 'libasound\.so' || { echo "    !! 未链接 libasound" >&2; exit 1; }
        if ldd "$dest" | grep -Eq 'libmpv|libnode'; then
            echo "    !! 不应依赖 mpv/node" >&2; exit 1
        fi
        echo "      依赖：libasound 已解析，无 mpv/node 链接"
    fi
done

# 登录 shell 的 command -v（新版 shell 应解析到安装路径）
if [ "$do_user" = 1 ]; then
    resolved="$(bash -lc 'command -v zmuse' 2>/dev/null || true)"
    echo "    登录 shell 解析：command -v zmuse -> ${resolved:-（未找到）}"
    [ "$resolved" = "$USER_BIN" ] || echo "    !! 登录 shell 中 zmuse 未指向 $USER_BIN（检查 ~/.bashrc 的 PATH）" >&2
fi

# ---------- 6. 隔离试运行 ----------
if [ "$SMOKE" = 1 ] && [ "${#INSTALLED[@]}" -gt 0 ]; then
    SMOKE_BIN="${INSTALLED[0]}"
    if command -v python3 >/dev/null 2>&1; then
        TMP="$(mktemp -d /tmp/zmuse-install-smoke.XXXXXX)"
        cleanup_smoke() {
            rm -rf "$TMP"
        }
        trap cleanup_smoke EXIT
        mkdir -p "$TMP/config" "$TMP/music"
        python3 - "$TMP/music" <<'PY'
import sys, wave
with wave.open(f"{sys.argv[1]}/a-silence.wav", "wb") as w:
    w.setnchannels(2); w.setsampwidth(2); w.setframerate(44100)
    w.writeframes(b"\x00\x00\x00\x00" * 88200)  # 2s 44.1kHz/16bit 立体声静音
PY
        echo "==> 隔离试运行（XDG_CONFIG_HOME=$TMP/config，静音 WAV）"
        XDG_CONFIG_HOME="$TMP/config" "$SMOKE_BIN" daemon "$TMP/music" > "$TMP/daemon.log" 2>&1 &
        daemon_pid=$!
        sleep 0.5
        status_json="$(XDG_CONFIG_HOME="$TMP/config" "$SMOKE_BIN" status)"
        echo "$status_json" | grep -q '"ok":true' || { echo "    !! status 失败：$status_json" >&2; exit 1; }
        volume_json="$(XDG_CONFIG_HOME="$TMP/config" "$SMOKE_BIN" volume 55)"
        echo "$volume_json" | grep -q '"volume":55' || { echo "    !! volume 失败：$volume_json" >&2; exit 1; }
        play_json="$(XDG_CONFIG_HOME="$TMP/config" "$SMOKE_BIN" play 1)"
        echo "$play_json" | grep -q '"ok":true' || { echo "    !! play 失败：$play_json" >&2; exit 1; }
        sleep 0.35
        playing_json="$(XDG_CONFIG_HOME="$TMP/config" "$SMOKE_BIN" status)"
        echo "    试运行 status：$playing_json"
        echo "$playing_json" | grep -q '"playing":true' || echo "    !! 未能确认播放状态（可能无可用音频设备，见 playback_error）" >&2
        XDG_CONFIG_HOME="$TMP/config" "$SMOKE_BIN" quit >/dev/null 2>&1 || true
        sleep 0.3
        if kill -0 "$daemon_pid" 2>/dev/null; then
            kill "$daemon_pid" 2>/dev/null || true
            echo "    !! daemon 未在 quit 后退出" >&2
            exit 1
        fi
        echo "    daemon 起停正常；配置写入：$TMP/config/zmuse/config.toml"

        # TUI 首屏自检：用伪终端启动已安装二进制，确认真的画出界面并能按键退出。
        echo "==> TUI 首屏自检（伪终端 120x40）"
        python3 - "$SMOKE_BIN" "$TMP/config" "$TMP/music" <<'PYTUI'
import fcntl, os, pty, re, select, struct, subprocess, sys, termios, time
binp, cfg, music = sys.argv[1:4]
master, slave = pty.openpty()
fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))
env = dict(os.environ, XDG_CONFIG_HOME=cfg, TERM="xterm-256color", COLORTERM="truecolor")
p = subprocess.Popen([binp, "tui", music], stdin=slave, stdout=slave, stderr=slave,
                     env=env, close_fds=True)
os.close(slave)
buf = b""
deadline = time.time() + 5
while time.time() < deadline:
    r, _, _ = select.select([master], [], [], 0.05)
    if r:
        try:
            chunk = os.read(master, 65536)
        except OSError:
            break
        if not chunk:
            break
        buf += chunk
        # ratatui 用光标定位序列绘制单元格，先剥掉 ANSI 序列再检查文字。
        plain = re.sub(rb"\x1b\[[0-9;?]*[ -/]*[@-~]", b"", buf).decode("utf-8", "ignore")
        if "zmuse" in plain and "歌曲" in plain and "▸" in plain and "正在播放" in plain:
            break
plain = re.sub(rb"\x1b\[[0-9;?]*[ -/]*[@-~]", b"", buf).decode("utf-8", "ignore")
if not ("zmuse" in plain and "歌曲" in plain and "▸" in plain and "正在播放" in plain):
    p.kill()
    print("    !! TUI 首屏自检失败：未看到 zmuse/歌曲/焦点标记/正在播放", file=sys.stderr)
    sys.exit(1)
try:
    os.write(master, b"q")
except OSError:
    pass
try:
    rc = p.wait(timeout=2)
except Exception:
    p.kill()
    print("    !! TUI 未能在 q 后退出", file=sys.stderr)
    sys.exit(1)
os.close(master)
if rc != 0:
    print(f"    !! TUI 退出码非 0：{rc}", file=sys.stderr)
    sys.exit(1)
print("    TUI 首屏渲染正常，按键退出正常")
PYTUI

        cleanup_smoke
        trap - EXIT
    else
        echo "==> 跳过隔离试运行（缺 python3 生成测试 WAV）"
    fi
fi

# ---------- 7. 汇总 ----------
echo "==> 完成"
for dest in "${INSTALLED[@]}"; do
    echo "    安装路径：$dest"
done
echo "    sha256：$BUILT_SHA"
if [ "$DO_SYSTEM" = 1 ] && [ "$SYSTEM_OK" = 0 ]; then
    echo "    系统级 /usr/local/bin/zmuse：未完成（见上方 sudo 命令）"
fi
if [ "$BACKUP" = 1 ]; then
    echo "    回滚：把同目录下的 *.bak-pre-$EXPECTED_VERSION-* 移回原位（或 rm 新文件）"
else
    echo "    回滚（未启用备份）：删除安装文件或重新安装旧版（0.1.1 可从 git master 构建）"
fi
