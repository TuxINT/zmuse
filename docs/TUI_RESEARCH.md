# TUI 音乐播放器调研与借鉴矩阵

调研时间 2027-01-01；全部基于实际源码（GitHub API 取默认分支 commit + raw 文件），不是只看截图/README。
目的是给 zmuse v5 的界面重做提供可核查的依据；GPL 项目只借鉴交互/布局思路，不拷代码。

| 项目 | commit（默认分支 HEAD） | 许可证 | 实际阅读的源码 | 借鉴到 zmuse v5 的做法 | 不借鉴的部分 / 原因 |
|---|---|---|---|---|---|
| [rmpc](https://github.com/mierak/rmpc) | `55fe23d0a10f` | BSD-3-Clause | `rmpc/src/ui/widgets/progress_bar.rs`、`rmpc/src/ui/widgets/header.rs`、`rmpc/src/ui/panes/header.rs`、`rmpc/src/config/theme/mod.rs` | 进度条拆成 `start/elapsed/thumb/track/end` 五种符号并分别配色（`ProgressBar` 的字段与 render 逻辑）；`tab_bar.active_style / inactive_style` 用不同样式区分当前页；`highlighted_item_style` 与 `current_item_style` 区分“光标选中”和“正在播放”；`scrollbar` 作为独立配置项；`header_background_color` 给状态区整块底色。 | 不照搬可编程的 pane 树/多栏 ranger 布局（zmuse 以单列表 + 顶部标签为主，低占用、实现面更小）；不引入六种封面协议依赖；不采用默认 `draw_borders: false` 的全无边框风格（终端里分区辨识度会下降）。 |
| [ncspot](https://github.com/hrkfdn/ncspot) | `09da61f0392e` | BSD-2-Clause | `src/ui/statusbar.rs`、`src/ui/layout.rs` | 常驻播放状态栏：一行进度条（整行 `┉` 底 + 已完成段）+ 一行当前曲目信息；播放状态图标 `▶ / ▮▮ / ◼`；右侧对齐 时间 / 循环 / 随机 / 音量；`layout.rs` 的 screen focus + previous_focus 栈和 `set_result` 消息 5 秒过期。 | 不用 cursive 框架；不引入 Spotify/command-line 命令系统相关复杂度；不用纯命令行输入模式（zmuse 已有 `/` 搜索框）。 |
| [termusic](https://github.com/tramhao/termusic) | `a503d15ddb79` | GPL-3.0 | `tui/src/ui/components/footer.rs`、`tui/src/ui/components/playlist/playlist_widget.rs`、`tui/src/ui/components/lyric.rs`、`lib/src/config/v2/tui/theme/styles.rs`、`tui/src/ui/mod.rs` | 底部帮助行把按键与说明分别用 highlight/bold 样式（`SpanStatic::styled(" Help: ", ...)` + `<key>`）；表格列布局用统一 spacing、总是尝试画表头、空数据画 `No Data`（我们保留中文空态）；主题按组件分 fg/bg/border/highlight 四类 token；只在有消息时重绘。 | GPL-3.0 代码不拷贝；不引入 tuirealm/tonic/gRPC 架构；不采用 emoji 作高亮符号（终端宽度差异大，保留单格 `▎`）。 |
| [spotify-player](https://github.com/aome510/spotify-player) | `865125b78d6a` | MIT | `spotify_player/src/ui/mod.rs`、`src/ui/playback.rs`、`src/ui/page.rs`、`src/config/theme.rs` | **常驻播放窗口**（先于弹窗/主区域渲染，底部或顶部）；`Orientation::from_size` 按宽高比切换横/竖布局；进度条带时间标签；页面 block 用 `Borders::TOP/RIGHT` 共享边避免重复边框；表格列用 `Fill(4)/Fill(3)/Fill(5)/Fill(1)` 比例；`utils::visible_table_rows` 只渲染可见行；`Begin/EndSynchronizedUpdate` 减少闪烁。 | 不引入 `ratatui-image` 封面协议（增加依赖与内存，zmuse 坚持低占用）；不照搬 Spotify 页面状态与网络流式代码；不复制其 idle 刷新定时器（zmuse 已在暂停时零重绘）。 |
| [ncmpcpp](https://github.com/ncmpcpp/ncmpcpp) | `84fc45f0cc4f` | GPL-2.0 | `src/title.cpp`、`src/statusbar.cpp`、`src/status.cpp` | 顶部 header：左侧页面标题、右侧音量；Alternative 设计用两条分隔线夹住居中标题；底部 `Progressbar::draw` 用 `[0]` 已播、`[1]` 当前位置、`[2]` 底纹三种字符并单独着色。 | GPL-2.0 代码不拷贝；不照搬 curses 的经典双设计切换；不引入 MPD 协议层。 |
| [lazygit](https://github.com/jesseduffield/lazygit) | `2a736d528042` | MIT | `pkg/gui/layout.go`、`pkg/gui/controllers/helpers/window_arrangement_helper.go`、`pkg/gui/controllers/helpers/app_status_helper.go` | 显式最小尺寸判断（`Limit.Visible = height < minHeight || width < minWidth`）与宽度变化触发的重排；状态栏固定一行显示当前上下文提示。 | 不照搬 Go/gocui 的 window manager；不复制其大量快捷键分组。 |
| [gitui](https://github.com/gitui-org/gitui) | `d7214eccb3ca` | MIT | `src/ui/style.rs`、`src/ui/scrolllist.rs` | 主题 token 明确区分 `selection_bg/selection_fg/disabled_fg/block_title_focused`；当前标签用下划线/强调色（我们在胶囊高亮基础上保留焦点标题色）；`scroll_bar_pos` 独立样式；滚动条与列表状态解耦。 | 不照搬 git 状态模型和命令面板；不使用其全量重绘策略。 |

## 从调研落到 zmuse v5 的设计决定

1. **常驻 now-playing deck（2 行）**：借鉴 rmpc 的 header 区 + ncspot 的 statusbar + spotify-player 的 playback window。
   第 1 行：状态胶囊（`▶ / ⏸ / ■`）+ 当前曲目标题 — 艺人 · 专辑 + 音质/收藏标签，右侧对齐 队列/音量/随机/循环；
   第 2 行：带旋钮的进度条 + `已播 / 总长`。所有页面（除播放详情页）常驻可见。
2. **4 行固定 chrome**：header 1 + deck 2 + footer 1 = 4，与原 header 1 + footer 3 等高，主内容区高度不变，
   大曲库滚动窗口几何和原有 `scroll_behavior` 测试结果不变。
3. **顶部标签栏**（rmpc tab_bar 思路）：当前标签用强调色胶囊，窄于 110 列折叠为当前标签；不再占一列侧栏。
4. **列表**：斑马纹（gitui/termusic 表格行）、选中行背景 + `▎` 标记、正在播放行 `▶` + 播放色标题（rmpc highlighted vs current），
   列间距 2、空列表居中空态（termusic 空态组件）；只在超出视口时在最右列画比例滚动条（rmpc scrollbar / gitui scroll_bar_pos）。
5. **进度条**：rmpc 式多段符号（`━` 已播 / `●` 旋钮 / `─` 未播），同一页面只出现一条进度（播放详情页吸收 deck，避免重复）。
6. **焦点与响应式**：沿用 gitui 的 `block_title_focused` 思路（焦点面板标题 `▸` + 强调边框），
   所有文本按预算截断加省略号，80 列时 deck 自动省略次要信息而不是互相覆盖。
7. **低占用**：不加依赖、不加线程；空闲不重绘；虚拟化只渲染视口行；滚动条/装饰都是纯绘制，无额外状态。

## 设计验收清单（已固化为测试）

- `tests/ui_design_contract.rs`：
  - 源码令牌纪律（`theme.rs` 之外无 `Color::/Rgb(/Indexed(`）、视图不使用 ratatui `Layout::`、不自建滚动窗口；
  - 全部页面 × 4 主题 × 4 能力 × 80/120/200 不溢出，CJK/English/emoji 混排；
  - 焦点环在 Normal/Search/Help/Edit 均可见；
  - 常驻 deck：每个页面的 80/120/200 都显示当前曲目、音质、时间、音量；每页只出现一条进度；
  - 滚动条只在溢出时出现（歌曲列表、队列）；
  - 5 万曲库虚拟页只取视口行；当前播放行标记 `▶` 与选中行 `▎` 并存。
- `tests/ui_golden.rs` / `tests/onboarding_ui.rs`：主页面 80/120/200 快照矩阵、`contrast` 主题、混排快照。
- `tests/scroll_behavior.rs` + `src/ui/scroll.rs`：scrolloff=3、单调性、快速滚动不丢锚点。
- `examples/ui_perf.rs`：10 万曲库按键→更新→渲染、80/120/200 重绘、10 万单帧耗时。


## 追加（v6）：Folia 官网设计线索与落地

查看 <https://www.foliamusic.cn/>（2027-01-01）后提取到的核心设计语言：

- **歌词是主角**：全屏/沉浸歌词、逐行高亮、周围行淡出；"流光/浮名/群唱"等视觉模式；
- **配色**：官方示例主题「雾青」（冷青/墨青）与「暖暮」（暖橙），强调色跟随氛围；
- **版面**：封面 + 歌名 + 歌词占据视觉中心，控制项弱化；宽屏采用"墙面/拼贴"式浏览，但永远保留当前播放上下文；
- **少即是多**：没有信息流干扰，专注当前歌曲。

据此在 zmuse v6 的落地（全部用既有 token/组件实现，无新依赖）：

1. **默认 dark 主题改为「雾青」**：墨青底 `#08121a` + 薄荷青强调 `#6fe3d0` + 暖金播放色 `#ffd166`；高对比/light/mono 主题保持不变。
2. **宽屏常驻播放/歌词侧栏（≥120 列）**：曲库页右侧 42 列显示当前曲目、音质/状态 chips、镜像频谱、旋钮进度、播放控制与同步歌词；
   此时隐藏顶部 2 行 deck（避免重复进度），把 2 行还给主内容；窄屏（<120）仍用 deck。
3. **新频谱组件 `components/spectrum.rs`**：2 格宽柱体 + 1 格间隔的镜像均衡器，使用半块 `▀/▄/█` 提供半格精度；
   峰值按宽度线性插值，按强度分三档配色（subtle / accent / playing），暂停时整体弱化；空数据画一条安静基线。
4. **详情页**：宽屏 `封面卡 + 信息列` → 全宽 5 行镜像频谱 → 分隔线 → 居中歌词（当前行强调、±2 行正常、其余淡出）；
   80×24 收成 `信息 6 行 + 频谱 3 行 + 歌词` 单栏。
5. **交互减负**：宽屏浏览曲库时无需切页即可看到当前播放、频谱和歌词；提示行仍保持精简（Normal ≤ 6 条）。

护栏：`tests/ui_design_contract.rs` 新增 `wide_terminals_show_side_pane_with_now_playing_spectrum_and_lyrics`
与 `detail_page_has_a_full_width_mirrored_spectrum_with_gaps`；`spectrum.rs` 自带对称性/插值/空态单测；快照矩阵覆盖 80/120/200。
