# oh-my-scene 协作规范

为《骑马与砍杀：战团》的场景作者和本机 Agent 提供独立工具。Rust 负责数据与事务，Tauri 2 管理多标签桌面，Three.js 绘制预览。应用标识和用户工作簿路径与迁移前一致。

## 仓库地图

- [.github/](.github/AGENTS.md) Windows 原生构建与发布前版本校验。

- [docs/](docs/AGENTS.md) 中英文首页、版本徽章、实景对比图、桌面截图与使用手册。
- [src/](src/AGENTS.md) 解析场景、读取资源、生成地形和估算植被，提供 CLI、草稿、寻路、预览、备份与撤销。
- [viewer/](viewer/AGENTS.md) 桌面窗口与离线 HTML 共用的视口。只有桌面端可以确认应用草稿。
- [agent/](agent/AGENTS.md) 命令行与两个复制入口内嵌的唯一 Agent 说明。
- [tools/](tools/AGENTS.md) 在本仓库构建桌面和离线资源，运行时无需 Node。
- [icons/](icons/AGENTS.md) 应用图标及源文件。
- [tests/](tests/AGENTS.md) 临时 MOD、会话与查看器回归测试。
- `Cargo.toml`、`Cargo.lock` 定义二进制、构建入口、桌面特性和 Rust 依赖。
- `package.json`、`package-lock.json` 固定前端工具、Three.js 和本地打包命令。
- `tauri.conf.json` 定义应用标识、窗口、离线策略和各平台打包参数，在首次打包前生成桌面资源。
- `README.md` 通过桥梁改造案例介绍试用下载、并行草稿和 Agent 调用。
- `.gitignore` 排除游戏资产、本地状态、依赖与构建产物。

## 协作与数据边界

- 本仓库从 main 开发。开工前检查 git status -sb，改动后核对暂存差异。目录和接口变化同步维护模块说明、文件头、README 与 Agent 指令。
- 默认只读。Agent 以固定标签 ID 和版本保存草稿。只有针对已预览方案的明确确认才允许写入指定 MOD 的 SceneObj。显式 terrain.generate 经确认还可替换 scenes.txt 目标行地形码。写入前检查版本、加锁并备份。创建场景绝不覆盖。游戏本体、BRF、DDS 和脚本只读。
- 资源解析局限在 src/assets，复用本仓库中的实现。禁止依赖工作区相邻目录、全局 npm 包或个人路径。测试用临时 MOD 和隔离的 OH_MY_SCENE_HOME，不写入真实存档。游戏资源、草稿、本机目录和打包产物不入库。
- 从根目录执行以下检查。桌面变更还需要对照独立构建的窗口与命令行，核对标签、截图和应用确认边界。

```sh
npm ci
npm test
cargo fmt --check
cargo test --locked --no-default-features
cargo test --locked --features custom-protocol
cargo clippy --locked --features custom-protocol --all-targets -- -D warnings
npm run build
```

## 变更记录

2026-12-25 中英文首页共用 docs/badges 中的本地徽章与 docs/images 中的场景实图。

2026-12-25 通过 GitHub Actions 为官网构建和校验 Windows x64 单文件程序。

2026-12-25 首页改为实景对比和三步上手，安装说明与保存测试收录于手册。

2026-12-25 首页以桥畔城下町实景和并行保存测试为例，下载指向独立的官网产品页。新案例保留同一机位和测试口径。

2026-12-25 从 OpenBRF Studio 拆出独立仓库。保留原场景目录及更名前 Scene Agent 的五次提交，原提交号记录在提交说明中。独立构建从拆分提交开始支持。

2026-12-25 同一场景可开多份草稿，地形、寻路、碰撞、对象共享版本与预览。创建和克隆单独确认。

2026-12-24 Tauri 桌面和 CLI 共用 Agent 说明，支持截图定位、当前窗口查询、只读漫游及受控写入。

2026-12-25 0.1.2 修复 Windows 桌面、草稿和场景写入的文件锁，原生构建加入真实窗口启动与重复唤醒验收。

2026-12-26 0.1.3 加入地形码生成和自然植被估算，先预览再确认。

2026-12-26 固定室外场景的 SCO 与地形码尺寸不同时，查看器按原点对齐预览。Agent 查询和写入继续隔离估算高度。

[PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md

## 版本更新

2026-12-26 与 OpenBRF Studio 同步 Windows 系统目录查询和 Linux 安装前复验，保留用户确认流程。

2026-12-25 新增 [src/update/](src/update/AGENTS.md)。桌面启动异步检查，Agent 先检查后征得同意。官网签名清单、Cargo 版本、安装包和变更说明一起核对。两款程序独立构建，修改更新模块时核对另一仓库同名目录。
