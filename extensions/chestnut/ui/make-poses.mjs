// Chestnut's 40 pixel animation frames. Run with Node.js 24. Writes poses.png beside this script.
import { writeFileSync } from 'node:fs'
import { crc32, deflateSync } from 'node:zlib'

// Top-left light, warm outlines and cool reflected light from the kerchief.
const color = {
  ink:'392023', line:'692e27', under:'812f25', rust:'b64828', red:'d65a2d', sun:'ee783a', tip:'ffa956',
  cream:'fff1cf', milk:'fff9e4', hazel:'d48a5b', tan:'ffca8e', rose:'ff9c78', lip:'ed7364',
  dark:'3e2325', bark:'573027', paw:'6f3a2d', shine:'8f4c39', pad:'d56b50',
  deep:'274031', leaf:'31715a', fern:'4b9e6e', lime:'a0d877', knot:'80c962',
  iris:'261822', glow:'a7573a', white:'fffdf2', star:'ffbf25', gold:'e67b19',
  key:'fff7dd', shade:'c6aa98', space:'80686b', base:'624747', ground:'49252358'
}

function save(path, width, height, pixels) {
  const int = n => { const b = Buffer.alloc(4); b.writeUInt32BE(n); return b }
  const chunk = (kind, bytes) => {
    const data = Buffer.concat([Buffer.from(kind), bytes])
    return Buffer.concat([int(bytes.length), data, int(crc32(data))])
  }
  const raw = Buffer.alloc((width*4+1)*height)
  for (let i=0; i<width*height; i++) {
    const hex = pixels[i]
    if (hex) raw.writeUInt32BE(parseInt(hex.length===6 ? hex+'ff' : hex,16), 1 + i*4 + Math.floor(i/width))
  }
  writeFileSync(path,Buffer.concat([
    Buffer.from('89504e470d0a1a0a','hex'),
    chunk('IHDR', Buffer.concat([int(width),int(height),Buffer.from([8,6,0,0,0])])),
    chunk('IDAT',deflateSync(raw,{level:9})), chunk('IEND',Buffer.alloc(0))
  ]))
}

let pixels, ox, oy
function put(c, x, y) {
  const xx=x+ox, yy=y+oy
  if (xx<0 || yy<0 || xx>=64 || yy>=64) throw new Error('Out of bounds '+[xx,yy,c])
  if (!(c in color)) throw new Error('Unknown color '+c)
  pixels[yy*64+xx]=color[c]
}
function rect(c, x,y,w=1,h=1) {
  for (let i=y;i<y+h;i++) for (let j=x;j<x+w;j++) put(c,j,i)
}
function oval(c,x,y,w,h) {
  for (let i=0;i<h;i++) for (let j=0;j<w;j++) {
    if (((2*i+1-h)/h)**2 + ((2*j+1-w)/w)**2<=1) put(c,x+j,y+i)
  }
}
// Filled contours use pixel centers. Right/bottom endpoints are exclusive.
function poly(c,...p) {
  const ys = p.filter((_,i)=>i%2)
  for (let y=Math.min(...ys);y<Math.max(...ys);y++) {
    const xs=[]
    for(let i=0,j=p.length-2; i<p.length; j=i,i+=2) {
      const y1=p[i+1], y2=p[j+1]
      if ((y1<=y)!==(y2<=y)) xs.push(p[i]+(y+.5-y1)*(p[j]-p[i])/(y2-y1))
    }
    xs.sort((a,b)=>a-b)
    for(let i=0;i<xs.length;i+=2) {
      const a=Math.round(xs[i]), b=Math.round(xs[i+1])
      rect(c,a,y,b-a)
    }
  }
}
// Draw a layer into its own bitmap and trace a one-pixel contour.
function layer(x,y,draw,stroke='ink') {
  const below=pixels
  pixels=Array(4096)
  ox+=x; oy+=y
  draw()
  ox-=x; oy-=y
  pixels.forEach((_,i)=>{
    for (const n of [-64,-1,1,64]) below[i+n]=color[stroke]
  })
  pixels.forEach((c,i)=>{ below[i]=c })
  pixels=below
}

