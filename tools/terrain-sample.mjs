/*
 * [INPUT]: Viewer terrain grid with encoded cell diagonals and coastline points.
 * [OUTPUT]: Height sampler matching viewer/ground.js triangles and inward coastline points.
 * [POS]: Shared geometry for the two read-only Constantinople previews.
 * [PROTOCOL]: Update this header and check tools/AGENTS.md when changing this file.
 */
export function terrainSampler({w,h,step,z,split}){
  const diagonal=Buffer.from(split,'base64')
  return (x,y)=>{
    const gx=Math.max(0,Math.min(w-1,x/step)),gy=Math.max(0,Math.min(h-1,y/step))
    const a=Math.min(Math.floor(gx),w-2),b=Math.min(Math.floor(gy),h-2),u=gx-a,v=gy-b
    const i=b*w+a,[za,zb,zc,zd]=[z[i],z[i+1],z[i+w],z[i+w+1]]
    if(diagonal[i])return u>=v?za+u*(zb-za)+v*(zd-zb):za+v*(zc-za)+u*(zd-zc)
    return u+v<=1?za+u*(zb-za)+v*(zc-za):zd+(1-u)*(zc-zd)+(1-v)*(zb-zd)
  }
}

export function insetCoast(points,[cx,cy],distance){
  return points.map(([x,y])=>{
    const length=Math.hypot(cx-x,cy-y)
    return [x+(cx-x)*distance/length,y+(cy-y)*distance/length]
  })
}
