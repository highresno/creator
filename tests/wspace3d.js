// 3D layers and cameras (src/space3d.js), with a real mouse, real keys and real pixels.
// Usage: node wspace3d.js [layer|depth|camera|move|free|keys|dof|nest|adjust|paint|mask|onto|vector|ui] (none = all). SHOT=dir also saves pictures.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const SHOT=process.env.SHOT;
const T={};
async function start(tag){const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']}),cx=await b.newContext({viewport:{width:1500,height:900},deviceScaleFactor:SHOT?2:1}),pg=await cx.newPage();pg.setDefaultTimeout(4000);
  const ok=(n,c,x)=>{if(!c)process.exitCode=1;console.log((c?'ok   ':'FAIL ')+tag+' '+n+(c||x===undefined?'':'  '+JSON.stringify(x)))};
  pg.on('pageerror',e=>ok('page error '+e.message+(e.stack||'').slice(0,400),false));
  await pg.route('**/*',r=>r.request().url().startsWith('http://localhost')||SHOT?r.continue():r.abort());
  await pg.goto('http://localhost:8766/test.html');await pg.waitForFunction(()=>window.__ng&&window.CreateMedia&&CreateMedia.list);await sl(400);
  const ev=s=>pg.evaluate(s=>__ng.ev(s),s),run=s=>ev('(()=>{'+s+'})()');
  await run("S.framems=0;S.wheelms=0;compNew({w:1000,h:500,fps:25,rs:0,re:99})");
  const px=pts=>run(`dirty=true;paint(performance.now());const c=shown(performance.now()),[ox,oy]=originOf(c),o=new Uint8Array(4);return ${JSON.stringify(pts)}.map(([x,y])=>{gl.readPixels(Math.floor(ox+x*c.zoom),H-1-Math.floor(oy+y*c.zoom),1,1,gl.RGBA,gl.UNSIGNED_BYTE,o);return [...o].slice(0,3)})`);
  const pic=()=>run(`dirty=true;paint(performance.now());const a=new Uint8Array(W*H*4);gl.readPixels(0,0,W,H,gl.RGBA,gl.UNSIGNED_BYTE,a);let s='';for(let i=0;i<a.length;i+=4)s+=String.fromCharCode(a[i],a[i+1],a[i+2]);return btoa(s)`);
  const diff=(a,b)=>{a=Buffer.from(a,'base64');b=Buffer.from(b,'base64');let m=0,n=0;for(let i=0;i<a.length;i++){const d=Math.abs(a[i]-b[i]);if(d>m)m=d;if(d>6)n++}return {max:m,share:+(n/a.length).toFixed(5)}};
  const near=(a,b,t=4)=>a.every((v,i)=>Math.abs(v-b[i])<=t);
  const shot=async n=>{if(SHOT)await pg.screenshot({path:SHOT+'/'+n+'.png'})};
  // comp px -> css px on the page
  const at=(x,y)=>run(`const c=shown(performance.now()),[ox,oy]=originOf(c),r=cv.getBoundingClientRect();return [r.left+(ox+${x}*c.zoom)/dpr,r.top+(oy+${y}*c.zoom)/dpr]`);
  const move=async(x,y)=>pg.mouse.move(...await at(x,y)),key=async k=>{await pg.keyboard.press(k);await sl(60)};
  const get=(i,ks)=>run(`const L=layers.find(L=>L.name===${JSON.stringify(i)});return ${JSON.stringify(ks)}.map(k=>L[k]??0)`);
  const labels=()=>pg.evaluate(()=>AppHistory.done.map(u=>u.label)),st=()=>pg.evaluate(()=>__h.state());
  return {b,pg,ok,ev,run,px,pic,diff,near,shot,labels,st,at,move,key,get}}
// a solid of its own size and colour, in the middle of the comp
const solid=(n,c,w,h,more='')=>`lyNew('Solid');sel.name='${n}';sel.solid='${c}';sel.w=${w};sel.h=${h};sel.ax=${w/2};sel.ay=${h/2};sel.px=500;sel.py=250;lySolidPaint(sel);${more}`;
const D3="c3Set(sel,true);";
const R=[255,0,0],G=[0,255,0],B=[0,0,255];

T.layer=async()=>{const t=await start('layer'),{ok,run,px,pic,diff,near,get}=t;
  await run(solid('a','#ff0000',300,200,'sel.rot=20;sel.sx=1.3;sel.px=420;')+"c3Toggle([sel])");
  ok('3D on is one undo step',(await t.labels()).at(-1)==='3D layer on');
  await run('sel=null;selList([])');const a=await pic();await run("AppHistory.undo();selList([]);sel=null");const b=await pic();ok('the picture does not change when 3D is switched on',diff(a,b).share<.0005,diff(a,b));
  await run('AppHistory.redo();selList([layers[0]]);Object.assign(sel,{rot:0,sx:1,px:500,rx:0,ry:0})');
  await run('sel.pz=c3Dist(50)');let p=await px([[500,250],[430,250],[420,250],[580,250]]);ok('twice as far away = half as big',near(p[0],R)&&near(p[1],R)&&!near(p[2],R)&&!near(p[3],R),p);
  await run('sel.pz=0;sel.ry=60');const c=await run('return cornersOf(sel)');ok('turned: the right side comes nearer and gets bigger (After Effects)',c[1][1]<c[0][1]&&c[2][1]-c[1][1]>c[3][1]-c[0][1]&&c[1][0]-c[0][0]<170,c);
  ok('the shader draws where the handles are',await run(`dirty=true;const [x0,y0]=localToWorld(sel,3,100),[x1]=localToWorld(sel,297,100),o=[];for(const x of [x0,x1,x0-6,x1+6]){dirty=true;paint(performance.now());const c=shown(performance.now()),[ox,oy]=originOf(c),q=new Uint8Array(4);gl.readPixels(Math.floor(ox+x*c.zoom),H-1-Math.floor(oy+250*c.zoom),1,1,gl.RGBA,gl.UNSIGNED_BYTE,q);o.push(q[0]>200&&q[1]<60)}return o.join()==='true,true,false,false'`));
  ok('and back again',await run(`const p=localToWorld(sel,40,60),q=worldToLocal(sel,...p);return Math.hypot(q[0]-40,q[1]-60)<1e-6`));
  await run('Object.assign(sel,{rx:30,ry:-40,rot:25,pz:200})');const k0=await run('return cornersOf(sel).flat()');await run('setAnchorKeep(sel,10,20)');const k1=await run('return cornersOf(sel).flat()');ok('moving the anchor keeps the picture',k0.every((v,i)=>Math.abs(v-k1[i])<.05),[k0,k1]);
  // parents
  await run("lyNew('Empty');sel.name='e';Object.assign(sel,{px:300,py:100});c3Set(sel,true);sel.ry=35;sel.pz=-150;lyParentTo([layers.find(L=>L.name==='a')],sel.uid)");
  const k2=await run("return cornersOf(layers.find(L=>L.name==='a')).flat()");ok('a parent leaves it where it is in space',k1.every((v,i)=>Math.abs(v-k2[i])<.5),[k1,k2]);
  await run("sel.ry=90");const k3=await run("return cornersOf(layers.find(L=>L.name==='a')).flat()");ok('and turns it along',Math.abs(k3[0]-k2[0])>20);
  await run("sel.ry=35;lyParentTo([layers.find(L=>L.name==='a')],null)");const k4=await run("return cornersOf(layers.find(L=>L.name==='a')).flat()");ok('and lets it go where it is',k2.every((v,i)=>Math.abs(v-k4[i])<.5),[k2,k4]);
  await run("selList([layers.find(L=>L.name==='a')]);c3Toggle([sel],false)");ok('3D off keeps the values',(await get('a',['pz','ry','d3'])).every((v,i)=>i<2?v!==0:v===false));
  ok('and is flat',await run('return !c3On(sel)&&Math.abs(cornersOf(sel)[0][0]-localToParent(sel,0,0)[0])<1e-6'));
  await run('c3Toggle([sel],true)');const k5=await run("return cornersOf(sel).flat()");ok('on again: as it was',k4.every((v,i)=>Math.abs(v-k5[i])<1e-6));
  await t.b.close()};

