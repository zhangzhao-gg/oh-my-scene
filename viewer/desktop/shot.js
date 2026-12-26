/*
 * [INPUT]: 当前三维帧、标签版本、场景版本、选择原点、视角和操作来源
 * [OUTPUT]: 带定位标记与简要场景信息的本地 PNG，仅预览的地面或水面只标 XY
 * [POS]: 仅在用户截图或 Agent 明确请求出图时调用
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
const xyz=point=>point.map(n=>n.toFixed(3)).join('  /  ')
function caption({selection:o,source,camera}){
  if(!o)return '镜头  '+xyz(camera.eye)
  if(o.preview_only)return '选点 XY  '+xyz(o.xy)
  const original=o.original_id
  const id=o.id!=null?'#'+o.id+(original===null?'  新增':original!==o.id?'  原 #'+original:''):''
  const op=source?'  ops['+source.op_index+']'+(source.point_index!=null?' / '+(source.point_index+1):''):''
  const label=o.id!=null&&!o.hit?'原点 XYZ  ':'选点 XYZ  '
  return [o.name||o.kind,id+op,label+xyz(o.hit||o.position)].filter(Boolean).join('    ')
}
export function stamp({output,mark},info){
  const {camera}=info
  const width=Math.min(1600,Math.max(940,output.width/devicePixelRatio))
  const scale=output.width/width, height=output.height/scale
  const image=document.createElement('canvas')
  image.width=output.width
  image.height=output.height+Math.ceil(68*scale)
  const ctx=image.getContext('2d')
  ctx.drawImage(output,0,0)
  const accent='#ffc176'
  ctx.save()
  ctx.scale(scale,scale)
  if(mark&&Math.abs(mark.z)<=1){
    const x=(mark.x+1)*width/2,y=(1-mark.y)*height/2
    for(const [color,r] of [['#14191d',5],[accent,2.4]]){
      ctx.strokeStyle=color
      ctx.lineWidth=r
      ctx.beginPath()
      ctx.arc(x,y,10,0,Math.PI*2)
      ctx.stroke()
    }
    ctx.fillStyle=accent
    ctx.beginPath()
    ctx.arc(x,y,3,0,Math.PI*2)
    ctx.fill()
  }
  ctx.restore()
  ctx.translate(0,output.height)
  ctx.scale(scale,scale)
  const tag=[info.title,info.pending?'草稿'+(info.version?' v'+info.version:''):'原场景',info.scene,info.revision.slice(0,12)]
  if(info.preview_only)tag.push('地形仅供预览')
  ctx.fillStyle='rgba(14,18,22,.92)'
  ctx.fillRect(0,0,width,69)
  ctx.font='600 14px -apple-system,system-ui,sans-serif'
  ctx.fillStyle=accent
  ctx.fillText(tag.join('   ·   '),20,25,width-210)
  ctx.textAlign='right'
  ctx.fillText('oh-my-scene',width-20,25)
  ctx.textAlign='left'
  ctx.font='13px ui-monospace,Menlo,monospace'
  ctx.fillStyle='#f5f6f6'
  ctx.fillText(caption(info),20,50,width-315)
  ctx.fillStyle='#b9c4cb'
  ctx.textAlign='right'
  ctx.fillText('方向  '+xyz(camera.direction),width-20,50,260)
  return image.toDataURL('image/png')
}
