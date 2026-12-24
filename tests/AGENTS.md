# scene-agent/tests/
> L2 | 父级 [场景工具](../AGENTS.md)

- `cli.rs` 合成独立 MOD、双层 BRF 和 SCO，验证地形增量、取点、水深、模型面采样、批量落点、中文地名与过期编号、预览编号映射、离线请求复用、令牌隔离、计划、确认、撤销和异常输入。
- `viewer.test.js` 用 Node 与 Three.js 检查对角线选面、岸线裁剪、分层寻路与缺失地面，无需 WebGL 设备。

2026-12-24 使用临时 SCO 构造已知高度与涂层，验证落点和查看器共用的采样数据。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
