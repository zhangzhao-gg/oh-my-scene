/*
 * [INPUT]: Repository Three.js primitives and the shared offline viewer.
 * [OUTPUT]: A deterministic circa-1150 schematic with supported sea walls clear of complete house footprints, snapshot and HTML.
 * [POS]: Standalone concept-map generator; no game assets or MOD writes.
 * [PROTOCOL]: Update this header and check AGENTS.md when changing this file.
 */
import * as T from 'three'
import {mergeGeometries} from 'three/addons/utils/BufferGeometryUtils.js'
import {buildSync} from 'esbuild'
import {deflateSync} from 'node:zlib'
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs'
import {dirname,join,resolve} from 'node:path'
import {fileURLToPath} from 'node:url'
import {terrainSampler,insetCoast} from './terrain-sample.mjs'

const root=resolve(dirname(fileURLToPath(import.meta.url)),'..')
const out=resolve(root,process.argv[2]||'.local/constantinople')
mkdirSync(out,{recursive:true})
const models={},textures={},objects=[],landmarks=[]
const palette={stone:'#d8c5a0',white:'#eee2cb',roof:'#a6553e',dome:'#687e70',gold:'#c5a164',road:'#c2ae87',dark:'#645d4f',garden:'#6c8554',water:'#477e8a',sand:'#b7ab83'}
function crc32(buf){let c=0xffffffff;for(const byte of buf){c^=byte;for(let i=0;i<8;i++)c=c&1?(c>>>1)^0xedb88320:c>>>1}return (c^0xffffffff)>>>0}
function chunk(type,data){const name=Buffer.from(type),length=Buffer.alloc(4),crc=Buffer.alloc(4);length.writeUInt32BE(data.length);crc.writeUInt32BE(crc32(Buffer.concat([name,data])));return Buffer.concat([length,name,data,crc])}
for(const [key,hex] of Object.entries(palette)){
  const header=Buffer.alloc(13);header.writeUInt32BE(1,0);header.writeUInt32BE(1,4);header[8]=8;header[9]=6
  const rgb=hex.slice(1).match(/../g).map(v=>parseInt(v,16))
  textures[key]=Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),chunk('IHDR',header),chunk('IDAT',deflateSync(Buffer.from([0,...rgb,255]))),chunk('IEND',Buffer.alloc(0))]).toString('base64')
}
function pointIn(x,y,polygon){let inside=false;for(let i=0,j=polygon.length-1;i<polygon.length;j=i++){const a=polygon[i],b=polygon[j];if((a[1]>y)!==(b[1]>y)&&x<(b[0]-a[0])*(y-a[1])/(b[1]-a[1])+a[0])inside=!inside}return inside}
const city=[[190,130],[330,95],[470,115],[560,145],[650,220],[710,325],[690,405],[640,450],[550,480],[440,525],[320,565],[180,585],[130,530]]
const peninsula=[[0,130],...city,[0,530]]
const north=[[0,680],[220,680],[420,625],[580,555],[720,480],[760,450],[775,800],[0,800]]
const asia=[[880,0],[1000,0],[1000,800],[890,800],[830,700],[850,580],[830,470],[830,350],[840,200]]
const isLand=(x,y)=>[peninsula,north,asia].some(p=>pointIn(x,y,p))
function elevation(x,y){
  if(!isLand(x,y))return -7
  const hills=[[555,345,13],[460,340,18],[365,390,20],[265,445,24],[210,325,17],[250,225,16],[415,205,11]]
  return 3+hills.reduce((sum,[a,b,h])=>sum+h*Math.exp(-((x-a)**2+(y-b)**2)/8500),0)
}
const w=101,h=81,z=[],weights=[]
for(let y=0;y<h;y++)for(let x=0;x<w;x++){z.push(elevation(x*10,y*10));weights.push(isLand(x*10,y*10)?255:0)}
const ground={w,h,step:10,z,split:Buffer.alloc(w*h).toString('base64'),layers:[{name:'turf',scale:4,map:null,weights:Buffer.from(weights).toString('base64')},{name:'pebbles',scale:4,map:null,weights:Buffer.from(weights.map(v=>255-v)).toString('base64')}],river:{plane:0,diffuse:null,bump:null,muddy:false}}
const displayedHeight=terrainSampler(ground)
function model(name,build){
  const groups=new Map()
  const add=(geometry,color='stone',x=0,y=0,z=0,rz=0)=>{
    geometry.rotateZ(rz).translate(x,y,z)
    if(geometry.index)geometry=geometry.toNonIndexed()
    if(!geometry.attributes.uv)geometry.setAttribute('uv',new T.Float32BufferAttribute(new Float32Array(geometry.attributes.position.count*2),2))
    if(!geometry.attributes.normal)geometry.computeVertexNormals()
    if(!groups.has(color))groups.set(color,[])
    groups.get(color).push(geometry)
  }
  const box=(x,y,z,w,d,h,color='stone',angle=0)=>add(new T.BoxGeometry(w,d,h),color,x,y,z+h/2,angle)
  const cylinder=(x,y,z,r,h,color='stone',top=r,segments=12)=>add(new T.CylinderGeometry(top,r,h,segments).rotateX(Math.PI/2),color,x,y,z+h/2)
  const dome=(x,y,z,r,color='dome',height=r)=>add(new T.SphereGeometry(r,20,10,0,Math.PI*2,0,Math.PI/2).rotateX(Math.PI/2).scale(1,1,height/r),color,x,y,z)
  const roof=(x,y,z,w,d,h,color='roof')=>add(new T.CylinderGeometry(0,1,1,4).rotateY(Math.PI/4).rotateX(Math.PI/2).scale(w/Math.SQRT2,d/Math.SQRT2,h),color,x,y,z+h/2)
  const arch=(x,y,z,w,h,d=2,color='stone')=>{
    box(x-w*.43,y,z,w*.14,d,h*.7,color);box(x+w*.43,y,z,w*.14,d,h*.7,color)
    const s=new T.Shape(),r=w*.36,base=h*.65
    s.moveTo(-w/2,base);s.lineTo(-w/2,h);s.lineTo(w/2,h);s.lineTo(w/2,base);s.lineTo(r,base)
    for(let j=0;j<=12;j++){const a=j*Math.PI/12;s.lineTo(r*Math.cos(a),base+r*Math.sin(a))}s.lineTo(-w/2,base)
    add(new T.ExtrudeGeometry(s,{depth:d,bevelEnabled:false}).rotateX(Math.PI/2),color,x,y+d/2,z)
  }
  build({add,box,cylinder,dome,roof,arch})
  models[name]=Array.from(groups,([color,geometries])=>{
    const g=mergeGeometries(geometries);const part={p:Array.from(g.attributes.position.array),n:Array.from(g.attributes.normal.array),uv:Array.from(g.attributes.uv.array),i:null,map:color,cut:0};g.dispose();geometries.forEach(v=>v.dispose());return part
  })
}
function object(name,mesh,x=0,y=0,z=0,scale=[1,1,1],angle=0){
  const c=Math.cos(angle),s=Math.sin(angle)
  objects.push({id:objects.length,kind:'prop',name,mesh,position:[x,y,z],rotation:[c,s,0,-s,c,0,0,0,1],scale,number:0,menu:0,body:'',hidden:false,placeholder:false,binding:null,conflict:false})
}
function landmark(name,x,y,build,category='地标'){
  const id=landmarks.length+1,key='landmark_'+id,z=elevation(x,y)
  model(key,build);object(String(id).padStart(2,'0')+' '+name,key,x,y,z)
  landmarks.push({id,name,x,y,category})
}
function pathModel(name,points,width,color='road',height=.45){
  model(name,({box})=>{for(let i=1;i<points.length;i++){const [a,b]=[points[i-1],points[i]],x=(a[0]+b[0])/2,y=(a[1]+b[1])/2;box(x,y,elevation(x,y)+.3,Math.hypot(b[0]-a[0],b[1]-a[1])+1,width,height,color,Math.atan2(b[1]-a[1],b[0]-a[0]))}})
  object(name,name)
}
const mese=[[180,165],[280,235],[350,245],[425,270],[530,280],[605,294],[627,302]]
pathModel('梅塞大道',mese,6)
pathModel('通往圣使徒教堂的大道',[[350,245],[335,325],[330,420],[280,465],[150,525]],5)
pathModel('北部城区道路',[[330,420],[430,445],[550,450],[640,420],[642,355]],4)
pathModel('南部城区道路',[[260,155],[350,180],[440,195],[520,205],[605,265]],4)