function tail(flick,lift=0) {
  // Anchored at the haunch. Only the fluffy outer end bobs.
  layer(0,-lift,()=>{
    poly('under',4,43+flick, 11,38+flick, 21,36, 27,38, 32,55,
      26,58, 14,58+flick, 9,57+flick, 5,54+flick, 3,51+flick, 3,46+flick)
    poly('rust',4,43+flick,11,38+flick, 21,36, 26,38, 22,52,17,56+flick,
      10,56+flick, 6,54+flick, 3,50+flick, 3,46+flick)
    poly('red',4,43+flick,11,38+flick, 20,36, 22,43,10,49+flick,3,49+flick,3,46+flick)
    poly('sun',4,43+flick, 11,38+flick, 17,37, 16,42, 8,46+flick, 4,51+flick, 3,49+flick,3,46+flick)
    poly('tip',5,43+flick,10,39+flick,15,38,14,40,9,42+flick,5,46+flick)
    poly('red',7,55+flick, 11,49+flick, 18,45, 23,44, 23,49, 17,52, 13,57+flick)
    poly('sun',7,54+flick, 11,48+flick, 16,45, 22,43, 21,47, 14,51+flick,11,56+flick)
    poly('line',20,49,25,44,27,57,24,58,17,58,18,57)
    rect('tip',13,47+flick,2)
    rect('tip',15,46+flick,2)
    rect('red',16,54+flick,2,2)
  })
}

function torso(dy) {
  layer(0,dy,()=>{
    oval('under',19,29,31,28)
    oval('red',19,30,29,21)
    poly('sun',20,40,26,35,24,40,22,41,20,45)
    oval('bark',24,41,25,16)
    oval('paw',25,40,23,11)
    oval('dark',21,48,11,9)
    oval('bark',21,46,10,8)
    oval('paw',22,46,7,5)
    rect('shine',23,47,2)
    oval('dark',42,48,9,8)
    oval('bark',42,46,9,7)
  })
}
function foot(x,y) {
  layer(x,y,()=>{
    oval('dark',0,1,10,6)
    oval('bark',0,0,9,5)
    rect('paw',2,1,5,2)
    rect('shine',2,1,2)
    rect('ink',3,4,1,2); rect('ink',6,4,1,2)
  })
}
function scarf(x,y) {
  layer(x,y,()=>{
    poly('leaf',1,4, 0,1, 6,0, 14,3, 21,5, 22,7, 13,6, 10,5, 5,6)
    poly('lime',1,1,5,0,12,3,6,4,3,3)
    poly('fern',2,8,5,5,10,4,12,6,9,9,2,10)
    poly('lime',2,8,8,5,6,8)
  },'deep')
  layer(x+9,y+1,()=>{
    poly('leaf',0,0, 10,3, 23,1, 25,4, 19,10, 16,13, 11,10, 3,6)
    poly('fern',1,1,10,3,24,2,22,6,16,11,11,9,4,5)
    poly('knot',1,1,6,3,12,4,20,4,23,3,16,7,9,6,4,4)
    rect('lime',10,4,6)
    rect('knot',14,8,3)
    rect('lime',16,7,2)
  },'deep')
}
function arm(x,y) {
  layer(x,y,()=>{
    oval('dark',0,1,8,14)
    oval('bark',0,0,8,13)
    oval('paw',1,0,6,9)
    rect('shine',2,2,3,2)
    rect('shine',2,4,1)
    rect('paw',1,11,5,2)
    rect('ink',2,12,1,2); rect('ink',5,12,1,2)
  })
}

