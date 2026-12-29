# UI 重设计快照与证据

本次只重写 `src/ui/`（`theme.rs` / `render.rs` / `help.rs`），`src/interaction/` 零改动。

## 首次配置向导：参考 Miyu 欢迎配置界面（最新一轮）

用户反馈初版欢迎配置界面“太丑”，本轮只重做向导视觉，不改 7 步流程、键位表、状态机与校验。

- **新增令牌**：`theme.rs` 增加 Miyu/Tokyo Night 的 `OOBE_DARK` / `OOBE_LIGHT`
  （bg `#1a1b26`、panel `#24283b`、text `#c0caf5`、accent `#7aa2f7`、picked `#bb9af7`、
  error `#f7768e`、good `#9ece6a`），通过 `Theme::oobe()` 门面走同一条
  TrueColor → 256 → 16 → Mono 降级链；主界面 `DARK_TOKENS` 保持原值，现有精确色值测试不动。
- **标记与布局令牌**：`MARKS`（`❯ ` / `●` / `○` / `◉` / `✓` / `✗` / `─` / `→` / ` · ` / `▏` /
  `▰▱` 及星点）、`OOBE_CONTENT_WIDTH=60`、`OOBE_GAP=4`、`OOBE_MAX_HEIGHT=24`、
  `OOBE_FIGURE_MIN_WIDTH=96`。
- **全屏舞台**：`render_with_theme` 在 `onboarding.is_some()` 时交给向导独占整屏（无主界面
  顶栏/底栏）；全屏 `OOBE.bg`、稀疏星点（避开卡片/左图/进度/提示）、顶部品牌行与
  `● ── ◉ ── ○` 进度（80 列宽连接符、60 列紧排 `●欢迎 ─ ○目录 …`、再窄退化为仅当前名）、
  底部居中且由 `keymap::hints()` 生成的淡色提示；宽屏（≥96 列）显示 14 列音乐图形，窄屏隐藏。
- **卡片与行**：圆角细边框 + `panel` 底 + 两侧 2 列内边距；标题粗体、副标题 dim 自动换行；
  焦点行 `❯` + 整行 `row_focus_bg`（16 色/Mono 退化为反白粗体）；文本输入框地面填充
  `ground(true)`（Mono 反白）并带 `▏` 光标、长路径保留尾部；错误行 `⚠ …` 用 error 色；
  `体积/循环` 用 `❯` 焦点行 + 右侧值 chip；主题用带说明的选项行；完成页按 schema 汇总。
- **TERM=dumb**：`Capability::detect_with` 现在把 `TERM=dumb` 识别为 `Mono`（不输出颜色）。
- **兼容性**：现有 180 个测试全部原样通过（没有删测试、没有改断言；golden 文件按新视觉重生成）；
  新增 2 个 theme 测试（OOBE 对比度/Mono 无颜色）、5 个 `tests/onboarding_narrow.rs`
  （60 列全部步骤 ×4 能力 ×2 配色、60 列错误/完成页、颜色降级链、dumb 检测、Miyu token
  进度/图/`❯`/`▏`）与 1 个 player ALSA 错误恢复单测（负 errno / EBADFD 说明），共 **188** 个测试通过。
- **旧快照备份**：`before-miyu-oobe/` 保存了本轮之前的 3 份 onboarding golden 文本
  （旧版边框式向导：欢迎、目录报错、音量）；`after/` 重生成后为 17 个界面 × 3 尺寸 × 5
  主题/能力组合 = 255 份（新增 `onboarding_audio` / `onboarding_appearance`，覆盖全部 7 步）。
- **真实启动截图**：`after-launch/launch-{80,60}{tc,dumb}.png`，由已安装的
  `~/.local/bin/zmuse` 在 niri + kitty 中按实际 `stty size` 20×60 / 24×80 启动并截图
  （`/tmp/zmuse-launch/results.json` 记录窗口尺寸与进程；最终保留 80×24 真彩窗口给用户）。
- **与 Miyu 对齐表与未验证项**：见 `docs/ONBOARDING_UI.md`。

## 设计语言（"modern" 的可检查定义）

- **分层表面**：整帧底色 `background`，顶栏/侧栏/主面板/底栏使用 `panel` 表面；主面板用圆角
  细边框（同一层级只用一种边框风格），层次主要靠留白与明度。
