/*
 * [INPUT]: 合成四顶点高度、两层寻路面、桌面 Agent 入口和离线查看器的地形函数
 * [OUTPUT]: 地形、导航、提示词、场景查询、海墙支撑与住宅净空、游戏素材和相对路径安装的回归断言
 * [POS]: Node 无窗口验证，不读取本机游戏数据
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import {bindPrompt,visibleScene} from '../viewer/desktop/agent.js'
import test from 'node:test'
import assert from 'node:assert/strict'
import {execFile} from 'node:child_process'
import {mkdtempSync,readFileSync,rmSync,writeFileSync,chmodSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {Script} from 'node:vm'
import {promisify} from 'node:util'
import * as T from 'three'
import {terrain,makeWater,profile,reviewPoint} from '../viewer/ground.js'
import {applyWarbandAssets} from '../tools/render-constantinople-warband.mjs'
import {terrainSampler} from '../tools/terrain-sample.mjs'

const bytes=values=>Buffer.from(values).toString('base64')
function footprint(positions,o){
  const r=o.rotation,matrix=new T.Matrix4().makeBasis(new T.Vector3(...r.slice(0,3)),new T.Vector3(...r.slice(3,6)),new T.Vector3(...r.slice(6)))
    .scale(new T.Vector3(...o.scale)).setPosition(...o.position)
  const points=[]
  for(let i=0;i<positions.length;i+=3){const p=new T.Vector3(...positions.slice(i,i+3)).applyMatrix4(matrix);points.push([p.x,p.y])}
  points.sort((a,b)=>a[0]-b[0]||a[1]-b[1])
  const cross=(a,b,c)=>(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0])
  const half=points=>{const hull=[];for(const p of points){while(hull.length>1&&cross(hull.at(-2),hull.at(-1),p)<=0)hull.pop();hull.push(p)}return hull.slice(0,-1)}
  return [...half(points),...half(points.toReversed())]
}
function overlaps(a,b){
  return ![a,b].some(polygon=>polygon.some((p,i)=>{
    const q=polygon[(i+1)%polygon.length],axis=[q[1]-p[1],p[0]-q[0]]
    const extent=points=>points.map(p=>p[0]*axis[0]+p[1]*axis[1])
    const aa=extent(a),bb=extent(b)
    return Math.max(...aa)<Math.min(...bb)||Math.max(...bb)<Math.min(...aa)
  }))
}
function assertCoastalHousingClear(data){
  const walls=[]
  for(const o of data.original.filter(o=>o.name.includes('海墙'))){
    for(const part of data.models[o.mesh]){
      const size=o.mesh.startsWith('native/')?part.p.length:108
      for(let i=0;i<part.p.length;i+=size)walls.push(footprint(part.p.slice(i,i+size),o))
    }
  }
  assert(walls.length>0)
  for(const o of data.original.filter(o=>o.mesh.startsWith('house_'))){
    const house=footprint(data.models[o.mesh].flatMap(part=>part.p),o)
    assert(!walls.some(wall=>overlaps(house,wall)),`住宅与海墙相交 ${o.name} ${o.position.slice(0,2)}`)
  }
}
test('生成的城市 HTML 保留有效脚本和完整场景数据',async t=>{
  const out=mkdtempSync(join(tmpdir(),'oh-my-scene-html-'))
  t.after(()=>rmSync(out,{recursive:true,force:true}))
  await promisify(execFile)(process.execPath,[fileURLToPath(new URL('../tools/generate-constantinople.mjs',import.meta.url)),out])
  const html=readFileSync(join(out,'constantinople.html'),'utf8')
  const scripts=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)]
  assert.equal(scripts.length,3)
  assert.deepEqual(JSON.parse(scripts[0][2]),JSON.parse(readFileSync(join(out,'snapshot.json'),'utf8')))
  assert.equal(typeof JSON.parse(scripts[1][2]),'string')
  assert.doesNotThrow(()=>new Script(scripts[2][2]))
  assert(!scripts[2][2].includes('/*SCRIPT*/'))
  const schematic=JSON.parse(scripts[0][2]),displayed=terrain(schematic.ground,new Map())
  await t.test('城区住宅完整足迹避开内移海墙及塔楼',()=>assertCoastalHousingClear(schematic))
  for(const name of ['南侧与博斯普鲁斯海墙','金角湾海墙']){
    for(const part of schematic.models[name])for(let i=0;i<part.p.length;i+=108){
      const xs=[],ys=[],zs=[]
      for(let j=i;j<i+108;j+=3){xs.push(part.p[j]);ys.push(part.p[j+1]);zs.push(part.p[j+2])}
      const bottom=Math.min(...zs),top=Math.max(...zs)
      if(top-bottom<2)continue
      const x=(Math.min(...xs)+Math.max(...xs))/2,y=(Math.min(...ys)+Math.max(...ys))/2
      const groundZ=profile([x,y,0],displayed,nav(),surface).ground_z
      assert(groundZ>0,`海墙应位于陆地 ${name} ${x},${y}`)
      assert(Math.abs(bottom-groundZ)<.0001,`海墙底部与显示地表不符 ${bottom} != ${groundZ}`)
    }
  }
  await t.test('游戏素材替换保留地形和地标，复用模型并校验资源',()=>{
    const data=JSON.parse(scripts[0][2])
    const geometry=new T.BoxGeometry(4,6,8).translate(7,-3,-10)
    const part={p:Array.from(geometry.attributes.position.array),n:Array.from(geometry.attributes.normal.array),
      uv:Array.from(geometry.attributes.uv.array),i:Array.from(geometry.index.array),map:'native.brf:wall3',cut:0}
    geometry.dispose()
    const names=['stone_house_a','stone_house_b','stone_house_c','stone_house_d','stone_house_e','stone_house_f',
      'tree_a01','ship','castle_f_battlement_a','castle_f_tower_a']
    const palette={models:Object.fromEntries(names.map(name=>[name,[structuredClone(part)]])),
      textures:Object.fromEntries(['wall3','stucco_4','roof_plates','planks','turf','pebbles','water','bump'].map(name=>['native.brf:'+name,data.textures.stone])),
      ground:{layers:['turf','pebbles'].map(name=>({name,map:'native.brf:'+name,scale:3})),
        river:{plane:100,diffuse:'native.brf:water',bump:'native.brf:bump'}}}
    const before=structuredClone(palette)
    const result=applyWarbandAssets(data,palette)
    assert.deepEqual(data,JSON.parse(scripts[0][2]))
    assert.deepEqual(palette,before)
    assert.deepEqual(result.ground.z,data.ground.z)
    assert.equal(result.ground.river.plane,data.ground.river.plane)
    assert.equal(result.ground.river.diffuse,'native.brf:water')
    assert.equal(result.ground.layers[0].map,'native.brf:turf')
    assert.deepEqual(result.models.landmark_1.map(p=>p.p),data.models.landmark_1.map(p=>p.p))
    assert(result.original.some(o=>o.mesh==='native/castle_f_battlement_a'))
    assert(result.original.some(o=>o.mesh==='native/castle_f_tower_a'))
    assert(result.assetSource.replacedObjects>1000)
    assert.equal(result.assetSource.models.house_0,'stone_house_a')
    assert.deepEqual(result.original.map(o=>o.id),result.original.map((_,id)=>id))
    const houses=objects=>objects.filter(o=>o.mesh.startsWith('house_')).map(({position,rotation,scale})=>({position,rotation,scale}))
    assert.deepEqual(houses(result.original),houses(data.original))
    assertCoastalHousingClear(result)
    for(const o of result.original.filter(o=>o.mesh.startsWith('native/'))){
      const [x,y,z]=o.position,groundZ=profile([x,y,z],displayed,nav(),surface).ground_z
      assert(Math.abs(z-groundZ)<.0001,`Native 城墙底部与显示地表不符 ${z} != ${groundZ}`)
      if(o.name.includes('海墙'))assert(groundZ>0,`Native 海墙应位于陆地 ${x},${y}`)
    }
    for(const parts of Object.values(result.models))for(const p of parts){
      assert(p.p.every(Number.isFinite))
      if(p.map)assert(result.textures[p.map],`缺少纹理 ${p.map}`)
    }
    const invalid=structuredClone(palette)
    delete invalid.models.stone_house_a
    assert.throws(()=>applyWarbandAssets(data,invalid),/stone_house_a/)
  })
})

