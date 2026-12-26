/*
 * [INPUT]: Rust 输出的地形三角网、材质权重与估算河面
 * [OUTPUT]: terrain、makeWater、分层采样 profile 与供面板和截图共用的 reviewPoint
 * [POS]: 离线地形与水面绘制，拾取沿用同一三角网
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import * as T from 'three'

const bytes = data => Uint8Array.from(atob(data), ch => ch.charCodeAt(0))
const palette = {
  gray_stone:0x918b82, brown_stone:0x856c5e, turf:0x798653, steppe:0xaf9f65,
  snow:0xe1e9ed, earth:0x886848, desert:0xd3b377, forest:0x526445,
  pebbles:0x948d83, village:0xb59977, path:0xbb996f
}

function geometry({w,h,z,step,split}) {
  const g = new T.BufferGeometry()
  const diagonal = bytes(split)
  const position = [], indices = []
  for(let a=0;a<w*h;a++) {
    position.push(a%w*step,Math.floor(a/w)*step,z[a])
    if(a%w===w-1||a>=w*(h-1))continue
    const b=a+1, c=a+w, d=c+1
    if(diagonal[a])indices.push(a,b,d,a,d,c)
    else indices.push(a,b,c,b,d,c)
  }
  g.setAttribute('position',new T.Float32BufferAttribute(position,3))
  g.setIndex(indices)
  g.computeVertexNormals()
  return g
}

// ---- 每四种涂层占一个顶点属性，其余涂层在顶点上折算为底色 ----
function attributes(g,layers) {
  const size=g.attributes.position.count
  const colors=new Float32Array(size*3)
  const maps=[]
  for(const layer of layers){
    if(layer.tex && maps.length<12){maps.push(layer);continue}
    const color=new T.Color(palette[layer.name]||0x958a72).toArray()
    for(let i=0;i<size;i++){
      const weight=layer.bytes[i]/255
      for(let k=0;k<3;k++)colors[i*3+k]+=weight*color[k]
    }
  }
  g.setAttribute('tint',new T.BufferAttribute(colors,3))
  for(let i=0;i<maps.length;i+=4){
    const packed=new Uint8Array(size*4)
    maps.slice(i,i+4).forEach((m,j)=>{
      for(let k=0;k<size;k++)packed[4*k+j]=m.bytes[k]
    })
    g.setAttribute('paint'+i/4,new T.BufferAttribute(packed,4,true))
  }
  return maps
}

function applySurface(shader,maps) {
  const attrs=['attribute vec3 tint;'],links=['varying vec3 baseTint;','varying vec2 siteXY;']
  const pass=['baseTint=tint;','siteXY=position.xy;'],uniforms=[],parts=['baseTint']
  maps.forEach(({scale,tex},i)=>{
    const j=Math.floor(i/4),name='groundTex'+i
    if(i%4===0){
      attrs.push('attribute vec4 paint'+j+';')
      links.push('varying vec4 mask'+j+';')
      pass.push('mask'+j+'=paint'+j+';')
    }
    shader.uniforms[name]={value:tex}
    uniforms.push('uniform sampler2D '+name+';')
    parts.push('texture2D('+name+',siteXY/'+scale.toFixed(5)+').rgb*mask'+j+'.'+'xyzw'[i%4])
  })
  const shared=links.join('\n')+'\n'
  shader.vertexShader=shared+attrs.join('\n')+'\n'+shader.vertexShader.replace(
    '#include <begin_vertex>','#include <begin_vertex>\n'+pass.join('\n'))
  shader.fragmentShader=shared+uniforms.join('\n')+'\n'+shader.fragmentShader.replace(
    '#include <map_fragment>','diffuseColor.rgb*=('+parts.join('+')+');')
}
export function terrain(data,textures,renderer) {
  const g=geometry(data)
  const layers=data.layers.map(({weights,map,name,scale})=>({name,scale,bytes:bytes(weights),tex:textures.get(map)}))
  const maps=attributes(g,layers)
  for(const {tex} of maps)tex.anisotropy=Math.min(4,renderer.capabilities.getMaxAnisotropy())
  const m=new T.MeshStandardMaterial({roughness:1,side:T.DoubleSide})
  m.onBeforeCompile=s=>applySurface(s,maps)
  const mesh=new T.Mesh(g,m)
  mesh.userData.layers=layers
  mesh.receiveShadow=true
  return mesh
}

function dominant(mesh,hit) {
  let best=-1,material=null
  for(const layer of mesh.userData.layers) {
    const w=['a','b','c'].reduce((sum,tag,i)=>sum+hit.barycoord.getComponent(i)*layer.bytes[hit.face[tag]],0)
    if(w>=best){best=w;material=layer.name}
  }
  return material
}
// ---- 兼容预览保留平面位置，不把估算的高度当作 Agent 落点 ----
export function reviewPoint(point,info){
  if(!info.preview_only||!['ground','water'].includes(point?.kind))return point
  return {kind:point.kind,xy:point.position.slice(0,2),preview_only:true}
}
export function profile([x,y,z],ground,nav,info) {
  const ray=new T.Raycaster(new T.Vector3(x,y,100001),new T.Vector3(0,0,-1))
  const bed=ground&&!info.preview_only?ray.intersectObject(ground,false)[0]:null
  const navHits=ray.intersectObject(nav,false)
  const faces=new Map(navHits.map(h=>[nav.userData.faceIds[h.faceIndex],h.point.z]))
  const nav_face_z=Array.from(faces).sort((a,b)=>a[1]-b[1])
  const nav_z=[...nav_face_z].sort((a,b)=>Math.abs(z-a[1])-Math.abs(z-b[1]))[0]?.[1]??null
  const ground_z=bed?.point.z??null
  const water_depth=bed?Math.max(0,info.water_plane_z-ground_z):null
  const water_z=water_depth>0?info.water_plane_z:null
  return {xy:[x,y],preview_only:info.preview_only,normal:bed?.face.normal.toArray()??null,ground_z,nav_z,nav_face_z,water_z,water_depth,water_source:info.water_source,
    water_plane_z:info.water_plane_z,material:bed?dominant(ground,bed):null,
    slope_deg:bed?T.MathUtils.radToDeg(Math.acos(T.MathUtils.clamp(bed.face.normal.z,-1,1))):null}
}

// ---- 裁出每个三角形在水位以下的部分，关闭地面后水域边界仍准确 ----
function cutTriangle(points,level){
  const out=[]
  for(let i=0;i<3;i++){
    const a=points[i],b=points[(i+1)%3]
    const wet=a.z<level
    if(wet)out.push(a)
    if(wet!==(b.z<level)){
      out.push(a.clone().lerp(b,(level-a.z)/(b.z-a.z)))
    }
  }
  return out
}
function waterGeometry(geo,level){
  const pos=geo.attributes.position,indices=geo.index.array
  const vertices=[],depth=[],uv=[]
  const pts=[new T.Vector3(),new T.Vector3(),new T.Vector3()]
  for(let i=0;i<indices.length;i+=3){
    if(Math.min(pos.getZ(indices[i]),pos.getZ(indices[i+1]),pos.getZ(indices[i+2]))>=level)continue
    pts.forEach((pt,n)=>pt.fromBufferAttribute(pos,indices[i+n]))
    const poly=cutTriangle(pts,level)
    for(let j=2;j<poly.length;j++){
      for(const p of [poly[0],poly[j-1],poly[j]]){
        vertices.push(p.x,p.y,level)
        depth.push(Math.max(0,level-p.z))
        uv.push(p.x*.125,p.y*.125)
      }
    }
  }
  const result=new T.BufferGeometry()
  result.setAttribute('position',new T.Float32BufferAttribute(vertices,3))
  result.setAttribute('uv',new T.Float32BufferAttribute(uv,2))
  result.setAttribute('bedDepth',new T.Float32BufferAttribute(depth,1))
  result.computeVertexNormals()
  return result
}
export function makeWater(ground,textures,{plane:level,diffuse,bump,muddy}) {
  const geo=waterGeometry(ground.geometry,level)
  const map=textures.get(diffuse)||null
  const ripple=textures.get(bump)
  if(ripple)ripple.colorSpace=T.NoColorSpace
  const mat=new T.MeshPhongMaterial({map,color:map?0xffffff:(muddy?0x675743:0x396468),specular:0x69828c,shininess:42,
    transparent:true,opacity:.86,depthWrite:false,side:T.DoubleSide})
  mat.forceSinglePass=true
  if(map && ripple)mat.onBeforeCompile=s=>{
    s.uniforms.waveTex={value:ripple}
    s.vertexShader='attribute float bedDepth;\nvarying float depthToBed;\n'+s.vertexShader.replace('#include <begin_vertex>','#include <begin_vertex>\n depthToBed=bedDepth;')
    s.fragmentShader='uniform sampler2D waveTex;\nvarying float depthToBed;\n'+s.fragmentShader
    .replace('#include <map_fragment>',[
      '#include <map_fragment>',
      'vec2 chop=texture2D(waveTex,vMapUv*1.75).ag*2.0-1.0;',
      'float fade=smoothstep(0.,.72,depthToBed);',
      muddy?'vec3 tint=mix(vec3(.25,.21,.12),vec3(.095,.080,.045),fade);':
        'vec3 tint=mix(vec3(.105,.28,.265),vec3(.017,.085,.116),fade);',
      'diffuseColor.rgb=diffuseColor.rgb*.45+tint*.88+vec3(.073,.15,.178)*chop.y;',
      'diffuseColor.a*=smoothstep(0.,.08,depthToBed)*(.58+fade*.42);'
    ].join('\n')).replace('#include <normal_fragment_maps>',[
      '#include <normal_fragment_maps>',
      'normal=normalize(normal+mat3(viewMatrix)*vec3(chop*.53,0.0));'
    ].join('\n'))
  }
  const m=new T.Mesh(geo,mat)
  m.renderOrder=-1
  m.receiveShadow=true
  return m
}
