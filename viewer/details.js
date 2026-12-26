/*
 * [INPUT]: world 的取点结果、Rust 场景元信息和检查列表
 * [OUTPUT]: 展示地形可信度、仅供预览区域的 XY、估算植被与地形参数、碰撞图层和场景检查
 * [POS]: 只读面板，不参与场景数据修改
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
export const names={ground:'地面',water:'水面',prop:'道具',flora:'手工植被',grass:'草丛 · 估算',tree:'树木 · 估算',shrub:'灌木 · 估算',rock:'岩石 · 估算',item:'物品',entry:'入口点',passage:'通道',
  collision:'碰撞体',avoid:'漫游避障',hidden:'隐藏对象',placeholder:'占位标记',unused:'未使用',nav:'寻路面',grid:'网格',diff:'变更标记',surface:'寻路面',interior:'室内模型'}
const warnings={unknown_ground:'无法还原地面',underwater:'可能浸水',steep:'坡度较大',
  above_surface:'底部悬空',below_ground:'埋入地面',on_nav:'位于寻路面上',outside:'超出地形',
  uneven:'地面不平',missing_bounds:'缺少模型尺寸',blocked_entry:'可能阻挡入口',spawn_overlap:'入口重叠',
  overlap:'模型可能相交',support_overlap:'与支撑物相交',possible_overlap:'包围盒相交'}
const binding={by_name:'按名称匹配，原编号已过期',missing:'未找到定义',ambiguous:'有多个同名定义'}
const materials={earth:'泥土',turf:'草地',path:'道路',snow:'积雪',forest:'林地',steppe:'草原',pebbles:'卵石',desert:'沙地',
  village:'村庄',gray_stone:'灰岩',brown_stone:'褐岩'}
export const el=id=>document.getElementById(id)
const decimal=n=>Number(n.toFixed(2)).toFixed(2)
const meter=n=>Number.isFinite(n)?decimal(n)+' m':'未知'
const water=surface=>surface.water_source==='override'?'指定水位':'估算水位'
export function title(o){
  if(o.kind==='entry')return '入口点 '+o.number
  if(o.kind==='passage')return '通道 '+o.number
  return o.name||names[o.kind]||o.kind
}
function append(parent,tag,text){
  const child=document.createElement(tag)
  child.textContent=text
  parent.append(child)
  return child
}
function row(parent,label,value){
  const line=append(parent,'div','')
  line.className='field'
  append(line,'span',label)
  append(line,'b',value)
}
function fold(parent,label){
  const block=append(parent,'details','')
  append(block,'summary',label)
  return block
}
export function detail(o,t,data,source){
  el('selected').textContent=title(o)
  const node=el('detail')
  node.replaceChildren()
  row(node,'场景',data.name)
  if(o.id!=null)row(node,'对象',names[o.kind]+' · #'+o.id)
  if(o.id!=null&&o.original_id!==o.id)row(node,'原场景',o.original_id==null?'新增对象':'#'+o.original_id)
  if(source)row(node,'方案位置','操作 '+(source.op_index+1)+(source.point_index!=null?' · 第 '+(source.point_index+1)+' 个':''))
  if(o.kind==='surface')row(node,'选中寻路面','#'+o.face)
  if(o.hit||o.kind==='interior')row(node,'模型表面高度',meter((o.hit||o.position)[2]))
  if(t.material)row(node,'地表',materials[t.material]||t.material)
  if(t.ground_z!=null)row(node,'地面高度',meter(t.ground_z))
  if(t.water_depth>0){
    row(node,water(t),meter(t.water_z))
    row(node,'水深',meter(t.water_depth))
  }
  for(const [id,height] of t.nav_face_z.slice(0,3))row(node,'寻路面 #'+id,meter(height))
  if(t.nav_face_z.length>3)append(node,'p','共 '+t.nav_face_z.length+' 层，可用 probe 查询全部寻路面。')
  if(t.slope_deg!=null)row(node,'坡度',t.slope_deg.toFixed(1)+'°')
  if(o.preview_only){
    row(node,'位置 XY',o.xy.map(decimal).join('  /  '))
    append(node,'p','地形仅供预览。这里的高度未经确认，截图只记录平面位置。')
  }else row(node,o.id!=null?'原点 XYZ':'位置 XYZ',o.position.map(decimal).join('  /  '))
  if(o.hit)row(node,'点击位置',o.hit.map(v=>v.toFixed(3)).join('  /  '))
  if(binding[o.binding])append(node,'p',binding[o.binding])
  if(o.mesh){
    const more=fold(node,'模型信息')
    row(more,'网格',o.mesh)
    row(more,'缩放',o.scale.map(decimal).join('  /  '))
  }
}
function findings(review,locate){
  const node=el('review')
  node.replaceChildren()
  if(!review)return
  const kinds=new Map()
  for(const f of review.findings){
    if(!kinds.has(f.code))kinds.set(f.code,[])
    kinds.get(f.code).push(f)
  }
  for(const [code,list] of kinds){
    const group=fold(node,(warnings[code]||code)+' · '+list.length)
    for(const f of list){
      const jump=append(group,'button','#'+f.id+'　'+f.message)
      jump.onclick=()=>locate(f.id)
    }
  }
  if(review.truncated)append(node,'p','仅列出前 500 条提示。')
  if(!review.checked)append(node,'p','本次没有新增或移动对象。')
  if(review.without_bounds)append(node,'p',review.without_bounds+' 个原有或新增对象缺少模型尺寸，无法检查相交。')
  append(node,'p','只检查变更对象与静态模型的关系。游戏内的碰撞体、脚本和实际通行情况需另行确认。')
}
export function report(data,rows,pending,locate){
  const review=pending?data.review:null
  const findingsCount=new Set(review?.findings.filter(f=>f.code!=='on_nav').map(f=>f.id)).size
  const count=pending?data.removed.length+data.originalIds.filter(i=>i==null).length+(data.spatial||[]).filter(r=>r.op!=='navigation.validate').length:0
  const check=el('check')
  const t=data.surface
  check.classList.toggle('notice-dot',!!review?.findings.length||!!t.preview_only)
  const label=t.preview_only?'地形仅供预览':'场景信息'
  const text=findingsCount?findingsCount+' 个对象需留意':pending?count+' 处改动 · 检查':label
  check.querySelector('span').textContent=text
  check.setAttribute('aria-label',text)
  el('stats').textContent=pending?'草稿 · 尚未写入':'原场景 · 只读'
  findings(review,locate)
  const node=el('summary')
  node.replaceChildren()
  row(node,'场景',data.name)
  row(node,'对象',rows.length)
  row(node,'寻路面',data.faces.length)
  if(t.preview_only){
    row(node,'地形','仅供预览')
    row(node,'场景文件网格',t.sco_grid.join(' × '))
    row(node,'地形码网格',t.grid.join(' × '))
    append(node,'p','两个网格尺寸不同。按原坐标显示重叠部分的高差和涂色，其他区域保留基础地形。自动贴地和地形笔刷已停用。请核对 scenes.txt 与对应的 .sco 文件。')
  }
  if(pending){
    const ops=data.spatial||[]
    const terrain=ops.filter(v=>v.op.startsWith('terrain.')&&v.op!=='terrain.generate')
    if(ops.some(v=>v.op==='terrain.generate'))append(node,'p','应用时将更改 scenes.txt 中的地形码。原有对象和寻路面不会自动移动。')
    if(terrain.length)row(node,'地形笔刷',terrain.length+' 次')
    for(const r of ops){
      if(r.op==='navmesh.rebuild'){
        row(node,'碰撞体 / 包围盒',r.brf_bodies+' / '+r.fallback_bounds)
        if(r.unresolved.length)row(node,'未解析阻挡',r.unresolved.length)
      }
      if(r.op!=='navigation.validate')continue
      row(node,r.agent==='infantry'?'步兵寻路':'骑兵寻路',r.components+' 个连通区')
      for(const t of r.routes||[])row(node,'入口 '+r.from_entry+' → '+t.entry,t.reachable?'网格连通':'未找到通路')
    }
  }
  if(pending){
    const inserts=data.originalIds.filter(id=>id==null).length
    const updates=data.added.length-inserts
    const changes=[['新增',inserts],['调整',updates],['移除',data.removed.length-updates]]
    for(const [label,count] of changes)if(count)row(node,label,count)
  }
  if(t.available){
    row(node,'地形范围',t.extent.join(' × ')+' m')
    const settings=t.generator?.settings,n=data.nature?.summary
    if(settings){
      row(node,'自然植被',settings.vegetation+' / 127')
      row(node,'自动长草',settings.disable_grass?'关':'开')
      row(node,'植被种子',settings.flora_seed)
    }
    if(n?.reason)append(node,'p','无自然层预览 · '+n.reason)
    if(n?.total){
      row(node,'自然层估算',n.total+' 处')
      append(node,'p','位置和数量为'+(n.limited?'限量采样':'估算')+'，实际以游戏为准。可在图层中隐藏。')
      if(n.simplified_models?.length)append(node,'p','部分模型面数较高，使用简化外形。')
      if(n.missing_models?.length)append(node,'p',n.missing_models.length+' 种模型缺失，使用简化外形。')
    }
    row(node,water(t),meter(t.water_plane_z))
    if(t.declared_water_z!=null)row(node,'场景表水位',meter(t.declared_water_z))
  }else if(!t.preview_only)append(node,'p',t.reason)
  const matches=rows.filter(o=>o.binding==='by_name').length
  const unresolved=rows.filter(o=>['missing','ambiguous'].includes(o.binding)).length
  if(matches)row(node,'按名称匹配',matches)
  if(unresolved)row(node,'未解析定义',unresolved)
  if(data.missing.length){
    const missing=fold(node,'资源提示 · '+data.missing.length)
    for(const note of data.missing)append(missing,'p',note)
  }
  if(t.available&&t.wet_vertices)append(node,'p','水域按地形和'+water(t)+'绘制。桥面、地面和寻路面可能高度不同。')
  append(node,'p',data.mapOnly?'简图模式使用标记代替模型。':'图层可显示碰撞体、开启漫游避障。只检查已解析的静态碰撞体。')
  append(node,'p','点中目标后，把截图和修改要求一起发给 Agent。')
}
