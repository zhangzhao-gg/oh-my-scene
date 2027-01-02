<h1 align="center"><img src="icons/icon.svg" width="38" alt="" align="absmiddle"> oh-my-scene</h1>

<p align="center">
  <strong>用 AI 编辑《骑马与砍杀：战团》的场景</strong><br>
  告诉 Agent 在哪儿修路、建房、设出生点。<br>
  在桌面上漫游、对比原场景和草稿，满意后再写入 MOD。
</p>

<p align="center">
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/#download"><img src="docs/badges/preview.svg" alt="预览版 v0.1.5"></a>
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/#download"><img src="docs/badges/platforms.svg" alt="Windows · macOS"></a>
  <a href="agent/SKILL.md"><img src="docs/badges/agent.svg" alt="Agent · CLI · JSON"></a>
  <a href="docs/guide.md#构建与安装"><img src="docs/badges/stack.svg" alt="Rust · Tauri 2 · Three.js"></a>
</p>

<p align="center">
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/">官网</a> ·
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/#download"><strong>下载</strong></a> ·
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/#compare">实景对比</a> ·
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/prompt.txt">Agent 提示词</a> ·
  <a href="docs/guide.md">使用手册</a> ·
  <a href="docs/README.en.md">English</a>
</p>

[![oh-my-scene 桌面窗口，三个草稿标签，当前显示木桥上的寻路网格](docs/images/drafts.webp)](docs/images/drafts.webp)

<p align="center"><sub>《下克上：维新之岚》 · 同一座桥，三个草稿标签。当前正在检查过桥路线。</sub></p>

## 从一座桥到一座城

这张地图原来只有一座木桥和三个出生点。Codex 用了约 **30 分钟**，在桥头建了商街，湖边修了码头，山上建了城。原来的桥和出生点都保留了。

| 原场景 | AI 布景后 |
| :---: | :---: |
| [![从南街望向木桥](docs/images/street-before.webp)](docs/images/street-before.webp) | [![同一视角下的商街和山城](docs/images/street-after.webp)](docs/images/street-after.webp) |
| [![俯瞰原来的道路、山坡和湖泊](docs/images/town-before.webp)](docs/images/town-before.webp) | [![俯瞰新增的街区、城门和湖港](docs/images/town-after.webp)](docs/images/town-after.webp) |

