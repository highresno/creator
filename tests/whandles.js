// The scale handles in the viewer (Magnus 2026-12-23): a corner follows the pointer, X and Y each by itself; Alt, before or during
// the drag, scales both by the same factor; Shift does nothing; Alt moves the anchor only from the anchor itself.
// Usage: node whandles.js (build with build.py --test, dist/ on port 8766)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']}),pg=await b.newPage({viewport:{width:1400,height:900}});let n=0,fails=0;const errs=[];pg.on('pageerror',e=>errs.push(e.message));
  await pg.route('**/*',r=>r.request().url().startsWith('http://localhost')?r.continue():r.abort());await pg.goto('http://localhost:8766/test.html');await pg.waitForFunction(()=>window.__ng&&window.CreateMedia,null,{timeout:20000});await sl(400);
  const E=x=>pg.evaluate(x=>__ng.ev(x),x),ok=(name,good,x)=>{n++;if(!good)fails++;console.log((good?'ok   ':'FAIL ')+name+(good?'':'  '+JSON.stringify(x)))};
  const scene=(o='',kind="lyNew('Solid')")=>E(`(()=>{closeMenu();selOnly(null);compNew();comp.w=960;comp.h=540;${kind};const L=sel;L.keys=null;L.px=480;L.py=270;if(L.kind==='Solid'){L.sx=.4;L.sy=.3}${o};selOnly(L);frameComp();panelBuild();AppHistory.done.length=0;dirty=true})()`).then(()=>sl(450));
  // handle i (0-3 corners from the top left, 4-7 edges from the top) in page px, and the scale of what the handles act on
  const at=i=>E(`(()=>{const L=gizSel(),r=cv.getBoundingClientRect(),q=shown(performance.now()),[ox,oy]=originOf(q),[x,y]=localToWorld(L,...HANDLES(L)[${i}]);return [r.left+(ox+x*q.zoom)/dpr,r.top+(oy+y*q.zoom)/dpr]})()`),S=()=>E('[gizSel().sx,gizSel().sy]');
  const K=pg.keyboard,M=pg.mouse,go=async(p,dx,dy)=>{await M.move(p[0]+dx,p[1]+dy,{steps:4});await sl(50)},grab=async(p,ox=0,oy=0)=>{await M.move(p[0]+ox,p[1]+oy);await M.down()};
  const near=(a,b,t=1.5)=>a.every((v,i)=>Math.abs(v-b[i])<=t),same=(s,t,e=.006)=>Math.abs(t[0]/s[0]-t[1]/s[1])<=e*Math.max(1/Math.abs(s[0]),1/Math.abs(s[1]));
  const follows=async(name,i=2,dx=50,dy=-22)=>{const p=await at(i),s=await S();await grab(p,2,-2);await go(p,dx+2,dy-2);const q=await at(i);await M.up();ok('the corner follows the pointer: '+name,near(q,[p[0]+dx,p[1]+dy])&&!near(await S(),s,.01),{q,want:[p[0]+dx,p[1]+dy]})};
  await scene();await follows('plain');ok('one undo step',await E('AppHistory.done.length')===1);
  for(const i of [0,1,3]){await scene();await follows('corner '+i,i,i===0?-30:30,20)}
  await scene('L.rot=35');await follows('turned');
  await scene('L.ax=L.w*.2;L.ay=L.h*.3');await follows('moved anchor');
  await scene("lyNew('Empty');const P=sel;P.rot=20;P.sx=1.4;L.parent=P.uid;L.px=L.py=0");await follows('in a parent');
  await scene('c3Toggle([L],true);L.ry=35;L.rx=15');await follows('3D');
  await scene('L.ax=L.w;L.ay=L.h/2');{const p=await at(2),s=await S();await grab(p,3,2);await go(p,60,25);const t=await S();await M.up();ok('an axis in line with the anchor stands still',t[0]===s[0]&&t[1]>s[1]*1.05&&t[1]<s[1]*3,{s,t})}
  await scene('L.ax=L.w;L.ay=L.h');{const p=await at(2),s=await S();await K.down('Alt');await grab(p,3,2);await go(p,60,25);await M.up();await K.up('Alt');ok('the corner the anchor is on',near(await S(),s,0),await S())}
  await scene();{const p=await at(2),s=await S(),a=await E('[sel.ax,sel.ay]');await grab(p);await go(p,60,5);const free=await S();await K.down('Alt');await sl(60);const alt=await S();await K.up('Alt');await sl(60);const back=await S();await M.up();
    ok('Alt during the drag: even at once, without moving the pointer',!same(s,free)&&same(s,alt)&&alt[0]>s[0]*1.02,{s,free,alt});ok('let go of Alt: free again',near(free,back,.001),{free,back});ok('the anchor is where it was',near(a,await E('[sel.ax,sel.ay]'),0))}
  await scene();{const p=await at(2),s=await S(),a=await E('[sel.ax,sel.ay]');await K.down('Alt');await grab(p);await go(p,60,5);await M.up();await K.up('Alt');const t=await S();ok('Alt before the drag: even, the anchor stays',same(s,t)&&t[0]>s[0]*1.02&&near(a,await E('[sel.ax,sel.ay]'),0),{s,t})}
  await scene();{const p=await at(2),s=await S();await K.down('Alt');await K.down('Control');await grab(p);await go(p,60,5);await M.up();await K.up('Control');await K.up('Alt');const t=await S();ok('Alt + Ctrl: 5 % steps, still even',same(s,t)&&Math.abs(t[0]*20-Math.round(t[0]*20))<.01&&t[0]!==s[0],{s,t})}
  await scene();{const p=await at(2);await grab(p);await go(p,60,5);const f=await S();await K.down('Shift');await sl(60);const t=await S();await K.up('Shift');await M.up();ok('Shift does nothing',near(f,t,0),{f,t})}
  await scene();{const p=await at(5),s=await S();await grab(p);await go(p,40,30);const f=await S();await K.down('Shift');await sl(50);const sh=await S();await K.up('Shift');await K.down('Alt');await sl(50);const t=await S();await K.up('Alt');await M.up();ok('an edge: one axis, Shift nothing, Alt both',f[0]>s[0]&&f[1]===s[1]&&near(f,sh,0)&&same(s,t)&&t[1]>s[1],{s,f,sh,t})}
  await scene();{const p=await at(2),s=await S();await grab(p);await go(p,60,25);await M.down({button:'right'});await M.up({button:'right'});await M.up();await sl(60);ok('right-click takes it back',near(await S(),s,0)&&await E('AppHistory.done.length')===0,await S())}
  // the anchor: Alt, and only from the anchor itself
  const an=()=>E(`(()=>{const r=cv.getBoundingClientRect(),q=shown(performance.now()),[ox,oy]=originOf(q),[x,y]=c3Anc(sel);return [r.left+(ox+x*q.zoom)/dpr,r.top+(oy+y*q.zoom)/dpr]})()`),A=()=>E('[sel.ax,sel.ay]'),alt=async(p,ox,oy,dx,dy)=>{await K.down('Alt');await grab(p,ox,oy);if(dx||dy)await go(p,ox+dx,oy+dy);await M.up();await K.up('Alt');await sl(40)};
  for(const [name,o] of [['plain',''],['turned','L.rot=30'],['3D','c3Toggle([L],true);L.ry=35'],['in a parent',"lyNew('Empty');const P=sel;P.rot=20;L.parent=P.uid;L.px=L.py=0"]]){await scene(o);const p=await an(),c=await at(2),a=await A();
    await alt(p,8,-6,0,0);ok('Alt+click on the anchor leaves it: '+name,near(a,await A(),0)&&await E('AppHistory.done.length')===0,await A());
    await alt(p,8,-6,30,18);ok('Alt+drag on the anchor: it follows, the layer stays: '+name,near(await an(),[p[0]+30,p[1]+18])&&near(await at(2),c)&&await E('AppHistory.done.length')===1,{a:await an(),p,c:await at(2)})}
  await scene();{const p=await an(),a=await A();await alt(p,40,25,30,10);await alt(p,40,25,0,0);ok('Alt anywhere else leaves the anchor',near(a,await A(),0)&&await E('AppHistory.done.length')===0,await A())}
  await scene("lyNew('Solid');sel.name='other';sel.sx=sel.sy=.1;sel.px=150;sel.py=100");{const r=await E("(()=>{const r=cv.getBoundingClientRect(),q=shown(performance.now()),[ox,oy]=originOf(q);return [r.left+(ox+150*q.zoom)/dpr,r.top+(oy+100*q.zoom)/dpr]})()");await alt(r,0,0,0,0);ok('Alt+click on another layer selects it',await E('sel.name')==='other')}
  await scene('L.ax=L.w;L.ay=L.h/2');{const p=await an(),a=await A(),s=await S();await grab(p);await go(p,0,0);await go(p,30,0);await M.up();const f=await A();await alt(p,0,0,-30,0);ok('on an edge: without Alt the edge, with Alt the anchor',near(a,f,0)&&!near(a,await A(),1)&&near(await S(),s,.001),{a,f,n:await A(),s:await S()})}
  await scene();{const p=await an();await M.move(p[0]+10,p[1]);const o=await E("gizHot&&gizHot.op");await K.down('Alt');await sl(40);const w=await E("gizHot&&gizHot.op");await K.up('Alt');await sl(40);ok('it lights up as Alt goes down',!o&&w==='anchor'&&!await E('gizHot'),[o,w])}
  await scene();{const p=await an(),a=await A();await K.down('Alt');await grab(p);await go(p,40,20);await M.down({button:'right'});await M.up({button:'right'});await M.up();await K.up('Alt');ok('right-click takes the anchor back',near(a,await A(),0))}
  await scene();{const p=await at(2),s=await S();await M.move(p[0]-20,p[1]-20);await K.press('s');await go(p,30,-10);await M.click(p[0]+30,p[1]-10);const t=await S();ok('S scales evenly',same(s,t)&&t[0]!==s[0],{s,t})}
  // a small layer: the handles give way, a tiny one has only a frame, and it is easy to catch
  const zoom=async px=>{await E(`(()=>{const b=aabb(gizSel()),z=${px}*dpr/Math.min(b.w,b.h);fitMode=false;settle();cam={zoom:z,cx:b.x+b.w/2,cy:b.y+b.h/2};dirty=true})()`);await M.move(5,5);await sl(350)};
  const hot=async(p,ox=0,oy=0,k)=>{if(k)await K.down(k);await M.move(p[0]+ox,p[1]+oy);await sl(40);const o=await E('gizHot&&gizHot.op+(gizHot.handle??"")');if(k)await K.up(k);return o},name=()=>E("sel?sel.name:''");
  await scene();await zoom(120);ok('large: corner, edge, anchor',await hot(await at(2))==='scale2'&&await hot(await at(4))==='scale4'&&await hot(await an(),0,0,'Alt')==='anchor');
  await zoom(34);ok('small: the corner is there, the short edge is not',await hot(await at(2))==='scale2'&&await hot(await at(5))!=='scale5',[await hot(await at(2)),await hot(await at(5))]);await follows('a small layer',2,9,6);
  await scene();await zoom(12);ok('tiny: nothing to grab, not even the anchor',!await hot(await at(2))&&!await hot(await at(2),6,6)&&!await hot(await an(),0,0,'Alt'));
  {const p=await at(1),n0=await name();await E('selOnly(null)');await M.click(p[0]+2,p[1]-2);ok('tiny: a click just outside the picture catches it',await name()===n0,await name())}
  {await E('selOnly(null)');const r=await E("(()=>{const r=cv.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]})()");await M.click(r[0]+60,r[1]);ok('tiny: a click further away does not',await name()==='')}
  await scene();await zoom(12);{const p=await an(),x=await E('sel.px');await M.move(p[0],p[1]);await K.press('g');await go(p,30,0);await M.click(p[0]+30,p[1]);ok('tiny: G moves it',await E('sel.px')>x+20)}
  await scene();await zoom(12);{const p=await an(),s=await S();await M.move(p[0]+20,p[1]);await K.press('s');await go(p,40,0);await M.click(p[0]+40,p[1]);const t=await S();ok('tiny: S scales it',t[0]>s[0]*1.3,{s,t})}
  await scene("L.sx=.5;L.sy=.004");ok('a long thin layer keeps its corners',!!await hot(await at(2)),await hot(await at(2)));
  await scene('',"lyNew('Empty')");await zoom(5);{const p=await an();await E('selOnly(null)');await M.click(p[0]+6,p[1]+5);ok('a tiny Empty is caught in its frame',await E('sel&&sel.kind')==='Empty')}
  await scene('c3Toggle([L],true)');await zoom(120);ok('3D: the arrows are there',(await E("c3Arrows(shown(performance.now()),...originOf(shown(performance.now()))).length"))===3);await zoom(12);ok('3D: and gone on a tiny layer',(await E("c3Arrows(shown(performance.now()),...originOf(shown(performance.now()))).length"))===0&&!await hot(await at(2)));
  // shapes, masks and text boxes
  const shape="lyNew('Vector');const e=vcMakeShape(sel,'rect',{sh_x:300,sh_y:200,sh_w:220,sh_h:140});sel.effects.push(e);window.__e=e.uid";
  await scene('',shape).catch(e=>ok('scene: shape',false,e.message));await E('void(vcPick(sel,[vcShapes(sel)[0].uid]),dirty=true)');await sl(200);ok('a shape has the handles',await E('!!gizSel().giz'));await follows('a shape');
  {const p=await at(2),s=await S();await K.down('Alt');await grab(p);await go(p,40,3);await M.up();await K.up('Alt');const t=await S();ok('a shape: Alt scales evenly',same(s,t)&&t[0]!==s[0],{s,t})}
  await scene();await E("void(mskDraw(sel,'rect',{sh_x:200,sh_y:150,sh_w:180,sh_h:120}),dirty=true)");await sl(200);ok('a mask has the handles',await E('!!gizSel().giz'));await follows('a mask');
  await scene("L.effects[0].values.text='Hei';L.effects[0].values.box='fixed';L.effects[0].values.box_w=300;L.effects[0].values.box_h=150;txMeasureLayer(L);txEnd()","txNew(null)");
  {const p=await at(2),s=await S(),w=await E('sel.w');await K.down('Alt');await grab(p);await go(p,40,10);await M.up();await K.up('Alt');ok('a text box: the box, not the scale',near(await S(),s,0)&&await E('sel.w')>w+5,[await S(),w,await E('sel.w')])}
  if(errs.length){fails++;console.log('PAGE ERRORS',[...new Set(errs)].slice(0,5))}
  await b.close();console.log(`${n} tests, ${fails} failed`);process.exit(fails?1:0)})();
