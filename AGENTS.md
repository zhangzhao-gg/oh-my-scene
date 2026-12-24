# scene-agent/
> L2 | 父级 [项目规范](../AGENTS.md)

- `Cargo.toml` 独立 Rust 二进制，不引入 Tauri，仅复用上级只读资源库。
- `Cargo.lock` 固定本工具编译依赖。
- `build.rs` 用根目录的 esbuild 在构建期打包离线查看器。
- `README.md` 说明构建、读写边界与验证。
- `SKILL.md` 外部 Agent 的使用契约与请求示例。
- [src/](src/AGENTS.md) 场景解析、地形、水深与模型面采样、空间检查、计划和事务。
- [viewer/](viewer/AGENTS.md) 浏览器只读查看器，支持漫游、对照和复制落点，无本地服务。
- [tests/](tests/AGENTS.md) Rust 合成文件端到端验证与 Node 离线三角网取点测试。

2026-12-24 只读页面默认聚焦结果，Agent 共用地表查询、落点和风险报告。写入仍须确认。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
