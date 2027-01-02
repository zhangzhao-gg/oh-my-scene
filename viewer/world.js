/*
 * [INPUT]: 估算自然层、BRF 碰撞体、SCO 旋转基、BRF 模型、ground.js 地形与河面、camera.js 相机控制
 * [OUTPUT]: 只读实例、阴影、室内剖切、按层拾取、含隐藏窗口尺寸回退的定位截图、视角恢复、资源释放与双版本地形和寻路
 * [POS]: 本地 Three.js 视口
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import * as T from 'three'
import {terrain,makeWater,profile} from './ground.js'
import {cameras} from './camera.js'

const v = a => new T.Vector3(...a)
const colors = {placeholder:0xc0a0ed,prop:0xc6b498,flora:0x85cb8d,entry:0xffb65c,passage:0xff7c96,item:0xbb9df1,hidden:0xe87b74,unused:0xaab2c0}
export const layer = o => o.hidden ? 'hidden' : o.placeholder?'placeholder':o.kind

function matrix(o) {
  const r = o.rotation
  return new T.Matrix4().makeBasis(v(r.slice(0,3)), v(r.slice(3,6)), v(r.slice(6)))
    .scale(v(o.scale)).setPosition(v(o.position))
}
function buildPart(g,textures) {
  const b=new T.BufferGeometry()
  b.setAttribute('position',new T.Float32BufferAttribute(g.p,3))
  b.setAttribute('normal',new T.Float32BufferAttribute(g.n,3))
  b.setAttribute('uv',new T.Float32BufferAttribute(g.uv,2))
  b.setIndex(g.i)
  const map=textures.get(g.map)
  const mat=new T.MeshStandardMaterial({map:map||null,color:map?0xffffff:0xafa99c,roughness:1,
    alphaTest:[0,.03125,.53,.98][g.cut],side:T.DoubleSide})
  return [b,mat]
}
// ---- 没有对应资源时，只画轮廓示意。自然层不参与拾取和漫游碰撞 ----
function silhouettes(){
  const part=(geo,color)=>[geo,new T.MeshLambertMaterial({color,side:T.DoubleSide})]
  const z=geo=>geo.rotateX(Math.PI/2)
  const blades=new T.BufferGeometry()
  const points=[]
  for(let i=0;i<7;i++){
    const a=i*2.4,x=Math.cos(a)*.16,y=Math.sin(a)*.16
    points.push(x-.04,y-.03,0,x+.04,y+.03,0,x*1.6,y*1.6,.22+.05*(i%4))
  }
  blades.setAttribute('position',new T.Float32BufferAttribute(points,3))
  blades.computeVertexNormals()
  return {
    grass:[part(blades,0x818045)],
    shrub:[part(new T.DodecahedronGeometry(.45).scale(1,1,.8).translate(0,0,.24),0x58653c)],
    rock:[part(new T.DodecahedronGeometry(.6).scale(1,.75,.8),0x80796c)],
    tree:[part(z(new T.CylinderGeometry(.09,.18,3,6)).translate(0,0,1.5),0x594231),
      part(z(new T.ConeGeometry(1.6,5,8)).translate(0,0,4.2),0x354d32)]
  }
}
function navigation(data) {
  const g=new T.BufferGeometry()
  g.setAttribute('position',new T.Float32BufferAttribute(data.vertices.flat(),3))
  const tris=[],faceIds=[]
  data.faces.forEach((face,id)=>{
    for(let j=2;j<face.length;j++){
      tris.push(face[0],face[j-1],face[j])
      faceIds.push(id)
    }
  })
  g.setIndex(tris)
  const floor=new T.Mesh(g,new T.MeshBasicMaterial({color:0x386568,side:T.DoubleSide,transparent:true,opacity:.50,depthWrite:false,polygonOffset:true,polygonOffsetFactor:-2}))
  floor.add(new T.LineSegments(new T.WireframeGeometry(g),new T.LineBasicMaterial({color:0x71c8c7,transparent:true,opacity:.32})))
  floor.userData.faceIds=faceIds
  return floor
}

// ---- 以 BRF 静态碰撞面限制相机移动，球与胶囊用包围盒 ----
function blockers(scene,bodies={}){
  let enabled=false,solids=[]
  const layer=new T.Group()
  const paint=new T.MeshBasicMaterial({color:0xff8062,transparent:true,opacity:.32,side:T.DoubleSide,depthWrite:false})
  layer.visible=false
  scene.add(layer)
  function clear(){
    for(const child of layer.children)child.geometry.dispose()
    layer.clear()
    solids=[]
  }
  function build(rows){
    clear()
    const points=[]
    for(const o of rows){
      const body=bodies[o.body]
      if(!body)continue
      const m=matrix(o),at=p=>v(p).applyMatrix4(m)
      const box=new T.Box3()
      const tris=body.triangles.map(t=>{
        const abc=t.map(at)
        for(const p of abc){box.expandByPoint(p);points.push(p.x,p.y,p.z)}
        return new T.Triangle(...abc)
      })
      if(tris.length)solids.push({box,tris})
      for(const [a,b,r] of body.capsules){
        const box=new T.Box3().setFromPoints([at(a),at(b)]).expandByScalar(r*Math.max(...o.scale.map(Math.abs)))
        const size=box.getSize(new T.Vector3())
        const mesh=new T.Mesh(new T.BoxGeometry(size.x,size.y,size.z),paint)
        box.getCenter(mesh.position)
        layer.add(mesh)
        solids.push({box})
      }
    }
    const geo=new T.BufferGeometry()
    geo.setAttribute('position',new T.Float32BufferAttribute(points,3))
    layer.add(new T.Mesh(geo,paint))
  }
  function advance(eye,offset){
    if(!enabled)return eye.add(offset)
    const steps=Math.max(1,Math.ceil(offset.length()/.18))
    const delta=offset.clone().divideScalar(steps)
    const probe=new T.Box3(),size=new T.Vector3(.56,.56,1.5)
    for(let i=0;i<steps;i++){
      const p=eye.clone().add(delta)
      probe.setFromCenterAndSize(p.add(new T.Vector3(0,0,-.63)),size)
      if(solids.some(s=>probe.intersectsBox(s.box)&&(!s.tris||s.tris.some(t=>probe.intersectsTriangle(t)))))break
      eye.add(delta)
    }
  }
  return {build,advance,visibility(allowed){
    layer.visible=allowed.has('collision')
    enabled=allowed.has('avoid')
  },destroy(){clear();paint.dispose()}}
}

export function world(host,data,pick,onWalk) {
  const renderer=new T.WebGLRenderer({antialias:true})
  renderer.setPixelRatio(Math.min(window.devicePixelRatio,2))
  renderer.shadowMap.enabled=!data.mapOnly
  renderer.shadowMap.type=T.PCFSoftShadowMap
  const canvas=renderer.domElement
  canvas.setAttribute('aria-label','场景预览，拖动旋转，滚轮缩放，点选模型或地面查看详情')
  host.append(canvas)
  const camera=new T.PerspectiveCamera(46,1,.06,25000)
  camera.up.set(0,0,1)
  const scene=new T.Scene()
  scene.background=new T.Color(data.ground?0xb4c9d3:0x222c38)
  const sun=new T.DirectionalLight(0xffedcf,2.25)
  sun.castShadow=true
  sun.shadow.mapSize.set(2048,2048)
  sun.shadow.bias=-.000045
  sun.shadow.normalBias=.035
  scene.add(sun,sun.target,new T.HemisphereLight(0xfff6e7,0xa9bfd4,1.95))
  const grid=new T.GridHelper(2000,200,0x506171,0x323f4b)
  grid.rotation.x=Math.PI/2
  grid.position.z=-.12
  let nav=navigation(data)
  const ring=new T.Mesh(new T.TorusGeometry(1,.055,8,40),
    new T.MeshBasicMaterial({color:0xffd381,depthTest:false,depthWrite:false,transparent:true}))
  ring.renderOrder=5
  ring.visible=false
  scene.add(grid,nav,ring)

  let queued=false,dead=false
  function draw(){
    if(queued||dead)return
    queued=true
    requestAnimationFrame(()=>{queued=false;if(dead)return;lighting();renderer.render(scene,camera)})
  }
  const loader=new T.TextureLoader()
  const textures=new Map()
  const loaded=[]
  for(const [name,png] of Object.entries(data.textures)){
    let ready
    loaded.push(new Promise(resolve=>{ready=resolve}))
    const map=loader.load('data:image/png;base64,'+png,()=>{draw();ready(true)},undefined,()=>ready(false))
    map.wrapS=map.wrapT=T.RepeatWrapping
    map.flipY=false
    map.colorSpace=T.SRGBColorSpace
    textures.set(name,map)
  }
  const models=new Map(Object.entries(data.models).map(([k,gs])=>[k,gs.map(g=>buildPart(g,textures))]))
  let ground=data.ground&&terrain(data.ground,textures,renderer)
  let water=data.ground?.river&&makeWater(ground,textures,data.ground.river)
  const structures=[]
  const bounds=new T.Box3()
  if(ground){
    scene.add(ground)
    bounds.expandByObject(ground)
  }
  if(water)scene.add(water)
  for(const [g,m] of models.get(data.interior)||[]){
    const building=new T.Mesh(g,m)
    structures.push(building)
    bounds.expandByObject(building)
    scene.add(building)
  }
  const basic=new T.SphereGeometry(1,10,8)
  const halo=new T.TorusGeometry(1.24,.045,6,40)
  const post=new T.CylinderGeometry(.07,.07,2,8).rotateX(Math.PI/2).translate(0,0,1)
  const forward=new T.ConeGeometry(.24,.7,6).translate(0,.65,2)
  const groups=new T.Group()
  scene.add(groups)
  const barrier=new T.MeshBasicMaterial({color:0xff7558,transparent:true,opacity:.32,depthWrite:false,side:T.DoubleSide})
  const materials=new Map()
  const marker=color=>{
    if(!materials.has(color))materials.set(color,new T.MeshBasicMaterial({color}))
    return materials.get(color)
  }
  function instances(geo,material,items,transform,key){
    const mesh=new T.InstancedMesh(geo,material,items.length)
    mesh.userData={key,items}
    mesh.castShadow=mesh.receiveShadow=material.isMeshStandardMaterial===true
    items.forEach((o,i)=>mesh.setMatrixAt(i,transform(o)))
    groups.add(mesh)
    return mesh
  }
  const proxies=silhouettes()
  const foliage=new Map()
  // ---- 低阈值会让远处草丛的整张透明面片变黑，只调整估算层 ----
  function plantMaterial(mat,kind){
    if(!mat.map||kind==='rock'||mat.alphaTest>=.4)return mat
    if(!foliage.has(mat)){
      const copy=mat.clone()
      copy.alphaTest=.4
      foliage.set(mat,copy)
    }
    return foliage.get(mat)
  }
  const matrixForPlant=([x,y,z,yaw,size])=>new T.Matrix4().makeRotationZ(yaw)
    .scale(new T.Vector3(size,size,size)).setPosition(x,y,z)
  function plants(){
    for(const [name,{kind,items,proxy}] of Object.entries(data.nature?.batches||{})){
      const model=models.get(name)
      const parts=!proxy&&model?.length?model:proxies[kind]
      for(const [geo,mat] of parts){
        const mesh=instances(geo,plantMaterial(mat,kind),items,matrixForPlant,kind)
        mesh.castShadow=kind==='tree'
        mesh.raycast=()=>{}
      }
    }
  }
  function markers(items,key,color,rise,radius){
    const at=o=>new T.Matrix4().makeTranslation(...o.position)
    if(rise)instances(post,marker(color),items,at,key)
    instances(basic,marker(color),items,o=>{
      const m=at(o).scale(new T.Vector3().setScalar(radius))
      m.elements[14]+=rise
      return m
    },key)
  }
  const physics=blockers(scene,data.bodies)
  function rebuild(rows,highlights) {
    physics.build(rows)
    ring.visible=false
    groups.children.forEach(obj=>obj.dispose())
    groups.clear()
    plants()
    const buckets=new Map()
    for(const o of rows){
      const key=layer(o)+'/'+o.mesh
      if(!buckets.has(key))buckets.set(key,[])
      buckets.get(key).push(o)
    }
    for(const items of buckets.values()){
      const first=items[0],k=layer(first)
      const parts=models.get(first.mesh)
      if(parts?.length) {
        for(const [g,m] of parts)instances(g,k==='hidden'?barrier:m,items,matrix,k)
      }else{
        const big=['entry','passage'].includes(k)
        markers(items,k,colors[k],big?2:0,big ? .42 : .32)
      }
    }
    const entries=rows.filter(o=>layer(o)==='entry')
    if(entries.length){
      instances(forward,marker(0xffcf86),entries,matrix,'entry')
    }
    if(highlights.length){
      const dots=highlights.map(i=>rows[i])
      const mat=marker(0x51ffd1)
      mat.depthTest=mat.depthWrite=false
      mat.transparent=true
      instances(halo,mat,dots,o=>new T.Matrix4().makeTranslation(...o.position),'diff')
      groups.children.at(-1).renderOrder=4
    }
    draw()
  }
  function visibility(allowed){
    physics.visibility(allowed)
    for(const m of groups.children)m.visible=allowed.has(m.userData.key)
    for(const [key,mesh] of Object.entries({grid,nav,ground,water})){
      if(mesh)mesh.visible=allowed.has(key)
    }
    draw()
  }

  // ---- 使用变换后的整个模型取景，切换方案时保留相机 ----
  function extents(objects){
    const box=new T.Box3()
    for(const o of objects){
      const parts=models.get(o.mesh)
      if(!parts?.length)box.expandByPoint(v(o.position))
      for(const [g] of parts||[]){
        if(!g.boundingBox)g.computeBoundingBox()
        box.union(g.boundingBox.clone().applyMatrix4(matrix(o)))
      }
    }
    return box
  }
  const original=data.original.filter(o=>!o.hidden)
  if(bounds.isEmpty()){
    bounds.union(extents(original))
    for(const a of data.vertices)bounds.expandByPoint(v(a))
  }
  const view=cameras(canvas,camera,data,bounds,extents,draw,onWalk,physics.advance)
  const lid=new T.Plane(new T.Vector3(0,0,-1),3)
  const sunlight=v([-180,-100,290]).normalize().multiplyScalar(700)
  const sky=new T.Color(0xb4c9d3),slate=new T.Color(0x25303b)
  // ---- 阴影范围随镜头变化，室内的外部视角剖去屋顶以便查看布置 ----
  function lighting(){
    const dist=view.walking?0:camera.position.distanceTo(view.target)
    if(ground)scene.background.copy(sky).lerp(slate,T.MathUtils.smoothstep(dist,130,320))
    const cut=data.indoors&&!data.mapOnly&&!view.walking
    const entrance=view.entry(data.original)
    const z=entrance?.position[2]??0
    lid.constant=Math.max(z+2.65,view.target.z+1.1)
    renderer.clippingPlanes=cut?[lid]:[]
    const range=T.MathUtils.clamp(dist*1.6,40,460)
    Object.assign(sun.shadow.camera,{left:-range,right:range,top:range,bottom:-range,far:1450})
    sun.shadow.camera.updateProjectionMatrix()
    sun.target.position.copy(view.walking?camera.position:view.target)
    sun.position.copy(sun.target.position).add(sunlight)
  }
  let started=false
  function resize(w=host.clientWidth,h=host.clientHeight){
    if(!w||!h)return
    renderer.setSize(w,h,false)
    camera.aspect=w/h
    camera.updateProjectionMatrix()
    if(!started){
      started=true
      view.home()
    }
    draw()
  }
  const observer=new ResizeObserver(()=>resize())
  observer.observe(host)
  function destroy(){
    dead=true
    observer.disconnect()
    view.destroy()
    physics.destroy()
    scene.traverse(o=>{o.geometry?.dispose();o.material?.dispose?.();if(o.isInstancedMesh)o.dispose()})
    foliage.forEach(m=>m.dispose())
    textures.forEach(t=>t.dispose())
    renderer.dispose()
    renderer.forceContextLoss()
    canvas.remove()
  }
  function restore(saved){
    resize()
    if(saved)view.restore(saved)
  }
  async function frame(){
    const decoded=await Promise.all(loaded)
    if(decoded.includes(false))throw new Error('截图前有贴图解码失败')
    resize(host.clientWidth||1340,host.clientHeight||860)
    lighting()
    renderer.render(scene,camera)
    const mark=ring.visible?ring.position.clone().project(camera):null
    const output=document.createElement('canvas')
    output.width=canvas.width
    output.height=canvas.height
    output.getContext('2d').drawImage(canvas,0,0)
    return {output,mark}
  }
  function select(o,focus){
    ring.visible=!!o
    if(!o)return draw()
    ring.position.copy(v(o.hit||o.position))
    if(focus)view.frame([o])
    draw()
  }
  function probe(o){
    return profile(o.hit||o.position,ground,nav,data.surface)
  }

  // ---- 表面与实例按镜头深度一起拾取，防止点穿地面 ----
  const surfaces=new Map([[nav,'surface'],[water,'water'],[ground,'ground']])
  let lastGround=data.ground,lastFaces=data.faces
  function detach(obj){
    if(!obj)return
    scene.remove(obj)
    obj.traverse(o=>{o.geometry?.dispose();o.material?.dispose()})
  }
  function surface(){
    if(lastGround!==data.ground){
      detach(ground)
      detach(water)
      lastGround=data.ground
      ground=data.ground&&terrain(data.ground,textures,renderer)
      water=data.ground?.river&&makeWater(ground,textures,data.ground.river)
      if(ground)scene.add(ground)
      if(water)scene.add(water)
    }
    if(lastFaces!==data.faces){
      detach(nav)
      lastFaces=data.faces
      nav=navigation(data)
      scene.add(nav)
    }
    surfaces.clear()
    surfaces.set(nav,'surface').set(water,'water').set(ground,'ground')
  }
  const ray=new T.Raycaster()
  let down
  canvas.addEventListener('pointerdown',e=>{down=[e.clientX,e.clientY]})
  canvas.addEventListener('pointercancel',()=>{down=null})
  canvas.addEventListener('pointerup',e=>{
    if(!down||e.button!==0||Math.hypot(e.clientX-down[0],e.clientY-down[1])>5)return
    const mouse=new T.Vector2(2*e.offsetX/canvas.clientWidth-1,1-2*e.offsetY/canvas.clientHeight)
    // ---- 视角刚切换时下一帧可能尚未绘制，拾取必须同步相机和剖切状态 ----
    camera.updateMatrixWorld()
    lighting()
    ray.setFromCamera(mouse,camera)
    const items=[...groups.children,...surfaces.keys(),...structures].filter(m=>m?.visible)
    const hit=ray.intersectObjects(items,false).find(h=>!renderer.clippingPlanes.length||h.point.z<=lid.constant)
    if(!hit)return pick(null)
    const o=hit.object.userData.items?.[hit.instanceId]
    if(o)return pick(hit.object.material.isMeshStandardMaterial?{...o,hit:hit.point.toArray()}:o)
    if(hit.object===nav)return pick({kind:'surface',face:nav.userData.faceIds[hit.faceIndex],position:hit.point.toArray()})
    pick({kind:surfaces.get(hit.object)||'interior',position:hit.point.toArray()})
  })
  return {surface,destroy,restore,save:()=>({...view.snapshot(),target:view.target.toArray()}),rebuild,select,visibility,probe,frame,fit:view.fit,home:view.home,snapshot:view.snapshot,
    walk:(o,rows)=>view.walk(o||view.entry(rows))}
}