function ear(x,y,mirror) {
  const rim = mirror ? 2 : 0
  layer(x,y,()=>{
    oval('rust',0,0,13,15)
    oval('sun',0,0,12,13)
    oval('milk',1,1,11,13)
    oval('cream',1,3,11,10)
    oval('bark',3,4,7,9)
    oval('rust',3+rim,5,5,8)
    rect('cream',2+rim*3,7,2,3)
    rect('red',3+rim,9,6,2)
  })
}
function eye(x,y,look) {
  // A tilted crescent, a squeezed line, or the open amber iris.
  if (look==='joy') {
    rect('iris',x-1,y+2,2,2)
    rect('iris',x,y+1,2,2)
    rect('iris',x+1,y,3,2)
    rect('iris',x+3,y+1,2,2)
    rect('iris',x+4,y+2,2,2)
  } else if (look==='blink') {
    rect('iris',x-1,y+3,7,2)
    rect('iris',x-1,y+2)
    rect('iris',x+5,y+2)
  } else {
    oval('iris',x-1,y-1,7,8)
    rect('bark',x,y+4,5,2)
    rect('glow',x+1,y+5,3)
    rect('white',x+1,y+1,2,2)
    rect('tan',x+3,y+3)
    rect('ink',x+1,y+6,3)
  }
}
function face(x,y,look,ears=0) {
  ear(x+1,y+2-ears,false)
  ear(x+25,y+ears,true)
  layer(x,y,()=>{
    poly('rust',1,16, 5,11, 11,7, 17,5, 24,5, 32,8, 36,12,
      38,16, 38,19, 41,21, 38,23, 39,25, 35,28, 27,31,
      19,33, 10,32, 4,29, 1,26, 2,24, -1,22, 1,20)
    poly('red',1,17, 4,12, 12,7, 18,5, 24,5, 31,8, 36,13,
      38,18, 36,23, 29,25, 21,26, 11,28, 4,25, 2,22, 0,22, 2,20)
    poly('sun',2,18, 4,12, 11,7, 18,5, 24,5, 28,7, 19,7, 15,9, 11,9, 8,12, 6,13, 5,16)
    rect('tip',10,8,4); rect('tip',7,10,2)
    // Ivory cheeks and chin
    poly('hazel',4,26,8,21,13,20,18,26,28,25,35,20,38,23,39,25,35,28,26,31,19,32,11,32,5,29)
    poly('cream',4,25,7,21,12,18,15,20,17,26,21,27,29,25,34,18,37,19,
      38,22,36,24,37,25,33,28,25,31,19,32,13,31,7,29,5,26)
    poly('tan',13,22,17,23,20,29,16,28,12,25)
    poly('tan',29,19,34,22,31,26,28,27)
    oval('milk',17,22,15,9)
    oval('cream',20,27,10,5)
    oval('rose',8,26,5,2)
    oval('rose',33,23,3,2)
    // Bright eyebrows
    oval('cream',11,12,6,5); rect('milk',12,13,3)
    oval('cream',26,11,5,5); rect('milk',27,12,2)
  })
  const busy=look==='busy'
  eye(x+13, y+(busy ? 20 : 19), look)
  eye(x+28, y+(busy ? 18 : 17), look)
  const noseY = y + (busy ? 25 : look==='joy' ? 22 : 23)
  rect('ink',x+22,noseY,4,1)
  rect('ink',x+23,noseY+1,2)
  rect('ink',x+23,noseY+2,2)
  if (look==='joy') {
    oval('dark',x+21,noseY+3,7,6)
    rect('dark',x+21,noseY+3,7,2)
    rect('dark',x+20,noseY+2,1,2)
    rect('dark',x+28,noseY+2,1,2)
    oval('lip',x+22,noseY+5,5,3)
    rect('rose',x+23,noseY+5,2)
  } else {
    rect('dark',x+23,noseY+2,1,2)
    rect('dark',x+20,noseY+4,3)
    rect('dark',x+24,noseY+3,3)
    if (!busy) {
      rect('dark',x+19,noseY+3,1,2)
      rect('dark',x+27,noseY+2,1,2)
    }
  }
}

function seated(i) {
  const bob=[0,0,0,0,-1,-1,-1,0][i]
  const wave=[0,-1,-2,-1,0,1,0,0][i]
  tail(wave)
  torso(1)
  foot(20,52)
  foot(44,52)
  arm(30,43)
  arm(40,42)
  scarf(12,34+bob)
  face(16,7+bob, i===3 ? 'blink':'open',i===1?1:i>=6?-1:0)
}

