<div align="center">
  <img src="../icons/icon.png" width="76" height="76" alt="">
  <h1>oh-my-scene</h1>
  <p><strong>AI scene editing for Mount &amp; Blade: Warband</strong></p>
  <p>Describe a change, let a local agent build it, then walk through the draft before applying it.</p>
  <p>
    <a href="https://openbrfstudio.okethan.com/oh-my-scene/en/"><b>Live demo</b></a> ·
    <a href="https://openbrfstudio.okethan.com/oh-my-scene/en/#download"><b>Download</b></a> ·
    <a href="https://openbrfstudio.okethan.com/oh-my-scene/en/prompt.txt">Agent prompt</a> ·
    <a href="../README.md">简体中文</a>
  </p>
</div>

## One bridge. A whole town.

> Keep the wooden bridge and all three spawns. Line the street with shops, put a dock by the lake and a keep on the hill. Leave room for horses and pedestrians.

In this Ishin no Arashi example, the author reports that **Codex took about 30 minutes** to build a castle town with **138 buildings and four gates**. All three spawn points stayed in place.

| Before | After |
| :---: | :---: |
| [![A dirt road leading to the bridge](images/street-before.webp)](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare) | [![Shops and a hilltop castle from the same angle](images/street-after.webp)](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare) |
| [![The original roads and lake from above](images/town-before.webp)](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare) | [![The castle, outer wall and neighbourhoods from above](images/town-after.webp)](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare) |

[Drag the divider to compare four viewpoints →](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare)

## Try the desktop preview

| Version 0.1.0 | How to launch |
| --- | --- |
| [Windows x64 · ZIP](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-windows-x64.zip) | Extract the whole folder. Keep the DLLs alongside `oh-my-scene.exe`. Requires WebView2. Cross-compiled, not verified on Windows hardware. |
| [macOS · Apple silicon · ZIP](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-macos-arm64.zip) | Unzip and move `oh-my-scene.app` to Applications. Tested on Apple silicon. Locally signed, without Apple notarization. |

[SHA-256 checksums](https://openbrfstudio.okethan.com/downloads/oh-my-scene/SHA256SUMS.txt) · [Build from source](#build-from-source)

1. Choose **打开 MOD** (Open mod) and select the folder containing `module.ini`. Find a scene by name or ID.
2. Click **复制 Agent 提示词** (Copy agent prompt). Paste it into an assistant such as Codex with local command access. The app includes its executable path. An [English starter prompt](https://openbrfstudio.okethan.com/oh-my-scene/en/prompt.txt) is available on the website.
3. Ask for a small change and switch between **原场景** (Original) and **草稿** (Draft).

```text
Look at the scene I have open. Find a stretch of road near an entry point.
In a new draft, place four lamps from this mod along the road. Keep junctions and spawn points clear.
Save the draft, open it for review and flag any issues. Leave the game files untouched.
```

Click an object, choose **截图** (Screenshot) and send the original PNG to your agent. It can recover the scene, camera and selection. When ready, choose **应用草稿** (Apply draft) and confirm. The app backs up the original before writing.

## One draft per agent

Give each agent a separate draft of the same map. Switch tabs to follow progress as agents save. Drafts survive a restart. Applying one draft changes the base file, so the remaining drafts need review. Drafts do not merge automatically.

[![Three drafts in the desktop viewer with a navigation overlay across the bridge](images/drafts.webp)](https://openbrfstudio.okethan.com/oh-my-scene/en/#agents)

**Three parallel saves took about 0.52 seconds for 1,509 operations.**

<details>
<summary>Measurement details</summary>

On an Apple M4 running oh-my-scene 0.1.0, three CLI processes saved 392, 557 and 560 operations to separate drafts of the same scene. After one warm-up, all three saves completed in 465, 479, 524, 520 and 518 ms across five trials. Median time was 518 ms, including validation and local persistence. AI generation, rendering and applying drafts were outside the timed interval. The 30-minute town build is a separate case study.

</details>

## Things to ask your agent

| Task | Example |
| --- | --- |
| Sculpt terrain | Raise the north slope, level the summit and paint a dirt path at its base. |
| Edit navigation | Connect both banks to the bridge and check routes for infantry and cavalry. |
| Place spawns | Add a spawn inside the south gate facing the bridge. Keep existing IDs. |
| Dress the scene | Put four shops on each bank, with one market stall per row. Keep the bridge clear. |

## Build from source

Install Rust, Node.js, npm and the Tauri 2 build dependencies for your platform. From the repository root run the following commands.

```sh
npm ci
npm run build
./target/release/oh-my-scene --help
```

Use `npm start` for development and `npm run package` for native bundles. Run `oh-my-scene skill`, `oh-my-scene current` and `oh-my-scene tabs` to read the local instructions and inspect the workspace. Use a fixed draft ID and expected version for each writer.

The desktop UI is in Simplified Chinese. Bring your own mod, game files and local agent. The viewer requires WebGL 2. Editing requires v4 SCO files with a complete navigation section. Creating or cloning files leaves scene registration and scripts to the author. Test height, water, collisions, routes and scripted behaviour in game.

[Agent reference in Chinese](../agent/SKILL.md) · [Manual in Chinese](guide.md) · [Report an issue](https://github.com/zhangzhao-gg/oh-my-scene/issues) · [OpenBRF Studio](https://openbrfstudio.okethan.com/en/)
