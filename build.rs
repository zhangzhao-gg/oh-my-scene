/*
 * [INPUT]: Three.js、esbuild、查看器及 Tauri 配置
 * [OUTPUT]: 独立桌面与标签资源、可选离线导出脚本与窗口元数据
 * [POS]: 构建期生成静态资源，运行时无需 Node 或服务器
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use std::process::Command;
fn main() {
    println!("cargo:rerun-if-changed=viewer");
    println!("cargo:rerun-if-changed=../package-lock.json");
    println!("cargo:rerun-if-changed=../node_modules/three/LICENSE");
    let script = r#"
      const fs=require('node:fs'), build=require('esbuild').buildSync
      const options={bundle:true,format:'iife',minify:true,target:'es2020'}
      build({...options,entryPoints:['viewer/main.js'],outfile:process.env.OUT_DIR+'/viewer.js'})
      if(process.env.CARGO_FEATURE_DESKTOP){
        fs.mkdirSync('dist',{recursive:true})
        const read=file=>fs.readFileSync(file,'utf8')
        const save=(name,text)=>{
          const path='dist/'+name
          if(!fs.existsSync(path)||read(path)!==text)fs.writeFileSync(path,text)
        }
        const html=read('viewer/index.html').split('<script id="payload"')[0]
          .replace(/<meta http-equiv=.*\n/,'')
          .replace('<style>/*STYLE*/</style>','<link rel="stylesheet" href="viewer.css">')
        save('index.html',html+read('viewer/desktop/start.html')+'<script src="viewer.js"></script></body></html>')
        save('viewer.css',read('viewer/style.css')+'\n'+read('viewer/desktop/start.css')+'\n'+read('viewer/desktop/tabs.css'))
        save('viewer.js',build({...options,entryPoints:['viewer/desktop/boot.js'],write:false}).outputFiles[0].text)
        save('three-license.txt',read('../node_modules/three/LICENSE'))
      }"#;
    let ok = Command::new("node")
        .args(["-e", script])
        .status()
        .expect("构建需要 Node");
    assert!(ok.success(), "请先在仓库根目录运行 npm ci");
    #[cfg(feature = "desktop")]
    tauri_build::build()
}
