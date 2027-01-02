# NeoGK 道具参数表

本页整理自《GK 编辑手册》（gk编辑文档.docx）。原文未注明服务端版本。道具的第一列 A 对应 `var_no1`（也写作 `var_no`），第二列 B 对应 `var_no2`。用 oh-my-scene 查看道具时，分别读 `number` 和 `menu`。相同编号在不同道具上有不同含义。

| 要查什么 | 对应表格 |
| --- | --- |
| 器械零件、缩放和数量 | [五种攻城器械](gk-scene-notes.md#攻城器械配方)、[连弩弹药](#连弩弹药) |
| 传送、伤害、治疗、升降台、转台 | [机关和出生点](gk-scene-notes.md#机关和出生点速查) |
| 天空、声音、光照、镜头 | [活动点](#活动点) |
| 吊灯、倒树、骷髅、火焰、钟声 | [互动与特效](#互动与特效) |
| 城墙倒塌后清除附属物 | [破坏联动](#破坏联动) |
| 武器、食物、马匹及修饰词 | [物品与马匹](#物品与马匹) |
| 复活船、固定甲板和联机测试 | [船只](gk-scene-notes.md#破坏补给和船只)、[验收步骤](gk-scene-notes.md#实图验收) |

## 连弩弹药

连弩的 `itm_sniper_crossbow` 和刷新点 `spr_zz_active_point` 都用 `[6,B]`。两者的 B 必须完全相同。例如连射普通箭时，两处都填 `[6,60]`。游戏编辑器中要切换到 **item** 才能选中弩。

| 弹药 | 单发 B | 连射 B |
| --- | --- | --- |
| 石头 | 0 至 9 | 50 至 59 |
| 箭 | 10 至 19 | 60 至 69 |
| 弩箭 | 20 至 29 | 70 至 79 |
| 飞镖 | 30 至 39 | 80 至 89 |
| 子弹 | 40 至 49 | 90 至 99 |
| 火箭 | 无 | 100 至 109 |
| 火弩箭 | 无 | 110 至 119 |
| 标枪 | 无 | 120 至 127 |

## 活动点

`spr_zz_active_point` 的 A 为 0 时默认白天。早晨、白天、傍晚、夜晚、午夜分别用 10 至 15、20 至 25、30 至 35、40 至 45、50 至 55。各时段的天气与个位数对应关系见[天气、声音和镜头](gk-scene-notes.md#天气声音和镜头)。

选天空和环境音时分别放置活动点。例如用 `[21,5]` 设置白天蓝天，用 `[60,9]` 播放海洋声。A 为 59 时，缩放 X、Y、Z 分别控制红、绿、蓝，各取 0.01 至 10。A 为 61 时，活动点决定开场镜头的位置。

| B | 天空与雾色（A 为时段值） | 环境音（A 为 60） |
| --- | --- | --- |
| 0 | 晴朗 | 竞技场 |
| 1 | 薄雾1 | 城镇 |
| 2 | 薄雾2 | 森林 |
| 3 | 薄雾3 | 鸟鸣1 |
| 4 | 晨雾 | 鸟鸣2 |
| 5 | 蓝天 | 夜晚 |
| 6 | 少云 | 下雨 |
| 7 | 暴风雨 | 河流 |
| 8 | 暮光1 | 瀑布 |
| 9 | 暮光2 | 海洋 |
| 10 | 日落 | 海边 |
| 11 | 月光 | 海鸥 |
| 12 | 午夜 | 风 |
| 13 | 绿色 | 大风 |
| 14 | 森林 | 蛙鸣 |
| 15 | 沙漠风暴 | 未列出 |

## 互动与特效

| 道具 | 参数 | 触发方式与效果 |
| --- | --- | --- |
| `spr_chandelier_tavern` | A=1 | 用远程武器射断绳索，吊灯落下可砸死下方玩家 |
| `spr_obstacle_fallen_tree_b` | A=1 | 砍倒后可作桥或梯子。检查倒向和落点，树会砸伤下方玩家 |
| `spr_dish_metal` | A=1 | 用武器敲击时发出锣声 |
| `spr_skeleton_a` | A=0 或 1 | 0 为装饰。1 会飞向玩家并吸取生命，可用近战或远程武器消灭 |
| `spr_dungeon_water_drops` | A=1 至 4 | 1 为鱼群，初始 Z 设为 0，开局自动调高。2、3、4 依次为薄雾、云、厚云 |
| `spr_Village_fire_big` | A=1、2、3 | 依次为红、绿、蓝火焰，默认红色。名称大小写沿用原文 |
| `spr_church_tower_a` | B=126 或 127 | 回合结束时，126 播放教堂钟声，127 播放日本锣声。B 还用于破坏联动，检查同号对象 |
| `spr_weavery_dye_pool_b` | `[75,B]` | 用同参数的 `spr_crude_fence_small_b` 倾倒热油或沸水 |

## 破坏联动

下表的组别与参数列 A、B 无关。父物体和子物体的第二列填同一个 1 至 127 的数，填 0 关闭联动。同组物体之间不联动。

| 父物体分组 | 被摧毁时一并清除的组别 |
| --- | --- |
| A 组 | B、C、D、E 组 |
| B 组 | C、D、E 组 |

例如把城墙 `spr_castle_battlement_a` 设为 `[12,5]`，木桶 `spr_barrel` 设为 `[1,5]`。城墙有 1200 点耐久。打破木桶只掉食物，打破城墙则会清除尚在墙上的木桶。相邻独立墙段用另一个编号。

- A、B 组结构和 D 组下列门墙用正数 A × 100 计算耐久。门墙从 `spr_castle_f_door_a` 到 `spr_arabian_castle_battlement_section_a` 共九项，A=0 时默认 2000。成对的门共用 B，有绞盘时也要核对配对编号。
- D 组的盾牌、木障和栅栏用 A=0 禁止破坏，A=1 允许手持武器破坏。原文另列 `spr_wood_heap_b`，提示用作可破坏木堆时有问题，未说明具体表现。
- D 组从 `spr_box_a` 到 `spr_winery_middle_barrel` 的四种容器用 A=1，打破后掉落食物。`spr_locked_player_chest` 用 A=1，打破后掉落随机武器。
- E 组被毁时会涉及配套的 `spr_winch_b`。双扇门若仍有一扇完好，绞盘保留。

以下清单按原文顺序排列。原文在 D 组把栅栏简写为 `crude_fence_small` 和 `crude_fence_small_b`，表中按第 8 节补上前缀。活动梯原文写作 `sprsiege_ladder_move_*`，使用前按目标 MOD 的 `scene_props.txt` 核对拼写。

### 分组待核对

原文把以下道具同时列在 A、B 两组。若要让它们带动 B 组物体，先核对目标服脚本，再在游戏中验证。后两份清单已移除这些重名项。

```text
spr_arabian_passage_house_a
spr_arabian_village_hut
spr_arabian_wall_a
spr_city_swad_passage_01
spr_courtyard_gate_a
spr_courtyard_gate_b
spr_courtyard_gate_c
spr_courtyard_gate_snowy
spr_passage_house_a
spr_passage_house_c
spr_passage_house_d
spr_rhodok_house_passage_a
spr_small_wall_b
spr_snowy_house_i
spr_snowy_wall_a
spr_village_wall_a
```

### A 组城墙与塔楼

```text
spr_arabian_castle_battlement_a
spr_arabian_castle_battlement_b_destroyed
spr_arabian_castle_battlement_d
spr_castle_e_battlement_a
spr_castle_e_battlement_a_destroyed
spr_castle_e_battlement_c
spr_castle_battlement_a
spr_castle_battlement_b
spr_castle_battlement_c
spr_castle_battlement_a_destroyed
spr_castle_battlement_b_destroyed
spr_battlement_a
spr_battlement_a_destroyed
spr_castle_f_battlement_a
spr_castle_f_battlement_a_destroyed
spr_castle_f_battlement_b
spr_castle_f_battlement_c
spr_castle_f_gatehouse_a
spr_gate_house_b
spr_castle_h_battlement_a
spr_castle_h_battlement_a2
spr_castle_h_battlement_c
spr_castle_h_battlement_b
spr_castle_h_battlement_b2
spr_snowy_castle_battlement_a
spr_snowy_castle_battlement_a_destroyed
spr_snowy_castle_battlement_b
spr_castle_g_battlement_a
spr_castle_g_battlement_b
spr_castle_g_battlement_c
spr_castle_i_battlement_a
spr_castle_i_battlement_c
spr_earth_wall_a
spr_earth_wall_a2
spr_earth_wall_b
spr_earth_wall_b2
spr_arabian_castle_battlement_c
spr_castle_battlement_stairs_a
spr_castle_battlement_stairs_b
spr_castle_f_battlement_d
spr_snowy_castle_battlement_stairs_a
spr_snowy_castle_battlement_stairs_b
spr_castle_g_battlement_a1
spr_castle_i_battlement_a1
spr_castle_e_tower
spr_stone_minaret_a
spr_church_tower_a
spr_arabian_castle_corner_a
spr_arabian_castle_corner_b
spr_arabian_castle_gate_house_a
spr_castle_e_gate_house_a
spr_castle_e_corner
spr_castle_e_corner_b
spr_castle_e_corner_c
spr_arena_tower_a
spr_arena_tower_b
spr_castle_battlement_corner_a
spr_castle_battlement_corner_b
spr_castle_battlement_corner_c
spr_castle_f_battlement_corner_a
spr_castle_f_battlement_corner_b
spr_castle_f_battlement_corner_c
spr_castle_f_tower_a
spr_gate_house_a
spr_gatehouse_b
spr_gatehouse_new_a
spr_gatehouse_new_b
spr_round_tower_a
spr_small_round_tower_a
spr_castle_h_corner_a
spr_castle_h_corner_c
spr_castle_h_gatehouse_a
spr_gatehouse_new_snowy_a
spr_snowy_castle_battlement_corner_a
spr_snowy_castle_battlement_corner_b
spr_snowy_castle_battlement_corner_c
spr_snowy_castle_gate_house_a
spr_snowy_castle_round_tower_a
spr_snowy_castle_tower_a
spr_castle_g_corner_a
spr_castle_g_corner_c
spr_castle_g_tower_a
spr_castle_g_gate_house
spr_castle_i_corner_a
spr_castle_i_corner_c
spr_castle_i_tower_a
spr_castle_i_gate_house
spr_arena_tower_c
spr_earth_gate_house_a
spr_earth_gate_house_b
spr_earth_tower_a
spr_earth_tower_small_a
spr_earth_tower_small_b
spr_castle_f_battlement_e
```

### B 组桥梁与矮墙

```text
spr_bridge_b
spr_bridge_modular_a
spr_destroy_bridge_a
spr_destroy_bridge_b
spr_bridge_wooden
spr_bridge_wooden_snowy
spr_brewery_bucket_platform_a
spr_suspension_bridge_a
spr_small_wall_a
spr_small_wall_c
spr_small_wall_connect_a
spr_small_wall_c_destroy
spr_small_wall_f
spr_small_wall_f2
spr_village_wall_b
spr_castle_h_battlement_barrier
spr_viking_stable_a
```

### C 组附属物与补给

```text
spr_arabian_castle_stairs
spr_arabian_castle_stairs_b
spr_arabian_castle_stairs_c
spr_arabian_village_stairs
spr_castle_e_stairs_a
spr_castle_f_stairs_a
spr_castle_f_wall_stairs_a
spr_castle_f_wall_stairs_b
spr_castle_f_wall_way_a
spr_castle_f_wall_way_b
spr_castle_h_stairs_a
spr_castle_h_stairs_b
spr_castle_stairs_a
spr_castle_stairs_b
spr_earth_stairs_a
spr_earth_stairs_b
spr_earth_stairs_c
spr_ramp_12m
spr_ramp_14m
spr_small_round_tower_roof_a
spr_snowy_castle_stairs_a
spr_square_tower_roof_a
spr_stairs_a
spr_stairs_arch_a
spr_stone_stairs_b
spr_stone_step_a
spr_square_stairs_a
spr_table_trestle_small
spr_torch
spr_torch_night
spr_brazier_with_fire
spr_bed_a
spr_apple_a
spr_apple_b
spr_cabbage
spr_door_destructible
spr_weavery_dye_pool_b
```

### D 组活动梯、门墙与容器

```text
sprsiege_ladder_move_6m
sprsiege_ladder_move_8m
sprsiege_ladder_move_10m
sprsiege_ladder_move_12m
sprsiege_ladder_move_14m
spr_castle_f_door_a
spr_castle_f_door_b
spr_castle_f_sally_door_a
spr_castle_e_sally_door_a
spr_earth_sally_gate_left
spr_earth_sally_gate_right
spr_viking_keep_destroy_sally_door_right
spr_viking_keep_destroy_sally_door_left
spr_arabian_castle_battlement_section_a
spr_stand_cloth
spr_siege_large_shield_a
spr_arena_barrier_a
spr_arena_barrier_b
spr_arena_barrier_c
spr_siege_wall_a
spr_tree_house_guard_b
spr_arabian_ramp_a
spr_arabian_ramp_b
spr_chair_trunk_b
spr_table_trunk_a
spr_railing_a
spr_crude_fence_small
spr_crude_fence_small_b
spr_box_a
spr_barrel
spr_snowy_barrel_a
spr_winery_middle_barrel
spr_locked_player_chest
spr_chandelier_tavern
```

### E 组闸门与吊桥

```text
spr_portcullis
spr_drawbridge
spr_gatehouse_door_left
spr_gatehouse_door_right
```

## 物品与马匹

打破生成器后，第一列 A 决定掉落内容，第二列 B 决定修饰词。先选道具，再查对应列。例如 `spr_apple_a [4,0]` 给练习斧，`spr_apple_b [4,0]` 给钢弩箭，`spr_cabbage [4,0]` 给鞍马。B=0 均表示无修饰。

### 武器与食物

表中保留英文名称，便于检索。原文将第二组的 24 至 31 合称为同一种盾的八个变体，未细分外观。第二组 62 至 68 为食物，原文称靠后的食物通常恢复更多生命。空缺表示手册没有列出该编号。

| A | `spr_apple_a` | `spr_apple_b` |
| --- | --- | --- |
| 1 | 1h practice sword | khergit arrows |
| 2 | 2h practice sword | barbed arrows |
| 3 | practice dagger | bodkin arrows |
| 4 | practice axe | steel bolts |
| 5 | practice staff | cartridges |
| 6 | practice shield | cudgel |
| 7 | practice bow | hammer |
| 8 | practice crossbow | club |
| 9 | practice javelin | winged mace |
| 10 | fire arrows(practice arrows) | spiked mace |
| 11 | fire bolts(practice bolts) | military hammer |
| 12 | arrows | maul |
| 13 | bolts | sledgehammer |
| 14 | wooden stick | pickaxe |
| 15 | great hammer | spiked cudgel |
| 16 | morningstar | fighting pick |
| 17 | military pick | hand axe |
| 18 | sickle | fighting axe |
| 19 | cleaver | axe |
| 20 | knife | soldier's cleaver |
| 21 | dagger | hafted blade 2 |
| 22 | falchion | broadhead spear |
| 23 | scimitar | warhammer/bec de corbin |
| 24 | elite scimitar | Reinforced Battle Shield 变体 |
| 25 | sarranid sword | Reinforced Battle Shield 变体 |
| 26 | sarranid arming sword | Reinforced Battle Shield 变体 |
| 27 | sarranid cav sword | Reinforced Battle Shield 变体 |
| 28 | sarranid guard sword | Reinforced Battle Shield 变体 |
| 29 | great sword | Reinforced Battle Shield 变体 |
| 30 | sword of war | Reinforced Battle Shield 变体 |
| 31 | hatchet | Reinforced Battle Shield 变体 |
| 32 | voulge | plain round shield |
| 33 | battle axe | plain kite shield |
| 34 | war axe | heavy kite shield |
| 35 | two-handed sword | plain heater shield |
| 36 | khergit long sabre | knightly heater shield |
| 37 | sarranid long sabre | plain board shield |
| 38 | war cleaver | plain cavalry shield |
| 39 | military cleaver | elite cavalry shield |
| 40 | military sickle | war darts |
| 41 | bastard sword | heavy throwing axes |
| 42 | heavy bastard sword | throwing daggers |
| 43 | one-handed war axe | hunting bow |
| 44 | one-handed battleaxe | short bow |
| 45 | great axe | nomad bow |
| 46 | great long axe | long bow |
| 47 | bardiche | khergit bow |
| 48 | great bardiche | strong bow |
| 49 | long voulge | war bow |
| 50 | great long bardiche | hunting crossbow |
| 51 | hafted blade | light crossbow |
| 52 | shortened military scythe | crossbow |
| 53 | sword | heavy crossbow |
| 54 | short sword | siege crossbow |
| 55 | arming sword | flintlock pistol |
| 56 | short arming sword | torch |
| 57 | long arming sword | lyre |
| 58 | nordic sword | lute |
| 59 | nordic short sword | strange sword |
| 60 | nordic war sword | strange greatsword |
| 61 | nordic short war sword | strange short sword |
| 62 | nomad sabre | smoked_fish |
| 63 | sabre | apples |
| 64 | heavy sabre | dried_meat |
| 65 | spiked club | bread |
| 66 | knobbed mace | cheese |
| 67 | spiked mace | sausages |
| 68 | winged mace | chicken |
| 69 | spiked staff | — |
| 70 | long spiked club | — |
| 71 | long-hafted knobbed mace | — |
| 72 | long-hafted spiked mace | — |
| 73 | iron mace (2h) | — |
| 74 | iron mace (1h) | — |
| 75 | iron battleaxe (1h) | — |
| 76 | iron waraxe (1h) | — |
| 77 | sarranid battleaxe (2h) | — |
| 78 | sarrnid waraxe (2h) | — |
| 79 | scythe | — |
| 80 | pitchfork | — |
| 81 | military fork | — |
| 82 | battle fork (lol) | — |
| 83 | jousting lance (blunt) | — |
| 84 | double-sided lance | — |
| 85 | light lance | — |
| 86 | lance | — |
| 87 | heavy lance | — |
| 88 | great lance | — |
| 89 | pike | — |
| 90 | ashwood pike | — |
| 91 | awlpike | — |
| 92 | long awlpike | — |
| 93 | glaive | — |
| 94 | poleaxe | — |
| 95 | polehammer | — |
| 96 | staff | — |
| 97 | quarterstaff | — |
| 98 | iron staff | — |
| 99 | shortened spear | — |
| 100 | spear | — |
| 101 | bamboo spear | — |
| 102 | war spear | — |
| 103 | military scythe | — |
| 104 | nordic shield | — |
| 105 | fur-covered shield | — |
| 106 | steel shield | — |
| 107 | old round shield | — |
| 108 | round shield | — |
| 109 | heavy round shield | — |
| 110 | huscarl's round shield | — |
| 111 | old kite shield | — |
| 112 | kite shield | — |
| 113 | knightly kite shield | — |
| 114 | old heater shield | — |
| 115 | heater shield | — |
| 116 | heavy heater shield | — |
| 117 | old board shield | — |
| 118 | board shield | — |
| 119 | heavy board shield | — |
| 120 | cavalry shield | — |
| 121 | darts | — |
| 122 | javelin | — |
| 123 | throwing spears | — |
| 124 | jarid | — |
| 125 | stones | — |
| 126 | throwing axes | — |
| 127 | light throwing axes | — |

### 马匹

| A | `spr_cabbage` |
| --- | --- |
| 1 | warmblood stallion |
| 2 | sarranid thoroughbred |
| 3 | sumpter horse |
| 4 | saddle horse |
| 5 | steppe horse |
| 6 | desert horse |
| 7 | courser |
| 8 | sarranid horse |
| 9 | hunter |
| 10 | warhorse |
| 11 | charger |
| 12 | sarranian warhorse |
| 13 | steppe charger |

### 修饰词

物品与马匹各用一套编号。原文未列出每种物品支持哪些修饰词。

| B | 两种苹果 | 卷心菜 |
| --- | --- | --- |
| 0 | none | no modifier |
| 1 | cracked | — |
| 2 | rusty | — |
| 3 | bent | — |
| 4 | chipped | — |
| 5 | battered | — |
| 6 | poor | — |
| 7 | crude | — |
| 8 | old | — |
| 9 | cheap | — |
| 10 | fine | — |
| 11 | well-made | — |
| 12 | sharp | — |
| 13 | balanced | — |
| 14 | tempered | — |
| 15 | deadly | — |
| 16 | exquisite | — |
| 17 | masterwork | — |
| 18 | heavy | — |
| 19 | strong | — |
| 20 | powerful | — |
| 30 | — | lame |
| 31 | — | swaybacked |
| 32 | — | stubborn |
| 33 | — | timid |
| 34 | — | meek |
| 35 | — | spirited |
| 36 | — | champion |
| 42 | large bag | — |