function board(key) {
  layer(0,0,()=>{
    poly('base',24,55, 29,50, 55,50, 59,55, 59,58, 24,58)
    poly('space',24,55,29,50,55,50,59,55)
    rect('space',24,56,35,1)
    for(let i=0; i<7; i++){
      rect('shade',28+i*4,51,3,2)
      rect('cream',28+i*4,51,3)
      const hit=(key===1 && i===2)||(key===2 && i===5)
      rect(hit ? 'shade':'key',26+i*4,53,3,2)
      rect(hit ? 'space':'shade',26+i*4,55,3)
    }
    rect('ink',42,51,1,2)
    rect('key',37,53,8,2)
    rect('shade',37,55,8)
    rect('lime',56,56,2)
  })
}
function tappingPaw(x,y) {
  layer(x,y,()=>{
    poly('dark',0,10,1,5,4,0,9,0,11,5,10,10,7,12,1,12)
    oval('bark',1,1,9,10)
    oval('paw',2,0,7,8)
    rect('shine',3,2,3,2)
    rect('ink',3,9,1,3); rect('ink',7,9,1,3)
  })
}
function working(i){
  const key=[0,1,1,0,0,2,2,0][i]
  const rise=[0,-1,-3,-5,-4,-2,0,0]
  const nod=[0,1,1,0,0,1,1,0][i]
  tail([0,0,-1,-1,-2,-2,-1,-1][i])
  torso(0)
  foot(18,52)
  board(key)
  tappingPaw(28,42+rise[(i+6)%8])
  tappingPaw(43,42+rise[(i+2)%8])
  scarf(12,33+nod)
  face(16,9+nod,'busy',i===0?1:0)
  if(key){
    const x=key===1? 7:56
    const y=(key===1? 31:41)-(i%2===0? 1:0)
    const b=key===1? 3:60
    rect('gold',x,y,2,4)
    rect('star',x,y,2,3)
    rect('gold',b,y+5,3,2)
    rect('star',b,y+5,2,1)
  }
}
function pawRaised(x,y) {
  // Broad paw pad and three toes.
  layer(x,y,()=>{
    poly('dark',0,6,4,0,8,0,14,12,8,19,4,16)
    poly('bark',1,6,5,1,9,2,13,12,9,15,6,13)
    oval('paw',0,0,11,10)
    oval('bark',0,3,11,8)
    oval('pad',3,5,5,4)
    rect('rose',4,5,2,1)
    rect('pad',1,3,2,2); rect('pad',4,1,2,2); rect('pad',8,2,2,2)
  })
}
function rightPaw(x,y,reach) {
  layer(x,y,()=>{
    poly('dark',0,9,4,5,reach+3,2,reach+8,6,6,16,0,15)
    poly('bark',1,11,5,5,reach+4,2,reach+7,5,5,15,1,13)
    oval('paw',reach,0,10,10)
    oval('bark',reach,2,10,8)
    oval('pad',reach+2,5,5,4)
    rect('rose',reach+3,5,2)
    rect('pad',reach+1,2,2,2); rect('pad',reach+4,1,2,2); rect('pad',reach+7,3,2,2)
  })
}
function sparkle(x,y,r) {
  if(!r)return
  const k=Math.max(1,r>>1)
  poly('gold',x-r,y, x-k,y-k, x,y-r-1, x+k,y-k, x+r+1,y, x+k,y+k,x,y+r+1,x-k,y+k)
  rect('star',x-r,y,r*2+1)
  rect('star',x,y-r,1,r*2+1)
  if(r>2) {
    rect('cream',x-1,y,3);rect('cream',x,y-1,1,3)
  }
}
function waving(i) {
  const bob=[0,1,0,-1,0,-1,0,1][i]
  const y=[38,35,28,28,27,29,30,36][i]
  tail([0,1,0,-1,-2,-1,0,0][i])
  torso(1)
  foot(20,52)
  foot(43,52)
  arm(30,43)
  scarf(12,34+bob)
  face(15,7+bob,i===0||i===7?'open':'joy',i===2||i===5?1:0)
  rightPaw(43,y,[0,4,5,9,6,9,5,4][i])
  if(i===2||i===4||i===6) {
    rect('gold',55,22,2,3);rect('star',55,22,2,2)
    rect('gold',59,24,2,3);rect('star',59,24,2,2)
  }
}
function leaping(i) {
  const up=[0,-2,2,7,6,3,-1,0][i]
  const flight=Math.max(0,up)
  tail(0,flight)
  torso(-flight)
  if(i>=2&&i<=5) {
    for (const [x,y] of [[20,44-flight],[39,47-flight]]) {
      layer(x,y,()=>{
        oval('dark',0,1,11,11)
        oval('bark',0,0,10,11)
        oval('pad',2,4,6,5)
        rect('rose',3,4,2,1)
        rect('pad',2,2,1,2); rect('pad',4,1,2,2); rect('pad',7,2,1,2)
      })
    }
  } else {
    foot(20,52)
    foot(44,52)
  }
  const armY=[38,36,31,28,29,32,36,38][i]
  const spread=[2,5,8,11,9,7,3,1][i]
  scarf(10,34-up)
  face(13,9-up,i===0||i===7?'open':'joy',i===1?1:0)
  pawRaised(20-spread,armY-up+1)
  rightPaw(43,armY-up+2,Math.min(9,spread))
  sparkle(7,20-flight,[0,0,2,5,3,1,0,0][i])
  sparkle(57,22-flight,[0,0,0,3,5,3,1,0][i])
  sparkle(9,28-flight,[0,2,1,0,0,0,0,0][i])
  sparkle(55,12-flight,[0,0,0,1,1,2,1,0][i])
}
function sleeping(i) {
  const breathe=[0,0,-1,-1,-2,-1,-1,0][i]
  const twitch=[0,1,1,0,0,0,0,0][i]
  layer(0,breathe,()=>{
    oval('under',5,32,42,24)
    oval('rust',6,32,34,22)
    oval('red',8,32,30,18)
    oval('sun',11,34,18,7)
  })
  layer(0,breathe,()=>{
    oval('leaf',16,32,15,13)
    oval('fern',16,33,12,8)
    poly('lime',17,39,11,36,9,32,16,32,24,35,22,42)
    poly('knot',10,38,17,37,21,39,17,43,12,42)
  },'deep')
  ear(23,19+breathe+twitch,false)
  ear(46,25+breathe,true)
  layer(0,breathe,()=>{
    poly('rust',20,37,24,29,31,26,38,26,47,29,53,34,57,43,56,51,49,56,30,56,19,50,17,42)
    poly('red',19,38,24,29,32,26,39,26,47,29,53,35,56,42,52,49,31,53,21,47)
    poly('sun',19,40,24,30,33,26,40,26,46,29,35,28,30,30,24,34)
    rect('tip',31,28,5)
    poly('cream',21,47,28,41,32,44,36,50,44,51,51,43,53,40,57,42,57,47,54,52,47,55,32,55)
    oval('milk',33,46,15,10)
    oval('cream',30,34,6,5)
    oval('cream',45,37,5,5)
    rect('ink',28,41,2,2)
    rect('ink',29,42,7,2)
    rect('ink',35,41,2,2)
    rect('ink',45,44,2,2)
    rect('ink',46,45,6,2)
    rect('ink',51,44,2,2)
    oval('rose',25,45,5,2)
    oval('rose',50,48,4,2)
    rect('ink',39,47,4,2);rect('ink',40,49,1)
  })
  foot(41,51)
  foot(50,51)
  // Wrap the ringed tail around the nose.
  layer(0,0,()=>{
    poly('under',4,42,10,40,18,41,29,45,36,47,42,51,43,56,39,59,15,59,7,56,3,51)
    poly('rust',4,42,10,39,19,41,32,46,39,49,42,53,39,57,17,57,7,54,3,49)
    poly('red',5,41,11,38,19,41,35,47,38,51,35,54,10,51,3,46)
    poly('sun',5,41,10,39,16,40,10,46,7,53,3,50,4,44)
    poly('tip',5,41,11,39,13,39,6,45,4,49)
    poly('sun',13,56,16,47,22,42,28,44,22,50,20,58)
    poly('tip',17,47,22,42,26,43,21,46)
    poly('sun',28,58,29,51,34,46,39,48,35,53,35,58)
    poly('tip',31,51,34,46,39,48,34,50)
    poly('line',40,50,44,53,42,58,38,58)
  })
  // Two tiny rising Zs are part of the motion, not a text label.
  for (const [rise,size] of [[i,5],[i-2,7]]){
    if(rise<1||rise>6) continue
    const x=(size===5?49:56)-rise
    const y=(size===5?14:10)-rise
    const c=size===5?'fern':'leaf'
    for (let n=0;n<=1;n++){
      const tone=n===0 ? 'milk' : c
      rect(tone,x,y+n,size,2)
      rect(tone,x,y+n+size, size,2)
      for (let u=2;u<size;u++) rect(tone,x+size-u,y+n+u,2)
    }
  }
}

const root=import.meta.dirname
const sheet=Array(512*320)
const states=[seated,working,leaping,sleeping,waving]
for (let row=0;row<5;row++) {
  for (let i=0;i<8;i++){
    pixels=Array(4096)
    ox=oy=0
    if (row===2&&i>=2&&i<=5) oval('ground',18,58,29,3)
    else oval('ground',12,57,41,4)
    states[row](i)
    if (row === 0 && i === 0) save(root+'/icon.png',64,64,pixels)
    pixels.forEach((c,index)=>{sheet[(row*64+Math.floor(index/64))*512+i*64+index%64]=c})
  }
}
save(root+'/poses.png',512,320,sheet)
