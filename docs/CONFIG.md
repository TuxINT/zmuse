# zmuse 配置指南

配置文件：`~/.config/zmuse/config.toml`（平铺 TOML，保持与 0.2.0 及更早版本兼容）。

- 首次运行（没有 `config.toml`）会进入 7 步「首次配置」向导：欢迎 → 音乐目录 → 输出设备 → 音量 → 播放偏好 → 外观主题 → 完成。
- 向导完成后写入 `config.toml` 并创建 `onboarding.json`（`{"completed": true}`）；之后不再出现。
- 中途退出（欢迎页 `Esc` 或任意步骤 `Ctrl-c`）会保存当前草稿并写入 `onboarding.json` 的 `completed: false`；下次启动自动重新进入向导并沿用草稿值。
- 已有 `config.toml` 但没有 `onboarding.json` 的老用户视为已配置，不会强制弹出向导。
- 命令行传入的音乐目录仍只对本次运行生效，不写回 `config.toml`。

## 设置项（声明式 schema）

设置页（按 `6`）由 `src/settings_schema.rs` 的 `SettingsRegistry` 驱动：每项都带分组、名称、说明、默认值、取值范围/校验与当前值；底部显示选中项说明、默认值与输入方式。修改后立即保存并反馈。

| 分组 | 字段 | 配置键 | 默认 | 取值 / 校验 | 修改方式 |
|---|---|---|---|---|---|
| 曲库 | 音乐目录 | `music_dir` | `~/Music` | 非空；`~` 可展开；目录必须存在 | 设置页 `e` 进入文本编辑；`Enter` 保存、`Esc` 取消、`Ctrl-u` 清空 |
| 音频 | 音量 | `volume` | `70%` | 整数 0–100，步进 5（f32 高精度增益，转换前应用） | `←/→` 调整，`Enter` +5 |
| 音频 | 输出设备 | `audio_device` | `default` | 非空、≤64 字符、仅 `A-Za-z0-9 : _ - , = .` | 设置页 `e` 文本编辑；`default` 走系统（PipeWire/Pulse），`hw:CARD=...,DEV=0` 为独占 |
| 播放 | 随机播放 | `shuffle` | 关 | 开 / 关；一轮内不重复 | `Enter` 切换，`←` 关 / `→` 开 |
| 播放 | 循环模式 | `repeat` | `off` | `off` / `all` / `one`（关 / 全部循环 / 单曲循环） | `←/→` 或 `Enter` 循环切换 |
| 外观 | 主题 | `theme` | `dark` | `dark` / `light` / `contrast` / `mono` | `←/→` 或 `Enter` 循环切换 |

配置文件示例：

```toml
music_dir = "/home/you/Music"
volume = 70
shuffle = false
repeat = "off"
theme = "dark"
audio_device = "default"
```

主题与色彩：`dark` / `light` 使用 `src/ui/theme.rs` 的语义色令牌，并按终端能力降级
TrueColor → 256 色 → 16 色 → Mono；`mono` 只用 BOLD/DIM/REVERSED，不设置任何前景或背景色。
对比度约束（正文/弱化 ≥ 4.5:1，边框 ≥ 3:1）由 `theme.rs` 的测试校验。

## 首次配置存储与兼容

- `config.toml`：保持 0.2.0 起的 6 个平铺字段，旧文件可直接读取；新向导不会新增/破坏字段。
- `onboarding.json`：仅保存 `{"completed": bool}`，用于判断首次运行 / 中断续跑 / 已完成；损坏或缺失时按「已有配置=已引导」处理。
- `favorites.json`：收藏的曲目路径集合，由界面 `f` 键维护。
- 迁移/回滚：删除 `onboarding.json` 后，已有 `config.toml` 不会触发向导；若要重新体验向导，删除
  `config.toml`（或把 `onboarding.json` 改为 `{"completed": false}`）。

## 未来插件

设置项已组织为声明式 schema/注册表（`SettingField` / `SettingsRegistry`），UI 与 `update`
只消费 schema；插件设置行可通过 `SettingsRegistry::with_plugin_fields` 追加，无需改导航/更新代码。
本次只预留该扩展点，插件加载运行时尚未实现——详见 [`PLUGINS.md`](PLUGINS.md)。

## 控制 socket

路径：`~/.config/zmuse/control.sock`（TUI 与 `zmuse daemon` 都会监听；首次运行未完成向导时 daemon 会提示先运行 `zmuse` 完成配置）。

协议：一行请求 `VERB [arg]` → 一行 JSON 回复；命令清单见 `zmuse help`：

```
zmuse status | list [词] | search <词> | queue
zmuse play [序号|关键词] | pause | resume | toggle | stop | next | prev
zmuse seek <±秒> | volume <0-100> | shuffle on|off | repeat off|all|one | quit
```

只读命令（`status/list/search/queue`）直接由当前状态回答；其余命令与键盘操作走同一个 `update` 状态机。
