/*
 * [INPUT]: A schematic snapshot and a local Native asset snapshot exported by the Rust viewer.
 * [OUTPUT]: A separate city preview with Native assets, inset sea walls and triangle-matched terrain support.
 * [POS]: Reuses parsed BRF/DDS data; never reads or writes a game installation directly.
 * [PROTOCOL]: Update this header and check AGENTS.md when changing this file.
 */
import {readFileSync,writeFileSync} from 'node:fs'
import {execFile} from 'node:child_process'
import {promisify} from 'node:util'
import {dirname,join,resolve} from 'node:path'
import {fileURLToPath} from 'node:url'
import {terrainSampler,insetCoast} from './terrain-sample.mjs'

const root=resolve(dirname(fileURLToPath(import.meta.url)),'..')
const houseMeshes=Object.fromEntries(Array.from({length:6},(_,i)=>['house_'+i,'stone_house_'+String.fromCharCode(97+i)]))
const replacements={...houseMeshes,cypress:'tree_a01',boat:'ship'}
const wallMesh='castle_f_battlement_a',towerMesh='castle_f_tower_a'
const wallLine=[[183,169],[156,241],[143,320],[136,398],[146,470],[164,527],[177,565]]
const city=[[190,130],[330,95],[470,115],[560,145],[650,220],[710,325],[690,405],[640,450],[550,480],[440,525],[320,565],[180,585],[130,530]]
const wallNames=new Set(['狄奥多西陆墙 · 主墙与塔楼','狄奥多西陆墙 · 外墙','南侧与博斯普鲁斯海墙','金角湾海墙'])

function bounds(parts,name){
  if(!Array.isArray(parts)||!parts.length)throw new Error(`Missing Native model: ${name}. Export it with the Rust viewer first.`)
  const min=[Infinity,Infinity,Infinity],max=[-Infinity,-Infinity,-Infinity]
  for(const part of parts){
    if(!part.p?.length||part.p.length%3)throw new Error(`Invalid model geometry: ${name}`)
    for(let i=0;i<part.p.length;i++){
      const v=part.p[i]
      if(!Number.isFinite(v))throw new Error(`Non-finite model geometry: ${name}`)
      min[i%3]=Math.min(min[i%3],v);max[i%3]=Math.max(max[i%3],v)
    }
  }
  const size=max.map((v,i)=>v-min[i])
  if(size.some(v=>v<.000001))throw new Error(`Empty model extent: ${name}`)
  return {min,size}
}

function fit(parts,source,target){
  const scale=target.size.map((v,i)=>v/source.size[i])
  return parts.map(part=>{
    const p=part.p.map((v,i)=>(v-source.min[i%3])*scale[i%3]+target.min[i%3])
    const n=[]
    for(let i=0;i<part.n.length;i+=3){
      const xyz=part.n.slice(i,i+3).map((v,a)=>v/scale[a]),length=Math.hypot(...xyz)||1
      n.push(...xyz.map(v=>v/length))
    }
    return {...part,p,n,uv:[...part.uv],i:part.i?[...part.i]:null}
  })
}

function tile(part){
  const uv=[]
  for(let i=0;i<part.p.length;i+=3){
    const normal=part.n.slice(i,i+3).map(Math.abs),axis=normal.indexOf(Math.max(...normal))
    const a=axis===0?1:0,b=axis===2?1:2
    uv.push(part.p[i+a]/4,part.p[i+b]/4)
  }
  return {...part,uv}
}

