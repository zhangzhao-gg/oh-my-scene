<div align="center">
  <img src="icons/icon.png" width="76" height="76" alt="">
  <h1>oh-my-scene</h1>
  <p><strong>让 AI 为《骑马与砍杀：战团》布景</strong></p>
  <p>你说想法，Agent 动手。打开桌面预览，走进场景，满意后再应用。</p>
  <p>
    <a href="https://openbrfstudio.okethan.com/oh-my-scene/"><b>官网实景</b></a> ·
    <a href="https://openbrfstudio.okethan.com/oh-my-scene/#download"><b>下载试用</b></a> ·
    <a href="https://openbrfstudio.okethan.com/oh-my-scene/prompt.txt">Agent 提示词</a> ·
    <a href="docs/README.en.md">English</a>
  </p>
</div>

## 从一座桥，到一座城

> 保留木桥和三个出生点。桥头开两排店铺，湖边建码头，山顶放天守。主路给行人和马匹留出来。

在《维新之岚》的这次布景中，**Codex 用约 30 分钟**，围绕原有木桥搭起了一座城下町。城里有 **138 处建筑、4 座城门**，三个出生点都留在原位。

| 布景前 | 布景后 |
| :---: | :---: |
| [![南街原景，一条土路通往木桥](docs/images/street-before.webp)](https://openbrfstudio.okethan.com/oh-my-scene/#compare) | [![南街同一机位，町屋沿街排开，山城出现在桥的另一头](docs/images/street-after.webp)](https://openbrfstudio.okethan.com/oh-my-scene/#compare) |
| [![全城原景，山坡、湖泊和几条土路](docs/images/town-before.webp)](https://openbrfstudio.okethan.com/oh-my-scene/#compare) | [![同一高度鸟瞰商街、寺院、山城和外墙](docs/images/town-after.webp)](https://openbrfstudio.okethan.com/oh-my-scene/#compare) |

[拖动分界线看四组同机位对比 →](https://openbrfstudio.okethan.com/oh-my-scene/#compare)

## 下载试用

| 0.1.0 预览版 | 启动方式 |
| --- | --- |
| [Windows x64 · ZIP](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-windows-x64.zip) | 完整解压，保留同目录下的 DLL，双击 `oh-my-scene.exe`。需要 WebView2。交叉编译，尚未在 Windows 实机验证。 |
| [macOS · Apple 芯片 · ZIP](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-macos-arm64.zip) | 解压，将 `oh-my-scene.app` 移到「应用程序」。已在 Apple 芯片 Mac 验证，本地签名，未经 Apple 公证。 |

[SHA-256 校验值](https://openbrfstudio.okethan.com/downloads/oh-my-scene/SHA256SUMS.txt) · [从源码构建](docs/guide.md#构建与安装)

1. **打开场景**。在 oh-my-scene 选择含 `module.ini` 的 MOD 根目录，搜索地名或场景 ID。
2. **把提示词发给 Agent**。点「复制 Agent 提示词」，粘贴给能运行本机命令的 Codex 等助手。应用会附上程序路径。没有打开应用时也可以用[官网通用提示词](https://openbrfstudio.okethan.com/oh-my-scene/prompt.txt)。
3. **先做一份草稿**。把下面这段话发给它，再切换「原场景 / 草稿」看效果。

```text
先看我正在打开的场景，找一段入口附近的主路。
在独立草稿里沿路摆四盏本 MOD 已有的灯，避开路口和出生点。
保存后打开给我看，告诉我还有哪些地方需要检查。先别写入游戏。
```

想改某个地方，先点中它，再点「截图」，把导出的原始 PNG 发给 Agent。它可以读出场景、镜头和选点。满意后点「应用草稿」并确认，程序会先备份再写入。

## 一个 Agent，一份草稿

让三个 Agent 在同一张地图上分别做商街、山城和寻路方案。每份草稿占一个标签，Agent 一保存，窗口就自动刷新。关掉窗口，草稿和历史仍保存在本机。

[![桌面预览中的桥头商街、山城与湖港、主路寻路三个标签，当前显示过桥的寻路网格](docs/images/drafts.webp)](https://openbrfstudio.okethan.com/oh-my-scene/#agents)

**三份草稿并行保存，合计 1,509 条操作，实测约 0.52 秒。** 应用一份后，其他基于旧场景的草稿需要重新核对，系统不会自动合并。

<details>
<summary>查看测试方法和原始耗时</summary>

Apple M4，oh-my-scene 0.1.0。三个 CLI 进程同时调用 `draft save`，向同一场景的三个独立草稿分别提交 392、557、560 条操作。预热一轮后，五轮耗时为 465、479、524、520、518 毫秒，中位数 518 毫秒。计时从发起并行保存到三个进程全部返回，包含校验和本地存稿，不含模型推理、渲染和应用到游戏的时间。

上方约 30 分钟为作者提供的城下町案例用时。其他场景的耗时取决于模型、资源、硬件和修改轮次。

</details>

## 还能让 AI 做什么

| 任务 | 直接告诉 Agent |
| --- | --- |
| 挖地造山 | 抬高北坡，削平山顶，给天守留出平地。沿山脚画一条土路。 |
| 布寻路网格 | 把桥面接到两岸的网格，分别检查步兵和骑兵能否通过。 |
| 设点位 | 在南门内侧新增一个面朝木桥的出生点，保留其他编号。 |
| 造景 | 两岸各排四间町屋，每四家选一家摆摊，桥面保持畅通。 |

## 给开发者和 Agent

```sh
oh-my-scene skill
oh-my-scene current
oh-my-scene tabs
```

用 `current` 确认当前窗口和场景。多个 Agent 工作时固定各自的草稿 ID，按版本保存。完整请求格式见 [Agent 调用说明](agent/SKILL.md)，包括地形笔刷、寻路网格、场景创建、备份和撤销。

- **使用条件**　自备游戏、MOD 和可访问本机终端的 AI 助手。查看器使用 WebGL 2，程序没有内置 AI 模型。
- **编辑范围**　写入支持寻路段完整的 v4 SCO。创建或克隆只生成场景文件，场景表和脚本由作者维护。
- **验收边界**　地形、水面与静态碰撞属于预览。实际通行、任务逻辑和动态效果仍需进游戏验证。

[使用手册](docs/guide.md) · [提交问题](https://github.com/zhangzhao-gg/oh-my-scene/issues) · [OpenBRF Studio 模型与贴图工具](https://openbrfstudio.okethan.com/) · 反馈 QQ 1730239726
