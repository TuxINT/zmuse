# zmuse 0.3（本地曲库重写）

低占用、音质优先的 **本地曲库** Hi-Fi 音乐播放器：一个 Rust 单进程可执行文件，
终端界面（ratatui）+ 音频直出（symphonia 解码 → ALSA S32_LE），没有 mpv、没有 node、不联网。

> 0.1.x（`master`）是网易云/多源在线终端播放器；本分支是全新重写，只做本地曲库播放。
> 在线源、下载、Meting 侧车、ncm-api、Apple Music 等都不在 0.2 范围（见文末“与 0.1.x 的差异”）。

## 功能

- 首次运行 7 步欢迎配置向导（欢迎 → 音乐目录 → 输出设备 → 音量 → 播放偏好 → 外观主题 → 完成），参考 Miyu 欢迎配置界面（全屏主题底色、星点、左图/居中内容、`● ── ◉ ── ○` 进度、`❯` 焦点行、地面输入框），支持中断保存草稿与下次续跑
- 设置页由声明式 schema 驱动：分组、说明、默认值、取值范围/校验、当前值与即时反馈；文本项按 `e` 在线编辑（`Enter` 保存 / `Esc` 取消）
- 递归扫描本地音乐目录（`flac / wav / mp3 / m4a / aac / ogg / oga`），`lofty` 读标签/采样率/位深
- 歌曲 / 专辑 / 艺人 / 收藏 / 队列 / 设置 / 正在播放 七个面板，专辑与艺人可下钻，`Esc` 逐级返回
- 播放队列、收藏、随机播放（一轮不重复）、循环（关 / 全部 / 单曲）、自动下一首
- 同目录 `.lrc` 歌词（自动滚动高亮）、逐包峰值波形、进度/位置（扣除 ALSA 排队延迟）
- 音量、快退/快进（±5 秒）、设置持久化到 `~/.config/zmuse/config.toml`
- 控制 socket + CLI（`zmuse status / play / pause / volume ...`），TUI 与 `zmuse daemon` 同一套状态机
- 主题：`dark` / `light` / `contrast`（高对比）/ `mono`；全部走语义 token，自动按 TrueColor → 256 → 16 → Mono 降级
- 统一 UI 框架（v6 雾青风格）：布局原语（`src/ui/layout.rs`）+ 组件库（`src/ui/components/`，含 `spectrum` 镜像均衡器、`now_pane` 宽屏播放/歌词侧栏）+ 焦点模型（`src/ui/focus.rs`）+ 光标锚定滚动/虚拟化（`src/ui/scroll.rs`），调研借鉴见 [`docs/TUI_RESEARCH.md`](docs/TUI_RESEARCH.md)，新页面只声明结构并复用组件（见 [`docs/UI_FRAMEWORK.md`](docs/UI_FRAMEWORK.md)）
- 常驻播放上下文：窄屏（<120 列）顶部 2 行 deck；宽屏（≥120 列）右侧 42 列「正在播放」侧栏（曲目信息 + 镜像频谱 + 进度 + 控制 + 同步歌词），浏览曲库时也随时可见；详情页自动吸收播放区，每页只有一条进度条
- 播放详情页：Folia 风格沉浸布局（雾青/暖金配色、封面卡、全宽镜像均衡器频谱、居中同步歌词）
- 列表：斑马纹、溢出比例滚动条、选中行 `▎` 与正在播放行 `▶` 双标记；`Esc`/`/`/help 等行为不变
- 播放详情页：Folia 风格信息层次（专辑封面卡、标题/艺人/专辑、音质与收藏标签、波形、带旋钮进度条、歌词），宽屏双栏、窄屏单栏自适应

### 资源占用与音质的设计

| 目标 | 做法 |
|------|------|
| 小占用 | 单进程、单音频线程；不启动 mpv / node / HTTP 服务；解码由 ALSA 阻塞写自然控速 |
| 零空转 | 空闲/暂停时音频线程阻塞在命令通道；TUI 仅在事件到达或播放中（5 帧/秒）重绘 |
| 小缓冲 | 每期 1024 帧、总缓冲 4096 帧；每曲复用一块 SampleBuffer；波形只留 96 个峰值；歌词按需读取；不缓存封面 |
| 线程/堆 | 线程栈 256 KB–1 MB；glibc 单 malloc arena + `malloc_trim`；空闲私有内存约 0.3 MB（PSS ≈ 2 MB、RSS ≈ 4.5 MB、VSZ ≈ 9.5 MB） |
| 音质 | symphonia 原生解 FLAC/ALAC/WAV/AAC/MP3/Vorbis；按曲目采样率与声道数打开 PCM（代码内不重采样） |
| 精度 | 输出固定 S32_LE；音量是 f32 增益，随后只做一次 `f32→i32` 转换和一次钳位 |
| 独占 | `audio_device = "default"` 交给系统转换；设为 `hw:CARD=...,DEV=0` 走独占/位完美 |
| 体积 | `opt-level = "z"` + fat LTO + strip；裁剪依赖默认特性（symphonia 仅带用到的格式/解码器，lofty 关压缩支持，ratatui 仅 crossterm）；二进制约 2.9 MB（含内置解码器） |

