# scene-agent/
> L2 | 父级 [项目规范](../AGENTS.md)

- `Cargo.toml` 独立 Rust 二进制，不引入 Tauri，仅复用上级只读资源库。
- `Cargo.lock` 固定本工具编译依赖。
- `build.rs` 用根目录的 esbuild 在构建期打包离线查看器。
- `README.md` 说明构建、读写边界与验证。
- `SKILL.md` 外部 Agent 的使用契约与请求示例。
- [src/](src/AGENTS.md) 场景解析、空间查询、计划和事务。
- [viewer/](viewer/AGENTS.md) 浏览器只读查看器，无本地服务。
- [tests/](tests/AGENTS.md) 合成文件端到端验证。

2026-12-24 独立工具采用命令行与离线快照，所有写入必须通过确认计划。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