这次布景共新增 **138 处建筑、4 座城门**。[拖动分界线，从四个角度看变化 →](https://openbrfstudio.okethan.com/oh-my-scene/#compare)

## 第一次布景

准备好战团 MOD 和能在本机执行命令的 AI 助手，例如 Codex。应用不内置 AI 模型，也不需要安装 OpenBRF Studio。

1. **打开场景**　点击「打开 MOD」，选择包含 `module.ini` 的目录，按地名或场景 ID 找到地图。
2. **告诉 Agent 要改什么**　点击「复制 Agent 提示词」，粘贴给助手，再发一句具体要求。

   > 在桥头两侧各摆四间店铺，挑两家摆摊。给骑兵留出过桥的路。先存成草稿给我看。

3. **检查草稿**　在同一视角切换「原场景」和「草稿」，或点「漫游」走一圈。要挪动某个摊位，点中它，点「截图」，把原始 PNG 发给 Agent。它能从图里读出选点。
4. **应用修改**　点「应用草稿」，核对目标和版本后确认。程序会备份并保存改动。物件和笔刷写入 SCO，生成地形会更新 `scenes.txt` 中的地形码。实际通行和脚本行为还需进游戏验证。

不想先打开 MOD？启动页支持[一句话生成地形](docs/guide.md#一句话生成地形)，例如「有河流的雪山」。本机生成后先预览，无需配置模型服务。

## 可以让 Agent 做什么

| 任务 | 可以直接这样说 |
| --- | --- |
| [生成地形与预览自然植被](docs/guide.md#地形生成与自然植被) | 保留木桥和道路，少长点树，草留下。再做一份不长草的草稿给我对比。 |
| 改地形、刷地表 | 把北坡抬高五米，削平山顶。从山脚到城门，把草地刷成土路。也可[导入绝对高度网格](docs/guide.md#导入绝对高度网格)。 |
| 布置街景 | 沿河摆一排民居，桥头留一块空地做集市。 |
| 设入口和出生点 | 在南门内加一个出生点，朝向木桥，保留原有编号。 |
| 调整寻路网格 | 把主街的网格铺到桥对岸，标出不连通的位置。 |

**同一张地图可以同时做几套方案。** 给每个 Agent 一份独立草稿。保存后，对应标签会自动刷新。退出应用后可以从「草稿与历史」重新打开。应用其中一份后，其他草稿仍保留，需要根据新场景重新核对。不同草稿不会自动合并。

[查看三份草稿并行保存的实测结果](docs/guide.md#并行保存测试) · [地形仅供预览是什么意思](docs/guide.md#高度和水面从哪里来) · [查看支持的 SCO 版本与写入范围](docs/guide.md#写入边界)

## 下载与更新

| 系统 | 安装包 | 运行要求 |
| --- | --- | --- |
| Windows | [x64 ZIP](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-windows-x64.zip) | 解压后打开 `oh-my-scene.exe`，需要 WebView2。 |
| macOS | [Apple 芯片 ZIP](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-macos-arm64.zip) | 将应用移到「应用程序」。本地签名，未经 Apple 公证。 |

Linux 可[从源码构建并安装到当前用户目录](docs/guide.md#linux-用户级安装)，安装后支持桌面菜单和命令行启动。

桌面界面为简体中文，预览需要 WebGL 2。安装包不含游戏和 MOD 资源。树木缺失时，请先关联战团本体目录，再查看「场景信息」里的资源提示。[校验下载文件](https://openbrfstudio.okethan.com/downloads/oh-my-scene/SHA256SUMS.txt)

启动时自动检查新版。Agent 会先说明版本和变化，等你同意、保存并退出后再更新。安装时保留旧版备份。[更新说明](docs/guide.md#更新应用)

## 给 Agent 和开发者

命令行和桌面共用一个程序。将程序加入 PATH 后，可以在 MOD 根目录运行以下只读命令。

```sh
oh-my-scene current
oh-my-scene tabs
oh-my-scene list bridge
```

前两条命令返回当前窗口和全部草稿标签，第三条按关键词查找场景。多个 Agent 同时工作时，各自按草稿 ID 保存，避免跟着窗口焦点切换目标。

布置带脚本的道具或物品时，可在 `place` 中用 `prop_vars` 指定 VarNo 和 VarNo2。物品需指定 `kind=item`。参数含义由目标 MOD 决定，详见 [Agent 说明](agent/SKILL.md)。

给 Native 多人地图添加传送地板、攻城器械或复活船，可参照 [NeoGK 场景实例](docs/gk-scene-notes.md)。查弹药、破坏联动、掉落物和马匹编号，见 [NeoGK 道具参数表](docs/gk-prop-reference.md)。

要让攻方攻下城门后在前线复活，参见 [给 NeoGK 攻城图布置推进检查点](docs/gk-siege-checkpoints.md)。文中用米那斯提力斯说明双方入口编号，附单级草稿示例。

制作整张地图时，按[制作、验证与交付地图](docs/map-production.md)先验证引擎样板，再扩展布局。源码版新增草稿路线检查、旧报告失效比对和建筑约束；静态报告与游戏实测分别记录，安装包另做依赖检查。

[Agent 完整用法](agent/SKILL.md) · [命令示例](docs/guide.md#在-mod-根目录试用) · [从源码构建](docs/guide.md#构建与安装) · [协作与测试](AGENTS.md)

**反馈问题**　请在 [GitHub Issues](https://github.com/Oshibuki/oh-my-scene/issues) 附上系统、应用版本、复现步骤和截图，或联系 QQ 1730239726。请先遮住个人路径，无需上传整个 MOD。
