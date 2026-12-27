# LMDict

朗文当代英语词典第 6 版英汉双解离线客户端，支持 Windows 和 Android。

## 下载与安装

发布文件位于 [GitHub Releases](https://github.com/AC-DB/LMDict/releases/latest)。

| 文件 | 平台 | 说明 |
|---|---|---|
| `LMDict_0.1.0_x64-setup.exe` | Windows x64 | 推荐，普通用户安装包 |
| `LMDict_0.1.0_x64_en-US.msi` | Windows x64 | MSI 安装包 |
| `app-universal-release.apk` | Android | 当前仅支持 `arm64-v8a` 手机 |
| `longman6-audio-word.ldpack` | Windows / Android | 可选单词发音包 |
| `longman6-audio-example.ldpack` | Windows / Android | 可选例句音频包 |

基础词典包 `longman6-base.ldpack` 已内置在应用里，不需要单独下载。

Windows：

1. 下载并运行 `LMDict_0.1.1_x64-setup.exe`。
2. 启动后即可离线查词和查看图片。
3. 当前安装包未购买代码签名证书，SmartScreen 可能显示“未知发布者”。

Android：

1. 下载 `app-universal-release.apk`。
2. 允许当前文件管理器或浏览器安装未知来源应用，然后安装 APK。
3. 当前 Release APK 只包含 `arm64-v8a` 原生库。

## 可选音频包

音频包不随安装程序分发，应用内也不提供下载功能。需要发音时：

1. 从 GitHub Releases 下载对应的 `.ldpack` 文件。
   - 单词发音：`longman6-audio-word.ldpack`
   - 例句音频：`longman6-audio-example.ldpack`
2. 把文件放到电脑任意目录，或手机的“下载”目录。
3. 打开应用右上角“资源”，选择对应的“选择文件安装”。
4. 通过系统文件选择器选中 `.ldpack` 文件，等待进度完成。
5. 安装后词条中的发音按钮会直接播放本地音频。

安装时会校验文件大小、SHA-256、词典版本和资源数量。删除音频包只会删除应用私有目录中的副本，不会删除用户下载的原始文件。

## 当前状态

`v0.1.0` 已完成 Windows 和 Android Release 验证。

已实现：

- 本机离线英汉查询，支持精确词头、短语和前缀联想。
- 使用系统 WebView 显示词典原始 HTML、中文释义、例句和图片。
- 内置 `longman6-base.ldpack`，包含 74,353 个词条及基础资源。
- 单词发音包和例句音频包通过系统文件选择器安装。
- 设置页可查看安装状态、覆盖安装或删除音频包。
- Android 页面适配状态栏、手势导航栏、横屏挖孔和底部提示的安全区。
- 英文查询和本地资源读取不依赖网络。

暂不包含：

- 中文反查、全文搜索和跨词典导入。
- 应用内下载音频包、自动更新和远程遥测。
- 账号系统或跨设备同步。
- 多架构 Android Release APK；当前产物仅包含 `arm64-v8a`。

### v0.1.1 更新

- 补充 MIT 开源许可证。
- 更换全新的 LMdict 桌面和 Android 图标。
- 精确查询和前缀查询合并为一次二分搜索，本机基准耗时降低约 55%～70%。
- Android 首次复制基础包改用 1 MiB 缓冲区，并增加完整性检查。
- 搜索防抖由 90 ms 调整为 60 ms。

## 数据与卸载行为

基础包随应用发布：

- Windows：安装目录中的 `longman6-base.ldpack`。
- Android：首次启动时复制到应用私有目录的 `packs/longman6-base.ldpack`。

用户安装的音频包保存在应用私有目录：

```text
Windows: %LOCALAPPDATA%\com.a-bcd.lmdict\packs
Android: 应用私有数据目录/packs
```

Windows 使用 NSIS 安装包卸载时，会出现可选的 `Delete the application data` 复选框，默认不勾选，因此音频包会保留。MSI 卸载同样不会移除 `%LOCALAPPDATA%\com.a-bcd.lmdict\packs`。

Android 卸载应用时，系统会删除应用私有目录中的音频包；手机“下载”目录中的原始 `.ldpack` 文件仍会保留。

数据包大小：

- `longman6-base.ldpack`：199,786,174 字节，内置。
- `longman6-audio-word.ldpack`：376,904,102 字节。
- `longman6-audio-example.ldpack`：975,416,877 字节。

## 权限与安全边界

- 词典外部链接已转换为 `data-external-href`，不会触发网页导航。
- `javascript:` 链接会转换为阻断属性。
- 主窗口只开放 `core:default` 能力，前端没有任意文件系统或 shell 权限。
- Android Release 权限只有 `INTERNET` 和 Android 自动生成的内部签名权限；没有存储、媒体、位置、相机或 `ACCESS_LOCAL_NETWORK` 权限。
- 应用当前没有发起网络请求的功能，保留 `INTERNET` 权限是明确的发布要求。
- 发布包使用独立的 Android 签名密钥；密钥库和 `keystore.properties` 均不进入 Git 仓库。

## 技术栈

- Svelte 5 + SvelteKit + TypeScript
- Tauri 2
- Rust + rust-analyzer
- pnpm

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

- `nsis/LMDict_0.1.1_x64-setup.exe`
- `msi/LMDict_0.1.1_x64_en-US.msi`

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

## 校验文件

GitHub Release 附带：

- `release_manifest.json`：数据包名称、大小和 SHA-256。
- `SHA256SUMS.txt`：安装包、APK 和音频包的 SHA-256。

## 数据格式

LD6P 数据格式见 [docs/PACK_FORMAT.md](docs/PACK_FORMAT.md)。转换器与数据构建说明位于总入口项目的 `projects/longman-dictionary/` 目录。

## 应用图标

- 原始图标：app-icon.png
- Android 自适应背景：android-bg.png
- 生成清单：app-icon-manifest.json

需要重新生成桌面和 Android 图标时运行：

    pnpm tauri icon .\app-icon-manifest.json

## 许可证

本仓库源代码采用 MIT License，见 [LICENSE](LICENSE)。

词典正文、图片、音频及原始 LD6P 数据包来自第三方词典资料，不属于源代码 MIT 许可证的授权范围；使用或分发数据包时应遵守相应权利人的许可和适用法律。
