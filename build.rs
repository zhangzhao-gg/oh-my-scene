/*
 * [INPUT]: 根目录的 Three.js 和 esbuild、viewer/main.js
 * [OUTPUT]: OUT_DIR 下的离线脚本
 * [POS]: 仅构建时需要 Node，运行时不启动服务
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use std::process::Command;
fn main() {
    println!("cargo:rerun-if-changed=viewer");
    println!("cargo:rerun-if-changed=../package-lock.json");
    let script = r#"require('esbuild').buildSync({
        entryPoints:['viewer/main.js'],bundle:true,format:'iife',minify:true,
        outfile:process.env.OUT_DIR+'/viewer.js',target:'es2020'
    })"#;
    let ok = Command::new("node")
        .args(["-e", script])
        .status()
        .expect("构建需要 Node");
    assert!(ok.success(), "请先在仓库根目录运行 npm ci");
}
