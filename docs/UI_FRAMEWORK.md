# zmuse TUI 框架（v3）

重做后的 TUI 由五层组成，新增页面只需要“声明结构 + 复用组件”。

## 1. 主题 token（`src/ui/theme.rs`）

- 四套调色板：`dark`（默认「雾青」：墨青底 + 薄荷青强调 + 暖金播放色）、`light`、`contrast`（高对比：纯黑底、白字、黄强调）、`mono`。
- 四档色彩能力自动降级：`TrueColor → Ansi256 → Ansi16 → Mono`（`NO_COLOR`/`TERM=dumb` 走 Mono）。
- 语义 token：背景/面板/边框/文本层级/强调/选中/播放/收藏/警告/错误/滚动条/焦点环/输入框/封面插画。
- 度量 token：`SPACE_0..3`、`HEADER_HEIGHT`、`FOOTER_HEIGHT`、`FULL_TABS_MIN_WIDTH`（< 110 列时头部只显示当前标签）、`metrics::*`（列宽、间距、固定开销）。
- **规则**：`theme.rs` 之外任何 UI 文件不得出现 `Color::`、`Rgb(`、`Indexed(`；有测试守护。

## 2. 布局原语（`src/ui/layout.rs`）

`vstack` / `hstack` / `centered` / `merge_v` / `modal` / `shell`（header 1 + deck 2 + body + footer 1，共 4 行固定 chrome）/ `detail` / `breakpoint` / `oobe_card`。
页面只声明结构，尺寸变化由这些原语和断点处理（头部标签栏在 < 110 列折叠为当前标签；deck 在 < 100 列省略随机/循环文案并按预算截断文本；详情页在窄/矮终端自动改为单栏，并吸收 deck 区域避免重复进度条）。

## 3. 滚动模型（`src/ui/scroll.rs`）

- **光标锚定**：`sel` 是唯一事实来源，`Viewport::new(sel, len, height)` 纯函数计算 `(top, count)`；
  vim scrolloff=3 边距，顶部/底部自然收拢，不振荡、不越界。
- **虚拟化**：视图只取 `top..top+count` 的可见行（`AppState::visible_track_page` 只分配视口大小），
  10 万首曲库的每帧渲染成本与 10 首相同量级。
- **输入一致**：键盘 `j/k`、`PgUp/PgDn`、`g/G` 与鼠标滚轮（映射为 `↑/↓`）走同一套 `Action`。
- 帮助覆盖层同样使用共享滚动参数与视口裁剪。

## 4. 焦点与键盘（`src/ui/focus.rs`）

- `FocusModel::from_state` 为每个 `Mode` 派生唯一焦点目标：
  Normal → 内容面板；Search → 搜索输入；Edit → 内联编辑器；Help → 模态覆盖层；Onboarding → 向导。
- 焦点环始终可见：`panel` 组件在聚焦时使用 `focus_border` + 标题前缀 `▸`；输入组件使用 ground 填充 + 光标 `▌`；
  模态框由 `dialog` 组件统一绘制（清除底层 + 聚焦标题）。Mono/16 色下降级为反显/加粗。
- 所有按键唯一来源仍是 `src/interaction/keymap.rs`：帮助面板列出全部绑定；底部提示只显示按 `hint_rank` 排序的上下文关键键（Normal ≤ 6、Search ≤ 4、Edit/Help/Onboarding ≤ 3），80 列不出现省略号。

## 5. 组件库与页面

- `components/`：`panel`（含焦点环）、`deck`（窄屏 2 行播放条）、`now_pane`（≥120 列曲库页右侧常驻播放/歌词侧栏）、`spectrum`（镜像半块频谱：2 格柱 + 1 格间隔、三档配色）、`lyrics`（同步歌词：当前行强调、远处淡出）、`list`（虚拟化列表，斑马纹 + 溢出滚动条）、`table`（虚拟化表格，斑马纹 + 2 列间距 + 溢出滚动条）、`nav`（顶部标签栏）、`input`（文本输入）、`dialog`（模态框）、`progress`（普通/带旋钮进度条）、`scrollbar`（比例滚动条）、`status_bar`（顶栏与 1 行提示栏）、`empty`（空状态）、`artwork`（详情页唱片封面卡）。
- `views/`：`tracks`（歌曲/专辑曲目/艺人曲目/收藏）、`collections`（专辑、艺人）、`queue`、`settings`、
  `now_playing`（Folia 风格播放详情页：封面卡 + 信息列 + 标签 + 波形 + 旋钮进度条 + 歌词；宽屏双栏、窄屏单栏）。
- 视图不得使用 ratatui `Layout::` 直接切坐标，也不得自己实现滚动窗口。

## 6. 护栏（测试与基准）

- `tests/ui_design_contract.rs`：源码 token 纪律、四套主题 × 四档能力 × 三种尺寸渲染不溢出、
  焦点环可见、10 万级曲库虚拟页正确、混合 CJK/English/emoji 渲染。
- `tests/ui_golden.rs` + `tests/onboarding_ui.rs`：主页面 80/120/200 列、高对比主题、
  CJK/英文/emoji 混排快照。更新快照：`UPDATE_GOLDEN=1 cargo test --offline`（只允许在确认设计变化时使用）。
- `tests/scroll_behavior.rs` 与 `src/ui/scroll.rs`：滚动不变量、快速跳转锚点稳定。
- 性能基准：`cargo run --release --offline --example ui_perf`
  （10 万曲库 按键→更新→渲染 延迟、80/120/200 重绘延迟、小曲库帧耗时）。

## 7. 新增一个页面

1. 在 `src/ui/views/` 新建模块，函数签名 `render(frame, area, state, theme, focus)`。
2. 用 `layout::vstack/hstack/detail/...` 声明区域，用 `components::*` 画面板/列表/进度条等。
3. 若需要新状态：在 `interaction/` 的 `Action` + `update` 加纯函数逻辑，键位只改 `keymap.rs` 一处。
4. 在 `views/mod.rs` 分发，在 `tests/ui_golden.rs` 加入 80/120/200 三档快照，并跑 `ui_perf`（原 `ui_bench` 仍保留）。


## v6 响应式规则

- `width < 110`：头部只显示当前标签；`width < 120`：使用 2 行 deck 作为播放上下文。
- `width >= 120` 且不在播放详情/帮助/引导页：body 吸收 deck，右侧固定 42 列 `now_pane`（播放信息 + 频谱 + 进度 + 控制 + 歌词），每页仍只有一条进度条。
- 播放详情页（`7`）在任何宽度都吸收 deck：宽屏 `封面卡 + 信息列 + 5 行频谱 + 分隔线 + 歌词`，窄屏单栏 `信息 6 行 + 3 行频谱 + 歌词`。
- 频谱不引入实时音频 FFT/线程：直接使用播放线程已有的 96 段峰值包络，按宽度线性插值绘制。