## 构建与运行

依赖：Rust ≥ 1.88、`pkg-config`、ALSA 头文件（Arch：`alsa-lib`；Debian/Ubuntu：`libasound2-dev`）。

```bash
cargo build --release          # 产物 target/release/zmuse
./run.sh [音乐目录]            # 源码更新时自动增量构建再启动
./scripts/install.sh           # 推荐：构建 release、幂等安装 ~/.local/bin/zmuse 与桌面入口并自检
./install.sh                   # 开发机快捷安装：装指向本仓库 run.sh 的启动器
cargo test                     # 206 项测试：状态机、键位契约、UI 框架契约、快照矩阵、向导、四档色彩降级、脚本化流程
cargo test --test scripted_flow -- --nocapture   # 打印一段完整会话的真实渲染画面
```

## 操作

所有按键只有一份来源：`src/interaction/keymap.rs` 的键位表。
运行后按 `?` 打开的帮助面板和底部提示行都从这张表自动生成，不会出现“提示和实际行为不一致”。

统一导航语汇（所有面板一致）：

- `j/k` 或 `↑/↓` 移动，`PgUp/PgDn` 翻页，`g/G`（`Home/End`）首尾；鼠标滚轮与 `↑/↓` 同义；列表采用光标锚定 + 3 行 scrolloff 边距 + 视口虚拟化（只渲染可见行）
- `Enter` 确认，`Esc` 返回（先清过滤，再回上一级），`Tab/Shift-Tab` 或 `1–7` 切面板
- `/` 进入搜索模式（列表实时过滤；搜索框里 `q`、空格、`n` 等都是文字，不会触发快捷键）
- `Space` 播放/暂停，`n/p` 切歌，`←/→` 快退/快进 5 秒（设置页里改为调整设置项）
- `-/+` 音量，`z` 随机，`r` 循环，`f` 收藏，`a` 入队，队列页 `d` 移出 / `c` 清空
- 设置页：`←/→` 或 `Enter` 调整/切换，文本项（音乐目录、输出设备）按 `e` 进入编辑，`Enter` 保存、`Esc` 取消、`Ctrl-u` 清空
- `?` 帮助，`q` 退出；`Ctrl-c` 在任意模式立即退出

任何没有绑定的键都会在顶部显示“无绑定 + 当前可用提示”，不会静默吞键。

## 控制正在运行的 zmuse

TUI 或 `zmuse daemon` 运行时监听 `~/.config/zmuse/control.sock`（一行请求 → 一行 JSON）：

```bash
zmuse status                 # 播放状态、当前曲目、队列位置、音量、随机/循环
zmuse list [关键词]          # 列出曲库（n 为 1 起的曲库序号，可直接给 play）
zmuse search 周杰伦
zmuse queue                  # 队列内容与当前位置
zmuse play 2                 # 播放曲库第 2 首；play 周杰伦 按名称匹配；play 不带参数继续/从头播当前
zmuse pause | resume | toggle | stop | next | prev
zmuse seek +5 | -5           # 相对跳转（秒）
zmuse volume 65              # 0–100
zmuse shuffle on|off
zmuse repeat off|all|one
zmuse quit
```

## 界面框架（src/ui/）

```
theme.rs        语义化 token（颜色、间距、度量、焦点环）与四套主题 × 四档色彩降级
layout.rs       布局原语：shell / vstack / hstack / centered / modal / detail / breakpoints
scroll.rs       光标锚定滚动模型：Viewport、window_with_scrolloff（虚拟化视口）
focus.rs        全局焦点模型：每个 Mode 唯一焦点目标，焦点环由组件统一绘制
components/     组件库：panel、list（虚拟化）、table、nav、input、dialog、progress、status_bar、empty、artwork
views/          页面（tracks / collections / queue / settings / now_playing），只声明结构 + 组合组件
render.rs       帧编排：顶部品牌/标签栏 + 主内容 + 3 行底部播放栏，答案全部来自 keymap/theme
```

