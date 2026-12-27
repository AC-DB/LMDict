# LMDict

朗文当代英语词典第 6 版英汉双解离线客户端，目标平台为 Windows 和 Android。

## 技术栈

- VS Code
- Svelte 5 + SvelteKit + TypeScript
- Tauri 2
- Rust + rust-analyzer
- pnpm

## 当前状态

阶段 0：项目基线清理完成。

- 已移除 Tauri 模板 Welcome 页面、`greet` 命令和外部 opener 插件。
- Windows 与 Android 构建基线已经验证。
- LD6P 数据格式说明位于 [docs/PACK_FORMAT.md](docs/PACK_FORMAT.md)。
- 词典数据包由外部构建器生成，不提交到本仓库。

## 开发命令

```powershell
pnpm install
pnpm check
pnpm build
pnpm tauri dev
pnpm tauri android dev
```

Rust 检查：

```powershell
cargo fmt --manifest-path .\src-tauri\Cargo.toml --check
cargo test --manifest-path .\src-tauri\Cargo.toml
cargo clippy --manifest-path .\src-tauri\Cargo.toml --all-targets -- -D warnings
```

## 数据约定位

- 基础包 `longman6-base.ldpack` 约 200 MB，未来作为 Tauri Resource 随应用分发。
- 单词发音包和例句音频包不随基础安装包分发，由用户自行下载后通过设置页选择安装。
- 所有 `*.ldpack` 均被 Git 忽略；`src-tauri/resources/.gitkeep` 只负责保留目录。

## 安全边界

应用完全离线运行，不包含下载、遥测、自动更新和外部浏览器能力。后续接入 WebView 词条页时，只允许访问应用自定义的本地协议。