T.depth=async()=>{const t=await start('depth'),{ok,run,px,near}=t;
  await run(solid('back','#ff0000',300,300,D3)+solid('front','#00ff00',200,200,D3+'sel.pz=200;')+'selList([]);sel=null');
  let p=await px([[500,250]]);ok('the nearest one is in front, whatever the timeline says',near(p[0],R),p);
  await run("layers[1].pz=0");p=await px([[500,250]]);ok('same distance: the timeline decides',near(p[0],G),p);
  await run("layers[0].ry=45;layers[1].ry=-45");p=await px([[440,250],[560,250]]);
  // red turned one way, green the other: each is in front on one side
  ok('two that cross cut through each other',near(p[0],R)&&near(p[1],G)||near(p[0],G)&&near(p[1],R),p);
  await run("layers[0].ry=layers[1].ry=0;layers[1].pz=300;"+solid('flat','#0000ff',60,60)+"sel.track=1;sel.px=500;for(const L of layers)if(L.name==='front')L.track=2;tlSort();selList([]);sel=null");
  p=await px([[500,250],[450,250]]);ok('a 2D layer between them splits them: the timeline decides across it',near(p[0],G)&&near(p[1],G),p);
  ok('a click picks what you see',await run("return hit(500,250).name==='front'&&hit(380,250).name==='back'"));
  await run("layers.find(L=>L.name==='flat').track=9;tlSort()");ok('… nearest first in a group',await run("return hit(450,250).name==='back'&&hit(500,250).name==='flat'"));
  // many that cross: no hole in the middle, no page error
  await run("layersDelete;layers.length=0;"+Array.from({length:12},(_,i)=>solid('s'+i,'#ffffff',400,300,D3+`sel.ry=${i*15};sel.rx=${i*7};`)).join('')+'selList([]);sel=null');
  p=await px([[500,250],[500,249],[499,251],[510,240]]);ok('twelve through one point: no gaps',p.every(q=>near(q,[255,255,255],8)),p);
  await t.shot('depth');await t.b.close()};

T.camera=async()=>{const t=await start('camera'),{ok,run,px,pic,diff,near}=t;
  await run(solid('a','#ff0000',300,200,'sel.px=420;')+solid('b','#0000ff',100,100)+'selList([]);sel=null');const a=await pic();
  const n=(await t.labels()).length;await run('c3NewCamera()');ok('a new camera is one undo step',(await t.labels()).length===n+1,await t.labels());
  ok('it lies on top, and the layers became 3D',await run("return layers.at(-1).name==='Camera 1'&&layers.every(L=>L.d3)"));
  await run('selList([]);sel=null');const b=await pic();ok('the picture is the same until something moves',diff(a,b).share<.0005,diff(a,b));
  await run("AppHistory.undo()");ok('undo takes all of it back',await run('return layers.length===2&&!layers.some(L=>L.d3)'));await run('AppHistory.redo()');
  await run("layers.at(-1).px+=100");let p=await px([[270,250],[160,250],[195,250]]);ok('the camera to the right = the picture to the left',near(p[0],R)&&near(p[2],R)&&!near(p[1],R),p);
  await run("layers.at(-1).px-=100;layers.at(-1).focal=100;layers.at(-1).pz=-c3Dist(100)");p=await run('return cornersOf(layers[0])');ok('a longer lens from further away: same size at depth 0',Math.abs(p[0][0]-270)<.1&&Math.abs(p[1][0]-570)<.1,p);
  await run("layers.at(-1).focal=50;layers.at(-1).pz=-c3Dist(50);layers.at(-1).px=1500;layers.at(-1).lookAt=layers[1].uid");p=await run('return c3Anc(layers[1])');ok('Look at: the layer stays in the middle',Math.abs(p[0]-500)<.01&&Math.abs(p[1]-250)<.01,p);
  // two cameras: the topmost at the playhead; cut by trimming
  await run("layers.at(-1).lookAt=null;layers.at(-1).px=500;const c=layers.at(-1);c3NewCamera();sel.name='c2';sel.px=800;sel.in=50;evalAll()");
  ok('before the cut: the lower camera',await run("T=10;return c3Active().name==='Camera 1'"));ok('after the cut: the upper one',await run("T=60;return c3Active().name==='c2'"));ok('muted: the next one',await run("layers.at(-1).muted=true;return c3Active().name==='Camera 1'"));
  await run("T=0;layers.at(-1).muted=false;evalAll()");
  // keys on the camera
  await run("const c=layers.find(L=>L.name==='Camera 1');selList([c]);c3KeyAll(c,'position');T=20;evalAll();c.pz+=500;c3KeyAll(c,'position');T=10;evalAll()");ok('the camera moves between keys',await run("const c=layers.find(L=>L.name==='Camera 1');return Math.abs(c.pz-(-c3Dist(50)+250))<1"));
  // cameras given to an Empty that turns
  await run("T=0;evalAll();layers.find(L=>L.name==='Camera 1').keys=null;lyNew('Empty');c3Set(sel,true);Object.assign(sel,{px:500,py:250});const e=sel,c=layers.find(L=>L.name==='Camera 1');lyParentTo([c],e.uid);e.ry=90");
  p=await run("return c3Anchor(layers.find(L=>L.name==='Camera 1'))");ok('parented to an Empty it swings round',Math.abs(p[2])<1&&Math.abs(p[0]-500)>1300,p);
  ok('saved and read back',await run("const s=JSON.parse(JSON.stringify(projState())),L=s.comps.flatMap(c=>c.layers).find(L=>L.name==='Camera 1');return L.kind==='Camera'&&L.focal===50&&L.d3===true&&L.srcRef.ly==='camera'"));
  await t.b.close()};