规则：`src/ui/theme.rs` 之外不出现字面量颜色；视图用 `layout` 和组件，不手写列表窗口或坐标；新增页面默认复用组件与焦点环。

## 配置

详见 [`docs/CONFIG.md`](docs/CONFIG.md)；插件设置扩展点见 [`docs/PLUGINS.md`](docs/PLUGINS.md)（仅规划，尚未实现插件运行时）。
首次运行（没有 `config.toml`）会自动进入欢迎配置向导；完成后写入 `onboarding.json`，中断退出会保存草稿并在下次续跑。

配置在 `~/.config/zmuse/config.toml`（平铺，兼容旧版）：

```toml
music_dir = "/home/you/Music"
volume = 70
shuffle = false
repeat = "off"        # "off" | "all" | "one"
theme = "dark"        # "dark" | "light" | "contrast" | "mono"
audio_device = "default"  # 或 "hw:CARD=DAC,DEV=0" 独占
```

命令行传入的音乐目录只对本次运行生效，不会写回配置。

## 代码结构

```
src/
  main.rs         入口（调用 zmuse::app::run）
  lib.rs          库导出，供 tests/ 集成测试使用
  app.rs          CLI 分发、TUI/daemon 初始化、引擎主循环（tick 200ms，仅播放时重绘）
  engine.rs       LoopEvent → keymap/update → 执行 Effect；控制命令处理
  control/        Unix socket 服务端 + CLI 客户端 + JSON 回复 + 命令解析
  interaction/    交互层（无 IO、可脱离终端测试）
    key.rs        终端键 → 稳定 Key 枚举（未知键也保留）
    action.rs     语义 Action 与副作用 Effect（互相解耦）
    keymap.rs     ★ 唯一键位表：resolve / 有效绑定 / 提示行 / 帮助面板全部由此生成
    state.rs      纯数据 AppState 与派生视图（过滤、专辑/艺人聚合、选择项、向导/编辑态）
    onboarding.rs 首次运行欢迎配置向导（7 步、校验、草稿、完成/中断 Effect）
    update.rs     ★ 纯函数 update(state, action) -> Vec<Effect>（播放/队列/设置/搜索/控制/编辑）
  settings_schema.rs  声明式设置 schema 与注册表（分组/说明/默认/校验/回调；插件扩展点）
  library/        递归扫描、lofty 标签、LRC 解析
  player/         symphonia 解码 + ALSA S32_LE 输出线程；DSP 纯函数（增益/转换/峰值/seek 钳位）
  storage/        config.toml / favorites.json 读写（*_from(dir) 便于测试）
  domain/         Track / Lyrics / Repeat 等基础类型
  ui/             theme 调色板、tui 终端进出、help（由键位表渲染）、render（纯绘制）
tests/
  common/         5 首歌的合成曲库 + 通过真实 keymap/update/render 的按键与截屏助手
  keymap_contract.rs  键 × 模式 × 面板全矩阵、动作全覆盖、绑定行==resolve 结果、提示/帮助自动生成
  scripted_flow.rs    脚本化完整会话（打开→搜索→入队→播放→帮助→正在播放→设置→退出）并打印真实画面
```

## 与 0.1.x 的差异（有意放弃的能力）

- 在线源（网易云 / QQ / 酷狗 / 咪咕 / YouTube / SoundCloud / Audius / Apple Music 等）、聚合与多源优先级
- 下载与批量下载、`ncm-api` 与 `meting` Node 侧车、`yt-dlp`、代理配置、均衡器/频谱子进程
- `zmuse config` / `zmuse source` 子命令（0.2 配置改为直接编辑 `config.toml`）
- 原有的 `scripts/play-e2e.sh`（依赖 mpv 与 tmux）、一键静态安装脚本 `install-static.sh`、`setup.sh`
- 播放时对 `mpv` 的音质参数/代理透传；0.2 由内置解码 + ALSA 直出替代

保留并强化：本地曲库浏览/搜索/收藏、播放队列与自动下一首、歌词、设置持久化、控制 socket/CLI、
`zmusic → zmuse` 的包替换关系、PKGBUILD 与 nfpm/CI 打包链路（依赖改为 `alsa-lib` / `libasound2`）。

## 许可

[GPL-3.0](LICENSE)
