# 首次配置向导：Miyu 欢迎配置界面参考对齐

参考源：本机 `/home/yuanjing/miyu-tui` 的 OOBE 实现（`src/ui/oobe/{mod,stage,screens,pick,content}.rs`、
`src/theme/mod.rs`、`packages/tui-theme-default/theme.json`、`src/oobe/look.rs`）。
本轮只改 `src/ui/theme.rs`、`src/ui/onboarding.rs`、`src/ui/render.rs` 的展示层；
`src/interaction/` 零改动，7 步流程 / 键位映射 / 校验 / 草稿与续跑保持原样。

## 参考对齐表

| Miyu OOBE 元素 | Miyu 取值/行为 | zmuse 落点 |
|---|---|---|
| 全屏底色 | 主题 `background` 铺满整帧 | `render_with_theme` 在引导态交给向导独占整屏；`Oobe::background()` 重铺 `#1a1b26`/浅色 |
| 星点 | 背景稀疏闪烁星点 | `MARKS.stars`（`· ✦ ✧ *`）+ `OOBE_DARK/LIGHT`，固定 16 点，避开卡片/左图/进度/提示 |
| 左侧装饰图 | `figure` 列，窄屏隐藏 | 14 列音乐图形；仅 `width >= OOBE_FIGURE_MIN_WIDTH(96)` 且主体足够高时显示，80/60 列隐藏 |
| 内容列宽 | `content_width: 60` | `OOBE_CONTENT_WIDTH=60`（外框 62，文本宽 56；窄屏 `width-4`） |
| 间距/最大高度 | `gap: 4`, `max_height: 24`, `margin: 6` | `OOBE_GAP=4`, `OOBE_MAX_HEIGHT=24`；卡片与左图作为一组水平居中 |
| 顶部进度 | `● done ── ◉ current ── ○ todo`，窄屏退化为紧凑/仅当前名 | `MARKS` + `progress_line`：` ── ` → ` ─ ` → 紧排 `●欢迎 ─ ○目录` → 仅当前名；60 列保留全部步骤名 |
| 标题/副标题 | 粗体标题 + dim 副标题（换行） | `heading()`：`strong` 标题 + `muted` 自动换行（CJK 逐字、ASCII 词不拆） |
| 焦点行 | `❯ ` 指针 + 整行 `row_bg` 背景 | `row_line()`：`pointer()` + `row_focus()`；16 色/Mono 退化为反白粗体 |
| 文本输入框 | 地面填充（focused `row_dim_bg`/非焦点 `panel_bg`）+ caret | `ground(true)` + `MARKS.caret="▏"`，长路径保留尾部，`❯` 指针行 |
| 选项/开关行 | pointer + label + value chip | 播放页 `❯ 随机播放/循环模式` + 右对齐值 chip；外观页 `dark/light/contrast/mono` 带说明选项行 |
| 错误提示 | red/dim 注记 | `⚠ {error}`，`Oobe::error()`（`#f7768e` 粗体），并随卡片高度扩展避免裁切 |
| 底部提示 | 居中淡色操作提示 | 由 `keymap::hints(Mode::Onboarding, …)` 生成，居中 `faint`，禁止手写键位文案 |
| 配色 token | Tokyo Night：bg `#1a1b26`, panel `#24283b`, text `#c0caf5`, accent `#7aa2f7`, picked `#bb9af7`, error `#f7768e`, good `#9ece6a` | `OOBE_DARK` / `OOBE_LIGHT`；`row_focus_bg`、`row_dim_bg` 经过 WCAG 调整（深色 `#30427c`，正文/焦点 ≥4.5:1） |
| 降级链 | TrueColor → 256 → 16 → Mono | 复用 `Theme::fg_color`/能力链；16 色改反白/命名色；Mono 不设任何 fg/bg；`TERM=dumb` 现识别为 Mono |
| 间距/圆角卡片 | Miyu 无卡片；zmuse 保留低对比圆角卡片承载内容并满足现有 `╭/╰` 契约 | `panel` 底 + `border` 圆角细边框 + 2 列内边距 + 动态垂直内边距 |

## 验收与证据

- `cargo test --offline`：**188 passed**（原 180 个测试全部原样通过，不删测试、不改断言；
  3 个 onboarding golden 因视觉重设计重新生成，旧文件备份在 `docs/ui-snapshots/before-miyu-oobe/`）。
- 新增测试：`src/ui/theme.rs` 2 个（OOBE 对比度/降级到 Mono、行/地面 token）；`tests/onboarding_narrow.rs`
  5 个（60×20 全 7 步 ×4 能力 ×2 配色不溢出且步骤名完整；60 列错误/完成页可见；Mono/16/256/TrueColor
  颜色链；`TERM=dumb` 检测；Miyu 标记/进度/左图显隐/`❯`/`▏`）；`src/player/mod.rs` 1 个
  ALSA 写入错误恢复单测（负 errno 约定与 EBADFD/EPIPE 可读说明）。
- 快照：`docs/ui-snapshots/after/` 共 255 份（7 个 onboarding 步骤 × 3 尺寸 × 5 主题组合）；
  旧版向导的 3 份 golden 文本备份在 `before-miyu-oobe/`。
- 真实启动（`~/.local/bin/zmuse`，sha256 `6ebf810f…`，niri + kitty）：
  - 80×24 真彩、60×20 真彩、80×24 `TERM=dumb`、60×20 `TERM=dumb` 全部实际启动，
    窗口通过 `stty size` 校验为精确的 `24 80` / `20 60`，截图在
    `docs/ui-snapshots/after-launch/launch-{80,60}{tc,dumb}.png`。
  - 最终保留 80×24 真彩欢迎窗口供查看；`~/.config/zmuse/onboarding.json` 临时为
    `{"completed": false}` 以显示欢迎页。

## 未验证 / 已知边界

- 只截取了欢迎页；其余 6 步在真实窗口里的逐键交互未逐屏截图，但交互状态机由 `tests/onboarding.rs`
  与 4 能力 × 3 尺寸的 `tests/onboarding_ui.rs`/`onboarding_narrow.rs` 覆盖。
- 未在 16 色真实终端里人工评估观感（TestBackend 与能力链断言已覆盖无 RGB/Indexed 与中文宽度模型）。
- 未在所有终端字体上验证 `❯ ◉ ▰ ▱ ▏` 的字形宽度；TestBackend 假定等宽 1/2 列，kitty 截图中显示正常。
- 系统级安装 `/usr/local/bin/zmuse` 仍需用户自行执行一次 sudo（非交互环境无法输密码）：
  `sudo install -Dm755 /home/yuanjing/Projects/zmusic/target/release/zmuse /usr/local/bin/zmuse`