T.move=async()=>{const t=await start('move'),{ok,run,pg,move,key,get,at}=t;
  await run(solid('a','#ff0000',300,200,D3));
  await move(500,250);await key('g');await move(560,280);await pg.mouse.click(...await at(560,280));let g=await get('a',['px','py','pz']);ok('G moves along the picture',Math.abs(g[0]-560)<=1&&Math.abs(g[1]-280)<=1&&g[2]===0,g);
  await key('Control+z');await move(500,250);await key('g');await key('z');for(const k of '300')await key(k);await key('Enter');g=await get('a',['px','py','pz']);ok('G Z 300 moves it 300 away',g.join()==='500,250,300',g);
  await move(500,250);await key('g');await key('z');await move(560,190);await key('Enter');g=await get('a',['pz']);ok('G Z up and right = away',g[0]>330,g);
  await run('Object.assign(sel,{pz:0})');await key('r');await key('x');for(const k of '30')await key(k);await key('Enter');await key('r');await key('y');for(const k of '45')await key(k);await key('Enter');await key('r');for(const k of '10')await key(k);await key('Enter');
  g=await get('a',['rx','ry','rot']);ok('R X 30, R Y 45, R 10',g.join()==='30,45,10',g);
  await key('Alt+r');g=await get('a',['rx','ry','rot']);ok('Alt+R resets all three',g.join()==='0,0,0',g);
  // on a turned layer the pointer stays on it
  await run('sel.ry=50;sel.pz=400;dirty=true');await move(500,250);await key('g');await move(600,300);await key('Enter');let c=await run('return c3Anc(sel)');ok('further away it still follows the pointer',Math.abs(c[0]-600)<1.5&&Math.abs(c[1]-300)<1.5,c);
  await key('s');for(const k of '50')await key(k);await key('Enter');g=await get('a',['sx','sy']);ok('S 50',g.join()==='0.5,0.5',g);
  await key('s');await key('z');const toast=await pg.textContent('#toastText');await key('Escape');ok('S Z on a flat layer says why not',/no depth/.test(toast),toast);
  // the arrows
  await run('Object.assign(sel,{px:500,py:250,pz:0,rx:0,ry:0,rot:0,sx:1,sy:1});dirty=true');const arrows=await run("const c=shown(performance.now()),r=cv.getBoundingClientRect();return c3Arrows(c,...originOf(c)).map(g=>[r.left+(g.a[0]+g.d[0]*35*dpr)/dpr,r.top+(g.a[1]+g.d[1]*35*dpr)/dpr,g.k])");
  for(const [i,k,f] of [[0,'px',1],[1,'py',1],[2,'pz',1]]){await run('Object.assign(sel,{px:500,py:250,pz:0});dirty=true');const [x,y]=arrows[i],d=[[60,0],[0,40],[40,-40]][i];await pg.mouse.move(x,y);await sl(50);await pg.mouse.down();await pg.mouse.move(x+d[0],y+d[1],{steps:4});if(i===2)await t.shot('gizmo');await pg.mouse.up();await sl(50);
    g=await get('a',['px','py','pz']);const w=[500,250,0],moved=g.map((v,j)=>v-w[j]);ok('drag the '+'XYZ'[i]+' arrow',moved[i]>20&&moved.every((v,j)=>j===i||v===0),g)}
  // 2D as before
  await run(solid('flat','#00ff00',100,100));await move(500,250);await key('g');await key('z');await move(520,260);await key('Enter');g=await get('flat',['px','py']);ok('a 2D layer is not affected by Z',Math.abs(g[0]-520)<=1,g);
  await run("selList(layers.filter(L=>L.kind==='Solid'));Object.assign(layers.find(L=>L.name==='a'),{px:500,py:250,pz:c3Dist(50)})");await move(500,250);await key('g');await move(530,250);await key('Enter');g=[await get('a',['px']),await get('flat',['px'])];ok('several: each follows the pointer at its own depth',Math.abs(g[0][0]-560)<=1&&Math.abs(g[1][0]-550)<=2,g);
  // a camera through its own lens
  await run('c3NewCamera()');const c0=await get('Camera 1',['px','py','pz','rot']);await move(500,250);await key('g');await move(550,250);await key('Escape');ok('Esc puts the camera back',(await get('Camera 1',['px','py','pz','rot'])).join()===c0.join());
  await move(500,250);await key('g');await move(550,250);await key('Enter');g=await get('Camera 1',['px','pz']);ok('G moves the camera you look through',Math.abs(g[0]-c0[0]-50)<=1&&Math.abs(g[1]-c0[2])<1,g);
  await run('sel.lookAt=layers[0].uid');await key('r');await key('x');ok('Look at: R X says why not',/Look at/.test(await pg.textContent('#toastText')));await key('Escape');
  await key('s');ok('S on a camera says why not',/no size/.test(await pg.textContent('#toastText')));
  await t.b.close()};

