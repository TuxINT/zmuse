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

## 已知坑（2027-01-01 实测）

- **Synology `scp` 写 `/tmp/...` 会报 `No such file or directory`**，即使目录已存在；`scripts/release.sh` 改用
  `ssh "mkdir -p DIR && cat > DIR/file" < localfile` 流式上传。
- **CF token 目前只有 DNS 权限，没有 Cache Purge 权限**（purge_cache 返回 HTTP 401）。
  dito-repo 的 `db/files/sig/pub` 在 NAS nginx 已配置 `Cache-Control: no-store`（实测 `cf-cache-status: BYPASS/DYNAMIC`），
  入库后公网立刻是新 db；脚本在 401 时只告警，并用「公网 db sha256 == NAS 刚生成的 DB_SHA256」做硬校验。
  如果以后换了带 purge 权限的 token，脚本会自动 purge。
- **预编译打包含 `replaces/conflicts`**：临时 PKGBUILD 必须与仓库 PKGBUILD 的 `replaces=('zmusic') conflicts=('zmusic')` 一致，
  脚本在 `makepkg` 后用 `pacman -Qip` 断言这两项存在（否则旧 `zmusic` 不会被声明替换）。

## 0.3.0 发布记录（2027-01-01）

| 项 | 值 |
|---|---|
| 版本 | `0.3.0-1`（`zmuse`） |
| 源码提交 | `3096583b050246fdc8066de40237fc06e214b6c3` |
| 附注 tag `v0.3.0` | `1b6679a6ae671ad1593e46ea181bbc52454e302b`（PKGBUILD 固定到上面源码提交） |
| 源码归档 sha256 | `02a1f1c873a25e68672c09af89cb5cb847c87c88db8a83a5399b7db89e6eed3c` |
| homeserver 二进制 sha256 | `c86a106d6bdca961df28966872ff516d620c1808e9a9cfda7fdf8601b9d024b8` |
| 包文件 | `zmuse-0.3.0-1-x86_64.pkg.tar.zst`（1,199,781 字节） |
| 包 sha256 | `8b5f47d373fa1cc42c432f933216edfbc97edb650d8067f1821d3766d4aa35da` |
| dito-repo db sha256 | `40c5cb371d58a0aec50a7c4b7f3c24deed2a068e8959f272d7b4526e67faba2a` |
| 公网包 | <https://repo.dito.asia/x86_64/zmuse-0.3.0-1-x86_64.pkg.tar.zst> |
| GPG | Dito Arch Repo `<repo@dito.local>`，`6469F0BEB079C3EDCC47947627FEDD0D74F7D714` |
| GitLab Release | <http://10.42.0.45:8929/TuxINT/zmuse/-/releases/v0.3.0> |

后续发版把版本号三处同步后，按本文件流程执行 `scripts/release.sh` 并用 API 建 release 即可。