- **语义色令牌**：`src/ui/theme.rs` 的 `DARK_TOKENS` / `LIGHT_TOKENS` 定义全部颜色；
  `render.rs` / `help.rs` 中没有任何 `Color::` 字面量（`tests/ui_design_contract.rs` 静态断言）。
- **降级链**：TrueColor → 256 色（xterm 索引近似）→ 16 色（ANSI 名色）→ Mono
  （只用 BOLD/DIM/REVERSED，不设任何 fg/bg），由 `Capability` 检测
  （`NO_COLOR` → Mono；`TERM=dumb` → Mono；`COLORTERM=truecolor/24bit` → TrueColor；
  `TERM=*256color` → 256；否则 16）。
- **配色**：Dark 深蓝黑底 `#0B0D12` / 面板 `#11141C` / 紫强调 `#B69CFF`；Light 纸白底
  `#F7F8FC` / 紫强调 `#4F46CD`。正文/弱化/次要四档前景：`strong` `text` `muted` `subtle`。
  强调色只用于焦点行、正在播放、选中标记、进度条已播放段。对比度用 WCAG 公式在
  `theme::tests::contrast_ratios_meet_wcag_thresholds_in_both_palettes` 中校验
  （正文/弱化 ≥ 4.5:1，边框 ≥ 3:1，选中前景/高亮底 ≥ 4.5:1）。
- **焦点态双信号**：选中行 = 高亮背景 + 加粗前景 + 行首 `▎` 标记；正在播放 = `♪` +
  `playing` 语义色（列表与队列一致）。
- **布局预算**：顶栏 1 行 + 主体（侧栏 20 列 + 主面板，宽度 < 100 时侧栏收起，信息不丢）+
  底栏 3 行（正在播放信息 / 进度条 / 键位提示）。所有界面共用。
- **组件**：`panel()` / `render_center()` / `progress_line()` / 侧栏导航 / 表格式曲目表 /
  列表项（专辑/艺人/队列/设置）/ 帮助弹层；进度条用 `━`/`─` 细条。
- **单一事实来源**：底栏提示由 `keymap::hints()` 生成、帮助由 `keymap::help_lines()` 生成；
  静态测试禁止 UI 源文件出现手写键位文案（如 `Space 播放`）。

## 快照

- `before/`：改版前（dark/light truecolor + mono，9 个界面 × 3 尺寸）。
- `after/`：改版后（truecolor dark+light、ansi256、ansi16、mono；17 个界面：9 个基础界面 +
  `settings_edit` + 7 个首次配置步骤，× 80x24 / 120x40 / 200x60，共 255 份）。
- `before-miyu-oobe/`：本轮 Miyu 风格向导重设计之前的 3 份 onboarding golden 备份。
- `after-launch/`：真实安装后启动的 PNG 截图（80/60 列 × 真彩/dumb）。
- `golden/`：逐字黄金快照（`tests/ui_golden.rs` + `tests/onboarding_ui.rs` 逐字比对；
  `UPDATE_GOLDEN=1` 重生成）：songs/help/now_playing dark truecolor 120x40、
  queue_empty dark ansi16 80x24、queue mono 80x24、onboarding_welcome dark truecolor 120x40、
  onboarding_library_error dark ansi16 80x24、onboarding_volume mono 80x24、
  settings_detailed dark truecolor 120x40、settings_edit mono 80x24。

## 渲染性能

同一 `examples/ui_bench.rs`（120x40、48 首歌曲表、5 轮 × 500 帧取中位）：

| 版本 | 中位耗时 | 说明 |
|---|---:|---|
| 改版前 | 218.2 µs/帧 | 单层边框 + ANSI 名色 |
| 改版后 | 238.0 µs/帧 | truecolor、全帧底色、侧栏、语义令牌 |

+9.1%（约 +20 µs/帧）；播放时 5 帧/秒 的重绘开销约 1.2 ms/s（0.12% 单核），不影响帧预算。

## 验证

```bash
cargo test                                   # 188 passed
cargo run --release --example ui_snapshot -- docs/ui-snapshots/after truecolor  # 以及 ansi256/ansi16/mono
cargo run --release --example ui_bench
```

未验证：真实终端字体对 `▎ ♪ ▦ ◉ ≡ ✦ ▁▂▃` 等字形的宽度差异（TestBackend 为等宽 1/2 列模型）；
终端实际渲染的 16 色配色观感；原生 Wayland GUI 无影响（TUI 无关）。