T.free=async()=>{const t=await start('free'),{ok,run,pg,move,key,pic,diff,at}=t;
  await run(solid('a','#ff0000',300,200,D3+'sel.pz=300;')+solid('b','#00ff00',200,200,D3+'sel.px=300;')+solid('flat','#0000ff',900,60,'sel.py=40;'));
  await run('c3NewCamera();selList([]);sel=null');const p0=await pic(),cam0=await run('return JSON.stringify(cam)');
  await move(500,250);await key('Numpad0');ok('Num 0 opens the free view',await run('return !!c3FreeNow()'));await sl(100);await t.shot('free');
  ok('2D layers are not in it',await run("return hit(...toWorld(cam,W/2,H/2))?.name!=='flat'&&!c3Stack(1).some(x=>x.L.name==='flat')"));
  ok('everything is in sight',await run("return layers.filter(c3On).every(L=>{const b=aabb(L),c=shown(performance.now()),[ox,oy]=originOf(c);return ox+b.x*c.zoom>=-1&&oy+b.y*c.zoom>=-1&&ox+(b.x+b.w)*c.zoom<=W+1&&oy+(b.y+b.h)*c.zoom<=H+1})"));
  // pick the camera on its lines
  const g=await run("const [a,b]=c3Glyph(layers.find(c3IsCam),c3View())[0];return [(a[0]+b[0])/2,(a[1]+b[1])/2]");await pg.mouse.click(...await at(...g));await sl(60);ok('a click on its lines picks the camera',await run("return sel?.name==='Camera 1'"));await t.shot('free-camera');
  const pose=()=>run('const f=c3FreeNow();return [f.rx,f.ry]'),r0=await pose(),mid=await at(...await run('return c3Proj(c3View(),c3Bounds(layers.filter(L=>c3On(L)&&!c3IsCam(L))).mid).slice(0,2)'));
  const pivot=()=>run('return c3Proj(c3View(),c3Bounds(layers.filter(L=>c3On(L)&&!c3IsCam(L))).mid).slice(0,2)'),q0=await pivot();
  await run('selList([]);sel=null');await pg.keyboard.down('Shift');await pg.mouse.move(700,300);await pg.mouse.down({button:'middle'});await pg.mouse.move(800,340,{steps:4});await pg.mouse.up({button:'middle'});await pg.keyboard.up('Shift');
  const r1=await pose(),q1=await pivot();ok('Shift + middle drag orbits',r1[1]>r0[1]+20&&r1[0]<r0[0]-8,[r0,r1]);ok('round the middle of the layers',Math.hypot(q1[0]-q0[0],q1[1]-q0[1])<.01,[q0,q1]);
  ok('looking is not an undo step',!(await t.labels()).some(l=>/view|orbit/.test(l)));
  await key('Numpad0');ok('Num 0 goes back to the same picture',diff(await pic(),p0).share<.0005&&await run('return JSON.stringify(cam)')===cam0,diff(await pic(),p0));
  // orbit straight from the camera: no jump
  const c1=await run('return c3Anc(layers[0])');await run('c3OrbitStart(300,300);c3Orbit(300,300);drag=null');const c2=await run('return c3Anc(layers[0])');ok('orbit from the camera starts where it stands',Math.hypot(c1[0]-c2[0],c1[1]-c2[1])<.01,[c1,c2]);
  // the camera to this view
  await run('c3OrbitStart(300,300);c3Orbit(420,360);drag=null;dirty=true');const f0=await run("const c=shown(performance.now()),[ox,oy]=originOf(c);return cornersOf(layers[0]).map(p=>[ox+p[0]*c.zoom,oy+p[1]*c.zoom]).flat()");
  await move(500,250);await key('Control+Alt+Numpad0');ok('Ctrl+Alt+Num 0 goes to the camera view',await run('return !c3FreeNow()'));ok('one undo step',(await t.labels()).at(-1)==='camera to this view');
  const f1=await run("const c=shown(performance.now()),[ox,oy]=originOf(c);return cornersOf(layers[0]).map(p=>[ox+p[0]*c.zoom,oy+p[1]*c.zoom]).flat()"),w=Math.abs(f0[2]-f0[0]);ok('with nearly the same picture',f0.every((v,i)=>Math.abs(v-f1[i])<w*.12),[f0,f1]);
  await run('AppHistory.undo()');ok('undo puts the camera back',diff(await pic(),p0).share<.001);
  await run("for(const L of layers)L.d3=false;layers.find(c3IsCam).d3=false;dirty=true;paint(performance.now())");ok('no 3D: no button',await run('return c3B.hidden'));
  await t.b.close()};

T.keys=async()=>{const t=await start('keys'),{ok,run,ev}=t;
  await run(solid('a','#ff0000',300,200,D3)+"sel.pz=100;c3KeyAll(sel,'position');T=20;evalAll();sel.pz=300;sel.px=600;c3KeyAll(sel,'position');T=10;evalAll()");
  ok('keying Position takes Z along',await run('return sel.pz===200&&sel.px===550'));
  ok('the timeline has the rows',await run("return tlUVals(sel).join()==='position,position_z'&&tlGroups(sel).find(G=>G.id==='tf').vals.join()==='blend,opacity,anchor,anchor_z,position,position_z,scale,rotation,rotation_x,rotation_y'"),await run('return [tlUVals(sel),tlGroups(sel)[0].vals]'));
  await run('T=0;evalAll();c3Toggle([sel],false)');ok('2D: the Z rows are gone, the keys are kept',await run("return tlUVals(sel).join()==='position'&&!!sel.keys.position_z"));await run('c3Toggle([sel],true)');
  await run("exSet(sel,'rotation_y','time*10+5')");ok('an expression on Rotation Y',await run('T=25;evalAll();return Math.abs(exView(sel).ry-15)<1e-6'));
  await run("exSet(sel,'rotation_x','yRotation*2')");ok('and one that reads it',await run('return Math.abs(exView(sel).rx-30)<1e-6'),await run('return exView(sel).rx'));
  await run(solid('b','#00ff00',100,100,D3)+"drvPaste({u:sel.uid,k:'pz'},{u:layers[0].uid,k:'pz'})");ok('a driver on Position Z',await run('T=20;evalAll();return sel.pz===300'),await run('return sel.pz'));
  await run("T=0;evalAll();AppHistory.done.length;selList([layers[0]]);kmCtx='viewer'");
  await t.b.close()};

T.dof=async()=>{const t=await start('dof'),{ok,run,px,near}=t;
  await run(solid('near','#ff0000',200,300,D3+'sel.px=300;')+solid('far','#00ff00',200,300,D3+'sel.px=700;sel.pz=900;')+'c3NewCamera();sel.dof=true;sel.dofAmt=60;const c=sel;selList([]);sel=null;');
  const w=()=>run("dirty=true;paint(performance.now());return layers.slice(0,2).map(c3Blur)");
  let b=await w();ok('in focus: sharp; far away: blurred',b[0]===0&&b[1]>5,b);await t.shot('dof');
  ok('the blur is in the picture',await run('return !layers[0].fxOut&&!!layers[1].fxOut'));
  await run("layers.find(c3IsCam).focusOn=layers[1].uid");b=await w();ok('Focus on a layer turns it round',b[1]===0&&b[0]>5,b);
  await run("layers.find(c3IsCam).dof=false");b=await w();ok('off: nothing is blurred',b.join()==='0,0'&&await run('return !layers[0].fxOut&&!layers[1].fxOut'),b);
  await t.b.close()};

