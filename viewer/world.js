/*
 * [INPUT]: SCO 旋转基、顶点和 BRF 贴图
 * [OUTPUT]: 可选择的只读实例、标记、寻路面与相机
 * [POS]: 本地 Three.js 视口
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import * as T from 'three'
import { OrbitControls } from 'three/addons/controls/OrbitControls.js'

const v = a => new T.Vector3(...a)
const colors = {prop:0xc6b498,flora:0x85cb8d,entry:0xffb65c,passage:0xff7c96,item:0xbb9df1,hidden:0xe87b74,unused:0xaab2c0}
export const layer = o => o.hidden ? 'hidden' : o.kind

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
function navigation(data) {
  const g=new T.BufferGeometry()
  g.setAttribute('position',new T.Float32BufferAttribute(data.vertices.flat(),3))
  const tris=[]
  for (const face of data.faces)
    for(let j=2;j<face.length;j++) tris.push(face[0],face[j-1],face[j])
  g.setIndex(tris)
  const floor=new T.Mesh(g,new T.MeshBasicMaterial({color:0x386568,side:T.DoubleSide,transparent:true,opacity:.68}))
  floor.add(new T.LineSegments(new T.WireframeGeometry(g),new T.LineBasicMaterial({color:0x71c8c7,transparent:true,opacity:.32})))
  return floor
}

export function world(host,data,pick) {
  const renderer=new T.WebGLRenderer({antialias:true})
  renderer.setPixelRatio(Math.min(window.devicePixelRatio,2))
  const canvas=renderer.domElement
  host.append(canvas)
  const camera=new T.PerspectiveCamera(46,1,.06,25000)
  camera.up.set(0,0,1)
  const controls=new OrbitControls(camera,canvas)
  controls.screenSpacePanning=false
  controls.maxPolarAngle=Math.PI*.98
  const scene=new T.Scene()
  scene.background=new T.Color(0x202933)
  const sun=new T.DirectionalLight(0xffedcf,2.25)
  sun.position.set(-200,-140,320)
  scene.add(sun,new T.HemisphereLight(0xfff6e7,0xa9bfd4,1.75))
  const grid=new T.GridHelper(2000,200,0x506171,0x323f4b)
  grid.rotation.x=Math.PI/2
  grid.position.z=-.12
  const nav=navigation(data)
  const ring=new T.Mesh(new T.TorusGeometry(1,.055,8,40),
    new T.MeshBasicMaterial({color:0xffd381,depthTest:false}))
  ring.renderOrder=5
  ring.visible=false
  scene.add(grid,nav,ring)

  let queued=false
  function draw(){
    if(queued)return
    queued=true
    requestAnimationFrame(()=>{queued=false;renderer.render(scene,camera)})
  }
  controls.addEventListener('change',draw)
  const loader=new T.TextureLoader()
  const textures=new Map()
  for(const [name,png] of Object.entries(data.textures)){
    const map=loader.load('data:image/png;base64,'+png,draw)
    map.wrapS=map.wrapT=T.RepeatWrapping
    map.flipY=false
    map.colorSpace=T.SRGBColorSpace
    textures.set(name,map)
  }
  const models=new Map(Object.entries(data.models).map(([k,gs])=>[k,gs.map(g=>buildPart(g,textures))]))
  const basic=new T.SphereGeometry(1,10,8)
  const halo=new T.TorusGeometry(1.24,.045,6,40)
  const post=new T.CylinderGeometry(.07,.07,2,8).rotateX(Math.PI/2).translate(0,0,1)
  const forward=new T.ConeGeometry(.24,.7,6).translate(0,.65,2)
  const groups=new T.Group()
  scene.add(groups)
  const materials=new Map()
  const marker=color=>{
    if(!materials.has(color))materials.set(color,new T.MeshBasicMaterial({color}))
    return materials.get(color)
  }
  function instances(geo,material,items,transform,key){
    const mesh=new T.InstancedMesh(geo,material,items.length)
    mesh.userData={key,items}
    items.forEach((o,i)=>mesh.setMatrixAt(i,transform(o)))
    groups.add(mesh)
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
  function rebuild(rows,highlights) {
    ring.visible=false
    groups.children.forEach(obj=>obj.dispose())
    groups.clear()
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
        for(const [g,m] of parts)instances(g,m,items,matrix,k)
      }else{
        const big=['entry','passage'].includes(k)
        markers(items,k,colors[k],big?2:0,big ? .42 : .32)
      }
    }
    const entries=rows.filter(o=>o.kind==='entry')
    if(entries.length){
      instances(forward,marker(0xffcf86),entries,matrix,'entry')
    }
    if(highlights.length){
      const dots=highlights.map(i=>rows[i])
      const mat=marker(0x51ffd1)
      mat.depthTest=false
      instances(halo,mat,dots,o=>new T.Matrix4().makeTranslation(...o.position),'diff')
      groups.children.at(-1).renderOrder=4
    }
    draw()
  }
  for(const [g,m] of models.get(data.interior)||[])scene.add(new T.Mesh(g,m))
  function visibility(allowed){
    groups.children.forEach(m=>{m.visible=allowed.has(m.userData.key)})
    nav.visible=allowed.has('nav')
    grid.visible=allowed.has('grid')
    draw()
  }
  const bounds=new T.Box3()
  for(const o of data.original)bounds.expandByPoint(v(o.position))
  for(const a of data.vertices)bounds.expandByPoint(v(a))
  if(bounds.isEmpty()&&data.proposed)for(const o of data.proposed)bounds.expandByPoint(v(o.position))
  const center=bounds.getCenter(new T.Vector3())
  const size=Math.max(bounds.getSize(new T.Vector3()).length(),20)
  function frame(rows){
    if(!rows.length)return fit()
    const box=new T.Box3().setFromPoints(rows.map(o=>v(o.position)))
    const dist=Math.max(22,box.getSize(new T.Vector3()).length()*1.44)
    position(box.getCenter(new T.Vector3()),dist/Math.min(camera.aspect,1))
  }
  function position(target,distance,top=false){
    controls.target.copy(target)
    camera.position.set(0,top?-.0001:-.76,top?1:.88).normalize().multiplyScalar(distance).add(target)
    controls.update()
    draw()
  }
  let started=false
  function fit(top=false){
    position(center,size*.99/Math.min(1,camera.aspect),top)
    started=true
  }
  new ResizeObserver(()=>{
    const w=host.clientWidth,h=host.clientHeight
    if(!w||!h)return
    renderer.setSize(w,h,false)
    camera.aspect=w/h
    camera.updateProjectionMatrix()
    if(!started){
      started=true
      if(data.proposed)frame(data.added.length?data.added.map(i=>data.proposed[i]):data.removed.map(i=>data.original[i]))
      else fit()
    }
    draw()
  }).observe(host)
  function select(o,focus){
    ring.visible=!!o
    if(!o)return draw()
    ring.position.copy(v(o.position))
    if(focus){started=true;position(ring.position,30)}
    draw()
  }
  const ray=new T.Raycaster()
  let down
  canvas.addEventListener('pointerdown',e=>{down=[e.clientX,e.clientY]})
  canvas.addEventListener('pointerup',e=>{
    if(!down||e.button!==0||Math.hypot(e.clientX-down[0],e.clientY-down[1])>5)return
    ray.setFromCamera(new T.Vector2(2*e.offsetX/canvas.clientWidth-1,1-2*e.offsetY/canvas.clientHeight),camera)
    const hit=ray.intersectObjects(groups.children.filter(m=>m.visible),false)[0]
    if(hit)return pick(hit.object.userData.items[hit.instanceId])
    if(!nav.visible)return
    const surface=ray.intersectObject(nav,false)[0]
    if(surface)pick({kind:'surface',position:surface.point.toArray()})
  })
  return {rebuild,fit,select,visibility}
}
