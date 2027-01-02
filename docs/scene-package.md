# 校验地图安装包

在安装到独立测试 MOD 前，核对交付文件、声明依赖、场景记录和道具表基线。本仓库的校验工具使用 Python 3 标准库，只读检查解压后的安装包，不执行安装器。

~~~sh
python3 tools/verify-scene-package.py PACKAGE_DIR --manifest manifest.json --module BASE_MOD
~~~

PACKAGE_DIR 是解压后的包目录。manifest.json 位于包内，BASE_MOD 是准备安装补丁的独立目标 MOD。命令在标准输出返回 JSON。退出码 0 表示 PASS，1 表示 FAIL，2 表示 INCOMPLETE。未提供目标 MOD 时无法核对兼容基线，不能得到完整 PASS。

## 描述包的内容

manifest 为 UTF-8 JSON，schema_version 为 1。未知字段、重复目标和不安全路径会被拒绝。

| 字段 | 内容 |
| --- | --- |
| files | 数组。每项包含包内相对 path、相对 MOD 的 target 和文件 sha256。列出拟安装的全部文件 |
| dependencies | 数组。每项 source 为 package 或 module，target 指安装后的相对路径，可选 sha256。package 依赖必须对应 files，module 依赖从 BASE_MOD 核对 |
| scene | id 为目标场景名，sco 为其 SCO target，record 含完整场景条目片段的包内 path 与 sha256，terrain_code 为配套地形码 |
| props | target 指向拟安装的 scene_props.txt，baselines 数组逐项包含兼容原表的 sha256 与 count |
| module_ini | 包含资源加载语句片段的包内 path 和 sha256 |

所有 sha256 使用文件字节的 64 位小写十六进制摘要。路径使用相对路径和正斜线，不使用绝对路径、上级目录、反斜线、符号链接或大小写重复别名。场景记录和加载语句是包内辅助片段，分别提供自己的摘要。--manifest 也接受位于包目录内的绝对路径。

例如，files 可以将包内 MOD补丁/SceneObj/scn_example.sco 映射为 SceneObj/scn_example.sco。dependencies 中显式列出自定义 Resource/example.brf 和 Textures/example.dds；原生资源列为 module 依赖，由指定 BASE_MOD 提供。使用实际文件名、目录和摘要生成清单，不要把示意名称当成现有资源。

加载语句片段支持 load_mod_resource 与 load_module_resource。每条语句对应的 Resource/*.brf 必须有声明依赖，相关文件也必须存在并满足摘要要求。该片段不是整个 module.ini。

## 保持场景和道具编号一致

scene.record 必须包含目标场景的完整四行记录，地形码与 scene.terrain_code 一致。SCO 必须映射到对应场景名，不能用另一个场景的文件替代。这里只核对记录格式、目标和文件摘要，SCO 中的地形网格仍需通过应用后回读核对。

props.baselines 描述允许接收补丁的原表。校验器核对 BASE_MOD 的道具表摘要和数量，并检查拟安装表保留每条原始道具及其完整脚本块前缀。重排原条目或修改原脚本块都会失败。原表前缀必须完整保留，追加部分与 SCO 的编号映射仍须通过草稿回读和实际加载验证。已安装同一目标表的 MOD 可再次通过基线检查，工具自身不会追加任何条目。

不能通过简单替换基线摘要来兼容不同 MOD。必须先完成资源合并和 SCO 编号迁移，再建立新的兼容基线与测试证据。

## 记录验证边界

这个工具检查清单声明的依赖，不解析 BRF 内部的材质和贴图，也不推断任意 SCO 的全部引用。清单作者应列齐资源，并结合草稿验证命令和实际加载检查。PASS 不证明安装器已正确实施安装、SCO 内部编号有效或玩法已通过。

通过只读检查后，在干净独立副本执行安装、重复安装和错误基线拒绝测试。保留安装前后文件摘要、备份和测试服实际版本。交付与测试服文件不一致时明确记录差异。完整步骤见[制作、验证与交付地图](map-production.md)。

维护工具时，从仓库根目录运行：

~~~sh
python3 -m unittest discover -s tests -p 'test_scene_package.py'
~~~

测试使用临时小包和合成字节，不读取本机游戏或地图。