test('Linux 安装器接受当前目录下不带路径分隔符的程序名',{skip:process.platform!=='linux'},async t=>{
  const out=mkdtempSync(join(tmpdir(),'oh-my-scene-install-'))
  t.after(()=>rmSync(out,{recursive:true,force:true}))
  const candidate=join(out,'candidate')
  writeFileSync(candidate,'#!/bin/sh\nprintf \'oh-my-scene synthetic\\n\'\n')
  chmodSync(candidate,0o755)
  const prefix=join(out,'prefix')
  await promisify(execFile)('bash',[fileURLToPath(new URL('../tools/install-linux.sh',import.meta.url)),
    '--binary','candidate','--prefix',prefix],{cwd:out,env:{...process.env,XDG_DATA_HOME:join(out,'data')}})
  assert.equal(readFileSync(join(prefix,'bin/oh-my-scene'),'utf8'),readFileSync(candidate,'utf8'))
})

const surface={water_plane_z:.25,water_source:'override'}
function bed(direction){
  const turf={name:'turf',weights:bytes([255,0,0,255])}
  const path={name:'path',weights:bytes([0,255,255,0])}
  return terrain({w:2,h:2,step:1,z:[0,1,1,0],split:bytes([direction,0,0,0]),layers:[turf,path]},new Map())
}
function nav(){
  const geo=new T.BufferGeometry()
  const points=[2,5].flatMap(z=>[0,0,z, 1,0,z, 0,1,z])
  geo.setAttribute('position',new T.Float32BufferAttribute(points,3))
  const mesh=new T.Mesh(geo,new T.MeshBasicMaterial({side:T.DoubleSide}))
  mesh.userData.faceIds=[4,11]
  return mesh
}
test('对角线控制高度、涂层与是否涉水',()=>{
  const a=profile([.25,.25,0],bed(1),nav(),surface)
  const b=profile([.25,.25,0],bed(0),nav(),surface)
  assert.equal(a.ground_z,0)
  assert.equal(a.material,'turf')
  assert.equal(a.water_depth,.25)
  assert.equal(b.ground_z,.5)
  assert.equal(b.water_depth,0)
  assert.equal(b.water_z,null)
  assert.equal(b.material,'path')
})

