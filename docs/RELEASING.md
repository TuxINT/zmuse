# zmuse 发版流程

原则：

- **编译在 homeserver**（`scripts/remote-build.sh`，`yuanjing@10.42.0.45`），本机只做打包/安装，不跑 release 编译。
- GitLab 主仓库 `TuxINT/zmuse`：附注 tag `v<version>` + GitLab Release（版本说明、包 sha256、公网包地址、GPG 指纹）。
- dito-repo（`https://repo.dito.asia/x86_64`）：NAS `192.168.1.20` 上的 `/volume1/archrepo`，由 `archrepo-nginx` 提供；
  签名私钥在 NAS `/root/.gnupg`（key id `6469F0BEB079C3EDCC47947627FEDD0D74F7D714`），由 `archlinux:latest`
  容器里的 `/volume1/archrepo/bin/release.sh --nas` 完成 `gpg --detach-sign` + `repo-add` + db/files 签名。
  发布后必须用 Cloudflare token（`~/.dsh/bot/workspace/.secrets/cf_dns_token`，zone `acbc77656c472907e6da8d74608fa065`）
  purge 仓库索引与新版包，再走公网下载/验签/db 条目核对。

## 版本号与 PKGBUILD

1. 同步 bump `Cargo.toml`、`Cargo.lock` 的 `name = "zmuse"` 条目、`PKGBUILD` 的 `pkgver`。
2. 提交源码/文档（提交信息带 `Co-authored-by: Agent <agent@tuxai.org>`）。
3. 取该提交的 GitLab 归档 sha256（私有仓库需带 `PRIVATE-TOKEN`）：
   ```bash
   curl -sS -H "PRIVATE-TOKEN: $(cat ~/.secrets/gitlab-agent.token)" \
     "http://10.42.0.45:8929/TuxINT/zmuse/-/archive/<commit>/zmuse-<commit>.tar.gz" | sha256sum
   ```
4. 第二个提交把 `PKGBUILD` 的 `_commit`、`_srcdir`、`source`、`sha256sums` 固定到该提交；打附注 tag 并 push（tag 指向第二个提交）。
   PKGBUILD 的归档地址在私有 GitLab 上匿名不可取，`scripts/release.sh` 用本地 `makepkg` 预编译包完成发布，不依赖该 URL。

## 一键发布

```bash
scripts/release.sh            # homeserver 编译 → 本机 makepkg → NAS 签名入库 → CF purge → 公网验证
scripts/release.sh --prepare-only   # 只编译 + 打包（不碰仓库）
scripts/release.sh --publish-only   # 复用上次产物发布
```

脚本约束：

- 工作区必须干净；`PKGBUILD` / `Cargo.toml` 版本一致；homeserver 产物 `--version` 必须等于 `pkgver`。
- 本机不编译：`makepkg` 用预编译二进制，`!strip`，并断言包内 `usr/bin/zmuse` 与 homeserver 产物 sha256 一致。
- 同版本已在 dito-repo 时默认拒绝覆盖（先升版本或 `pkgrel`；必要时才 `--force`）。
- 发布后验证：公网包 sha256、包与 db 的 GPG 签名、db 里 `zmuse-<version>/` 的 NAME/VERSION/FILENAME。
- 结果写入 `~/build/zmuse-release/out/release.env`（PKG_SHA256 / DB_SHA256 / BIN_SHA256 / COMMIT / gpkg 路径）。

## GitLab Release

发布包入库并验证后，用 GitLab API 创建 Release（附注 tag 已存在）：

```bash
curl -sS -X POST -H "PRIVATE-TOKEN: $(cat ~/.secrets/gitlab-agent.token)" \
  -H 'Content-Type: application/json' \
  "http://10.42.0.45:8929/api/v4/projects/51/releases" \
  -d @release.json
```

Release 正文包含：变更摘要、TUI v6 说明、安装方式（dito-repo `pacman -S zmuse` / 本机 `scripts/install.sh`）、
包文件名 + sha256、db sha256、GPG 指纹、源码 / tag 链接。
