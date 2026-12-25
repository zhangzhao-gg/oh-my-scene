# <img src="icons/icon.png" width="34" height="34" align="center" alt=""> oh-my-scene

**用 AI 编辑《骑马与砍杀：战团》的场景。**

让 AI 改地形、建房、铺寻路网格、设出生点。你在桌面上看草稿，满意后再写入 MOD。

[**下载试用**](https://openbrfstudio.okethan.com/oh-my-scene/#download) · [实景对比](https://openbrfstudio.okethan.com/oh-my-scene/#compare) · [提示词](https://openbrfstudio.okethan.com/oh-my-scene/prompt.txt) · [手册](docs/guide.md) · [English](docs/README.en.md)

## 从一座桥到一座城

《下克上：维新之岚》的这张地图原来只有一座木桥和三个出生点。**Codex 用了约 30 分钟**，在桥头建了商街，湖边修了码头，山上建了城。原来的桥和出生点都保留了。

| 布景前 | 布景后 |
| :---: | :---: |
| [![从南街看木桥](docs/images/street-before.webp)](https://openbrfstudio.okethan.com/oh-my-scene/#compare) | [![从同一位置看商街和山城](docs/images/street-after.webp)](https://openbrfstudio.okethan.com/oh-my-scene/#compare) |
| [![原来的山坡、道路和湖泊](docs/images/town-before.webp)](https://openbrfstudio.okethan.com/oh-my-scene/#compare) | [![全城鸟瞰，138 处建筑和 4 座城门](docs/images/town-after.webp)](https://openbrfstudio.okethan.com/oh-my-scene/#compare) |

这次共建了 138 处建筑和 4 座城门。[拖动分界线，看四个角度的变化 →](https://openbrfstudio.okethan.com/oh-my-scene/#compare)

## 第一次使用

下载 [Windows x64](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-windows-x64.zip) 或 [macOS Apple 芯片版](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-macos-arm64.zip)。准备好你的 MOD 和能在本机运行命令的 AI 助手，例如 Codex。[安装说明与版本限制](docs/guide.md#下载与安装)

1. **打开场景**。解压后启动 oh-my-scene，点「打开 MOD」，选择包含 `module.ini` 的文件夹，再选一张地图。
2. **把要求发给 AI**。点「复制 Agent 提示词」，粘贴给 Codex，再发一句你想改什么。比如下面这句。

   ```text
   在桥头两侧各摆四间店铺，挑两家摆摊。给骑兵留出过桥的路。先存成草稿给我看。
   ```

3. **看效果**。点「漫游」走一圈。想改哪里，点中它，点「截图」，把原图发给 AI。满意后点「应用草稿」并确认，程序会先备份，再写入场景。

## 检查更新

从 v0.1.1 起，桌面启动时在后台检查新版。Agent 每次会话先运行 `oh-my-scene update check`，无需打开 MOD。发现新版时先告诉你版本和变化。你同意并退出应用后，Agent 才能用本次返回的 `confirmation_token` 运行 `oh-my-scene update install --confirm TOKEN`。确认只用一次。如果版本、说明或安装包有变化，就要重新确认。

更新只处理官网安装的程序。macOS 与 Windows 在原位置旁保留备份，不改草稿或场景。设置 `OPENBRF_NO_UPDATE_CHECK=1` 可跳过桌面启动检查。旧版没有更新命令时，复制官网最新提示词给 Agent 查版本。

## 一个 Agent，一份草稿

多个 Agent 可以同时改同一张地图。每份草稿占一个标签，Agent 保存后就能看到变化。关掉窗口不会丢失草稿。

[![三个草稿标签，当前显示桥面的寻路网格](docs/images/drafts.webp)](https://openbrfstudio.okethan.com/oh-my-scene/#agents)

草稿不会自动合并。应用一份后，其他方案需要重新核对。[实测同时保存 3 份草稿用时 0.52 秒。](docs/guide.md#并行保存测试)

[Agent 命令](agent/SKILL.md) · [从源码构建](docs/guide.md#构建与安装) · [反馈问题](https://github.com/zhangzhao-gg/oh-my-scene/issues) · 反馈 QQ 1730239726
