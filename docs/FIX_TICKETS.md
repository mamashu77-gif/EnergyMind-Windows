# 修复工单（第 1 批）

给 ZCode 执行。项目没有 git，请严格按工单改，不要顺手重构，不要动未列出的文件。

## T1 · 加单实例保护（P0，启动类）

**现象（已实测复现 3 次）**

```
Failed to setup app: runtime error: failed to create webview:
WebView2 error: WindowsError(Error { code: HRESULT(0x800700AA),
message: "请求的资源在使用中。" })
```

第二次启动必然 panic，原因是多个实例共用 `%LOCALAPPDATA%\com.energymind.desktop\EBWebView`。

**改动 1：`src-tauri/Cargo.toml`**

在第 23 行 `tauri-plugin-dialog = "2"` 之后新增一行：

```toml
tauri-plugin-single-instance = "2"
```

**改动 2：`src-tauri/src/lib.rs`**

在第 20 行 `use tauri::AppHandle;` 改为：

```rust
use tauri::{AppHandle, Manager};
```

在 `tauri::Builder::default()` 之后、`tauri_plugin_opener` 之前插入：

```rust
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
```

**不要动**：7 个 command 的注册顺序、其他 plugin、`open_file` 实现。

**验收**
1. `cargo check` 0 error；
2. `npm run tauri dev` 启动，窗口正常；
3. 应用已在运行时，再双击 `src-tauri\target\debug\EnergyMind-win.exe`：第二个进程立即退出，第一个窗口弹到前台，不再出现 0x800700AA。

---

## T2 · 修正 files 工具路由（P0，功能类）

**现象**：`files_write_file`、`files_edit_file` 已实现，但被路由到 `organize::execute`，模型一调就返回“未知工具”。

**改动：`src-tauri/src/skills.rs` 第 357-362 行**

现状：

```rust
    } else if name.starts_with("files_") {
        if name == "files_list_directory" || name == "files_read_file" {
            files::execute(name, args)
        } else {
            organize::execute(name, args)
        }
```

替换为：

```rust
    } else if name.starts_with("files_") {
        if name == "files_preview_organize" || name == "files_apply_organize" {
            organize::execute(name, args)
        } else {
            files::execute(name, args)
        }
```

**不要动**：`files.rs` 和 `organize.rs` 内部实现、工具定义列表、其他前缀分支。

**验收**
1. `cargo check` 0 error；
2. `files_write_file` / `files_edit_file` 不再返回“未知工具”（可在配置 Key 后由模型实际调用验证）。

---

## 执行约束

- 不要运行 `npm run build`、`tauri build`（会写 `dist`）。
- 不要修改 `App.tsx`、`App.css`、`SettingsModal.tsx`、`tauri.conf.json`。
- 本批只做 T1、T2；MCP 初始化、guard 名单、动态技能放到下一批。
- 改完请把 `cargo check` 输出贴回来。
