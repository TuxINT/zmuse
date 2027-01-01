#!/usr/bin/env bash
# zmuse 一条命令发布：homeserver 编译 → 本机用预编译产物打 Arch 包 →
# NAS dito-repo 签名入库 → Cloudflare purge → 公网下载/验签/入库核对。
#
# 用法：scripts/release.sh [--prepare-only] [--publish-only] [--force] [--help]
#   --prepare-only   只做 homeserver 编译 + 本机 makepkg 打包（不碰线上仓库）
#   --publish-only   复用 out/last-build.env 里的包，只做 NAS 入库 + purge + 验证
#   --verify-only    不碰 NAS，只做 CF purge 尝试 + 公网下载/验签/条目核对
#   --force          允许覆盖仓库中已存在的同版本条目（一般应改 pkgrel/版本）
#
# 环境变量：ZMUSE_RELEASE_WORK（默认 ~/build/zmuse-release）
#           ZMUSE_BUILD_HOST / ZMUSE_BUILD_KEY（透传给 scripts/remote-build.sh）
#           ZMUSE_CF_TOKEN_FILE（默认 ~/.dsh/bot/workspace/.secrets/cf_dns_token）
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
WORK_DIR="${ZMUSE_RELEASE_WORK:-$HOME/build/zmuse-release}"
NAS_USER="${ZMUSE_NAS_USER:-巫元昱}"
NAS_HOST="${ZMUSE_NAS_HOST:-192.168.1.20}"
NAS_KEY="${ZMUSE_NAS_KEY:-$HOME/.ssh/id_ed25519_nas}"
NAS_REPO="/volume1/archrepo"
REPO_NAME="dito-repo"
ARCH="x86_64"
PUBLIC_BASE="https://repo.dito.asia"
CF_ZONE="${ZMUSE_CF_ZONE:-acbc77656c472907e6da8d74608fa065}"
CF_TOKEN_FILE="${ZMUSE_CF_TOKEN_FILE:-$HOME/.dsh/bot/workspace/.secrets/cf_dns_token}"
GPG_KEY_ID="6469F0BEB079C3EDCC47947627FEDD0D74F7D714"

log()  { printf '[%s] %s\n' "$(date '+%H:%M:%S')" "$*"; }
step() { printf '\n=== %s ===\n' "$*"; }
die()  { printf 'ERROR: %s\n' "$*" >&2; exit 1; }

PREPARE_ONLY=0
PUBLISH_ONLY=0
VERIFY_ONLY=0
FORCE=0
while [ $# -gt 0 ]; do
    case "$1" in
        --prepare-only) PREPARE_ONLY=1 ;;
        --publish-only) PUBLISH_ONLY=1 ;;
        --verify-only)  VERIFY_ONLY=1 ;;
        --force)        FORCE=1 ;;
        -h|--help)      sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) die "未知参数：$1" ;;
    esac
    shift
done

SSH=(ssh -i "$NAS_KEY" -o BatchMode=yes -o ConnectTimeout=10 -o StrictHostKeyChecking=accept-new "$NAS_USER@$NAS_HOST")
SCP=(scp -i "$NAS_KEY" -o BatchMode=yes -o ConnectTimeout=10 -o StrictHostKeyChecking=accept-new)

pkgver="$(sed -n 's/^pkgver=//p' PKGBUILD)"
pkgrel="$(sed -n 's/^pkgrel=//p' PKGBUILD)"
cargo_ver="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
[ -n "$pkgver" ] && [ -n "$pkgrel" ] || die "PKGBUILD 里读不到 pkgver/pkgrel"
[ "$pkgver" = "$cargo_ver" ] || die "PKGBUILD pkgver=$pkgver 与 Cargo.toml version=$cargo_ver 不一致"
FULLVER="$pkgver-$pkgrel"
PKGFILE="zmuse-$FULLVER-$ARCH.pkg.tar.zst"

