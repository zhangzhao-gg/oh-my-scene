# <img src="../icons/icon.png" width="34" height="34" align="center" alt=""> oh-my-scene

**Edit Mount & Blade: Warband scenes with AI.**

Ask your agent to place buildings, reshape the terrain, edit the navigation mesh or move spawns. Walk through the draft on your desktop before you change the mod.

[**Download**](https://openbrfstudio.okethan.com/oh-my-scene/en/#download) · [Compare scenes](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare) · [Agent prompt](https://openbrfstudio.okethan.com/oh-my-scene/en/prompt.txt) · [简体中文](../README.md)

## From a bridge to a castle town

This map in Gekokujo: Ishin no Arashi started with a wooden bridge and three spawns. **Codex took about 30 minutes** to add a shopping street, a dock and a hilltop castle. The bridge and all three spawns stayed in place.

| Before | After |
| :---: | :---: |
| [![Road to the bridge](images/street-before.webp)](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare) | [![Shops and a hilltop castle from the same viewpoint](images/street-after.webp)](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare) |
| [![Original roads, hills and lake](images/town-before.webp)](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare) | [![The finished town from above](images/town-after.webp)](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare) |

The town has 138 buildings and four gates. [Drag the divider to compare four views →](https://openbrfstudio.okethan.com/oh-my-scene/en/#compare)

## Get started

Download the preview for [Windows x64](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-windows-x64.zip) or [Apple silicon](https://openbrfstudio.okethan.com/downloads/oh-my-scene/oh-my-scene-macos-arm64.zip). Bring your own game, mod and an AI assistant that can run commands on your computer. The app is in Chinese.

1. **Open a scene.** Extract the archive, launch oh-my-scene and click 打开 MOD (Open mod). Choose the folder containing `module.ini` and select a scene.
2. **Ask for a change.** Click 复制 Agent 提示词 (Copy agent prompt). Paste it into Codex or another local agent, then send a request like this one.

   ```text
   Place four shops on each side of the bridge approach. Add two stalls.
   Leave room for horses to cross. Save a draft for me to review.
   ```

3. **Review the draft.** Click 漫游 (Walk) to look around. To request a change, select a spot, click 截图 (Screenshot) and send the original PNG to your agent. Confirm 应用草稿 (Apply draft) to back up the original and write the scene.

## One draft per agent

Several agents can work on the same map at once. Each draft has a tab that updates on save. Drafts survive a restart and stay separate. Applying one changes the base scene, so review the others before using them.

[![Three draft tabs showing the navigation mesh across the bridge](images/drafts.webp)](https://openbrfstudio.okethan.com/oh-my-scene/en/#agents)

Three parallel saves took 0.52 seconds on an Apple M4. [See what we measured.](https://openbrfstudio.okethan.com/oh-my-scene/en/#agents)

## Preview notes

Windows requires WebView2. Keep the DLLs with the executable. The Windows build is cross-compiled and untested on Windows hardware. The Mac build is locally signed without Apple notarization. Editing requires a v4 SCO with a complete navigation section. Test routes in game.

[Checksums](https://openbrfstudio.okethan.com/downloads/oh-my-scene/SHA256SUMS.txt) · [Build instructions in Chinese](guide.md#构建与安装) · [Agent reference in Chinese](../agent/SKILL.md) · [Report an issue](https://github.com/zhangzhao-gg/oh-my-scene/issues)

## Updates

Starting with v0.1.1, the desktop app checks for updates at startup. The agent runs `oh-my-scene update check` once per session, reports both versions and the changes, and waits for your approval each time. Save and quit before installing. If you use an older release, copy the latest agent prompt from the website to check for updates. Set `OPENBRF_NO_UPDATE_CHECK=1` to skip the desktop check.