T.nest=async()=>{const t=await start('nest'),{ok,run,pic,diff,px,near}=t;
  await run(solid('bg','#444444',1000,500)+solid('a','#ff0000',300,200,D3+'sel.ry=40;sel.px=400;')+solid('b','#00ff00',200,200,D3+'sel.pz=300;sel.px=600;')+"c3NewCamera();sel.px=700;sel.ry=-8;selList([]);sel=null");
  const p0=await pic();await run("selList(layers.filter(L=>L.name==='a'||L.name==='b'));ncPrecompose();selList([]);sel=null");const d=diff(await pic(),p0);
  ok('pre-compose without the camera: the picture stays (only the edges are smoothed once more)',d.share<.003,d);ok('the camera is copied in',await run("const L=layers.find(ncIs);return ncOf(L).data.layers.filter(c3IsCam).length===1&&layers.some(c3IsCam)"));
  const inner=()=>run("dirty=true;paint(performance.now());return ncInst.get(layers.find(ncIs)).sig");const s0=await inner();
  await run("const c=ncOf(layers.find(ncIs)).data.layers.find(c3IsCam);c.px+=200");ok('the inner camera moves the inner picture',await inner()!==s0);
  const s1=await inner();await run("layers.find(c3IsCam).px+=100");ok('the outer camera does not touch it',await inner()===s1);
  await run("const L=layers.find(ncIs);selList([L]);c3Toggle([L]);L.ry=50;selList([]);sel=null");ok('the inner comp is a flat picture that can be a 3D layer',await run("return c3Stack(1).some(x=>ncIs(x.L)&&x.pts)")&&diff(await pic(),p0).share>.01);await t.shot('nest');
  // an adjustment layer over 3D layers, a text layer, a solid with an effect
  await run("lyNew('Adjustment');const e=newInstance('invert');sel.effects.push(e);const A=sel;selList([]);sel=null");const q=await px([[20,20]]);ok('Adjustment works on the 3D layers below',q[0][0]>150,q);
  ok('Adjustment cannot be 3D',await run("return !c3Can(layers.find(L=>L.kind==='Adjustment'))"));
  await run("const n=layers.length;AppHistory.undo()");
  await t.b.close()};

// an Adjustment layer over 3D layers with the camera above it: the same zoomed in, where the comp is drawn once more (lyAdjustAhead)
T.adjust=async()=>{const t=await start('adjust'),{ok,run,px,near}=t;
  await run(solid('a','#ff0000',300,200,D3+'sel.ry=35;sel.pz=-100;')+solid('b','#00aa44',300,200,D3+'sel.pz=60;sel.px=620;')+"lyNew('Adjustment');const e=newInstance('invert');sel.effects=[e];c3NewCamera();sel.px=560;sel.ry=-8;selOnly(null)");
  const P=await run("return ['a','b'].flatMap(n=>{const L=layers.find(L=>L.name===n);return [[.2,.3],[.8,.7]].map(([u,v])=>localToWorld(L,L.w*u,L.h*v))})"),one=await px(P);await run("layers.find(L=>L.kind==='Adjustment').effects[0].enabled=false");const raw=await px(P);ok('the effect shows on the 3D layers',one.filter((c,i)=>!near(c,raw[i],30)).length>=3,[raw,one]);
  await run("layers.find(L=>L.kind==='Adjustment').effects[0].enabled=true;anim=null;fitMode=false;cam={cx:680,cy:250,zoom:cam.zoom*2.2}");const two=await px(P);await t.shot('adjust');ok('zoomed in: the same picture',one.every((c,i)=>near(c,two[i],4)),[one,two,P]);
  ok('the layer list is whole again',await run("return layers.length===4&&!lyCut&&!!c3Active()"));await t.b.close()};
// the brush on 3D layers: paint lands under the pointer, on the layer's plane
T.paint=async()=>{const t=await start('paint'),{ok,run,px,near,at,move,key,pg,shot}=t,W3=c=>Math.max(...c);
  const line=async(...ps)=>{await move(...ps[0]);await pg.mouse.down();for(const p of ps.slice(1)){const a=await at(...p);await pg.mouse.move(...a,{steps:5})}await pg.mouse.up();await sl(120)};
  await run(solid('s','#0000ff',400,300,D3+'sel.ry=40;sel.rx=10;')+"localStorage.removeItem('create.proto.brush');pdSet.color='#FF0000';autoKeyOn=false;ViewTools.set('brush')");
  await line([420,230],[520,280]);await run("const p=layers.find(pdIs);window.__p=[p.d3,p.parent===layers.find(L=>L.name==='s').uid]");
  ok('a stroke on a 3D layer makes 3D paint on it',(await pg.evaluate(()=>__p)).every(Boolean));let c=await px([[470,255],[420,300]]);ok('it lies under the pointer, on top of the layer',c[0][0]>200&&c[0][2]<80&&c[1][2]>200,c);
  await run("selOnly(layers.find(pdIs))");await line([480,330],[560,220]);c=await px([[520,275]]);ok('the next stroke too',c[0][0]>200,c);ok('no more layers',await run("return layers.length===2"));await shot('paint');
  await run("const s=layers.find(L=>L.name==='s');s.ry=-35;s.pz=200;dirty=true");const q=await run("const L=layers.find(pdIs),s=Strokes.bounds(pdIds(L,pdAt(L)));const a=pdIds(L,pdAt(L));return [[...localToWorld(L,...(()=>{const u=layers.find(L=>L.name==='s');return [u.w*.5,u.h*.45]})())],a.length]");ok('it follows the layer',q[1]===2);
  // the onion skin lies on the same plane as the paint it shows
  await run("const s=layers.find(L=>L.name==='s');s.ry=40;s.pz=0;const L=layers.find(pdIs);selOnly(L);setT(20);COMMANDS.find(c=>c.id==='paint.new_drawing').run();if(!pdOnion)COMMANDS.find(c=>c.id==='paint.onion').run()");await sl(100);
  const on=await run("dirty=true;paint(performance.now());const c=shown(performance.now()),[ox,oy]=originOf(c);return [[470,255],[520,275],[420,340]].map(([x,y])=>[...oc.getImageData(Math.round(ox+x*c.zoom),Math.round(oy+y*c.zoom),1,1).data])");ok('onion skin in perspective',on[0][3]>40&&on[0][0]>150&&on[1][3]>40&&on[2][3]<40,on);await shot('onion');
  await t.b.close()};
