# src/assets/dds/
> L2 | 父级 [只读资源](../AGENTS.md)

- `mod.rs` 解析压缩格式，统一输出宽高和 RGBA8 数据。
- `surface.rs` 检查 DDS 文件边界，按需选择 mip 层并逐行解码。
- `raw.rs` 解码通道掩码和半精度双通道纹理。
- `jpeg.rs` 校验使用 DDS 后缀的 JPEG 并将其解码为 RGBA8。

2026-12-25 场景预览单独维护缩略纹理解码。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
