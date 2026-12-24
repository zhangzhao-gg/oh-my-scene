# tools/
> L2 | 父级 [协作规范](../AGENTS.md)

- `build.rs` Cargo 构建入口，跟踪前端输入，生成静态资源后按特性运行 Tauri。
- `bundle.mjs` 通过本地 esbuild 打包离线查看器和桌面入口，附带 Three.js 许可。

2026-12-25 采用本仓库的 npm 锁文件，所有路径以项目根目录为基准。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
