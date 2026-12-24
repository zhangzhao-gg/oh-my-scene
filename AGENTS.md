# oh-my-scene/
> L2 | 父级 [项目规范](../AGENTS.md)

- `Cargo.toml` 独立 Rust 二进制，Tauri 2 桌面和可裁剪 CLI，复用上级只读资源库。
- `Cargo.lock` 固定本工具编译依赖。
- `tauri.conf.json` 独立窗口、资源边界、应用标识和打包配置。
- [icons/](icons/AGENTS.md) 同系列桌面图标。
- `build.rs` 用根目录的 esbuild 在构建期打包离线查看器。
- `README.md` 说明构建、读写边界与验证。
- `SKILL.md` 桌面与 CLI 共享的 Agent 使用契约与请求示例。
- [src/](src/AGENTS.md) 多草稿、场景创建和克隆、寻路拓扑、地形、水深与碰撞面采样、空间检查、计划和事务。
- [viewer/](viewer/AGENTS.md) 多标签桌面验收、受控应用与只读离线快照，支持漫游、对照和复制落点，无本地服务。
- [tests/](tests/AGENTS.md) Rust 合成文件端到端验证与 Node 离线三角网取点测试。

2026-12-25 地形、寻路、碰撞和对象共用版本化草稿。创建与克隆单独确认。

2026-12-24 主窗口恢复多个草稿，CLI 以标签 ID 和版本保存。用户在窗口确认后应用。

2026-12-24 启动页与场景内复制同一份通用提示词，`current` 单独读取活跃窗口。截图和离线快照不携带程序路径。

2026-12-24 独立打包 Tauri，复用视口与快照。原始 PNG 可交给 CLI 定位。

2026-12-24 只读窗口默认聚焦结果，Agent 共用地表查询、落点和风险报告。写入仍须确认。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
