/*
 * [INPUT]: 内置提示词、桌面按钮及当前显示的原场景或预览方案
 * [OUTPUT]: 一致的提示词复制行为、current 的场景记录、自然层估算与统计
 * [POS]: 复制内容与场景查询分开，不传递镜头、选点或模型贴图
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
export function visibleScene(data,pending){
  const rows=pending?data.proposed:data.original
  const counts={}
  for(const row of rows)counts[row.kind]=(counts[row.kind]||0)+1
  return {
    tab_id:data.tab?.id,version:data.tab?.version,draft:data.tab?.name,
    scene:data.name,title:data.title,revision:data.revision,pending,
    count:rows.length,counts,nav_faces:data.faces.length,surface:data.surface,nature:data.nature?.summary,
    request:pending?data.request:null,
    objects:rows.map(row=>({...row,original_id:pending?data.originalIds[row.id]:row.id})),
  }
}

export function bindPrompt(button,text,copy){
  const label=button.querySelector('span')
  const initial=label.textContent
  let timer
  button.title='复制通用调用说明和程序路径，不含 MOD 路径和场景数据'
  button.onclick=()=>copy(text,()=>{
    clearTimeout(timer)
    button.classList.add('done')
    label.textContent='已复制提示词'
    timer=setTimeout(()=>{
      button.classList.remove('done')
      label.textContent=initial
    },2000)
  })
}