prepare() {
    step "0. 检查源码状态"
    [ -d .git ] || die "不是 git 仓库：$ROOT"
    [ -z "$(git status --porcelain)" ] || die "工作区不干净（先 commit；未跟踪文件也会阻止发版）"
    local branch commit
    branch="$(git rev-parse --abbrev-ref HEAD)"
    commit="$(git rev-parse HEAD)"
    log "源码：$branch @ ${commit:0:12}；版本：$pkgver-$pkgrel"

    step "1. homeserver 编译 release（scripts/remote-build.sh）"
    bash "$ROOT/scripts/remote-build.sh"
    local built_ver
    built_ver="$(./target/release/zmuse --version)"
    [ "$built_ver" = "zmuse $pkgver" ] || die "homeserver 产物版本不符：$built_ver != zmuse $pkgver"
    local bin_sha
    bin_sha="$(sha256sum target/release/zmuse | awk '{print $1}')"
    log "二进制 sha256：$bin_sha"

    step "2. 本机打包（不编译，使用 homeserver 产物）"
    rm -rf "$WORK_DIR"
    mkdir -p "$WORK_DIR/dist" "$WORK_DIR/out"
    cp target/release/zmuse "$WORK_DIR/zmuse-bin"
    cp LICENSE README.md zmuse.install "$WORK_DIR/"
    cp docs/CONFIG.md "$WORK_DIR/CONFIG.md"
    cat > "$WORK_DIR/PKGBUILD" <<EOF
pkgname=zmuse
pkgver=$pkgver
pkgrel=$pkgrel
pkgdesc="Low-footprint local Hi-Fi music player for Linux (Rust / ratatui TUI / ALSA)"
arch=('$ARCH')
url="http://10.42.0.45:8929/TuxINT/zmuse"
replaces=('zmusic')
conflicts=('zmusic')
license=('GPL-3.0-only')
depends=('gcc-libs' 'alsa-lib')
install=zmuse.install
options=('!strip' '!debug')
source=()
sha256sums=()
package() {
  install -Dm755 "\$startdir/zmuse-bin" "\$pkgdir/usr/bin/zmuse"
  install -Dm644 "\$startdir/LICENSE" "\$pkgdir/usr/share/licenses/\$pkgname/LICENSE"
  install -Dm644 "\$startdir/README.md" "\$pkgdir/usr/share/doc/\$pkgname/README.md"
  install -Dm644 "\$startdir/CONFIG.md" "\$pkgdir/usr/share/doc/\$pkgname/CONFIG.md"
}
EOF
    ( cd "$WORK_DIR" && PKGDEST="$WORK_DIR/dist" makepkg --force --nodeps --noconfirm >/dev/null )
    local pkg="$WORK_DIR/dist/$PKGFILE"
    [ -f "$pkg" ] || die "makepkg 未生成 $PKGFILE"
    # 包内二进制必须与 homeserver 产物逐字节一致（!strip + 直接 install）
    local pkg_bin_sha
    pkg_bin_sha="$(bsdtar -xOf "$pkg" usr/bin/zmuse | sha256sum | awk '{print $1}')"
    [ "$pkg_bin_sha" = "$bin_sha" ] || die "包内二进制与 homeserver 产物不一致：$pkg_bin_sha vs $bin_sha"
    local pkgsha
    pkgsha="$(sha256sum "$pkg" | awk '{print $1}')"
    log "包：$pkg（$(stat -c%s "$pkg") 字节，sha256 $pkgsha）"
    bsdtar -tf "$pkg" | sed 's/^/  /' | head -20
    pacman -Qip "$pkg" | sed -n '1,14p'
    pacman -Qip "$pkg" | grep -q 'Replaces.*zmusic' || die "包元数据缺少 Replaces: zmusic"
    pacman -Qip "$pkg" | grep -q 'Conflicts With.*zmusic' || die "包元数据缺少 Conflicts: zmusic"
    {
        echo "PKG_PATH=$pkg"
        echo "PKG_SHA256=$pkgsha"
        echo "PKG_VERSION=$FULLVER"
        echo "BIN_SHA256=$bin_sha"
        echo "COMMIT=$commit"
    } > "$WORK_DIR/out/last-build.env"
    log "写入 $WORK_DIR/out/last-build.env"
}

