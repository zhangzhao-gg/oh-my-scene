/*
 * [INPUT]: Tauri 工作簿、草稿版本、共享三维视口
 * [OUTPUT]: 多标签切换与导航通知、独立于预览刷新的窗口唤醒、历史、只读地形预览和受控应用
 * [POS]: 只保留一个活动 WebGL 上下文，视角按标签保存
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import {el} from '../details.js'
const invoke=window.__TAURI__.core.invoke
const storage=id=>'oms:camera:'+id
const button=(title,run)=>{
  const b=document.createElement('button')
  b.textContent=title
  b.onclick=run
  return b
}
function remember(tab,viewer){
  if(!viewer||!tab)return
  try{localStorage.setItem(storage(tab.id),JSON.stringify(viewer.save()))}catch{}
}
function recall(tab){
  try{return JSON.parse(localStorage.getItem(storage(tab.id)))}catch{return null}
}
export function workbench(show,browse,problem,navigate){
  let book,active,viewer,busy=false,again=false,loaded='',pending=false,standalone=false
  const seen=new Map()
  function announce(text){
    el('saved').textContent=text
    el('saved').title=text
  }
  function warn(error){
    if(viewer)viewer.notify(String(error),4800)
    else problem(error)
  }
  function status(){
    el('apply').disabled=!pending||!active?.dirty||active.conflict||busy
    if(standalone)return announce('生成的地形 · 只读预览')
    if(!active)return announce('选择场景')
    if(active.conflict)return announce('原文件已变化 · 暂停应用')
    announce(active.dirty?'已自动保存 · v'+active.version:'原场景')
  }
  async function act(action,id=active?.id,extra={}){
    navigate()
    try{
      if(standalone){standalone=false;loaded='';leave()}
      const result=await invoke('tab_action',{action,id,version:active?.version,...extra})
      el('drafts').close()
      if(result?.applied)announce('已备份并应用')
      await refresh()
      return result
    }catch(error){
      el('drafts').close()
      warn(error)
      await refresh()
    }
  }
  const select=id=>act('select',id)
  function drawTabs(){
    const list=el('tabs')
    const prev=list.scrollLeft
    list.replaceChildren()
    for(const tab of book.tabs.filter(t=>t.open)){
      const row=document.createElement('div')
      row.className='tab'
      row.classList.toggle('current',!standalone&&tab.id===book.active)
      row.classList.toggle('dirty',tab.dirty)
      row.classList.toggle('fresh',tab.id!==book.active&&seen.has(tab.id)&&seen.get(tab.id)!==tab.version)
      const name=button(tab.name,()=>select(tab.id))
      name.title=tab.title+' · '+tab.id+'\n'+tab.module
      name.setAttribute('role','tab')
      name.setAttribute('aria-selected',!standalone&&tab.id===book.active)
      const close=button('×',()=>act('close',tab.id))
      close.title='关闭标签，保留草稿'
      row.append(name,close)
      row.onauxclick=e=>{if(e.button===1)act('close',tab.id)}
      list.append(row)
      if(!seen.has(tab.id))seen.set(tab.id,tab.version)
    }
    list.scrollLeft=prev
    list.querySelector('.current')?.scrollIntoView({block:'nearest',inline:'nearest'})
  }
  function leave(){
    remember(active,viewer)
    viewer?.destroy()
    viewer=null
    active=null
    pending=false
    el('generation').hidden=true
  }
  async function load(tab){
    if(!tab){
      leave()
      el('launch').hidden=false
      await invoke('visible_scene',{scene:null})
      await browse(false)
      return
    }
    announce('正在载入…')
    const bytes=await invoke('load_tab',{id:tab.id,version:tab.version})
    if(standalone)return
    const data=JSON.parse(new TextDecoder().decode(bytes))
    const updated=active?.id===tab.id
    leave()
    active={...tab,conflict:data.conflict}
    const saved=recall(tab)
    viewer=show(data,saved,value=>{pending=value;status()})
    seen.set(tab.id,tab.version)
    if(data.conflict)viewer.notify('原场景已改变。保留草稿，当前显示磁盘版本。',5500)
    else if(updated)viewer.notify(tab.dirty?'草稿已更新 · v'+tab.version:'已载入原场景')
  }
  async function refresh(){
    if(busy){again=true;return}
    busy=true
    try{
      const raised=await invoke('wake_up')
      if(raised){
        navigate()
        if(standalone){standalone=false;loaded='';leave()}
      }
      if(standalone)return
      const next=await invoke('workspace')
      if(standalone)return
      if(book?.sequence===next.sequence&&loaded)return
      const tab=next.tabs.find(t=>t.id===next.active)
      const peers=tab?next.tabs.filter(t=>t.id!==tab.id&&t.scene===tab.scene&&t.module===tab.module&&t.last_apply).map(t=>t.id+'/'+t.last_apply).join(','):''
      const key=tab?tab.id+'/'+tab.version+'/'+peers:'picker'
      book=next
      if(key!==loaded){
        el('apply').disabled=true
        await load(tab)
        if(standalone)return
        loaded=key
      }else if(active)active.name=tab.name
      drawTabs()
    }catch(error){
      if(standalone)return
      loaded='error'
      leave()
      problem(error)
      if(book)drawTabs()
    }finally{
      busy=false
      status()
      if(again){again=false;void refresh()}
    }
  }
  async function preview(data){
    standalone=true
    loaded=''
    leave()
    await invoke('visible_scene',{scene:null})
    if(!standalone)return
    viewer=show(data)
    drawTabs()
    status()
  }
  function section(id,title){
    const box=el(id),heading=document.createElement('h4')
    heading.textContent=title
    box.replaceChildren(heading)
    return box
  }
  async function manage(){
    const current=active
    const history=section('history',active?'版本历史 · '+active.title:'')
    el('operations').hidden=!active
    if(current){
      const items=await invoke('tab_action',{action:'history',id:current.id})
      if(active!==current)return
      el('draftName').value=current.name
      el('discard').disabled=!current.dirty
      for(const row of items.reverse()){
        const time=new Date(row.time).toLocaleString()
        const restore=button('v'+row.version+'　'+row.note+'　'+time+'　'+(row.version===current.version?'当前':'恢复'),()=>act('restore',current.id,{at:row.version,version:current.version}))
        restore.disabled=row.version===current.version
        history.append(restore)
      }
    }
    const shelf=section('shelf','全部标签 · 关闭后仍可重新打开')
    for(const tab of book.tabs.slice().sort((a,b)=>b.updated-a.updated)){
      const row=button((tab.dirty?'● ':'')+tab.name+'　'+tab.scene+'　v'+tab.version,()=>select(tab.id))
      row.title=tab.module+' · '+tab.id
      shelf.append(row)
    }
    el('drafts').showModal()
  }
  async function start(){
    document.body.prepend(el('workspace'))
    document.body.classList.add('studio')
    el('workspace').hidden=false
    el('plus').onclick=()=>select(null)
    el('manager').onclick=()=>manage().catch(warn)
    el('apply').onclick=()=>act('apply')
    el('fork').onclick=()=>act('fork',active.id,{name:el('draftName').value===active.name?active.name+' · 副本':el('draftName').value})
    el('rename').onclick=()=>act('rename',active.id,{name:el('draftName').value})
    el('discard').onclick=()=>act('discard')
    window.addEventListener('pagehide',()=>remember(active,viewer))
    await refresh()
    setInterval(refresh,850)
    setInterval(()=>remember(active,viewer),2500)
  }
  return {start,select,preview,newTab:scene=>act('new',scene)}
}
