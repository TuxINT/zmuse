# Maintainer: yuanjing <yuanjing@yuanjing.art>
pkgname=zmuse
pkgver=0.2.0
pkgrel=1
# 0.2 是本地曲库播放器重写；旧的 zmusic 仍由 replaces/conflicts 自动替换。
replaces=('zmusic')
conflicts=('zmusic')
pkgdesc="Low-footprint local Hi-Fi music player for Linux (Rust / ratatui TUI / ALSA)"
arch=('x86_64' 'aarch64')
install=zmuse.install
# 仓库路径暂时仍是 personal/zmusic（与 GitHub 仓库名一致），发版前按实际路径调整。
url="https://git.tuxai.org/personal/zmusic"
license=('GPL-3.0-only')
depends=('gcc-libs' 'alsa-lib')
makedepends=('cargo' 'rust' 'pkgconf')

# 源码固定到 GitLab 上**已推送**的 commit 归档（本地未推的 commit 会 404）。
# 0.2 发版前把 _commit 换成已推送的 0.2 commit，并重算 sha256sums：
#   curl -sSfL "$url/-/archive/$_commit/$_srcdir.tar.gz" | sha256sum
# 归档顶层目录名是 <项目路径>-<commit>，项目路径是 zmusic，所以用 _srcdir。
_commit=56a7c0f8c21cb4a726ce5c0937a549ef3bab41fb
_srcdir="zmusic-$_commit"
source=("$_srcdir.tar.gz::$url/-/archive/$_commit/$_srcdir.tar.gz")
sha256sums=('ce00ba37fe6a1795993212946e92f5456058387114a29b1ffe5ec76e456c48b0')

build() {
  cd "$srcdir/$_srcdir"
  export CARGO_HOME="$srcdir/cargo-home"
  export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$srcdir=/build/zmuse --remap-path-prefix=$HOME=/build/home"
  cargo build --release --locked
}

package() {
  cd "$srcdir/$_srcdir"
  install -Dm755 target/release/zmuse "$pkgdir/usr/bin/zmuse"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
  install -Dm644 docs/CONFIG.md "$pkgdir/usr/share/doc/$pkgname/CONFIG.md"
}
