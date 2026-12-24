# oh-my-scene/src/mesh/
> L2 | 父级 [场景内核](../AGENTS.md)

- `mod.rs` 编排空间请求、导出网格与草稿查询。
- `terrain.rs` 地形高差、平滑和画笔，保存未修改的原始层。
- `nav.rs` 多边形拓扑编辑、边重建和二进制回读。
- `obstacles.rs` 通过 assets 读取并变换 BRF 碰撞面、胶囊和球，保留缺失来源供复核。
- `route.rs` 共享边、静态碰撞采样与指定入口通行评估。
- `rebuild.rs` 坡度、水深、桥面与阻挡采样，生成地面寻路。

2026-12-25 地形先于贴地，寻路在最终布局上构建与验证。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
