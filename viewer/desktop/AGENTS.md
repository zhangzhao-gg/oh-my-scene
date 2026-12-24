# oh-my-scene/viewer/desktop/
> L2 | 父级 [场景视口](../AGENTS.md)

- `start.html` 仅桌面版使用的场景选择和载入层。
- `start.css` 启动页、搜索列表及窗口工具栏的布局。
- `boot.js` 通过 Tauri 请求已选目录或命令行快照，复用主视口，将 PNG 与剔除原始请求的定位数据交给 Rust 保存。
- `shot.js` 把选点坐标、场景编号、方案来源和相机方向绘制在本机截图中。

2026-12-24 桌面只读观察，调用本地命令，不开网络端口。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
