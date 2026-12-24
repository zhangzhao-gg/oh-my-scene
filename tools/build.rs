/*
 * [INPUT]: 项目内的前端依赖、工具脚本和 Tauri 配置
 * [OUTPUT]: 离线查看器、可选桌面资源和窗口元数据
 * [POS]: Cargo 构建入口，构建后运行应用无需 Node
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use std::process::Command;

fn main() {
    for input in [
        "viewer",
        "tools/bundle.mjs",
        "package.json",
        "package-lock.json",
        "node_modules/three/LICENSE",
    ] {
        println!("cargo:rerun-if-changed={input}");
    }
    let status = Command::new("node")
        .arg("tools/bundle.mjs")
        .status()
        .expect("构建需要 Node.js");
    assert!(status.success(), "请先在 oh-my-scene 根目录运行 npm ci");
    #[cfg(feature = "desktop")]
    tauri_build::build();
}
