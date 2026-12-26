/*
 * [INPUT]: 本机 JSON、world.js、ground.js 的取点边界、details.js 和可选的版本切换回调
 * [OUTPUT]: 原场景与草稿地形、自然层、寻路和对象对照、图层、定位、提示词复制与手动复制回退、截图取点上下文
 * [POS]: 桌面与离线快照共用的只读视口，提供取点和当前帧
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import {world,layer} from './world.js'
import {reviewPoint} from './ground.js'
import {el,names,title,detail,report} from './details.js'
// ---- 剪贴板被系统禁用时保留同一份可选文本 ----
export async function copyText(text,done){
  try{
    await navigator.clipboard.writeText(text)
    done()
  }catch{
    const dialog=el('manual'),area=dialog.querySelector('textarea')
    area.value=text
    dialog.showModal()
    area.focus()
    area.select()
  }
}
export function mount(data,onChange,saved){
  const events=new AbortController()
  el('scene').textContent=data.title
  el('scene').title=data.name
  document.title=data.title+' · oh-my-scene'
  const colors={ground:'#c39e69',water:'#62b5ed',entry:'#ffb65c',passage:'#ff7c96',flora:'#85cb8d',grass:'#a4bb68',tree:'#619c76',shrub:'#8eb874',rock:'#b2a595',nav:'#5ac7c5',diff:'#51ffd1'}
  const enabled=new Set(['prop','flora','item','ground','water','grass','tree','shrub','rock'])
  if(!data.ground&&!data.models[data.interior]?.length)enabled.add('nav')
  if(!data.ground&&!data.faces.length&&!data.models[data.interior]?.length)enabled.add('grid')
  if(data.mapOnly)for(const key of ['entry','passage'])enabled.add(key)
  const targets=data.proposed||data.original
  for(const id of [...(data.added||[]),data.focus]){
    if(targets[id]&&(!targets[id].hidden||id===data.focus))enabled.add(layer(targets[id]))
  }
  for(const id of data.removed||[])if(!data.original[id].hidden)enabled.add(layer(data.original[id]))
  if(saved?.layers){enabled.clear();saved.layers.forEach(k=>enabled.add(k))}
  const base=Object.fromEntries(Object.keys(data.alternate||{}).map(k=>[k,data[k]]))
  if(data.alternate?.faces&&(!saved||saved.version!==data.tab?.version))enabled.add('nav')
  let rows,selected,pointInfo,highlights,pending,viewport,timer
  function notify(text,delay=2300){
    clearTimeout(timer)
    el('status').textContent=text
    el('status').hidden=false
    if(delay)timer=setTimeout(()=>{el('status').hidden=true},delay)
  }
  function panel(id){
    for(const node of document.querySelectorAll('.panel'))node.hidden=node.id!==id
    for(const button of document.querySelectorAll('[aria-controls]')){
      button.setAttribute('aria-expanded',button.getAttribute('aria-controls')===id)
    }
    if(id)el(id).scrollTop=0
  }
  function layers(){
    el('layers').replaceChildren()
    const counts={grid:1,ground:+!!data.ground,water:+!!data.ground?.river,nav:data.faces.length,diff:highlights.length}
    for(const k of ['grass','tree','shrub','rock'])counts[k]=data.nature?.summary?.[k]
    counts.collision=counts.avoid=rows.filter(o=>data.bodies?.[o.body]).length
    for(const o of rows)counts[layer(o)]=(counts[layer(o)]||0)+1
    for(const k of Object.keys(names)){
      if(!counts[k])continue
      const row=document.createElement('label')
      const dot=document.createElement('i')
      dot.style.background=colors[k]||'#a3afbc'
      const count=document.createElement('small')
      if(!['grid','ground','water'].includes(k))count.textContent=counts[k]
      const box=document.createElement('input')
      box.type='checkbox'
      box.checked=enabled.has(k)
      box.onchange=()=>{
        if(box.checked)enabled.add(k)
        else enabled.delete(k)
        viewport.visibility(enabled)
      }
      row.append(dot,names[k],count,box)
      el('layers').append(row)
    }
    viewport.visibility(enabled)
  }
  function select(o,focus=false){
    selected=o?.id==null?o:{...o,original_id:pending?data.originalIds[o.id]:o.id}
    pointInfo=o?viewport.probe(o):null
    if(focus&&o?.id!=null&&!enabled.has(layer(o))){
      enabled.add(layer(o))
      layers()
    }
    viewport.select(o,focus)
    panel(o?'info':null)
    if(o)detail(reviewPoint(selected,data.surface),pointInfo,data,source(selected))
  }
  function options(id,items,label){
    const node=el(id)
    node.replaceChildren(new Option(label,''))
    node.hidden=!items.length
    for(const o of items)node.add(new Option(title(o)+'  ·  #'+o.id,o.id))
    node.onchange=()=>{
      if(node.value!=='')select(rows[Number(node.value)],true)
      node.value=''
    }
  }
  function show(next){
    if(next===pending)return
    pending=next
    Object.assign(data,next?data.alternate:base)
    viewport.surface()
    rows=next?data.proposed:data.original
    highlights=(next?data.added:data.removed)||[]
    el('before').setAttribute('aria-pressed',!next)
    el('after').setAttribute('aria-pressed',next)
    options('entries',rows.filter(o=>o.kind==='entry').sort((a,b)=>a.number-b.number),'定位入口点')
    options('changed',highlights.map(i=>rows[i]),next?'定位新增或修改的对象':'定位移除或修改的对象')
    report(data,rows,pending,id=>select(rows[id],true))
    viewport.rebuild(rows,highlights)
    layers()
    select(null)
    onChange?.(pending)
  }
  // ---- 仅为已有的静态表面提供可直接带回请求的落点 ----
  function placement(o){
    if(!o||o.preview_only||(data.mapOnly&&o.id!=null))return null
    const [x,y,z]=o.hit||o.position
    const xy=[x,y]
    if(o.kind==='ground')return pointInfo.water_z==null?xy:{xy,surface:'ground'}
    if(o.kind==='water')return {xy,surface:'water'}
    if(o.kind==='surface')return {xy,surface:'nav',face:o.face}
    if(o.kind==='interior')return {xy,surface:'model',model:'interior',near_z:z}
    if(!o.hit||o.original_id==null||(pending&&highlights.includes(o.id)))return null
    return {xy,surface:'model',model:o.original_id,near_z:z}
  }
  function source(o){
    if(!pending||o?.id==null||!highlights.includes(o.id))return null
    if(o.original_id!=null){
      const index=data.request.ops.findIndex(op=>op.id===o.original_id&&['move','orient','reindex'].includes(op.op))
      return index<0?null:{op_index:index}
    }
    const start=rows.length-data.insertedBy.length
    const [op_index,point_index]=data.insertedBy[o.id-start]
    return {op_index,point_index}
  }
  function context(){
    const selection=reviewPoint(selected,data.surface)
    return {camera:viewport?.snapshot(),scene:data.name,title:data.title,revision:data.revision,pending,tab_id:data.tab?.id,version:data.tab?.version,draft:data.tab?.name,
      source:source(selected),preview_only:data.surface.preview_only,
      selection:selection??null,at:placement(selection),terrain:pointInfo??null,water_level:data.surface.water_plane_z,water_source:data.surface.water_source}
  }
  const hint=el('hint').textContent
  function onWalk(active){
    el('walk').setAttribute('aria-pressed',active)
    el('walk').querySelector('span').textContent=active?'退出漫游':'漫游'
    el('hint').textContent=active?'拖动环顾　滚轮移动　WASD 平移　QE 升降':hint
  }
  function start(){
    viewport=world(el('viewport'),data,select,onWalk)
    el('walk').onclick=()=>{
      const chosen=selected
      select(null)
      viewport.walk(chosen,rows)
    }
    el('home').onclick=()=>{select(null);viewport.home()}
    el('all').onclick=()=>{select(null);viewport.fit()}
    el('top').onclick=()=>{select(null);viewport.fit(true)}
    el('focus').onclick=()=>select(selected,true)
    el('before').onclick=()=>show(false)
    el('after').onclick=()=>show(true)
    el('compare').hidden=!data.proposed
    el('home').querySelector('span').textContent=data.proposed?'看改动':'初始视角'
    for(const node of document.querySelectorAll('[aria-controls]')){
      node.onclick=()=>panel(node.getAttribute('aria-expanded')==='true'?null:node.getAttribute('aria-controls'))
    }
    for(const node of document.querySelectorAll('.x')){
      node.onclick=()=>node.closest('aside').id==='info'?select(null):panel(null)
    }
    document.addEventListener('keydown',e=>{
      if(e.key!=='Escape'||el('manual').open)return
      if(!document.querySelector('.panel:not([hidden])')&&viewport.snapshot().walking)viewport.walk(null,rows)
      select(null)
    },{signal:events.signal})
    show(!!data.proposed&&(saved?.version!==data.tab?.version||saved?.pending!==false))
    viewport.restore(saved?.camera)
    if(!saved&&data.focus!=null)select(rows[data.focus])
    if(data.surface.preview_only)notify('地形网格尺寸不一致，地面仅供预览')
    else if(data.mapOnly)notify('简图模式 · 模型以标记显示')
    else if(!data.ground&&!data.models[data.interior]?.length)notify('未还原地形，可在场景信息中查看原因')
  }
  start()
  return {notify,context,frame:viewport.frame,
    save:()=>({version:data.tab?.version,camera:viewport.save(),layers:[...enabled],pending:data.proposed?pending:null}),
    destroy(){events.abort();clearTimeout(timer);viewport.destroy();el('status').hidden=true;onWalk(false);panel(null)}
  }
}

const payload=el('payload')
if(payload){
  try{
    const viewer=mount(JSON.parse(payload.textContent))
    const text=JSON.parse(el('prompt').textContent)
    el('copy').onclick=()=>copyText(text,()=>viewer.notify('已复制 Agent 提示词'))
  }
  catch(error){
    el('status').hidden=false
    el('status').textContent='无法显示场景，请检查 WebGL 2 支持。'
    console.error(error)
  }
  payload.remove()
}