export function applyWarbandAssets(data,palette){
  const result=structuredClone(data)
  const sourceModels=palette.models||{},sourceTextures=palette.textures||{}
  const imported={...replacements,['native/'+wallMesh]:wallMesh,['native/'+towerMesh]:towerMesh}
  const extents={}
  for(const name of new Set(Object.values(imported))){
    extents[name]=bounds(sourceModels[name],name)
    for(const part of sourceModels[name]){
      if(!part.map||!sourceTextures[part.map])throw new Error(`Missing Native texture for ${name}: ${part.map||'(unassigned)'}`)
    }
  }
  const texture=name=>{
    const key=Object.keys(sourceTextures).find(key=>key.endsWith(':'+name))
    if(!key)throw new Error(`Missing Native texture: ${name}. Export matching Native materials first.`)
    return key
  }
  const paints={stone:texture('wall3'),white:texture('stucco_4'),roof:texture('roof_plates'),
    dome:texture('roof_plates'),gold:texture('roof_plates'),dark:texture('planks'),road:texture('wall3')}
  for(const [key,parts] of Object.entries(result.models)){
    result.models[key]=parts.map(part=>paints[part.map]?{...tile(part),map:paints[part.map]}:part)
  }
  for(const [target,name] of Object.entries(replacements)){
    const b=bounds(data.models[target],target)
    result.models[target]=fit(sourceModels[name],extents[name],{min:[-b.size[0]/2,-b.size[1]/2,0],size:b.size})
  }
  for(const name of [wallMesh,towerMesh]){
    result.models['native/'+name]=fit(sourceModels[name],extents[name],{min:[-.5,-.5,0],size:[1,1,1]})
  }
  const replacedObjects=result.original.filter(o=>Object.hasOwn(replacements,o.mesh)).length
  result.original=result.original.filter(o=>!wallNames.has(o.mesh))
  for(const name of wallNames)delete result.models[name]
  const ground=result.ground
  const elevation=terrainSampler(ground)
  let wallObjects=0
  const add=(name,mesh,x,y,size,angle)=>{
    const c=Math.cos(angle),s=Math.sin(angle)
    result.original.push({id:0,kind:'prop',name,mesh,position:[x,y,elevation(x,y)],rotation:[c,s,0,-s,c,0,0,0,1],scale:size,number:0,menu:0,body:'',hidden:false,placeholder:false,binding:null,conflict:false})
    wallObjects++
  }
  const walls=(name,points,height,width,towers)=>{
    for(let i=1;i<points.length;i++){
      const [a,b]=[points[i-1],points[i]],length=Math.hypot(b[0]-a[0],b[1]-a[1]),angle=Math.atan2(b[1]-a[1],b[0]-a[0])
      const n=Math.ceil(length/20)
      for(let j=0;j<n;j++){
        const t=(j+.5)/n
        add(name+' · Native城墙','native/'+wallMesh,a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t,[length/n+.2,width,height],angle)
      }
      if(towers)for(let d=0;d<length;d+=28){
        const t=d/length
        add(name+' · Native塔楼','native/'+towerMesh,a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t,[width*2,width*2,height+5],angle)
      }
    }
  }
  walls('狄奥多西主墙',wallLine,13,3.8,true)
  walls('狄奥多西外墙',wallLine.map(([x,y])=>[x-10,y]),8,2.5,false)
  walls('南侧与博斯普鲁斯海墙',insetCoast(city.slice(0,9),[410,330],16),5,1.7,true)
  walls('金角湾海墙',insetCoast(city.slice(8).concat([city[0]]).slice(0,5),[410,330],16),5,1.7,true)
  result.original.forEach((o,id)=>o.id=id)
  for(const layer of ground.layers){
    const source=palette.ground?.layers?.find(v=>v.name===layer.name)
    if(source?.map){layer.map=source.map;layer.scale=source.scale}
  }
  if(ground.river&&palette.ground?.river){
    ground.river.diffuse=palette.ground.river.diffuse
    ground.river.bump=palette.ground.river.bump
  }
  result.textures={...result.textures,...sourceTextures}
  const usedMaps=new Set(Object.values(result.models).flat().map(part=>part.map))
  for(const layer of ground.layers)usedMaps.add(layer.map)
  usedMaps.add(ground.river?.diffuse);usedMaps.add(ground.river?.bump)
  for(const key of Object.keys(result.textures))if(!usedMaps.has(key))delete result.textures[key]
  for(const key of usedMaps)if(key&&!result.textures[key])throw new Error(`Missing referenced texture: ${key}`)
  result.title=data.title+' · 战团 Native 素材'
  result.revision=data.revision+'-native-v1'
  result.assetSource={game:'Mount & Blade: Warband',module:'Native',models:imported,replacedObjects,wallObjects,
    retainedLandmarks:'Procedural landmark silhouettes; Native material textures'}
  return result
}

async function main(){
  const args=process.argv.slice(2),options={out:'.local/constantinople-warband'}
  for(let i=0;i<args.length;i++){
    const key=args[i]
    if(!['--assets','--out'].includes(key)||!args[i+1])throw new Error('Usage: node tools/render-constantinople-warband.mjs --assets snapshot.json [--out directory]')
    options[key.slice(2)]=args[++i]
  }
  if(!options.assets)throw new Error('Supply --assets with a local Native snapshot exported by the Rust viewer.')
  const palette=JSON.parse(readFileSync(resolve(options.assets),'utf8')),out=resolve(root,options.out)
  if(out===resolve(root,'.local/constantinople'))throw new Error('Use a separate output directory to preserve the procedural preview.')
  await promisify(execFile)(process.execPath,[join(root,'tools/generate-constantinople.mjs'),out],{cwd:root})
  const snapshot=join(out,'snapshot.json'),htmlPath=join(out,'constantinople.html')
  const data=applyWarbandAssets(JSON.parse(readFileSync(snapshot,'utf8')),palette)
  let html=readFileSync(htmlPath,'utf8')
  html=html.replace(/(<script id="payload" type="application\/json">)[\s\S]*?(<\/script>)/,(_,open,close)=>open+JSON.stringify(data).replaceAll('<','\\u003c')+close)
  html=html.replace('<summary>君士坦丁堡 · 约 1150</summary>','<summary>君士坦丁堡 · 战团 Native</summary>')
    .replace('<small>历史布局概念图。','<small>住宅、城墙、塔楼、树木和船使用战团 Native 模型。主要地标保留示意轮廓并使用游戏贴图。模型尺寸按示意布局调整，并非历史原貌。历史布局概念图。')
  writeFileSync(snapshot,JSON.stringify(data))
  writeFileSync(htmlPath,html)
  writeFileSync(join(out,'asset-source.json'),JSON.stringify(data.assetSource,null,2))
  writeFileSync(join(out,'README.md'),'# 君士坦丁堡 · 战团 Native 素材预览\n\n住宅、城墙、塔楼、树木和船来自本机 Native 模型与贴图。主要地标保留程序化示意轮廓并使用游戏贴图，模型按布局缩放，不是历史复原或可写入游戏的关卡。\n\n打开 constantinople.html 查看，asset-source.json 记录模型映射。本目录包含游戏素材，仅作为本机预览；未改写游戏或 MOD。\n')
  console.log(JSON.stringify({out,objects:data.original.length,models:Object.keys(data.models).length,textures:Object.keys(data.textures).length,assetSource:data.assetSource}))
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))main().catch(error=>{console.error(error.message);process.exitCode=1})
