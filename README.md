# Scene Agent

独立的战团场景子工具。Agent 在命令行布置场景，作者打开离线 3D 快照查看和验收。查看器只有浏览、定位、对比与复制能力，没有保存或编辑接口。使用本地文件，无常驻服务。

## 从源码构建

在 OpenBRF Studio 仓库根目录运行，需 Rust、Node.js 和 npm。工具独立锁定依赖，使用主项目的只读 Rust 库和 Three.js，无需启动 Studio 或游戏。

```sh
npm ci
cd scene-agent
cargo build --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

将 `target/release/scene-agent` 放入 PATH，Windows 使用 `scene-agent.exe`。可将 [SKILL.md](SKILL.md) 放进 Agent 的 scene-agent 技能目录，或运行 `scene-agent skill` 复制说明。发行二进制内置查看器和技能正文。

## 使用

```sh
scene-agent --module "$MOD" list town_1
scene-agent --module "$MOD" inspect scn_town_1_center --kind entry
scene-agent --module "$MOD" view scn_town_1_center --out edo.html --open
```

模型预览要求本地 WebGL 2 浏览器。拖动旋转，右键平移，滚轮缩放。点选模型、入口或青色寻路面，复制上下文给 Agent。页面是静态快照，修改后生成新文件。快照包含简化的模型与贴图，请勿直接对外分发。

[完整操作契约](SKILL.md) 覆盖按半径查询、取点、摆放、移动、复制、删除、预览、确认和撤销。工具输出 JSON，报错写 stderr 并返回非零退出码。check 会在 errors 中汇总无法读取的场景。

## 数据边界

- 按文件实际结构读取 SCO v2–4，以及 Native 中无文件头、只含入口点的旧表（标记为 version 0）。仅写入已解析完整寻路段的 v4 文件。读取 scenes.txt、scene_props.txt、flora_kinds.txt 和本地 BRF，保留未编辑对象、未知字段、寻路与地表原始字节。格式参考 [Swyter 的 SCO 模板](https://github.com/Swyter/mab-tools/blob/master/mab_sco_file.bt)。
- edit 默认只返回计划。确认令牌绑定场景路径、原始快照、定义表和目标内容。写入在 MOD 下的 .scene-agent 目录加锁并保存校验备份，然后在 SceneObj 内原子替换。undo 按当前内容匹配备份，不能代替版本控制。不要与游戏内编辑器同时写入。
- 只编辑既有文件中的入口、场景道具和植被。入口号按当前工具限制为 0–255。物品与通道只读。暂不修改地形、脚本、寻路和场景定义，也不创建全新 SCO。
- 预览使用静态模型、基础贴图和寻路网格。编号冲突时按名称查找模型。标记、隐藏屏障、植被变体、动态光效、碰撞与特殊材质可能和游戏有差异。没有复现游戏的地形生成，寻路面只用作空间参考。最终需进游戏检查效果。