landmark('圣索菲亚大教堂',635,322,({box,cylinder,dome})=>{
  box(0,0,0,37,48,3,'white');box(0,0,3,29,38,13,'white');box(0,0,16,23,23,8,'stone')
  cylinder(0,0,24,11.5,3,'stone');dome(0,0,27,12,'gold',8)
  for(const y of [-17,17]){cylinder(0,y,12,10,3,'white');dome(0,y,15,10,'dome',6)}
  for(const x of [-17,17])for(const y of [-18,0,18])box(x,y,0,5,8,18,'stone')
},'宗教')
landmark('君士坦丁堡竞技场 / 大赛车场',594,257,({add,box,cylinder})=>{
  box(0,0,0,38,92,1,'road')
  for(let i=0;i<4;i++){
    box(-21-i,0,i*1.5,3,78,1.5,'white');box(21+i,0,i*1.5,3,78,1.5,'white')
    const ring=new T.TorusGeometry(21+i,1.2,4,28,Math.PI).rotateZ(Math.PI).scale(1,1,1.3)
    add(ring,'stone',0,-39,i*1.5+1)
  }
  box(0,41,0,47,8,8,'stone');for(let i=-3;i<=3;i++)box(i*6,41,8,4,8,3,'roof')
  box(0,-1,1,3.5,62,1.2,'garden')
  for(const y of [-21,15]){box(0,y,1,4,4,2,'white');cylinder(0,y,3,1.8,11,'stone',.7,4);cylinder(0,y,14,.8,2,'gold',0,4)}
  cylinder(0,-2,2,.9,6,'dome',.4,6)
},'公共设施')
landmark('大皇宫建筑群',654,248,({box,cylinder,dome,roof})=>{
  box(0,0,0,54,68,2,'white');box(0,0,2,28,36,.5,'garden')
  for(const x of [-23,23]){box(x,0,2,8,62,10);roof(x,0,12,9,63,4)}
  for(const y of [-28,28]){box(0,y,2,48,8,9);roof(0,y,11,48,10,4)}
  box(0,15,3,21,16,13,'white');dome(0,15,16,10,'gold',6)
  for(const x of [-18,0,18]){box(x,-41,0,15,16,11,'white');roof(x,-41,11,16,17,5)}
  for(const x of [-23,23])for(const y of [-28,28]){cylinder(x,y,1,4,15);dome(x,y,16,4,'dome',3)}
},'宫殿')
landmark('圣伊琳娜教堂',641,373,({box,dome,roof})=>{box(0,0,0,20,30,10,'white');roof(0,0,10,22,32,5);box(0,1,11,13,13,5);dome(0,1,16,7,'dome',5)},'宗教')
landmark('奥古斯塔广场与查士丁尼柱',620,298,({box,cylinder})=>{box(0,0,0,24,18,.6,'white');cylinder(0,0,.6,3,2);cylinder(0,0,2.6,1,15,'stone');cylinder(0,0,17.6,2,1,'gold')},'广场')
landmark('君士坦丁广场',530,280,({cylinder,box})=>{cylinder(0,0,0,20,.8,'road',20,32);for(let i=0;i<16;i++){const a=i*Math.PI/8;cylinder(Math.cos(a)*18,Math.sin(a)*18,1,.8,6)}cylinder(0,0,1,4,2);cylinder(0,0,3,1.7,17,'dark');box(0,0,20,3,3,3,'gold')},'广场')
landmark('狄奥多西广场',425,270,({box,cylinder,arch})=>{box(0,0,0,30,25,.7,'white');arch(0,-11,.7,20,12,3);cylinder(0,2,1,3,2);cylinder(0,2,3,1.3,15)},'广场')
landmark('圣使徒教堂',330,420,({box,cylinder,dome})=>{box(0,0,0,38,38,2,'white');box(0,0,2,15,37,11);box(0,0,2,37,15,11);for(const [x,y] of [[0,0],[-12,0],[12,0],[0,-12],[0,12]]){cylinder(x,y,13,5.5,3);dome(x,y,16,6,'dome',5)}},'宗教')
landmark('瓦伦斯引水桥',348,360,({arch,box})=>{for(let i=-7;i<=7;i++){arch(i*9,0,0,9,15,3);arch(i*9,0,15,9,12,3)}box(0,0,27,140,4,1.5)},'供水')
landmark('潘托克拉托尔修道院',405,453,({box,dome})=>{box(0,0,0,38,30,2,'white');for(const x of [-10,10]){box(x,0,2,16,25,10);dome(x,0,12,6,'dome',5)}box(0,-19,0,40,8,7);box(0,19,0,40,8,7)},'宗教')
landmark('布拉赫奈宫与教堂',164,527,({box,dome,roof,cylinder})=>{box(0,0,0,42,26,10);roof(0,0,10,44,28,6);for(const x of [-20,20])cylinder(x,0,0,5,18);box(25,8,0,12,18,9,'white');dome(25,8,9,6)},'宫殿')
landmark('斯图狄奥斯修道院',263,162,({box,roof})=>{box(0,0,0,27,34,1,'white');box(0,8,1,22,17,8);roof(0,8,9,24,19,5);for(const x of [-12,12])box(x,-8,1,3,20,6)},'宗教')
landmark('地下水宫入口与地下蓄水池示意',610,332,({box,cylinder})=>{box(0,0,0,13,16,1,'dark');for(let x=-4;x<=4;x+=4)for(let y=-6;y<=6;y+=4)cylinder(x,y,1,.5,4,'white');box(0,0,5,14,17,1)},'供水')
for(const [name,x,y,w,d] of [['埃提乌斯露天蓄水池',214,437,33,22],['阿斯帕尔露天蓄水池',263,490,29,25],['莫基奥斯露天蓄水池',241,276,34,28]]){
  landmark(name,x,y,({box})=>{box(0,0,0,w,d,1,'water');for(const xx of [-w/2,w/2])box(xx,0,0,2,d+2,5);for(const yy of [-d/2,d/2])box(0,yy,0,w+2,2,5)},'供水')
}
landmark('宙克西普斯浴场',566,310,({box,dome})=>{box(0,0,0,20,23,7,'white');for(const x of [-5,5])for(const y of [-6,6])dome(x,y,7,5,'roof',3)},'公共设施')
landmark('金门',183,169,({box,arch})=>{arch(0,0,0,10,13,8,'white');for(const x of [-12,12])box(x,0,0,11,11,18,'white');box(0,0,13,16,8,3,'gold')},'城防')