publish() {
    step "3. 读取构建产物"
    [ -r "$WORK_DIR/out/last-build.env" ] || die "没有 $WORK_DIR/out/last-build.env，先跑 --prepare-only 或完整流程"
    # shellcheck disable=SC1091
    . "$WORK_DIR/out/last-build.env"
    [ -f "$PKG_PATH" ] || die "包不存在：$PKG_PATH"
    [ "$(sha256sum "$PKG_PATH" | awk '{print $1}')" = "$PKG_SHA256" ] || die "包内容变更，sha 不匹配：$PKG_PATH"
    [ "$PKG_VERSION" = "$FULLVER" ] || die "PKGBUILD 版本 $FULLVER 与已打包版本 $PKG_VERSION 不一致"

    step "4. NAS dito-repo 签名入库（容器 root，NAS release.sh --nas）"
    if "${SSH[@]}" "tar -tzf $NAS_REPO/$ARCH/$REPO_NAME.db.tar.gz | grep -qx 'zmuse-$FULLVER/'" 2>/dev/null; then
        [ "$FORCE" = 1 ] || die "仓库里已存在 zmuse-$FULLVER（不覆盖；要覆盖请升 pkgrel/版本，或显式 --force）"
        log "已存在同版本条目，--force 覆盖"
    fi
    local stage="/tmp/zmuse-release-stage-$$"
    # Synology 的 scp 对 /tmp 绝对路径上传会报 No such file or directory，
    # 改用 ssh stdin 流式写入（等价 cp）。
    "${SSH[@]}" "mkdir -p '$stage' && cat > '$stage/$(basename "$PKG_PATH")'" < "$PKG_PATH"
    local nas_log="$WORK_DIR/out/nas-publish.log"
    "${SSH[@]}" "docker run --rm \
        -v $NAS_REPO:$NAS_REPO \
        -v /root/.gnupg:/root/.gnupg \
        -v '$stage':'$stage' \
        -v $NAS_REPO/bin/release.sh:/release.sh:ro \
        archlinux:latest bash /release.sh --nas --stage '$stage' --repo $NAS_REPO" \
        | tee "$nas_log" | sed 's/^/  /'
    "${SSH[@]}" "rm -rf '$stage'" || true
    grep -qx "PUBLISHED_PKG=zmuse-$FULLVER" "$nas_log" || die "NAS 入库结果缺少 PUBLISHED_PKG=zmuse-$FULLVER"
    local published_sha
    published_sha="$(grep '^PUBLISHED_SHA256=' "$nas_log" | cut -d= -f2)"
    [ "$published_sha" = "$PKG_SHA256" ] || die "NAS 发布 sha 不一致：$published_sha vs $PKG_SHA256"
    local db_sha
    db_sha="$(grep '^DB_SHA256=' "$nas_log" | cut -d= -f2)"
    log "NAS 入库完成：zmuse-$FULLVER，db sha256 $db_sha"
    cf_purge
    verify_public "$db_sha"
}

cf_purge() {
    step "5. Cloudflare purge（db/files/sig/pub + 新包）"
    [ -r "$CF_TOKEN_FILE" ] || { log "缺少 CF token（$CF_TOKEN_FILE），跳过 purge"; return 0; }
    local rc=0
    python3 - "$CF_TOKEN_FILE" "$CF_ZONE" "$PUBLIC_BASE/$ARCH" "$REPO_NAME" "$PKGFILE" <<'PY' || rc=$?
import json, sys, urllib.error, urllib.request
tok_file, zone, base, name, pkg = sys.argv[1:6]
token = open(tok_file).read().strip()
files = [f"{base}/{name}{s}" for s in
         (".db", ".db.sig", ".db.tar.gz", ".db.tar.gz.sig",
          ".files", ".files.sig", ".files.tar.gz", ".files.tar.gz.sig", ".pub")]
files += [f"{base}/{pkg}", f"{base}/{pkg}.sig"]
req = urllib.request.Request(
    f"https://api.cloudflare.com/client/v4/zones/{zone}/purge_cache",
    data=json.dumps({"files": files}).encode(),
    headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json"},
)
try:
    d = json.loads(urllib.request.urlopen(req, timeout=30).read())
except urllib.error.HTTPError as e:
    print(f"  CF purge HTTP {e.code}（token 可能缺少 Cache Purge 权限）")
    sys.exit(3)
except Exception as e:
    print(f"  CF purge 请求失败：{e}")
    sys.exit(4)
if not d.get("success"):
    print(f"  CF purge 失败：{d.get('errors')}")
    sys.exit(4)
print(f"  CF purge OK（success=True，{len(files)} 个 URL）")
PY
    if [ "$rc" -eq 3 ]; then
        log "CF token 无 purge 权限；dito-repo 的 db/files/sig 已设 no-store，由公网核对确认是否已最新"
    elif [ "$rc" -ne 0 ]; then
        die "CF purge 调用失败（rc=$rc）"
    fi
}

