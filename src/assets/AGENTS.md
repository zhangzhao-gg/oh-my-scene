# src/assets/
> L2 | 父级 [场景内核](../AGENTS.md)

- `mod.rs` 组合资源索引，解析首选材质、几何、碰撞体和贴图；独立预览通过 standalone 入口加载本体。
- `project.rs` 读取 module.ini，与场景定义共用本体目录发现，确定本体与 MOD 的加载顺序和 DDS 路径；standalone 按文件名顺序索引 CommonRes、DDS，无需 MOD 定义。
- `models.rs` 从物品表查场景模型，按包匹配同名主体与数字分件。
- `textures.rs` 关联贴图定义、DDS 文件和序列首帧，显式验证时列出缺失引用与序列缺帧。
- `evidence.rs` 复用资源加载顺序和 module.ini 容错解码，按原始文件字节计算验证指纹并报告缺失输入；仅显式验证读取全部资源。
- `tests.rs` 以临时 MOD 与本体资源覆盖加载顺序、分件、物品、DDS 覆盖与序列缺帧。
- [brf/](brf/AGENTS.md) 读取静态网格、材质、贴图与物理碰撞体。
- [dds/](dds/AGENTS.md) 有界解码地表与模型纹理。

2026-12-25 从 OpenBRF Studio 的 ba8a062 提取场景读取所用的代码，保持资源顺序与首帧语义。此模块不提供游戏文件写入。

2027-01-01 models.rs 同时提供物品表原始编号与默认模型，供 Project 和预览共用。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