function walls(name,points,height,width,towerEvery=20,sample=elevation){
  model(name,({box})=>{
    let run=0
    for(let i=1;i<points.length;i++){
      const a=points[i-1],b=points[i],length=Math.hypot(b[0]-a[0],b[1]-a[1]),angle=Math.atan2(b[1]-a[1],b[0]-a[0]),n=Math.ceil(length/8)
      for(let j=0;j<n;j++){
        const t=(j+.5)/n,x=T.MathUtils.lerp(a[0],b[0],t),y=T.MathUtils.lerp(a[1],b[1],t),z=sample(x,y)
        box(x,y,z,length/n+.3,width,height,'stone',angle)
        box(x,y,z+height,width*1.2,width*1.2,1,'white',angle)
      }
      for(let d=run;d<length;d+=towerEvery){const t=d/length,x=T.MathUtils.lerp(a[0],b[0],t),y=T.MathUtils.lerp(a[1],b[1],t);box(x,y,sample(x,y),width*2.2,width*2.2,height+4,'white',angle)}
      run=(run+length)%towerEvery
    }
  });object(name,name)
}
const wallLine=[[183,169],[156,241],[143,320],[136,398],[146,470],[164,527],[177,565]]
walls('狄奥多西陆墙 · 主墙与塔楼',wallLine,13,3.8,19)
walls('狄奥多西陆墙 · 外墙',wallLine.map(([x,y])=>[x-10,y]),8,2.5,24)
pathModel('城外壕沟',wallLine.map(([x,y])=>[x-22,y]),7,'water',.2)
landmarks.push({id:landmarks.length+1,name:'狄奥多西双重城墙、塔楼与壕沟',x:140,y:355,category:'城防'})
const seaWallWidth=1.7,seaWallPaths=[
  ['南侧与博斯普鲁斯海墙',insetCoast(city.slice(0,9),[410,330],16)],
  ['金角湾海墙',insetCoast(city.slice(8).concat([city[0]]).slice(0,5),[410,330],16)]
]
for(const [name,path] of seaWallPaths)walls(name,path,5,seaWallWidth,28,displayedHeight)
const seaWallRadius=seaWallWidth*1.1*Math.SQRT2

