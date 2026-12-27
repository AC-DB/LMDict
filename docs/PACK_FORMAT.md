# LD6P Pack Format v1

全部整数使用 little-endian。LD6P 是固定的朗文离线数据格式，不提供通用字典导入能力。

## 文件头

前缀为 20 字节，struct 为 `<4sIIII>`：

| 字段 | 类型 | 值 |
|---|---|---|
| magic | 4 bytes | `LD6P` |
| version | u32 | 1 |
| manifest_length | u32 | JSON 实际长度 |
| manifest_slot_size | u32 | 65536 |
| reserved | u32 | 0 |

随后是 manifest JSON，剩余空间以空格补满 64 KiB。数据 section 从下一个 8 字节对齐位置开始。Manifest 的 `sections` 保存每个 section 的文件绝对偏移和长度。

## 基础 Pack sections

| Section | 内容 |
|---|---|
| `word_index` | 排序词头索引 |
| `entry_directory` | entry_id 到 HTML 块位置的映射 |
| `html_block_directory` | HTML 压缩块目录 |
| `html_blocks_zstd` | 连续 zstd frames |
| `resource_index` | 图片、字体、CSS/JS 的路径索引 |
| `resource_blobs` | 原始资源字节 |

音频 Pack 只包含 `resource_index` 与 `resource_blobs`。

## 索引通用头

Word index 与 Resource index 共用 16 字节头 `<4sIII>`：

- magic：`WIDX` 或 `RIDX`
- version：1
- count：记录数
- data_start：记录区相对 section 起点的偏移

紧接着是 count + 1 个 u32，表示每条记录相对记录区起点的偏移。

## Word record

`<HHI>`：

- normalized UTF-8 长度 u16
- original UTF-8 长度 u16
- entry_id u32
- normalized bytes
- original bytes

记录按 normalized 字典序、original 大小写折叠序、entry_id 排序。前缀查询先二分到第一个不小于 normalized 查询的位置，再顺序扫描。

## Entry directory

每条记录固定 16 字节 `<IIII>`：

- block_id
- offset_in_decompressed_block
- byte_length
- flags（当前为 0）

## HTML block directory

每条记录固定 16 字节 `<QII>`：

- compressed_offset，相对 `html_blocks_zstd` 起点
- compressed_length
- uncompressed_length

Rust 端按 block_id 读取单个 zstd frame，只解压这个词条所在的块，并使用 LRU 缓存。

## Resource record

`<IIQQ>`：

- path UTF-8 长度
- mime UTF-8/ASCII 长度
- resource_blobs 内偏移 u64
- 字节长度 u64
- path bytes
- mime bytes

路径统一为小写、正斜杠、无前导斜杠，例如：

- `img/abacus.jpg`
- `hwd/ame/0/ld5_000.mp3`
- `exa/ame/1/p032-000414549.mp3`

## HTML URL 约定

构建时把本地链接改写为：

- `https://dict.localhost/resource/<path>`
- `https://dict.localhost/audio/<path>`
- `https://dict.localhost/entry?word=<encoded>#<anchor>`

外部 http/https/mailto 等 href 改为 `data-external-href`，不再自动导航。WebView 的 CSP 只允许本地 `dict.localhost` 协议。

