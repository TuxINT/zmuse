# 插件扩展点（规划，尚未实现插件运行时）

本次改动只做**设置层的声明式扩展点**，没有实现插件加载、沙箱、权限模型或第三方 API。
下面是给未来插件留出的稳定边界。

## 已有扩展点：声明式设置 schema

`src/settings_schema.rs`：

- `SettingField`：一行设置的完整描述
  - `id`（稳定标识，如 `plugin.demo.flag`）、`group`、`label`、`description`
  - `default_text`、`kind`（`Directory / Text / Integer{min,max,step} / Toggle / Choice`）
  - 回调：`value(&Settings)->String`、`adjust(&mut Settings, delta)->Result<String,String>`、
    `set_text: Option<fn(&mut Settings,&str)->Result<String,String>>`
  - `plugin: bool`：区分内建与插件贡献的行
- `SettingsRegistry`：有序设置行注册表；`SettingsRegistry::builtin()` 含 6 个内建项；
  `with_plugin_fields(Vec<SettingField>)` 追加插件行，`find(id)` / `get(index)` 查询。

**为什么不需要改 UI/update**：
- `src/interaction/update.rs` 的 `adjust_setting`、`begin_setting_edit`、`commit_setting_edit`
  都只通过 `state.settings_registry` 取字段并调用 `value/adjust/set_text`；
- `src/ui/render.rs` 的设置页与 `src/ui/onboarding.rs` 的向导同样按 schema 遍历字段，
  分组标签、说明、默认值、取值范围提示、插件徽标全部来自 `SettingField`；
- 新设置行的校验/错误信息由字段回调返回，`update` 统一转成状态栏反馈，不做 I/O。

**测试证据**：`tests/settings_edit.rs::plugin_fields_register_into_schema_without_ui_or_update_changes`
注册了一个 `plugin: true` 的示例字段，设置页直接渲染其标签/说明/插件徽标，`Enter/→`
经 schema 回调生效，且未改任何 UI/update 分支。

## 现状边界（明确不做）

- 不加载 `.so`/脚本/子进程插件，不提供插件 registry 目录扫描；
- 不提供权限/沙箱/签名校验；
- 不暴露网络或播放控制 API 给第三方；
- 插件设置行的持久化存储：内建字段直接读写 `Settings`（`config.toml` 平铺字段）。
  未来插件字段应使用带命名空间的独立存储（例如 `~/.config/zmuse/plugins/<id>/settings.toml`），
  在插件设置行的 `value/adjust/set_text` 回调中读写自己的 store，不要往 `Settings` 里堆字段。

## 未来接入步骤（规划）

1. 插件清单与加载器（独立模块）：发现插件 → 校验 manifest → 在启动早期注册
   `SettingField`（`with_plugin_fields`）与事件钩子；
2. 插件设置存储隔离（每插件独立文件/命名空间）；
3. 权限声明与用户确认（首次加载时展示）；
4. UI 设置页已经能显示 `插件` 徽标与分组；无需为每个插件改渲染代码。