for(const [name,x,y] of [['狄奥多西港',365,117],['朱利安 / 索菲亚港',510,139],['尼奥里翁港',594,464],['普罗斯福里翁港',650,435]]){
  landmark(name,x,y,({box})=>{const sign=y>400?1:-1;for(const offset of [-13,0,13])box(offset,sign*7,0,3,24,1.2,'dark');box(0,0,0,32,4,1.5);for(const xx of [-10,10]){box(xx,-sign*5,0,7,6,5);box(xx,-sign*5,5,8,7,2,'roof')}},'港口')
}
pathModel('金角湾封锁铁链 · 示意',[[679,424],[708,454],[740,485]],.8,'dark',.3)
landmarks.push({id:landmarks.length+1,name:'金角湾封锁铁链',x:710,y:455,category:'城防'})
landmarks.push({id:landmarks.length+1,name:'加拉塔 / 佩拉居民区',x:686,y:565,category:'城区'})

for(let variant=0;variant<6;variant++)model('house_'+variant,({box,roof})=>{const w=4+variant%3,d=5+variant%2,h=3+variant%4;box(0,0,0,w,d,h,variant%2?'white':'stone');roof(0,0,h,w+.6,d+.6,2.5,'roof')})
const houseRadii=Array.from({length:6},(_,v)=>{
  let x=0,y=0
  for(const part of models['house_'+v])for(let i=0;i<part.p.length;i+=3){x=Math.max(x,Math.abs(part.p[i]));y=Math.max(y,Math.abs(part.p[i+1]))}
  return Math.hypot(x,y)
})
model('cypress',({cylinder})=>{cylinder(0,0,0,.35,3,'dark');cylinder(0,0,2,1.5,7,'garden',0,8)})
model('boat',({add,box,cylinder})=>{add(new T.SphereGeometry(1,8,5,0,Math.PI*2,0,Math.PI/2).rotateX(-Math.PI/2).scale(2,5,1),'dark',0,0,.2);cylinder(0,0,.2,.15,5,'dark');box(1,0,3,.2,3,2,'white')})
let state=1150
const random=()=>{state=(Math.imul(state,1664525)+1013904223)>>>0;return state/4294967296}
function lineDistance(x,y,points){let best=Infinity;for(let i=1;i<points.length;i++){const [a,b]=[points[i-1],points[i]],dx=b[0]-a[0],dy=b[1]-a[1],t=T.MathUtils.clamp(((x-a[0])*dx+(y-a[1])*dy)/(dx*dx+dy*dy),0,1);best=Math.min(best,Math.hypot(x-a[0]-t*dx,y-a[1]-t*dy))}return best}
let houses=0
for(let attempt=0;attempt<30000&&houses<1450;attempt++){
  const x=170+random()*520,y=135+random()*405
  if(!pointIn(x,y,city)||elevation(x,y)<3||landmarks.some(p=>Math.hypot(x-p.x,y-p.y)<(p.name.includes('竞技场')?48:p.name.includes('皇宫')?48:25))||lineDistance(x,y,mese)<9||lineDistance(x,y,wallLine)<16)continue
  if(lineDistance(x,y,[[350,245],[330,420],[150,525]])<7)continue
  const v=Math.floor(random()*6)
  if(seaWallPaths.some(([,path])=>lineDistance(x,y,path)<=houseRadii[v]+seaWallRadius))continue
  object('城区住宅 '+(houses+1),'house_'+v,x,y,elevation(x,y),[1,1,1],(random()-.5)*.8);houses++
}
for(let i=0;i<130;i++){const x=610+random()*115,y=540+random()*60;if(isLand(x,y))object('佩拉居民住宅','house_'+i%6,x,y,elevation(x,y),[1,1,1],random()*.7)}
for(let i=0;i<220;i++){const x=190+random()*420,y=155+random()*370;if(pointIn(x,y,city)&&!landmarks.some(p=>Math.hypot(x-p.x,y-p.y)<25))object('庭园柏树','cypress',x,y,elevation(x,y),[1,1,1])}
for(let i=0;i<35;i++){const x=300+random()*480,y=random()>.5?65+random()*45:480+random()*60;if(!isLand(x,y))object('商船','boat',x,y,.3,[1,1,1],random()*6)}
const data={name:'scn_constantinople_1150_schematic',title:'君士坦丁堡 · 约 1150 年城市示意',revision:'procedural-constantinople-1150-v1',original:objects,proposed:null,request:null,insertedBy:null,removed:null,added:null,originalIds:null,alternate:{},nature:null,spatial:null,ground,focus:null,vertices:[],faces:[],bodies:{},models,textures,interior:'none',indoors:false,missing:[],mapOnly:false,surface:{available:true,extent:[1000,800],grid:[w,h],step:10,water_plane_z:0,water_source:'schematic',layers:['turf','pebbles']},review:null,floraSource:null,floraIssue:null}
writeFileSync(join(out,'snapshot.json'),JSON.stringify(data))
writeFileSync(join(out,'landmarks.json'),JSON.stringify({period:'circa 1150 CE',schematic:true,landmarks,city,peninsula,north,asia,mese,wallLine,houseCount:houses},null,2))
const script=buildSync({absWorkingDir:root,entryPoints:['viewer/main.js'],bundle:true,format:'iife',minify:true,target:'es2020',write:false}).outputFiles[0].text
const read=p=>readFileSync(join(root,p),'utf8')
let html=read('viewer/index.html')
  .replace('/*STYLE*/',()=>read('viewer/style.css'))
  .replace('/*LICENSE*/',()=>read('node_modules/three/LICENSE'))
  .replace('/*SCRIPT*/',()=>script)
  .replace('/*PROMPT*/',()=>JSON.stringify('本文件为约1150年的君士坦丁堡程序化示意，不是可写入游戏的MOD。'))
  .replace('/*DATA*/',()=>JSON.stringify(data).replaceAll('<','\\u003c'))
