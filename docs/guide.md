# oh-my-scene 使用手册

[产品首页](../README.md) · [下载试用](https://openbrfstudio.okethan.com/oh-my-scene/#download) · [Agent 完整用法](../agent/SKILL.md)

如果要让 Agent 继续已有方案，请说清草稿名，或把该标签导出的原始 PNG 发给它。只读预览时无需提交到游戏。

## 下载与安装

[0.1.3 预览版](https://openbrfstudio.okethan.com/oh-my-scene/#download) · [SHA-256 校验值](https://openbrfstudio.okethan.com/downloads/oh-my-scene/SHA256SUMS.txt)

- **Windows x64**　解压后双击 `oh-my-scene.exe`。需要 WebView2。旧版若报 `lock acquisition failed due to I/O error`，请把新版解压到新目录再启动。保留原有草稿和锁文件即可。
- **macOS Apple 芯片**　解压后将 `oh-my-scene.app` 移到「应用程序」。已在 Apple 芯片 Mac 验证，使用本地签名，未经 Apple 公证。

请自备游戏、MOD 和能运行本机命令的 AI 助手。查看器需支持 WebGL 2。写入范围见下文[写入边界](#写入边界)，实际通行和脚本效果请在游戏内确认。

## 作者怎样验收

- **打开就看**　双击 oh-my-scene，打开 MOD 目录，搜索地名或场景 ID。也可以让 Agent 直接打开指定场景。新方案默认对准改动，原场景与方案共用镜头。普通室外快照打开看全景，有入口的室内优先从入口看。
- **走进场景**　点「漫游」从入口或选择的位置进入。拖动环顾，滚轮前进后退，WASD 平移，Q/E 升降。退出会回到之前的观察位置。室内的外部视角会剖去上部，便于俯视室内。
- **截图反馈**　点中目标，再点「截图」。原始 PNG 内有精确选点和镜头，底部也印有场景、版本和定位信息。只发截图不会附带完整方案和写入令牌。没有选点时只记录视角。
- **复制 Agent 提示词**　启动页和场景窗口的按钮复制同一份使用说明和本机程序路径，不带 MOD、当前场景、镜头或选点。把提示词粘贴给能运行本机命令的 Agent，之后直接描述需求。要指定位置时再发定位截图。
- **读取当前场景**　Agent 用 `current` 查看最近激活且已载入 MOD 的窗口。切换「原场景 / 草稿」时，对象统计和清单同步切换。窗口更新时在用户目录 `.cache/oh-my-scene/windows` 暂存场景记录，退出后查询忽略已失效的记录。离线 HTML 不参与窗口查询。
- **按需检查**　展开右上角的检查可以定位对象。图层里可显示入口、通道、寻路面、变更、隐藏对象和缺失模型的占位标记。

## 一个窗口看多个方案

同一场景可以开多份草稿。点「＋」打开另一个场景，或在「草稿与历史」里另存一份。每个标签保留自己的视角。关闭标签、退出应用后仍能从历史重新打开。看中某一版时切到「草稿」，点「应用草稿」，核对目标和版本后确认。

让多个 Agent 各自记住一份草稿 ID。每次保存后，前台标签自动刷新，后台更新只点亮标记。保存只修改用户目录中的 `~/.local/share/oh-my-scene/workbench`，可用 `OH_MY_SCENE_HOME` 隔离。磁盘版本改变后，其他基于旧版本的方案会暂停应用，需要重新核对。

```sh
oh-my-scene draft new scn_gekokujo_bridge_1 --name "桥头市集" --open
oh-my-scene draft show ID
oh-my-scene draft save ID --version 1 --request @plan.json
oh-my-scene draft inspect ID --kind entry
oh-my-scene mesh --tab ID --from-entry 0 --to-entries 1,2 --collision
```

替换示例中的 ID、版本和入口编号。每次保存会重新校验原场景版本和草稿版本。每次修改本地请求文件后都要运行 `draft save`，窗口才会刷新。

### 多份草稿与原文件

每个 Agent 先创建或派生独立草稿，后续始终按返回的 ID 和版本保存。用 `draft show ID` 复核当前版本与历史，用 `draft open ID` 重新打开。应用一份草稿后，其他草稿仍然保留。若原文件版本已经变化，需重新核对差异，再以新版本为基础调整。不同方案不会自动合并。

网页通用提示词会指引 Agent 查找本机程序。桌面按钮还会附上程序路径。Agent 查不到时，将安装位置告诉它即可。应用不内置 AI 模型。

## 并行保存测试

Apple M4，oh-my-scene 0.1.0。三个命令行进程同时执行 `draft save`，向同一场景的三份独立草稿分别提交 392、557、560 条操作，共 1,509 条。预热一轮后，五次耗时为 465、479、524、520、518 毫秒，中位数 518 毫秒。

计时从发起并行保存到三个进程都返回，包括校验和本地存稿。AI 生成、渲染和写入游戏的时间另计。首页约 30 分钟是作者提供的桥畔城下町布景用时，其他项目会随场景规模和修改轮次而变化。

## 构建与安装

准备 Rust、Node.js、npm 和当前平台的 Tauri 2 桌面构建环境。

```sh
git clone https://github.com/zhangzhao-gg/oh-my-scene.git
cd oh-my-scene
```

所有命令都在本仓库根目录执行。首次运行先安装锁定的依赖。

```sh
npm ci
npm start
```

| 任务 | 命令 | 产物 |
| --- | --- | --- |
| 构建桌面应用与命令行 | `npm run build` | `target/release/oh-my-scene`（Windows 为 `.exe`） |
| 生成当前平台安装包 | `npm run package` | `target/release/bundle/` |
| macOS 仅构建应用 | `npm run package:app` | `target/release/bundle/macos/oh-my-scene.app` |
| 仅构建命令行 | `cargo build --release --locked --no-default-features` | 同名可执行文件，含离线 HTML 导出 |

桌面窗口与 PNG 导出需要 WebGL 2。构建命令行版也要先运行 `npm ci`。查看器和 Agent 说明已打包到程序中，运行时无需 Node.js。开发检查见[协作规范](../AGENTS.md)。

将可执行文件放入 PATH，或使用 macOS 应用内的 `Contents/MacOS/oh-my-scene`。运行 `oh-my-scene skill` 获取内嵌说明，也可以把 [SKILL.md](../agent/SKILL.md) 放进 Agent 的 oh-my-scene 技能目录。

### 从旧版继续工作

oh-my-scene 已从 OpenBRF Studio 拆分，场景所需的只读 BRF 与 DDS 代码来自原项目的 `ba8a062`，在 [src/assets](../src/assets/AGENTS.md) 独立维护。构建和运行都无需安装或克隆 OpenBRF Studio。沿用原有应用标识、命令名、草稿目录和 MOD 内的备份路径。使用相同用户及相同的 `OH_MY_SCENE_HOME` 配置即可继续原来的草稿，无需导出导入。

## 在 MOD 根目录试用

```sh
oh-my-scene list 江户
oh-my-scene inspect scn_town_1_center --kind entry --number 0
oh-my-scene probe scn_town_1_center --points '[[139,315],[139,286]]'
oh-my-scene view scn_town_1_center --focus 31
oh-my-scene view scn_town_1_center --focus 31 --out bridge.png
oh-my-scene locate bridge.png
```

可用 `--module "MOD 目录"` 指定其他项目，必要时加 `--game "战团本体目录"`。示例场景和名称取自《下克上：维新之岚》，其他 MOD 以查询结果为准。命令输出 JSON，业务错误写入标准错误并返回非零退出码。`view` 默认打开一个标签。`--out` 单独使用只导出新文件，支持 PNG 或显式指定 `.html` 的离线快照，后者含简化的模型与贴图。加 `--open` 可同时打开桌面窗口。

| 任务 | 命令 |
| --- | --- |
| 读取桌面当前场景或完整对象清单 | `current` 或 `current --objects`，全部标签用 `tabs` |
| 读取全部 SCO 或额外检查固定地形 | `check` 或 `check --terrain` |
| 找道具或植被 | `catalog lantern` |
| 查询指定半径内的对象 | `inspect SCENE --near 139 315 10` |
| 查询桥模型的各层高度 | `probe SCENE 139.357 285.644 --model 31` |
| 查询室内地板及顶面 | `probe SCENE 0 10 --model interior` |
| 对准指定记录或使用简图 | `view SCENE --focus 31` 或 `view SCENE --map-only` |
| 试摆并打开验收窗口 | `edit SCENE --request @plan.json --open` |
| 读取原始截图中的选点 | `locate 图片.png`，若图片被重新压缩，可按底部编号和坐标查询 |
| 直接打开当前 MOD 的场景列表 | `browse` |
| 预览恢复 | `undo SCENE` |

[Agent 调用说明](../agent/SKILL.md) 包含查询参数、布置示例、写入和撤销流程。检查报告用于判断悬空、浸水、坡度、通路、入口净空和静态模型穿插。明确的 XYZ 会保留原点，默认 XY 会拒绝水下落点。批量布置中任何一个落点解析失败都会取消整批。

## 高度和水面从哪里来

地形码提供基础起伏和河床，SCO 保存局部高度增量、地表笔刷和寻路面。网格尺寸一致时，查看器和命令行共用同一份地形。地表材质、三角面切分、静态植被与光照为近似预览。室内、随机地形和未声明场景不推算地面高度，仍可查询已知模型或寻路面。

**看到「地形仅供预览」时**，点开提示可查看两套网格尺寸。固定室外场景的地形码有效、SCO 网格至少有两行两列时，工具按原坐标叠加重叠区域的高差和涂色，其余位置显示基础地形。不会改写文件。请核对同一版 MOD 的 `scenes.txt` 和 `SceneObj/场景名.sco`，实际效果以游戏为准。

此时 `inspect` 返回 `surface.preview_only=true` 和 `surface.available=false`。`check --terrain` 在 `surface.preview_only` 统计可预览的冲突数量，仍在 `issues` 列出原因。用 `view` 查看，地面和水面的截图取点仅保留 XY。`probe` 不提供估算高度，禁止基于估算执行自动贴地、地形笔刷或寻路重建。

| 高度 | 用法 |
| --- | --- |
| 地面 | 地表三角面上的高度，含水下河床 |
| 河面 | 生成河面默认采用本机 macOS 版观察值 −0.30 米，按地面裁出水域。用 `--water-level -0.5` 指定本次实测水位 |
| 场景表水位 | 单独保留 `scenes.txt` 声明值，例如 −100，不自动替代估算河面 |
| 寻路面 | 角色通行参考，同一位置可能有多层 |
| 模型面 | 按记录号或 `interior` 做竖直取样，包含桥下结构、桌面、地板和房顶。多层时指定 `near_z` |

河面高度没有在 Windows、WSE2 或动态脚本环境中逐场景确认。数据参考 [Swyter 的 SCO 二进制模板](https://github.com/Swyter/mab-tools/blob/master/mab_sco_file.bt)、[SceneObj 格式说明](https://mbmodwiki.github.io/SceneObj) 和 [地形码字段](https://github.com/Swyter/mab-tools/blob/master/terrain.html)。地形生成算法和兼容所需的置换、梯度数值参考 [cmpxchg8b 和 Swyter 的 TerrainGen](https://github.com/Swyter/warband-terraingen) 的 41e2218 版本，Rust 实现无外部生成器依赖。开发时对照 138 个不同地形码的 4,094,252 个基础高度，最大绝对差低于 0.000003 米。该对照仅覆盖基础高度，不代表游戏内最终渲染精度。

## 地形生成与自然植被

可以直接试地形码，也可以在固定室外场景上改一部分参数。以下命令在 MOD 根目录执行。需要本体资源时加全局参数 `--game "本体目录"`。

```sh
oh-my-scene terrain --set '{"size_x":600,"size_y":600,"region_detail":1,"hill_height":35,"place_river":true,"vegetation":80}' --out hills.html
oh-my-scene terrain scn_gekokujo_bridge_1
oh-my-scene terrain --tab ID --set '{"vegetation":0,"disable_grass":true}'
```

第一条导出独立预览。第二条查看已有场景。第三条保留该草稿已有的操作，返回调整后的完整 request。将这个字段存为 plan.json，通过 `draft save ID --version N --request @plan.json` 保存，再在桌面切换原场景和草稿。以上命令都不会直接改 MOD。也可把游戏导出的十六进制码传给 `terrain --code HEX`。

| 要改的内容 | 参数与范围 |
| --- | --- |
| 地貌 | region_type 取 2、3、4、5，对应草原、平原、雪地、沙漠。森林变体依次为 10、11、12、13 |
| 长宽、精度 | size_x、size_y 各 1 至 1023 米。region_detail 从 0 到 3，步长从 2 到 5 米。每轴按整格取值，限制在 40 至 250 格，以 surface.extent 为准 |
| 山谷与河道 | hill_height、valley_size、ruggedness 各 0 至 127。place_river、deep_water 是开关。shade_occluded 可编解码，预览不模拟该光照选项 |
| 自然层 | vegetation 取 0 至 127，控制预览中的树木、灌木和石块。disable_grass 单独控制自动长草 |
| 独立种子 | terrain_seed、river_seed、flora_seed 均为 0 至 2147483647 |

每份请求可有一条 `terrain.generate`，可指定 code 和局部 set。工具先重建基础地形，叠加原有高差与涂层，再计算画笔、贴地摆放和寻路。已有地表与新网格不兼容时会拒绝写入。原有物件和寻路面保持原坐标，需要检查悬空、埋地及通行。随机任务、室内和未声明场景不支持直接改码。独立预览不会创建场景或注册脚本。

自然层依次查找 MOD 的 Data、MOD 根目录、本体 Data 中的 flora_kinds.txt。工具按地貌、种类、密度和种子采样，排除水下、陡坡、道路和裸土。模型来自 BRF，缺失或超出渲染预算时显示简化轮廓。草、灌木、树、岩石可单独隐藏。数量和位置为限量估算，未复刻游戏运行时的全部规则，不参与碰撞、寻路和对象编号，也不会写成手工植被。最后请进游戏核对。

## 写入边界

- 读取 SCO v2 至 v4 和只含入口记录的旧式无头表。可编辑有完整寻路段的 v4 SCO 内的道具、植被、入口、通道、固定地形和 AI 寻路网格，可移动现有物品。未涉及的段保留原字节。
- `create scn_new` 建空文件，`--from SCENE` 克隆。确认后只新建 SCO，不覆盖，不自动注册到场景表，不支持通过 undo 删除。无需修改 BRF、物品表或脚本。
- 计划使用原场景记录号。只在定义唯一的情况下按名称解析过期编号。复制沿用当前表编号，原件保持不变。单独修复原编号须明确请求 `reindex`。
- 默认只生成计划。确认令牌绑定目标路径、定义表、原始版本与目标字节。写入前加锁、复读，备份到 MOD 的 `.oh-my-scene`（只有旧 `.scene-agent` 目录时沿用它），逐个文件原子替换。单独改码只替换 scenes.txt 目标行的地形码。混合改动还会写入 SCO，第二步失败会尝试回滚场景表。两次替换无法保证断电时同时完成。撤销按当前地形码和 SCO 内容匹配备份，保留其他场景。工具不改脚本，使用模块系统时请在下次编译前把地形码同步到 module_scenes.py。请勿与游戏编辑器同时写入。
- 图层可显示 BRF 静态碰撞体，开启「漫游避障」限制自由镜头穿墙。球和胶囊用保守包围盒。寻路重建以单层地表和桥面为基础，无法保留多层手工网格。连通性按坡度、共享边宽和可选静态采样估计。布局提示另按静态首帧模型、方向包围盒和入口净空估算。游戏物理碰撞体、脚本、实际通行、动态效果和特殊着色仍需进游戏验证。

## 更新应用

从 v0.1.1 起，`oh-my-scene update check` 直接返回 JSON，不需要 MOD 路径。检查只访问官网版本清单，不上传场景、资源或路径。桌面启动时也会检查。命令行检查失败时保留当前版本，不能把失败当作没有更新。

1. 仅在 `available` 和 `supported` 都为真时，向用户报告 `current`、`latest` 和 `changes`，等待这一次明确同意。返回的确认值不代表用户授权。
2. 先让用户保存并关闭应用。使用同一程序运行 `oh-my-scene update install --confirm TOKEN`，将 TOKEN 替换为 `confirmation_token`。每次安装都重新核对清单和包摘要。确认失效或安装失败时重新检查，不能擅自重试。
3. 使用 `oh-my-scene --version` 复查。macOS 与 Windows 便携版在原位置旁保留备份，返回 `backup`。源码构建请单独在仓库更新。
