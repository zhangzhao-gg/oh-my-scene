# oh-my-scene/tests/
> L2 | 父级 [场景工具](../AGENTS.md)

- [workbench/](workbench/AGENTS.md) 草稿、地形、寻路与并发写入的隔离回归。
- `cli.rs` 合成独立 MOD、双层 BRF 和 SCO，验证地形增量、取点、水深、模型面采样、批量落点、中文地名与过期编号、预览编号映射、离线请求复用、令牌隔离、计划、确认、旧版备份撤销和异常输入。
- `viewer.test.js` 用 Node 与 Three.js 检查对角线选面、岸线裁剪、分层寻路、自然层摘要、缺失地面、双入口提示词一致性与实时场景数据边界，无需 WebGL 设备。

2026-12-24 使用临时 SCO 构造已知高度与涂层，验证落点和查看器共用的采样数据。

2026-12-26 cli.rs 检查异尺寸地形的叠加和写入隔离，viewer.test.js 验证截图 XY 与多层导航面查询。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
