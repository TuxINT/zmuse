# Maintainer: yuanjing <yuanjing@yuanjing.art>
pkgname=zmuse
pkgver=0.3.0
pkgrel=1
# 0.3 是本地曲库播放器 + TUI v6（雾青主题/宽屏播放侧栏/镜像频谱）；旧的 zmusic 仍由 replaces/conflicts 自动替换。
replaces=('zmusic')
conflicts=('zmusic')
pkgdesc="Low-footprint local Hi-Fi music player for Linux (Rust / ratatui TUI / ALSA)"
arch=('x86_64' 'aarch64')
install=zmuse.install
# 主仓库：内网 GitLab TuxINT/zmuse；GitHub TuxINT/zmuse 仅作只读镜像。
url="http://10.42.0.45:8929/TuxINT/zmuse"
license=('GPL-3.0-only')
depends=('gcc-libs' 'alsa-lib')
makedepends=('cargo' 'rust' 'pkgconf')

# 源码固定到 GitLab 上 0.3.0 的源码提交（tag v0.3.0 指向上层 PKGBUILD 固定提交）。
# 归档顶层目录名是 <项目名>-<commit>（私有 GitLab 归档需带 PRIVATE-TOKEN 获取；
# scripts/release.sh 用 homeserver 预编译二进制打包，不依赖线上归档权限）。
_commit=3096583b050246fdc8066de40237fc06e214b6c3
_srcdir="zmuse-$_commit"
source=("$_srcdir.tar.gz::$url/-/archive/$_commit/$_srcdir.tar.gz")
sha256sums=('02a1f1c873a25e68672c09af89cb5cb847c87c88db8a83a5399b7db89e6eed3c')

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
