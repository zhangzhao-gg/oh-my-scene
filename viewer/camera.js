/*
 * [INPUT]: Three.js 视口、SCO 入口方向、选中点和对象整体范围
 * [OUTPUT]: 初始取景、全景、俯视、带可选碰撞的漫游控制、标签视角恢复和资源清理
 * [POS]: 只移动相机，不改变对象、入口或地形
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import * as T from 'three'
import {OrbitControls} from 'three/addons/controls/OrbitControls.js'

const v=a=>new T.Vector3(...a)
const direction=camera=>camera.getWorldDirection(new T.Vector3())
const entry=rows=>rows.find(o=>o.kind==='entry'&&o.number===0)||rows.find(o=>o.kind==='entry')

// ---- Z 轴朝上，入口局部 Y 轴是正前方。自由观察不替代游戏碰撞 ----
function freeLook(canvas,camera,draw,signal,advance){
  const keys=new Set()
  let active=false,mouse,heading,pitch,raf,previous
  function orient(){
    const x=Math.cos(heading)*Math.cos(pitch),y=Math.sin(heading)*Math.cos(pitch)
    camera.lookAt(v([x,y,Math.sin(pitch)]).add(camera.position))
    draw()
  }
  function start(eye,dir,angle=-.10){
    active=true
    heading=Math.atan2(dir.y,dir.x)
    pitch=angle
    camera.position.copy(eye)
    orient()
  }
  function reset(){
    keys.clear()
    mouse=null
    cancelAnimationFrame(raf)
    raf=0
  }
  function stop(){
    active=false
    reset()
  }
  function move(now){
    const distance=Math.min(.06,(now-previous)/1000)*(keys.has('ShiftLeft')?12:3.8)
    previous=now
    const axis=(p,n)=>Number(keys.has('Key'+p))-Number(keys.has('Key'+n))
    const delta=v([axis('W','S'),axis('A','D'),axis('E','Q')])
    delta.applyAxisAngle(camera.up,heading).normalize()
    advance(camera.position,delta.multiplyScalar(distance))
    draw()
    raf=keys.size?requestAnimationFrame(move):0
  }
  window.addEventListener('blur',reset,{signal})
  window.addEventListener('keydown',e=>{
    if(!active||e.altKey||e.ctrlKey||e.metaKey||e.target.matches('textarea,input,select'))return
    if(!/^(Key[WASDQE]|ShiftLeft)$/.test(e.code))return
    keys.add(e.code)
    if(!raf){previous=performance.now();raf=requestAnimationFrame(move)}
  },{signal})
  window.addEventListener('keyup',e=>keys.delete(e.code),{signal})
  canvas.addEventListener('pointerdown',e=>{
    if(!active||e.button!==0)return
    canvas.setPointerCapture(e.pointerId)
    mouse=e
  })
  canvas.addEventListener('pointermove',e=>{
    if(!mouse||e.pointerId!==mouse.pointerId)return
    heading-=(e.clientX-mouse.clientX)*.004
    pitch=T.MathUtils.clamp(pitch-(e.clientY-mouse.clientY)*.004,-1.55,1.55)
    mouse=e
    orient()
  })
  canvas.addEventListener('lostpointercapture',()=>{mouse=null})
  canvas.addEventListener('wheel',e=>{
    if(!active)return
    e.preventDefault()
    const step=e.deltaY*(e.deltaMode?0.18:0.009)
    advance(camera.position,direction(camera).multiplyScalar(T.MathUtils.clamp(-step,-1.8,1.8)))
    draw()
  },{passive:false})
  return {start,stop}
}

export function cameras(canvas,camera,data,bounds,extents,draw,onWalk,advance){
  const controls=new OrbitControls(camera,canvas)
  controls.screenSpacePanning=false
  controls.maxPolarAngle=Math.PI*.98
  controls.minDistance=.3
  controls.addEventListener('change',draw)
  const events=new AbortController()
  const look=freeLook(canvas,camera,draw,events.signal,advance)
  const changes=data.added?.length?data.added.map(i=>data.proposed[i])
    :(data.removed||[]).map(i=>data.original[i])
  if(bounds.isEmpty())bounds.union(extents(changes))
  const center=bounds.getCenter(new T.Vector3())
  const size=Math.max(bounds.getSize(new T.Vector3()).length(),15)
  const aspect=()=>Math.min(camera.aspect,1)
  let previous
  function mode(active){
    controls.enabled=!active
    camera.fov=active?69:46
    camera.updateProjectionMatrix()
    onWalk(active)
    if(!active)look.stop()
  }
  function position(target,dir,distance){
    mode(false)
    controls.target.copy(target)
    camera.position.copy(dir.normalize().multiplyScalar(distance)).add(target)
    controls.update()
    draw()
  }
  function fit(top=false){
    const dir=top?v([0,-.0001,1]):v([0,-.76,.88])
    position(center,dir,size*(top?1:.99)/aspect())
  }
  function frame(objects){
    if(!objects.length)return fit()
    const box=extents(objects)
    const span=box.getSize(new T.Vector3())
    const target=box.getCenter(new T.Vector3())
    const side=objects.length===1&&span.y>span.x*1.5
    const dir=side?v([-1,.42,.58]):v([.18,-1,.54])
    const distance=Math.max(data.indoors?5:9,span.length()*1.28)
    position(target,dir,distance/aspect())
  }
  function walk(o){
    if(!controls.enabled){
      if(!previous)return fit()
      const {target,offset}=previous
      return position(target,offset.clone(),offset.length())
    }
    previous=camera.position.lengthSq()>1?{target:controls.target.clone(),offset:camera.position.clone().sub(controls.target)}:null
    const dir=o?.kind==='entry'?v(o.rotation.slice(3,6)):direction(camera)
    const eye=v(o?.hit||o?.position||controls.target.toArray())
    eye.z+=1.62
    mode(true)
    look.start(eye,dir)
  }
  function home(){
    const rows=data.proposed||data.original
    const target=rows[data.focus]
    if(target)return frame([target])
    if(changes.length)return frame(changes)
    if(data.indoors&&!data.mapOnly&&entry(rows)){
      if(!controls.enabled)mode(false)
      fit()
      return walk(entry(rows))
    }
    fit()
  }
  function snapshot(){
    return {eye:camera.position.toArray(),direction:direction(camera).toArray(),walking:!controls.enabled}
  }
  function restore(saved){
    const eye=v(saved.eye),target=v(saved.target)
    if(!saved.walking)return position(target,eye.clone().sub(target),eye.distanceTo(target))
    previous=null
    controls.target.copy(target)
    mode(true)
    look.start(eye,v(saved.direction),Math.asin(saved.direction[2]))
  }
  function destroy(){events.abort();look.stop();controls.dispose()}
  return {frame,fit,walk,home,snapshot,entry,restore,destroy,
    get walking(){return !controls.enabled},get target(){return controls.target}}
}
