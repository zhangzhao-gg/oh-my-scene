/*
 * [INPUT]: 桌面真实启动与标签脚本、隔离 DOM 和可控异步 Tauri 响应
 * [OUTPUT]: 地形生成与取消进度、后续场景导航、预览隔离和显式窗口唤醒回归
 * [POS]: Node 无窗口桌面流程测试，不读取本机 MOD
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {runInNewContext} from 'node:vm'

const script=name=>readFileSync(new URL('../viewer/desktop/'+name,import.meta.url),'utf8').replace(/^import .*$/gm,'').replace('export function workbench','function workbench')
const deferred=()=>{let resolve,reject;const promise=new Promise((done,fail)=>{resolve=done;reject=fail});return {promise,resolve,reject}}
const settle=()=>new Promise(resolve=>setImmediate(resolve))
function desktop(){
  function element(){
    return {children:[],value:'',textContent:'',classList:{add(){},remove(){},toggle(){}},
      append(...nodes){this.children.push(...nodes)},replaceChildren(...nodes){this.children=nodes},
      setAttribute(){},removeAttribute(){},focus(){},before(){},after(){},close(){},
      querySelector(){return null},querySelectorAll(){return []}}
  }
  const elements=new Map(),el=id=>{if(!elements.has(id))elements.set(id,element());return elements.get(id)}
  const generation=deferred(),load=deferred(),mounted=[],intervals=[]
  let active=null,sequence=0,raised=false,wakes=0,reads=0
  const tab={id:'tab-a',name:'Scene A',title:'Scene A',scene:'scn_a',module:'test',open:true,version:0}
  const encode=data=>new TextEncoder().encode(JSON.stringify(data))
  const invoke=async(command,args)=>{
    if(command==='capturing')return false
    if(command==='agent_info')return ''
    if(command==='initial_data')return new Uint8Array()
    if(command==='generate_map')return generation.promise
    if(command==='wake_up'){const pending=raised;raised=false;if(pending)wakes++;return pending}
    if(command==='workspace'){reads++;return {sequence,tabs:[tab],active}}
    if(command==='load_tab')return load.promise
    if(command==='library')return {title:'Test',scenes:[{title:tab.title,scene:tab.scene,file:true}]}
    if(command==='tab_action'){active=args.id===null?null:tab.id;sequence++;return {}}
    if(command==='visible_scene')return null
    throw new Error('Unexpected command '+command)
  }
  const context={el,TextDecoder,window:{__TAURI__:{core:{invoke}},addEventListener(){}},
    document:{createElement:element,createElementNS:element,body:{prepend(){},classList:{add(){}}}},
    localStorage:{getItem(){return null},setItem(){}},setInterval(run,delay){intervals.push({run,delay})},bindPrompt(){},copyText(){},visibleScene(){return {}},
    mount(data){mounted.push(data.title);return {save(){return {}},destroy(){},notify(){}}}}
  runInNewContext('(function(){'+script('tabs.js')+';this.workbench=workbench}).call(this)',context)
  runInNewContext('(function(){'+script('boot.js')+'}).call(this)',context)
  return {el,mounted,generation,load,encode,
    tick:()=>intervals.find(timer=>timer.delay===850).run(),
    open(){active=tab.id;sequence++;raised=true},
    changed(){active=tab.id;sequence++},
    wakeState:()=>({raised,wakes,reads}),async generate(){
    await settle()
    el('mapPrompt').value='plain'
    return {done:el('generator').onsubmit({preventDefault(){}})}
  }}
}

test('生成预览正常完成时显示地形',async()=>{
  const app=desktop(),{done}=await app.generate()
  app.generation.resolve(app.encode({title:'Generated',generation:{summary:'Plain',code:'0x0'}}))
  await done
  assert.deepEqual(app.mounted,['Generated'])
  assert.equal(app.el('generationStatus').textContent,'预览已生成，可修改描述后再次生成。')
})

test('当前生成请求失败时保留错误提示',async()=>{
  const app=desktop(),{done}=await app.generate()
  app.generation.reject(new Error('generation failure'))
  await done
  assert.deepEqual(app.mounted,[])
  assert.equal(app.el('generationStatus').textContent,'Error: generation failure')
})

test('独立预览期间暂停普通工作簿刷新，显式打开请求仍唤醒并加载目标标签',async()=>{
  const app=desktop(),{done}=await app.generate()
  app.generation.resolve(app.encode({title:'Generated',generation:{summary:'Plain',code:'0x0'}}))
  await done
  const before=app.wakeState().reads
  app.changed()
  await app.tick()
  assert.equal(app.wakeState().reads,before)
  assert.deepEqual(app.mounted,['Generated'])
  app.load.resolve(app.encode({title:'Scene A'}))
  app.open()
  await app.tick()
  assert.deepEqual(app.wakeState(),{raised:false,wakes:1,reads:before+1})
  assert.deepEqual(app.mounted,['Generated','Scene A'])
  await app.tick()
  assert.equal(app.wakeState().wakes,1)
  assert.deepEqual(app.mounted,['Generated','Scene A'])
})

for(const action of ['select','open'])for(const loaded of [false,true]){
  test(`地形生成晚于${action}场景时保留后续导航，场景已加载=${loaded}`,async()=>{
    const app=desktop(),{done}=await app.generate()
    const navigate=action==='select'
      ?app.el('tabs').children[0].children[0].onclick()
      :app.el('matches').children[0].onclick()
    await settle()
    if(loaded){app.load.resolve(app.encode({title:'Scene A'}));await navigate}
    app.generation.resolve(app.encode({title:'Generated',generation:{summary:'Plain',code:'0x0'}}))
    await done
    if(!loaded){app.load.resolve(app.encode({title:'Scene A'}));await navigate}
    await settle()
    assert.deepEqual(app.mounted,['Scene A'])
    assert.equal(app.el('generationStatus').textContent,'')
  })
}

test('取消后的生成请求失败时清除进度且保留后续场景',async()=>{
  const app=desktop(),{done}=await app.generate()
  app.load.resolve(app.encode({title:'Scene A'}))
  await app.el('matches').children[0].onclick()
  app.generation.reject(new Error('late generation failure'))
  await done
  assert.deepEqual(app.mounted,['Scene A'])
  assert.equal(app.el('generationStatus').textContent,'')
})
