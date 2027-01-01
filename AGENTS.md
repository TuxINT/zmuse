# AGENTS.md

## 项目协作约定

- 主仓库是 GitLab `TuxINT/zmuse`（`http://10.42.0.45:8929/TuxINT/zmuse`，内网/mesh 访问）；`github` 远端保留但不再作为主仓库。
- 提交信息带联合作者：`Co-authored-by: Agent <agent@tuxai.org>`（GitLab agent 账号 id 7）。
- GitLab API 走 `http://10.42.0.45:8929/api/v4`（`git.tuxai.org:8929` 在 arch-box 上可能解析失败），token 在 `~/.secrets/gitlab-agent.token`。

## 查 GitLab issue（一条命令）

```bash
scripts/gitlab-issues.sh            # 当前 token 可见的全部项目里的 opened issue
scripts/gitlab-issues.sh TuxINT/zmuse   # 只看主仓库
```

规则：
- 只读查询，不关 issue、不评论、不改 label/assignee/milestone，除非用户明说可以。
- 必须翻完所有页，并把每个项目拉到的条数和响应头 `X-Total` 对账；对不上要重查，不能当成查全。
- 字段缺失或接口报错就原样说明，不猜、不编造 issue。

## TUI 框架硬性规则（v3）

- 颜色/间距只走 `src/ui/theme.rs` 的语义 token 与度量 token；其他 UI 文件不得出现 `Color::` / `Rgb(` / `Indexed(`（`tests/ui_design_contract.rs` 守护）。
- 页面（`src/ui/views/`）只用 `src/ui/layout.rs` 的布局原语和 `src/ui/components/` 组件；不直接写 ratatui `Layout::` 坐标，不自己实现滚动/选中窗口；统一用 `scroll::Viewport`。
- 焦点环只能由 `focus::FocusModel` 派生、由 `panel`/`input`/`dialog` 组件绘制；新增交互模式必须映射到唯一焦点目标。
- 键位唯一来源仍是 `src/interaction/keymap.rs`，帮助/提示/测试自动生成；不要手写按键提示。底部提示保持精简：由 `hint_rank`/`hint_cap` 选出上下文关键键（Normal ≤ 6、Search ≤ 4、Edit/Help/Onboarding ≤ 3），完整列表只在 `?` 帮助里。
- 布局基线：固定 4 行 chrome（header 1 + 常驻播放 deck 2 + footer 1），body 高度不随重做变化；播放详情页吸收 deck 且每页只允许一条进度条；列表溢出必须画比例滚动条；当前播放行 `▶` 与选中行 `▎` 必须可区分。调研与借鉴矩阵见 `docs/TUI_RESEARCH.md`。
- 改动界面后必须：`cargo test --offline` 全绿；确认设计变化才可用 `UPDATE_GOLDEN=1 cargo test --offline` 更新快照；跑一次 `cargo run --release --offline --example ui_perf` 对比 10 万曲库滚动、重绘和启动首帧数据。
- 保持低占用：不新增依赖，不在渲染热路径分配与列表长度成正比的 Vec（虚拟化分页只分配视口行）。
- **编译走 homeserver**：release 构建、基准 example 等耗 CPU 的编译在 homeserver `10.42.0.45` 上跑（`ssh -i ~/.ssh/id_ed25519_github yuanjing@10.42.0.45`，16 核 31G），本机只做编辑、增量测试与安装；用 `scripts/remote-build.sh` 同步源码并拉回 `target/release/`，再 `scripts/install.sh --skip-build` 安装。
- **发版**：`scripts/release.sh` 一键完成（homeserver 编译 → 本机 makepkg 预编译打包 → NAS dito-repo 签名入库 → Cloudflare purge → 公网验签/条目核对）；版本号三处同步（`Cargo.toml`、`Cargo.lock`、`PKGBUILD`），PKGBUILD 固定提交在第二个 commit，附注 tag + GitLab Release；流程与 GPG key 见 `docs/RELEASING.md`。