// a mask drawn on a 3D layer lies in its plane: under the pointer, and along when the layer turns
T.mask=async()=>{const t=await start('mask'),{ok,run,px,near,at,move,key,pg,shot}=t,red=c=>c[0]>200&&c[1]<60;
  const drag=async(a,b)=>{await move(...a);await pg.mouse.down();await move((a[0]+b[0])/2,(a[1]+b[1])/2);await move(...b);await pg.mouse.up();await sl(120)};
  await run(solid('s','#ff0000',500,360,D3+'sel.ry=40;sel.rx=12;')+"ViewTools.set('rect')");await drag([440,180],[560,300]);
  ok('drawing on the layer makes a mask',await run("return mskAll().length===1&&!!mskActive()"));
  const corners=()=>run("const M=mskActive()||mskAll()[0],e=M.effects[0],m=vcSM(M,e);return vcBase(e.values).p.map(q=>vcAp(m,q[0],q[1]))"),look=async()=>{await run("window.__s=[sel,P.selected];selOnly(null)");const cs=await corners(),c=[0,1].map(k=>cs.reduce((n,p)=>n+p[k],0)/4),to=k=>cs.map(p=>[p[0]+(c[0]-p[0])*k,p[1]+(c[1]-p[1])*k]);
    const r=await px([c,...to(.12),...to(-.12)]);await run("selOnly(__s[0]);P.selected=__s[1];sel.pick=[P.selected];panelBuild();dirty=true");return {c,in:r.slice(0,5),out:r.slice(5)}};
  let q=await corners();ok('it lies where the pointer went',near(q[0],[440,180],2)&&near(q[2],[560,300],2),q);
  let l=await look();ok('the layer shows inside it only',l.in.every(red)&&!l.out.some(red),l);await shot('mask');
  await run("ViewTools.set('select')");await drag(l.c,[l.c[0]+50,l.c[1]+20]);const l2=await look();ok('V drags it under the pointer',near(l2.c,[l.c[0]+50,l.c[1]+20],4)&&l2.in.every(red)&&!l2.out.some(red),[l.c,l2]);
  await run("sel.ry=-30;sel.pz=120;sel.rot=15;dirty=true");const l3=await look();ok('it follows when the layer turns',l3.in.every(red)&&!l3.out.some(red),l3);
  // the brush paints into the mask, under the pointer; on a layer with an empty mask too
  const paint=async(a,b)=>{const e=(await px([a]))[0];await run("ViewTools.set('brush')");await drag(a,b);await run("ViewTools.set('select')");const c=await px([a,[(a[0]+b[0])/2,(a[1]+b[1])/2]]);return [e,...c]},spot=(u,v)=>run(`const L=layers[0];return localToWorld(L,L.w*${u},L.h*${v})`);
  const A=await paint(await spot(.12,.2),await spot(.12,.8));ok('the brush adds to the mask under the pointer',!red(A[0])&&A.slice(1).every(red),A);
  await run("comp.masks=[];sel.effects=[newInstance('mask')];P.selected=sel.effects[0].uid;sel.pick=[P.selected];panelBuild();dirty=true");const E0=await spot(.7,.3),F0=await spot(.7,.7),N=await paint(E0,F0);ok('the first stroke makes the mask there',N.slice(1).every(red)&&!red((await px([await spot(.3,.5)]))[0]),N);
  await t.b.close()};