const legend=`<style>#cityKey{position:fixed;z-index:3;top:74px;right:18px;width:260px;max-height:calc(100vh - 165px);overflow:auto;background:#151c21ed;border:1px solid #c7ae7855;border-radius:10px;padding:16px 18px;color:#eadcc5;font:12px/1.7 system-ui}#cityKey summary{cursor:pointer;font-weight:700;font-size:15px;color:#efc780}#cityKey p{color:#b9c5c9;margin:8px 0}#cityKey ol{padding-left:24px;margin:8px 0}#cityKey small{color:#b9c5c9}#cityKey li{padding:1px 0}@media(max-width:800px){#cityKey{width:210px}}</style><details id="cityKey" open><summary>君士坦丁堡 · 约 1150</summary><p>北 ↑　东 →<br>金角湾在北，博斯普鲁斯海峡在东，马尔马拉海在南。</p><ol>${landmarks.map(p=>`<li>${p.name}</li>`).join('')}</ol><small>历史布局概念图。地形、建筑轮廓与位置均为近似；地标适当放大。竞技场与大赛车场为同一设施。无奥斯曼时期尖塔和现代跨湾桥梁。点击模型可查看名称。</small></details>`
html=html.replace('</body>',()=>legend+'</body>')
writeFileSync(join(out,'constantinople.html'),html)
writeFileSync(join(out,'README.md'),`# 君士坦丁堡城市概念图\n\n时代基准约为公元1150年。地理、建筑位置与体量是程序化示意，不是测绘或考古复原。\n\n打开 constantinople.html 可旋转、缩放、俯视和点选建筑。snapshot.json 可通过 oh-my-scene 的桌面快照入口预览。landmarks.json 记录示意坐标和地标。\n\n包含金角湾、博斯普鲁斯海峡、马尔马拉海、狄奥多西陆墙、海墙、金门、圣索菲亚、圣伊琳娜、大竞技场/大赛车场、大皇宫、圣使徒、潘托克拉托尔、瓦伦斯引水桥、广场、蓄水池、港口、佩拉、住宅、花园和商船。\n\n所有几何由 primitives 生成，不使用游戏或外部美术资源。不包含战团 SCO、寻路、脚本和可验收的碰撞体，不自动写入 MOD。\n`)
if(!landmarks.some(p=>p.name.includes('圣索菲亚'))||houses<1000)throw new Error('Missing required city content')
console.log(JSON.stringify({out,landmarks:landmarks.length,houses,objects:objects.length,models:Object.keys(models).length,vertices:Object.values(models).flat().reduce((n,g)=>n+g.p.length/3,0)}))
