<h1 align="center"><img src="../icons/icon.svg" width="38" alt="" align="absmiddle"> oh-my-scene</h1>

<p align="center">
  <strong>Edit Mount &amp; Blade: Warband scenes with an AI agent</strong><br>
  Ask your agent to lay roads, build a town or move spawn points.<br>
  Walk through the draft on your desktop and compare it with the original before writing to your mod.
</p>

<p align="center">
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/en/#download"><img src="badges/preview.svg" alt="Preview v0.1.5"></a>
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/en/#download"><img src="badges/platforms.svg" alt="Windows · macOS"></a>
  <a href="../agent/SKILL.md"><img src="badges/agent.svg" alt="Agent · CLI · JSON"></a>
  <a href="guide.md#构建与安装"><img src="badges/stack.svg" alt="Rust · Tauri 2 · Three.js"></a>
</p>

<p align="center">
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/en/">Website</a> ·
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/en/#download"><strong>Download</strong></a> ·
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/en/#compare">Before &amp; after</a> ·
  <a href="https://openbrfstudio.okethan.com/oh-my-scene/en/prompt.txt">Agent prompt</a> ·
  <a href="guide.md">Guide (中文)</a> ·
  <a href="../README.md">简体中文</a>
</p>

[![The desktop viewer with three draft tabs and the navigation mesh over the bridge](images/drafts.webp)](images/drafts.webp)

<p align="center"><sub>Gekokujo: Ishin no Arashi · Three drafts of the same scene. The active tab shows the path across the bridge.</sub></p>

## From a bridge to a castle town

This scene in *Gekokujo: Ishin no Arashi* started with a wooden bridge and three spawn points. In **about 30 minutes**, Codex added a market street, a lakeside dock and a hilltop castle. The bridge and all three spawns stayed in place.

| Original scene | Agent draft |
| :---: | :---: |
| [![Looking up the road toward the bridge](images/street-before.webp)](images/street-before.webp) | [![The market street and castle from the same position](images/street-after.webp)](images/street-after.webp) |
| [![Aerial view of the original roads, hills and lake](images/town-before.webp)](images/town-before.webp) | [![Aerial view of the new streets, gates and harbor](images/town-after.webp)](images/town-after.webp) |

The draft adds **138 buildings and four gates**. [Drag the divider to compare four views →](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare)

## Your first draft

You need a Warband mod and an AI agent that can run local commands, such as Codex. The app works independently of OpenBRF Studio. Bring your own AI model.

1. **Open a scene.** Click 打开 MOD (Open mod), choose the folder containing `module.ini`, then search by place name or scene ID.
2. **Describe a change.** Click 复制 Agent 提示词 (Copy agent prompt), paste it into your assistant and give it a task.

   > Place four shops on each side of the bridge approach. Add stalls outside two shops. Leave room for horses to cross. Save a draft for me to review.

3. **Review the draft.** Switch between 原场景 (Original) and 草稿 (Draft) from the same camera, or click 漫游 (Walk) to explore. To move a stall, select it, click 截图 (Screenshot) and send the original PNG to your agent. It can read the point you selected.
4. **Apply the changes.** Click 应用草稿 (Apply draft) and confirm the scene and revision. The app backs up the original before saving. Object and brush edits affect the SCO. Terrain generation updates the scene code in `scenes.txt`. Test movement and scripts in game.

No mod yet? The start screen also offers [one-sentence terrain generation](guide.md#一句话生成地形), for example `有河流的雪山` (a snowy mountain with a river). It runs locally, previews before saving and needs no model service.

## What to ask your agent

| Task | Example request |
| --- | --- |
| Generate terrain and preview vegetation | Keep the bridge and roads, thin out the trees, and show me a second draft without grass. |
| Shape and paint terrain | Raise the north slope five meters and flatten the top. Paint a dirt road from the foot of the hill to the gate. |
| Place props | Line the riverbank with houses. Leave space for a market near the bridge. |
| Set entry points | Add a spawn inside the south gate facing the bridge. Keep existing entry numbers. |
| Edit the navigation mesh | Connect the main street to the far bank across the bridge. Flag any gaps. |

**Several agents can work on the same scene.** Give each one its own draft. Its tab updates on save. Reopen saved drafts from 草稿与历史 (Drafts and history) after quitting. Applying one draft keeps the others intact. Review them against the new base scene before applying them. Drafts never merge automatically.

[Concurrent save benchmark](guide.md#并行保存测试) · [Preview-only terrain](guide.md#高度和水面从哪里来) · [SCO versions and editing limits](guide.md#写入边界) (Chinese)

## Downloads and updates

| OS | ZIP | Setup |
| --- | --- | --- |
| Windows | [x64](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-windows-x64.zip) | Extract the ZIP and run the app. Needs WebView2. |
| macOS | [Apple silicon](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-macos-arm64.zip) | Move the app to Applications. Locally signed, without Apple notarization. |

On Linux, [build from source and install for your user](guide.md#linux-用户级安装). The script adds a desktop entry and CLI launcher, and `--desktop` adds a desktop shortcut.

The interface is in Simplified Chinese. The viewer requires WebGL 2. Game and mod files are not included. [SHA-256 checksums](https://openbrfstudio.okethan.com/downloads/oh-my-scene/SHA256SUMS.txt)

The app checks for updates at startup. Your agent reports both versions and the changes, then waits for your approval. Save and quit before installation. The installer keeps a backup of the old version. [Update instructions](guide.md#更新应用) (Chinese)

## For agents and developers

The desktop app and CLI share one executable. Add it to your PATH and try these read-only commands in a mod directory.

```sh
oh-my-scene current
oh-my-scene tabs
oh-my-scene list bridge
```

The first two commands report the active window and all draft tabs. The third searches scene names. When several agents work in parallel, each should save by draft ID so that switching tabs never redirects an edit.

To set script parameters on a prop or item, add `prop_vars` with `VarNo` and `VarNo2` to `place`. Set `kind=item` for items. The target mod defines their meaning; see the [agent instructions](../agent/SKILL.md).

For NeoGK multiplayer maps, the [NeoGK scene examples](gk-scene-notes.md), [prop parameter reference](gk-prop-reference.md) and [siege checkpoint guide](gk-siege-checkpoints.md) cover teleport floors, siege engines, supply, respawn boats and attacker/defender entry allocation (Chinese).

For a complete map, follow the [production and verification workflow](map-production.md) (Chinese). The source build adds draft route checks, evidence freshness comparison, and explicit building constraints. Test a small playable section in the engine before expanding the map. Keep static reports, deployment records, and in-game results separate, and verify package dependencies before delivery.

[Agent instructions](../agent/SKILL.md) · [CLI examples](guide.md#在-mod-根目录试用) · [Build from source](guide.md#构建与安装) · [Contributing and testing](../AGENTS.md) (Chinese)

**Feedback** · [Open an issue](https://github.com/Oshibuki/oh-my-scene/issues) or contact QQ 1730239726. Include your OS, app version, steps to reproduce and a screenshot with personal paths hidden. You can leave out the mod files.
