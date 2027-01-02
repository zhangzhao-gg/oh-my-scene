/*
 * [INPUT]: Tauri 工作簿命令、agent.js 的提示词绑定和场景摘要、共用视口 mount 和 shot 的 PNG 生成
 * [OUTPUT]: 选择 MOD、检索场景、随导航失效且清除进度的地形预览、多标签草稿、通用提示词和本机截图
 * [POS]: 独立桌面程序入口，复用本地工作簿的确认流程
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import {workbench} from './tabs.js'
import {mount,copyText} from '../main.js'
import {bindPrompt,visibleScene} from './agent.js'
import {stamp} from './shot.js'
import {el} from '../details.js'
const invoke=window.__TAURI__.core.invoke
const decode=bytes=>JSON.parse(new TextDecoder().decode(bytes))
let capture=false,items=[]
function message(text,busy=false){
  el('launch').classList.toggle('busy',busy)
  el('activity').textContent=text
}
function problem(error){
  if(capture)return invoke('save_frame',{image:'',point:null,error:String(error)})
  el('launch').hidden=false
  message(String(error))
}
function contours(){
  const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg')
  svg.setAttribute('viewBox','0 0 1300 800')
  svg.setAttribute('preserveAspectRatio','xMidYMid slice')
  for(let i=0;i<68;i++){
    const path=document.createElementNS(ns,'path')
    const points=[]
    for(let j=0;j<=360;j++){
      const t=j*Math.PI/180,r=32+i*10
      const a=1+.12*Math.sin(t*3+i*.027)+.06*Math.cos(t*7)+.035*Math.sin(t*12-i*.09)
      const x=1050+r*a*Math.cos(t),y=342+r*a*.73*Math.sin(t)-.24*(x-1050)
      points.push(x.toFixed(1)+','+y.toFixed(1))
    }
    path.setAttribute('d','M'+points.join('L')+'Z')
    path.setAttribute('opacity',i%5?'.47':'1')
    svg.append(path)
  }
  el('ridge').replaceChildren(svg)
}
function show(data,saved,changed){
  el('launch').hidden=true
  el('generation').hidden=!data.generation
  if(data.generation){
    el('generationSummary').textContent=data.generation.summary
    const copy=el('copyTerrainCode')
    copy.textContent='复制地形码'
    copy.onclick=()=>copyText(data.generation.code,()=>{copy.textContent='已复制地形码'})
  }
  const viewer=mount(data,pending=>{
    changed?.(pending)
    if(capture||data.generation)return
    invoke('visible_scene',{scene:visibleScene(data,pending)}).catch(error=>viewer.notify('Agent 暂时无法读取场景 · '+error))
  },saved)
  const shoot=el('shoot'),back=el('switchScene')
  el('copy').before(shoot)
  el('scene').after(back)
  shoot.hidden=back.hidden=false
  back.onclick=()=>desk.select(null)
  const save=async()=>{
    shoot.disabled=true
    try{
      const frame=await viewer.frame()
      const point=viewer.context()
      const image=stamp(frame,point)
      const done=await invoke('save_frame',{image,point,error:''})
      if(done)viewer.notify('已保存定位截图')
    }catch(error){
      if(capture)await problem(error)
      else viewer.notify(String(error))
    }finally{shoot.disabled=false}
  }
  shoot.onclick=save
  if(capture)return save()
  return viewer
}
async function openScene(item){
  message('正在打开 '+item.title,true)
  await desk.newTab(item.scene)
}
function search(){
  const query=el('search').value.trim().toLowerCase()
  const matches=items.filter(o=>(o.title+' '+o.scene).toLowerCase().includes(query))
  el('amount').textContent=matches.length+' 个场景'
  const list=el('matches')
  list.replaceChildren()
  if(!matches.length)list.textContent='没有匹配的本地场景'
  for(const item of matches){
    const row=document.createElement('button')
    const title=document.createElement('span'),code=document.createElement('small'),arrow=document.createElement('b')
    title.textContent=item.title
    code.textContent=item.scene
    title.append(code)
    arrow.textContent='↗'
    row.append(title,arrow)
    row.onclick=()=>openScene(item).catch(problem)
    list.append(row)
  }
  list.scrollTop=0
}
async function browse(choose){
  const data=await invoke('library',{choose})
  message('')
  if(!data)return
  await invoke('visible_scene',{scene:null}).catch(error=>message('Agent 暂时无法读取 MOD · '+error))
  items=data.scenes.filter(o=>o.file)
  el('module').textContent=data.title
  el('picker').hidden=false
  el('chooseMod').textContent='更换 MOD'
  el('guide').textContent='选择场景即可查看'
  el('search').value=''
  search()
  el('search').focus()
}
let navigation=0
const desk=workbench(show,browse,problem,()=>{navigation++})
function generator(){
  const form=el('generator'),area=el('mapPrompt'),status=el('generationStatus')
  let generating=false
  for(const button of el('generationExamples').querySelectorAll('button')){
    button.onclick=()=>{area.value=button.textContent;area.focus()}
  }
  area.onkeydown=event=>{
    if(event.key==='Enter'&&(event.ctrlKey||event.metaKey)&&!event.isComposing){
      event.preventDefault()
      form.requestSubmit()
    }
  }
  form.onsubmit=async event=>{
    event.preventDefault()
    if(generating)return
    const prompt=area.value.trim()
    if(!prompt){area.focus();return}
    const token=++navigation
    generating=true
    form.setAttribute('aria-busy','true')
    status.classList.remove('error')
    status.textContent='正在生成地形…'
    for(const control of form.querySelectorAll('button,textarea'))control.disabled=true
    try{
      const bytes=await invoke('generate_map',{prompt})
      if(token!==navigation)return
      await desk.preview(decode(bytes))
      if(token!==navigation)return
      status.textContent='预览已生成，可修改描述后再次生成。'
    }catch(error){
      if(token!==navigation)return
      status.classList.add('error')
      status.textContent=String(error)
    }finally{
      if(token!==navigation)status.textContent=''
      generating=false
      form.removeAttribute('aria-busy')
      for(const control of form.querySelectorAll('button,textarea'))control.disabled=false
    }
  }
  el('openGenerator').onclick=async()=>{
    await desk.select(null)
    area.focus()
  }
}
async function start(){
  message('正在载入场景',true)
  el('chooseMod').onclick=()=>browse(true).catch(problem)
  el('chooseGame').onclick=async()=>{
    try{if(await invoke('base_folder'))el('chooseGame').textContent='已关联本体'}
    catch(error){problem(error)}
  }
  el('search').oninput=search
  el('search').onkeydown=e=>{
    if(e.key==='Enter'&&!e.isComposing)el('matches').querySelector('button')?.click()
  }
  capture=await invoke('capturing')
  if(!capture){
    generator()
    const text=await invoke('agent_info')
    bindPrompt(el('copyPrompt'),text,copyText)
    bindPrompt(el('copy'),text,copyText)
  }
  const bytes=await invoke('initial_data')
  if(bytes.byteLength)return show(decode(bytes))
  contours()
  await desk.start()
}
start().catch(problem)