verify_public() {
    local expected_db="${1:-}"
    step "6. 公网验证（下载 + 验签 + db 条目）"
    local vtmp
    vtmp="$(mktemp -d)"
    chmod 700 "$vtmp"
    curl -fsS --max-time 60 -o "$vtmp/$PKGFILE" "$PUBLIC_BASE/$ARCH/$PKGFILE" || die "公网下载包失败"
    local pub_sha
    pub_sha="$(sha256sum "$vtmp/$PKGFILE" | awk '{print $1}')"
    [ "$pub_sha" = "$PKG_SHA256" ] || die "公网包 sha256 不一致：$pub_sha vs $PKG_SHA256"
    log "公网包 sha256 OK：$pub_sha"
    curl -fsS --max-time 30 -o "$vtmp/repo.pub" "$PUBLIC_BASE/$ARCH/$REPO_NAME.pub" || die "下载仓库公钥失败"
    GNUPGHOME="$vtmp" gpg --batch --quiet --import "$vtmp/repo.pub" 2>/dev/null
    curl -fsS --max-time 30 -o "$vtmp/pkg.sig" "$PUBLIC_BASE/$ARCH/$PKGFILE.sig" || die "下载包签名失败"
    GNUPGHOME="$vtmp" gpg --batch --status-fd 1 --verify "$vtmp/pkg.sig" "$vtmp/$PKGFILE" 2>/dev/null \
        | grep -q '^\[GNUPG:\] VALIDSIG' || die "公网包验签失败"
    log "公网包验签 OK（key $GPG_KEY_ID）"
    curl -fsS --max-time 30 -o "$vtmp/db.tar.gz" "$PUBLIC_BASE/$ARCH/$REPO_NAME.db.tar.gz" || die "下载 db 失败"
    curl -fsS --max-time 30 -o "$vtmp/db.sig" "$PUBLIC_BASE/$ARCH/$REPO_NAME.db.tar.gz.sig" || die "下载 db 签名失败"
    GNUPGHOME="$vtmp" gpg --batch --status-fd 1 --verify "$vtmp/db.sig" "$vtmp/db.tar.gz" 2>/dev/null \
        | grep -q '^\[GNUPG:\] VALIDSIG' || die "公网 db 验签失败"
    local db_sha
    db_sha="$(sha256sum "$vtmp/db.tar.gz" | awk '{print $1}')"
    if [ -n "$expected_db" ] && [ "$db_sha" != "$expected_db" ]; then
        rm -rf "$vtmp"
        die "公网 db 仍是旧版本（sha $db_sha != NAS $expected_db）；需要 purge 或等待 CDN 生效"
    fi
    tar -tzf "$vtmp/db.tar.gz" | grep -qx "zmuse-$FULLVER/" || die "公网 db 里没有 zmuse-$FULLVER"
    tar -xOzf "$vtmp/db.tar.gz" "zmuse-$FULLVER/desc" > "$vtmp/desc"
    grep -qx 'zmuse' <(sed -n '/^%NAME%$/{n;p}' "$vtmp/desc") || die "db desc 的 NAME 不是 zmuse"
    grep -qx "$FULLVER" <(sed -n '/^%VERSION%$/{n;p}' "$vtmp/desc") || die "db desc 的 VERSION 不是 $FULLVER"
    grep -qx "$PKGFILE" <(sed -n '/^%FILENAME%$/{n;p}' "$vtmp/desc") || die "db desc 的 FILENAME 不是 $PKGFILE"
    log "公网 db 验签 + 条目 OK：zmuse $FULLVER（db sha256 $db_sha）"
    echo "  条目摘要："
    grep -E '^%(NAME|VERSION|FILENAME|REPLACES|CONFLICTS)%$' -A1 "$vtmp/desc" | tr '\n' ' ' | sed 's/^/    /'; echo
    pacman -Qip "$vtmp/$PKGFILE" 2>/dev/null | sed -n '1,14p' | sed 's/^/  /' || true

    {
        echo "PKG_PATH=$PKG_PATH"
        echo "PKG_SHA256=$PKG_SHA256"
        echo "PKG_VERSION=$PKG_VERSION"
        echo "BIN_SHA256=$BIN_SHA256"
        echo "COMMIT=$COMMIT"
        echo "DB_SHA256=$db_sha"
        echo "PUBLIC_PKG=$PUBLIC_BASE/$ARCH/$PKGFILE"
        echo "GPG_KEY_ID=$GPG_KEY_ID"
        echo "VERSION=$FULLVER"
    } > "$WORK_DIR/out/release.env"
    rm -rf "$vtmp"
    step "发布完成"
    log "版本 $FULLVER  commit ${COMMIT:0:10}  包 sha256 $PKG_SHA256"
    log "公网：$PUBLIC_BASE/$ARCH/$PKGFILE"
}

if [ "$VERIFY_ONLY" = 1 ]; then
    . "$WORK_DIR/out/last-build.env"
    cf_purge
    verify_public ""
elif [ "$PUBLISH_ONLY" = 1 ]; then
    publish
elif [ "$PREPARE_ONLY" = 1 ]; then
    prepare
else
    prepare
    publish
fi