test('工具高度采样与两种显示对角线的三角形及网格边界一致',()=>{
  for(const direction of [0,1]){
    const sample=terrainSampler({w:2,h:2,step:1,z:[0,1,1,0],split:bytes([direction,0,0,0])})
    const ground=bed(direction)
    for(const [x,y] of [[.25,.25],[.75,.25],[.25,.75],[.75,.75],[0,0],[1,1],[1,.5],[.5,1]]){
      assert(Math.abs(sample(x,y)-profile([x,y,0],ground,nav(),surface).ground_z)<.000001)
    }
  }
})
test('关闭地面时河面仍沿三角形的岸线结束',()=>{
  const ground=bed(1)
  const water=makeWater(ground,new Map(),{plane:.25})
  const wet=(x,y)=>new T.Raycaster(new T.Vector3(x,y,4),new T.Vector3(0,0,-1)).intersectObject(water).length>0
  assert(wet(.5,.4))
  assert(!wet(.5,.1))
  assert(wet(.3,.5))
  assert(!wet(.2,.5))
})
test('没有地形时不推断水面，保留多层导航面号与最近高度',()=>{
  const a=profile([.2,.1,4],null,nav(),{})
  assert.equal(a.ground_z,null)
  assert.equal(a.water_depth,null)
  assert.equal(a.normal,null)
  assert.deepEqual(a.nav_face_z,[[4,2],[11,5]])
  assert.equal(a.nav_z,5)
})

test('网格尺寸不同时保留选点 XY 和真实寻路面，不暴露估算的高度与落点',()=>{
  const info={preview_only:true,available:false}
  const a=profile([.2,.1,4],bed(1),nav(),info)
  for(const key of ['ground_z','water_z','water_depth','material','normal','slope_deg'])assert.equal(a[key],null)
  assert.equal(a.preview_only,true)
  assert.equal(a.nav_z,5)
  for(const kind of ['ground','water']){
    const point={kind,position:[.2,.1,99]}
    assert.deepEqual(reviewPoint(point,info),{kind,xy:[.2,.1],preview_only:true})
    assert.equal(reviewPoint(point,surface),point)
  }
  for(const kind of ['surface','prop','entry']){
    const point={kind,position:[.2,.1,5]}
    assert.equal(reviewPoint(point,info),point)
  }
  assert.equal(reviewPoint(null,info),null)
})

test('两个入口的提示词完全一致，不随点击的对象而变化',()=>{
  const prompt='请先执行 oh-my-scene current'
  const copied=[]
  for(const name of ['启动页','场景']){
    const button={querySelector:()=>({textContent:name})}
    bindPrompt(button,prompt,text=>copied.push(text))
    button.onclick()
  }
  assert.deepEqual(copied,[prompt,prompt])
})

test('窗口查询区分原场景和方案，排除视角、选点和渲染数据',()=>{
  const prop={id:0,kind:'prop'},entry={id:1,kind:'entry'}
  const data={name:'scn_test',revision:'v1',title:'测试',original:[prop],
    proposed:[prop,entry],originalIds:[0,null],faces:[[]],request:{ops:[]},
    nature:{summary:{grass:123,estimated:true},batches:{blade:[1,2,3]}},
    camera:{},selection:{},textures:{},token:'private'}
  const before=visibleScene(data,false),after=visibleScene(data,true)
  assert.equal(before.request,null)
  assert.deepEqual(before.counts,{prop:1})
  assert.equal(after.count,2)
  assert.deepEqual(after.nature,{grass:123,estimated:true})
  assert.deepEqual(after.counts,{prop:1,entry:1})
  assert.deepEqual(after.request,data.request)
  assert.deepEqual(after.objects.map(o=>o.original_id),[0,null])
  for(const key of ['camera','selection','textures','token'])assert(!Object.hasOwn(after,key))
})
