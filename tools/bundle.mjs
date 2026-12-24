/*
 * [INPUT]: viewer 源码、本地 Three.js、esbuild 及 Tauri 预构建参数或 Cargo 环境
 * [OUTPUT]: 离线内嵌脚本与 dist 下的 Tauri 静态资源
 * [POS]: 同一视口生成两个入口，只有桌面使用本机接口
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import {existsSync, mkdirSync, readFileSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {buildSync} from 'esbuild'

const read = file => readFileSync(file, 'utf8')
const options = {bundle:true, format:'iife', minify:true, target:'es2020'}
function save(name, text) {
  const path = join('dist', name)
  if (!existsSync(path) || read(path) !== text) writeFileSync(path, text)
}

function desktop() {
  const html = read('viewer/index.html').split('<script id="payload"')[0]
    .replace(/<meta http-equiv=.*\n/,'')
    .replace('<style>/*STYLE*/</style>','<link rel="stylesheet" href="viewer.css">')
  const css = ['style.css', 'desktop/start.css', 'desktop/tabs.css']
  const script = buildSync({...options, entryPoints:['viewer/desktop/boot.js'], write:false})
  mkdirSync('dist', {recursive:true})
  save('index.html', html+read('viewer/desktop/start.html')+'<script src="viewer.js"></script></body></html>')
  save('viewer.css', css.map(path => read(join('viewer',path))).join('\n'))
  save('viewer.js', script.outputFiles[0].text)
  save('three-license.txt', read('node_modules/three/LICENSE'))
}

// ---- Tauri 在调用 Cargo 前检查 dist。直接从 Cargo 构建时同样生成桌面资源。----
if (process.argv.includes('--desktop')) {
  desktop()
} else {
  buildSync({...options, entryPoints:['viewer/main.js'], outfile:join(process.env.OUT_DIR,'viewer.js')})
  if (process.env.CARGO_FEATURE_DESKTOP) desktop()
}