// one layer seen on another: as a mask source, as a layer input in Nodes, and a mask on another layer than the one it follows (c3Rel)
T.onto=async()=>{const t=await start('onto'),{ok,run,px,shot}=t,red=c=>c[0]>200&&c[1]<60,green=c=>c[1]>200&&c[0]<60;
  const TILT="sel.ry=50;sel.rx=20;sel.rot=10;sel.pz=80;sel.px=430;",look=async(cs,is)=>{const m=[0,1].map(k=>cs.reduce((n,p)=>n+p[k],0)/cs.length),to=k=>cs.map(p=>[p[0]+(m[0]-p[0])*k,p[1]+(m[1]-p[1])*k]),mid=cs.map((p,i)=>{const q=cs[(i+1)%4];return [(p[0]+q[0])/2,(p[1]+q[1])/2]}),edge=k=>mid.map(p=>[p[0]+(m[0]-p[0])*k,p[1]+(m[1]-p[1])*k]);
    await run("selOnly(null);P.selected=null;evalAll()");const inn=await px([m,...to(.07),...edge(.05)]),out=await px([...to(-.07),...edge(-.05)]);return {good:inn.every(is)&&!out.some(is),inn,out}};
  const TWO=(base,o,bd='')=>`layers.length=0;comp.masks=[];${solid('base','#ff0000',1000,500,base)}${solid('o','#00ff00',240,180,o)}window.B=layers.find(L=>L.name==='base');window.O=layers.find(L=>L.name==='o');O.muted=true;`;
  const cut="const e=newInstance('mask');B.effects=[e];selOnly(B);P.selected=e.uid;",asSource=cut+"mskSource('layer','x');const M=mskOf(B.effects[0]);M.effects[0].values.sh_layer=O.uid;";
  const cornersO=()=>run("return cornersOf(O)");
  // a 3D layer as the mask of a flat one
  await run(TWO('',D3+TILT)+asSource);let l=await look(await cornersO(),red);ok('a 3D layer as mask source on a 2D layer',l.good,l);await shot('onto-source');
  await run("O.ry=-35;O.pz=-60;dirty=true");l=await look(await cornersO(),red);ok('it follows when that layer turns',l.good,l);
  // a flat layer as the mask of a 3D one, and both 3D at different angles
  await run(TWO(D3+"sel.ry=35;sel.rx=-10;","sel.rot=15;")+asSource);l=await look(await cornersO(),red);ok('a 2D layer as mask source on a 3D layer',l.good,l);
  await run(TWO(D3+"sel.ry=35;sel.rx=-10;",D3+TILT)+asSource);l=await look(await cornersO(),red);ok('both 3D',l.good,l);await shot('onto-both');
  await run("c3NewCamera();sel.px=600;sel.py=200;sel.pz=-1200;sel.ry=-6;evalAll();dirty=true");l=await look(await cornersO(),red);ok('through another camera',l.good,l);
  await run("layers.splice(layers.findIndex(c3IsCam),1);evalAll()");
  // a drawn mask that follows O, used by the base; rect, and with feather on another plane
  const follow=(src)=>cut+`const M=mskMake({parent:O.uid,name:'m'});const s=vcMakeShape(M,'rect',{sh_x:120,sh_y:90,sh_w:160,sh_h:100});M.effects=[s${src||''}];mskAdd(M);e.values.mask=M.uid;`,cornersM=()=>run("const M=mskAll().at(-1),e=M.effects[0],m=vcSM(M,e);return vcBase(e.values).p.map(q=>vcAp(m,q[0],q[1]))");
  await run(TWO('',D3+TILT)+follow());l=await look(await cornersM(),red);ok('a mask that follows a 3D layer, on a 2D one',l.good,l);await shot('onto-mask');
  await run(TWO(D3+"sel.ry=35;sel.rx=-10;",D3+TILT)+follow());l=await look(await cornersM(),red);ok('on another 3D layer',l.good,l);
  await run(TWO(D3+"sel.ry=35;sel.rx=-10;","sel.rot=15;")+follow());l=await look(await cornersM(),red);ok('a mask that follows a 2D layer, on a 3D one',l.good,l);
  await run("B.effects[0].values.mask_invert=true;dirty=true");l=await look(await cornersM(),c=>!red(c));ok('inverted: everything but that',l.good,l);
  await run(TWO(D3+"sel.ry=35;","")+cut+"const M=mskMake({parent:null});const s=vcMakeShape(M,'rect',{sh_x:500,sh_y:250,sh_w:200,sh_h:120});M.effects=[s];mskAdd(M);e.values.mask=M.uid;");l=await look([[400,190],[600,190],[600,310],[400,310]],red);ok('a mask that follows nothing stays in the picture',l.good,l);
  // subtract first = everything but the shape, also outside its canvas; a gradient fills the whole layer
  await run(TWO('',D3+TILT)+follow()+"M.effects[0].values.sh_combine='subtract';");l=await look(await cornersM(),c=>!red(c));ok('subtract alone leaves the rest',l.good&&(await px([[20,20],[980,480],[20,480]])).every(red),l);
  await run(TWO('',D3+"sel.ry=50;")+cut+"const M=mskMake({parent:O.uid});const s=vcMakeShape(M,'gradient',{sh_x:120,sh_y:90,sh_w:240,sh_h:180});M.effects=[s];mskAdd(M);e.values.mask=M.uid;");await run("selOnly(null);evalAll()");
  const g=await run("const M=mskAll().at(-1),s=M.effects[0].values,b=vcGeo(M).list[0].box,m=vcW(M),X=x=>(b[0]+b[2])/2+(b[2]-b[0])*x/100,Y=y=>(b[1]+b[3])/2+(b[3]-b[1])*y/100,a=[X(s.sh_gx0),Y(s.sh_gy0)],c=[X(s.sh_gx1),Y(s.sh_gy1)],at=k=>vcAp(m,a[0]+(c[0]-a[0])*k,a[1]+(c[1]-a[1])*k);return [at(-.3),at(.1),at(.5),at(.9),at(1.4)]"),G=(await px(g)).map(c=>c[0]);
  await shot('onto-gradient');ok('a gradient lies in the plane it follows',G[0]>245&&G[1]>G[2]&&G[2]>G[3]&&G[4]<50&&G[2]>60&&G[2]<220,[g,G]);
  // a layer input in Nodes
  await run(TWO('',D3+TILT)+"selOnly(B);ngNewOnLayers();const g=ngTarget().g,i=ngNewInput(g,{name:'Layer',type:'layer',p:{},def:O.uid,mode:'comp'}),o=g.nodes.find(n=>n.type==='out');o.inp.in=ngInputsNode(g).id+':'+i.id;ngDraw(true);");
  l=await look(await cornersO(),green);ok('a 3D layer as an input in Nodes',l.good,l);await shot('onto-nodes');
  await run("c3Set(B,true);B.ry=30;evalAll();dirty=true");l=await look(await cornersO(),green);ok('on a 3D layer too',l.good,l);
  await run("O.ry=10;evalAll();dirty=true");l=await look(await cornersO(),green);ok('and when it turns',l.good,l);
  // flat layers: the same picture as without any of this
  await run(TWO('',"sel.rot=15;")+asSource);l=await look(await cornersO(),red);ok('two 2D layers as before',l.good,l);
  await t.b.close()};
