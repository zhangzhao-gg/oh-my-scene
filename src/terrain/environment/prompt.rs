/*
 * [INPUT]: 一句中英文地形描述
 * [OUTPUT]: 有界、确定性的地形参数与摘要，识别无植被和否定地貌，拒绝含里和英里的数字尺寸与道路
 * [POS]: 本地关键词生成，不调用模型或写入 MOD
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use anyhow::{Result, ensure};
use serde_json::{Value, json};

pub(super) struct Description {
    pub settings: Value,
    pub summary: String,
}

fn contains(text: &str, words: &[&str]) -> bool {
    words.iter().any(|word| text.contains(word))
}
fn english_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|token| token == word)
}
fn numeric_size(text: &str) -> bool {
    const NUMERALS: &str = "零〇一二三四五六七八九十百千万亿两壹贰叁肆伍陆柒捌玖拾佰仟萬億";
    text.chars().any(char::is_numeric)
        || text.char_indices().any(|(i, c)| {
            if !NUMERALS.contains(c) {
                return false;
            }
            let rest = text[i..].trim_start_matches(|c| NUMERALS.contains(c));
            text[i..]
                .chars()
                .take_while(|c| NUMERALS.contains(*c))
                .take(2)
                .count()
                > 1
                || ["米", "公尺", "公里", "里", "英里", "m", "×", "x", "乘"]
                    .iter()
                    .any(|unit| rest.trim_start().starts_with(unit))
        })
}

pub(super) fn parse(text: &str) -> Result<Description> {
    let text = text.trim().to_lowercase();
    ensure!(
        !text.is_empty() && text.chars().count() <= 500 && !text.chars().any(char::is_control),
        "请输入 1 至 500 个字符的单行地形描述"
    );
    ensure!(
        !contains(&text, &["城堡", "村庄", "道路", "公路", "城镇", "建筑"])
            && !["castle", "village", "road", "town", "building"]
                .iter()
                .any(|word| english_word(&text, word)),
        "本地生成目前支持地形、河流与植被密度，不支持建筑、道路或城镇"
    );
    let biomes: &[(&str, u32, &[&str])] = &[
        ("雪地", 4, &["雪", "snow"]),
        ("沙漠", 5, &["沙漠", "荒漠", "desert"]),
        ("森林", 11, &["森林", "林地", "forest", "woodland"]),
        ("草原", 2, &["草原", "steppe"]),
    ];
    let mountains = &["山", "mountain"];
    let hills = &["丘陵", "起伏", "hill"];
    let plains = &["平原", "平坦", "plain", "flat"];
    for prefix in ["无", "不要", "没有", "no ", "without "] {
        for feature in biomes
            .iter()
            .flat_map(|(_, _, words)| words.iter())
            .chain(mountains)
            .chain(hills)
            .chain(plains)
        {
            ensure!(
                !text.contains(&format!("{prefix}{feature}")),
                "暂不支持否定地貌，请直接描述目标地貌，例如：平坦草原无河流"
            );
        }
    }
    ensure!(
        !numeric_size(&text),
        "当前尺寸支持“小型、中型、大型”，暂不支持数字尺寸"
    );
    let selected: Vec<_> = biomes
        .iter()
        .filter(|(_, _, words)| contains(&text, words))
        .collect();
    ensure!(
        selected.len() <= 1,
        "请为一张地图选择一种地貌：雪地、沙漠、森林或草原"
    );
    let (biome, region) = selected
        .first()
        .map_or(("平原", 3), |entry| (entry.0, entry.1));
    let mountains = contains(&text, mountains);
    let hills = contains(&text, hills);
    let plains = contains(&text, plains);
    ensure!(
        !(mountains && plains),
        "平坦与山地描述冲突，请选择一种起伏程度"
    );
    let (relief, height, ruggedness) = if mountains {
        ("山地", 95, 65)
    } else if hills {
        ("丘陵", 40, 24)
    } else if plains {
        ("平坦", 4, 2)
    } else {
        ("缓坡", 25, 12)
    };
    let no_river = contains(
        &text,
        &["无河", "不要河", "没有河", "no river", "without river"],
    );
    let river = !no_river && contains(&text, &["河", "river"]);
    let barren = contains(
        &text,
        &[
            "无植被",
            "没有植被",
            "不要植被",
            "no vegetation",
            "without vegetation",
            "barren",
        ],
    );
    let dense = contains(&text, &["茂密", "浓密", "dense"]);
    let sparse = contains(&text, &["稀疏", "sparse"]);
    ensure!(!(barren && dense), "无植被与茂密植被描述冲突");
    ensure!(!(dense && sparse), "茂密与稀疏植被描述冲突");
    let vegetation = if barren {
        0
    } else if dense {
        90
    } else if sparse {
        12
    } else if region == 11 {
        65
    } else {
        25
    };
    let small = contains(&text, &["小型", "小地图", "small"]);
    let large = contains(&text, &["大型", "大地图", "large"]);
    ensure!(
        !(small && large),
        "地图尺寸描述冲突，请选择小型、中型或大型"
    );
    let size = if small {
        160
    } else if large {
        640
    } else {
        320
    };
    ensure!(
        !selected.is_empty()
            || mountains
            || hills
            || plains
            || river
            || no_river
            || barren
            || dense
            || sparse,
        "未识别地形。可试：小型雪山与河流、平坦草原无河流、沙漠丘陵"
    );
    let digest = crate::project::hash(&[text.as_bytes()]);
    let seed = |at| u32::from_str_radix(&digest[at..at + 8], 16).unwrap() & 0x7fff_ffff;
    Ok(Description {
        settings: json!({
            "region_type":region,"hill_height":height,"ruggedness":ruggedness,
            "valley_size":30,"vegetation":vegetation,"disable_grass":barren,
            "place_river":river,"deep_water":false,"size_x":size,"size_y":size,
            "region_detail":2,
            "terrain_seed":seed(0),"river_seed":seed(8),"flora_seed":seed(16)
        }),
        summary: format!(
            "{biome} · {relief} · {} · {}×{} 米 · 植被密度 {vegetation}；自然植被需关联本体资源",
            if river { "河流" } else { "无河流" },
            size,
            size
        ),
    })
}
