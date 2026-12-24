/*
 * [INPUT]: 合成四顶点高度、两层寻路面和离线查看器的地形函数
 * [OUTPUT]: 三角形切向、材质、河岸、模型与导航参考高度回归断言
 * [POS]: Node 无窗口验证，不读取本机游戏数据
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import test from 'node:test'
import assert from 'node:assert/strict'
import * as T from 'three'
import {terrain,makeWater,profile} from '../viewer/ground.js'

const bytes=values=>Buffer.from(values).toString('base64')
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