// Vector layers and blend modes in space (vectortool.js: vcW is a view in perspective on a 3D layer)
T.vector=async()=>{const t=await start('vector'),{ok,ev,run,pic,diff,near,px,shot,labels,at,move,key,pg}=t;
  const drag=async(a,b)=>{await move(...a);await pg.mouse.down();await move((a[0]+b[0])/2,(a[1]+b[1])/2);await move(...b);await pg.mouse.up();await sl(80)};
  await run("lyNew('Vector');ViewTools.set('rect')");await drag([350,150],[650,350]);await run("ViewTools.set('select');vcPick(sel,[]);selOnly(null)");
  const flat=await pic();await run("selOnly(layers[0]);vcPick(sel,[]);c3Toggle([sel]);selOnly(null)");const in3=await pic();ok('3D on changes nothing',diff(flat,in3).max<=6,diff(flat,in3));
  await run("selOnly(layers[0]);sel.ry=40;sel.rx=15;sel.pz=150;panelBuild()");
  // where the picture says the shape's corners are, and where the shape says so
  const corner=i=>run(`const e=vcShapes(sel)[0],m=vcSM(sel,e),q=vcBase(e.values).p[${i}];return vcAp(m,q[0],q[1])`),mid=()=>run("const e=vcShapes(sel)[0];return vcAp(vcSM(sel,e),0,0)");
  const cs=[];for(let i=0;i<4;i++)cs.push(await corner(i));const M=await mid();
  const step=(p,k)=>[p[0]+(M[0]-p[0])*k,p[1]+(M[1]-p[1])*k];
  await run("selOnly(null)");const lit=(await px([...cs.map(p=>step(p,.08)),...cs.map(p=>step(p,-.08))])).map(c=>Math.max(...c));ok('the points stand on the picture',lit.slice(0,4).every(v=>v>90)&&lit.slice(4).every(v=>v<60),lit);
  await run("selOnly(layers[0]);vcPick(sel,[vcShapes(sel)[0].uid]);panelBuild()");await sl(100);await shot('vector-shape');
  const val=ks=>run(`const v=vcShapes(sel)[0].values;return ${JSON.stringify(ks)}.map(k=>v[k])`);
  const v0=await val(['sh_x','sh_y']),to=[M[0]+90,M[1]+40];await drag(M,to);const M2=await mid();ok('V: a dragged shape follows the pointer',near(M2,to,2),[M2,to]);
  ok('it moved in the layer, not the layer',(await run("return [sel.px,sel.py,sel.pz]"))[2]===150&&(await val(['sh_x']))[0]>v0[0]+50);
  await key('Control+z');ok('one undo',near(await val(['sh_x','sh_y']),v0,.01));
  await move(...M);await key('g');await move(M[0]+60,M[1]-30);await key('x');await sl(50);const lk=await val(['sh_x','sh_y']);ok('G X: along the layer, its Y stays',lk[1]===v0[1]&&lk[0]!==v0[0],lk);await pg.mouse.click(...await at(M[0]+60,M[1]-30),{button:'right'});await sl(80);ok('right-click cancels',near(await val(['sh_x','sh_y']),v0,.01));
  await move(M[0]+60,M[1]);await key('s');await move(M[0]+120,M[1]);await pg.mouse.click(...await at(M[0]+120,M[1]));await sl(80);const sc=await val(['sh_sx','sh_sy']);ok('S scales the shape',Math.abs(sc[0]-200)<3&&Math.abs(sc[1]-200)<3,sc);await key('Control+z');
  await move(M[0]+60,M[1]);await key('r');await move(M[0],M[1]+60);await pg.mouse.click(...await at(M[0],M[1]+60));await sl(80);const r=await val(['sh_rot']);ok('R turns the shape',Math.abs(r[0]-90)<1,r);await key('Control+z');
  // single points
  await key('a');const c1=await corner(1),c1b=[c1[0]+30,c1[1]-25];await drag(c1,c1b);const c1c=await corner(1);ok('A: a dragged point follows the pointer',near(c1c,c1b,1.5),[c1c,c1b]);await shot('vector-point');
  // a new shape in the tilted layer
  await run("ViewTools.set('ellipse')");const a=[M[0]-60,M[1]-60],b=[M[0]+40,M[1]+40];await drag(a,b);const two=await run("const e=vcShapes(sel)[1],m=vcW(sel),v=e.values;return [vcAp(m,v.sh_x-v.sh_w/2,v.sh_y-v.sh_h/2),vcAp(m,v.sh_x+v.sh_w/2,v.sh_y+v.sh_h/2)]");ok('a new shape is drawn where the pointer goes',near(two[0],a,2)&&near(two[1],b,2),two);
  await run("ViewTools.set('select')");
  // blend modes: straight in front a 3D layer mixes as a 2D one, also cut in pieces
  await run("compNew({w:1000,h:500,fps:25,rs:0,re:99})");await run(solid('low','#3366aa',900,400));await run(solid('up','#cc8844',300,200,''));
  for(const m of ['multiply','overlay','difference','screen','darken']){await run(`for(const L of layers)c3Set(L,false);const u=layers.at(-1);u.blend='${m}';selOnly(null)`);const x=await px([[500,250],[200,250]]);await run("for(const L of layers)c3Set(L,true);dirty=true");const y=await px([[500,250],[200,250]]);await run("const u=layers.at(-1);u.ry=30;dirty=true");const z=await px([[470,250],[530,250]]);await run("layers.at(-1).ry=0");ok(m+' in 3D = in 2D, and the half behind is hidden',near(x[0],y[0],2)&&near(x[1],y[1],2)&&z.some(c=>near(c,x[0],3))&&z.some(c=>near(c,x[1],3)),[x,y,z])}
  await t.b.close()};
T.ui=async()=>{const t=await start('ui'),{ok,run,pg,key,move}=t;
  await run(solid('a','#ff0000',300,200)+'panelBuild();tlRender(true)');await sl(200);
  const rows=()=>pg.$$eval('#props .pldet .plabel',e=>e.map(x=>x.textContent.trim()));
  let r=await rows();ok('2D: a 3D switch, no Z',r.includes('3D')&&!r.includes('Position Z'),r);
  await pg.locator('#props .prow',{has:pg.locator('.plabel',{hasText:/^3D$/})}).locator('button[role=switch],.c-switch').first().click();await sl(150);r=await rows();
  ok('3D: the new rows',r.join().endsWith(',Colour,3D,Anchor,Anchor Z,Position,Position Z,Scale,Rotation,Rotation X,Rotation Y'),r);await t.shot('ui-layer');
  ok('the 3D view button is there',await run('return !c3B.hidden'));
  await run('c3NewCamera();panelBuild();tlRender(true)');await sl(200);r=await rows();ok('camera rows',r.join()==='Position,Position Z,Rotation X,Rotation Y,Rotation,Focal length,Look at,Depth of field',r);await t.shot('ui-camera');
  await run("sel.lookAt=layers[0].uid;sel.dof=true;panelBuild()");r=await rows();ok('Look at and depth of field',r.join()==='Position,Position Z,Rotation,Focal length,Look at,Depth of field,Focus on,Focus distance,Blur amount',r);await t.shot('ui-camera-dof');
  await pg.locator('.pldet .ng-lf').first().click();await sl(80);const list=await pg.$$eval('.ngdrop .mi',e=>e.map(x=>x.textContent.trim()));ok('Look at lists the layers, not itself',list.join()==='None,a',list);await key('Escape');
  await pg.mouse.click(...await pg.evaluate(()=>{const r=document.getElementById('c3btn').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]}));await sl(150);ok('the button opens the free view',await run("return !!c3FreeNow()&&c3B.getAttribute('aria-pressed')==='true'&&$('rulerbtn').disabled"));await t.shot('ui-free');
  ok('Settings lists the keys',await run("return KEYMAP.filter(k=>/Num 0/.test(k.k)).length===2&&KEYMAP.some(k=>k.k==='Z')"));
  await t.b.close()};

(async()=>{for(const k of process.argv.length>2?process.argv.slice(2):Object.keys(T))try{await T[k]()}catch(e){process.exitCode=1;console.log('FAIL '+k+' stopped: '+e.message.slice(0,500))}process.exit()})();
