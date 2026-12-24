/*
 * [INPUT]: 离线 JSON、world.js 和视口控件
 * [OUTPUT]: 图层、原场景与方案对照、上下文复制
 * [POS]: 只读快照入口
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import {world,layer} from './world.js'
const el=id=>document.getElementById(id)
const data=JSON.parse(el('payload').textContent)
el('payload').remove()
el('scene').textContent=data.name
document.title=data.name+' · Scene Agent'
const names={entry:'入口点',passage:'通道',prop:'场景道具',flora:'植被',item:'物品',hidden:'隐藏与屏障',unused:'未使用',nav:'寻路面',grid:'坐标网格',diff:'变更标记'}
const colors={entry:'#ffb65c',passage:'#ff7c96',flora:'#85cb8d',nav:'#5ac7c5',diff:'#51ffd1'}
const enabled=new Set(Object.keys(names).filter(k=>k!=='hidden'))
let rows,selected,highlights,proposed
const title=o=>o.name||names[o.kind]+' '+o.number
const viewport=world(el('viewport'),data,o=>select(o,false))
function layers(){
  el('layers').replaceChildren()
  const counts={grid:1,nav:data.faces.length,diff:highlights.length}
  for(const o of rows)counts[layer(o)]=(counts[layer(o)]||0)+1
  for(const k of Object.keys(names)){
    if(!counts[k])continue
    const row=document.createElement('label')
    const dot=document.createElement('i')
    dot.style.background=colors[k]||'#a3afbc'
    const box=document.createElement('input')
    box.type='checkbox';box.checked=enabled.has(k)
    box.onchange=()=>{if(box.checked)enabled.add(k);else enabled.delete(k);viewport.visibility(enabled)}
    row.append(dot,names[k]+(k==='grid'?'':' · '+counts[k]),box)
    el('layers').append(row)
  }
  viewport.visibility(enabled)
}
function select(o,focus){
  selected=o
  el('manual').hidden=true
  el('focus').disabled=!o
  el('copy').textContent='复制给 Agent'
  viewport.select(o,focus)
  el('entries').value=o?.kind==='entry'?String(o.id):''
  el('changed').value=o&&highlights.includes(o.id)?String(o.id):''
  if(!o){
    el('detail').textContent='点击模型、入口或青色寻路面，复制位置给 Agent。'
    return
  }
  if(o.kind==='surface'){
    el('detail').textContent='寻路面取点 · XYZ\n'+o.position.map(x=>x.toFixed(3)).join('  /  ')
    return
  }
  if(focus&&!enabled.has(layer(o))){enabled.add(layer(o));layers()}
  const coords=o.position.map(x=>x.toFixed(2)).join('  /  ')
  el('detail').textContent=[title(o),'#'+o.id+' · '+names[o.kind],o.mesh,'XYZ  '+coords,
    o.conflict?'注意 · 编号与现表不符或名称不唯一':''].filter(Boolean).join('\n')
}
function options(id,items,label){
  const node=el(id)
  node.replaceChildren(new Option(label,''))
  for(const o of items)node.add(new Option(title(o)+'  ·  #'+o.id,o.id))
  node.onchange=()=>{if(node.value!=='')select(rows[Number(node.value)],true)}
}
function show(next){
  proposed=next
  rows=next?data.proposed:data.original
  highlights=(next?data.added:data.removed)||[]
  el('before').setAttribute('aria-pressed',!next)
  el('after').setAttribute('aria-pressed',next)
  el('stats').textContent=rows.length+' 个对象 · '+rows.filter(o=>o.conflict).length+' 个编号提示'
  options('entries',rows.filter(o=>o.kind==='entry').sort((a,b)=>a.number-b.number),'定位入口点')
  options('changed',highlights.map(i=>rows[i]),next?'定位新增或修改的对象':'定位移除或修改的对象')
  el('changes').hidden=!highlights.length
  viewport.rebuild(rows,highlights)
  layers()
  select(null,false)
}
el('copy').onclick=async()=>{
  const text=JSON.stringify({scene:data.name,revision:data.revision,pending:proposed,selection:selected??null})
  try{await navigator.clipboard.writeText(text);el('copy').textContent='已复制'}
  catch{el('manual').hidden=false;el('manual').value=text;el('manual').select()}
}
el('warnings').textContent=data.missing.join('\n')||'未报告资源缺失'
el('notice').textContent=(data.mapOnly?'仅显示对象标记。':'按名称匹配道具，缺失模型以标记显示。')+
  '青色为寻路面，不代表地形或碰撞。未模拟游戏脚本。'
el('all').onclick=()=>viewport.fit()
el('top').onclick=()=>viewport.fit(true)
el('focus').onclick=()=>select(selected,true)
el('before').onclick=()=>show(false)
el('after').onclick=()=>show(true)
el('compare').hidden=!data.proposed
show(!!data.proposed)
