# LMDict

朗文当代英语词典第 6 版英汉双解离线客户端，支持 Windows 和 Android。

## 技术栈

- VS Code
- Svelte 5 + SvelteKit + TypeScript
- Tauri 2
- Rust + rust-analyzer
- pnpm

## 当前状态

`v0.1.0` 已完成 Windows 与 Android Release 验证。

已实现：

- 本机离线英汉查询，支持精确词头、短语和前缀联想。
- 使用系统 WebView 显示词典原始 HTML、中文释义、例句和图片。
- 内置基础包 `longman6-base.ldpack`，包含 74,353 个词条及基础资源。
- 可选单词发音包和例句音频包，通过系统文件选择器安装。
- 安装音频包时校验文件大小、SHA-256、词典版本和资源数量。
- 设置页可查看安装状态、覆盖安装或删除音频包。
- 音频包安装与删除不会修改用户下载的原始文件。
- 英文查询和本地资源读取不依赖网络。

暂不包含：

- 中文反查、全文搜索和跨词典导入。
- 应用内下载音频包、自动更新和远程遥测。
- iCloud、账号系统或跨设备同步。
- 多架构 Release APK；当前产物仅包含 `arm64-v8a`。

## 数据与存储

基础包随应用发布：

- Windows：安装目录中的 `longman6-base.ldpack`。
- Android：首次启动时复制到应用私有目录的 `packs/longman6-base.ldpack`。

用户安装的音频包保存在应用私有目录：

```text
Windows: %LOCALAPPDATA%\com.a-bcd.lmdict\packs
Android: 应用私有数据目录/packs
```

Windows 使用 NSIS 安装包卸载时，会出现可选的 `Delete the application data` 复选框，默认不勾选，因此音频包会保留。MSI 卸载同样不会移除 `%LOCALAPPDATA%\com.a-bcd.lmdict\packs`。Android 卸载应用时，系统会删除应用私有目录中的音频包；手机下载目录里的原始 `.ldpack` 文件仍会保留。

## 音频包

应用不内置下载功能。用户需要从发布页自行下载音频包，再在“资源”设置中选择安装：

- `longman6-audio-word.ldpack`：单词发音，376,904,102 字节。
- `longman6-audio-example.ldpack`：例句音频，975,416,877 字节。

安装会复制到应用自己的 `packs` 目录，并在复制过程中计算 SHA-256。安装完成后，应用会再次检查包类型、词典版本和资源数量。删除操作只删除应用私有副本。

## 安全边界

- 词典外部链接已转换为 `data-external-href`，不会触发网页导航。
- `javascript:` 链接会转换为阻断属性。
- 主窗口只开放 `core:default` 能力，前端没有任意文件系统或 shell 权限。
- Android Release 权限只有 `INTERNET` 和 Android 自动生成的内部签名权限；没有存储、媒体、位置、相机或 `ACCESS_LOCAL_NETWORK` 权限。
- 应用当前没有发起网络请求的功能，保留 `INTERNET` 权限是明确的发布要求。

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

## Release 构建

基础包必须存在于 `src-tauri/resources/longman6-base.ldpack`，该文件不提交到 Git。

Windows：

```powershell
pnpm tauri build
```

产物位于 `src-tauri/target/release/bundle/`：

- `nsis/LMDict_0.1.0_x64-setup.exe`
- `msi/LMDict_0.1.0_x64_en-US.msi`

Android：

发布签名配置保存在本地 `src-tauri/gen/android/keystore.properties`，该文件已被 `.gitignore` 排除。密钥库本身应保存在仓库外。

```powershell
pnpm tauri android build --apk --target aarch64
```

产物位于：

```text
src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
```

当前产物只有 `arm64-v8a` 原生库。需要支持其他手机架构时，重新使用对应 `--target` 构建。

## 数据格式

LD6P 数据格式见 [docs/PACK_FORMAT.md](docs/PACK_FORMAT.md)。转换器与数据构建说明位于总入口项目的 `projects/longman-dictionary/` 目录。
