# scene-agent/src/
> L2 | 父级 [场景工具](../AGENTS.md)

- `main.rs` 参数、JSON 输出、查询与编辑分发。
- `project.rs` 限定 MOD 路径并解析场景清单、道具和植被定义。
- `sco.rs` 有界解码旧入口表、对象、寻路面和地表层，保留原始记录。
- `edit.rs` 基于原始记录号批量规划变更，复读校验并报告差异。
- `store.rs` 版本指纹、加锁、备份、原子替换和受控撤销。
- `preview.rs` 复用 Catalog 查询分件和贴图，把场景打包到本地 HTML。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
