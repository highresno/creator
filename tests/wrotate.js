// Rotation is ONE angle shown as rounds + degrees: a drag past a round and back again, in Properties, the timeline, the Transform
// effect and with R / the corners in the viewer, on one and three layers. Needs dist/ on 8766 (build.py --test).
// Usage: node wrotate.js [1|3|view]: fields on one layer, on three layers, the viewer. The three can run side by side; none = all.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1400,height:1100}});pg.setDefaultTimeout(5000);
const errs=[];let bad=0;pg.on('pageerror',e=>errs.push(e.message));
const ok=(n,got,want)=>{const g=JSON.stringify(got),w=JSON.stringify(want),y=g===w;if(!y)bad++;console.log(y?'ok  ':'FAIL',n,y?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html');await pg.waitForFunction(()=>window.__ng&&window.CreateMedia,null,{timeout:20000});await sl(500);
const E=x=>pg.evaluate(x=>__ng.ev(x),x);
const scene=(n,more='')=>E(`(()=>{closeMenu();compNew();for(let i=0;i<${n};i++){lyNew('Solid');sel.rot=i*10}selList([...layers]);sel=layers[0];${more};tlFit();panelBuild();tlRender(true);AppHistory.done.length=0;dirty=true})()`);
const rot=(k='L.rot')=>E(`layers.map(L=>${k})`);
// drags a field to each of the distances in turn, one held drag; .5 degree a pixel, .02 round a pixel
const drag=async(loc,path,read,cancel)=>{const r=await loc.boundingBox(),x=r.x+r.width/2,y=r.y+r.height/2,out=[];let c=0;await pg.mouse.move(x,y);await pg.mouse.down();
  for(const t of path){while(c!==t){c+=Math.sign(t-c)*Math.min(50,Math.abs(t-c));await pg.mouse.move(x+c,y)}await sl(40);out.push(await read())}
  if(cancel){await pg.mouse.down({button:'right'});await pg.mouse.up({button:'right'})}await pg.mouse.up();await sl(60);return out};
const undo=async()=>{await pg.keyboard.press('Control+z');await sl(80)},steps=()=>E('AppHistory.done.length');
const DEG=[900,1700,100,0,-900,0,900],ROUNDS=[50,150,50,0,-100,0,50],plus=(l,n)=>l.map(d=>Array.from({length:n},(_,i)=>d+i*10));
const both=async(name,n,fields,read=rot)=>{for(const [what,i,path,want] of [['degrees',1,DEG,[450,850,50,0,-450,0,450]],['rounds',0,ROUNDS,[360,1080,360,0,-720,0,360]]]){
  ok(`${name}, ${what}: up, down, through zero`,await drag(fields().nth(i),path,read),plus(want,n));ok('  one step, taken back',[await steps(),(await undo(),await read())],[1,plus([0],n)[0]]);
  await drag(fields().nth(i),path.slice(0,2),read,true);ok('  a right-click takes it back',await read(),plus([0],n)[0])}};
const prop=()=>pg.locator('#pbody .prow:has(.plabel>span:text-is("Rotation"))').first().locator('.nf');
const part=process.argv[2],on=p=>!part||part===String(p);
for(const n of [1,3].filter(on)){const s=n>1?'three layers':'one layer';
  await scene(n);await both('Properties, '+s,n,prop);
  await scene(n,"tlRowSet(sel).add('rotation')");await both('timeline, '+s,n,()=>pg.locator('.tl-pc .nf'));
  await scene(n,"layers.forEach((L,i)=>{const e=newInstance('transform');e.values.rotation=i*10;L.effects=[e]});sel.fxExp=sel.view=P.selected=sel.effects[0].uid;sel.pick=[sel.fxExp]");
  await both('Transform effect, '+s,n,()=>pg.locator('#props .prow:has(.plabel>span:text-is("Rotation"))').last().locator('.nf'),()=>rot('L.effects[0].values.rotation'))}
// a key under the playhead takes the new angle
if(on(1)){await scene(1,"tlRowSet(sel).add('rotation');setKey(sel,'rotation',T)");await drag(pg.locator('.tl-pc .nf').nth(1),[900,850],rot);ok('keyed: the key has the angle',await E("sel.keys.rotation.map(k=>k.v.rot)"),[425])}
// the viewer: R, and a drag outside a corner
const at=()=>E("(()=>{const r=cv.getBoundingClientRect(),q=shown(performance.now()),[ox,oy]=originOf(q);return [r.left+(ox+sel.px*q.zoom)/dpr,r.top+(oy+sel.py*q.zoom)/dpr]})()");
const turn=async(c,R,a0,path,read)=>{let a=0;const out=[];for(const t of path){while(a!==t){a+=Math.sign(t-a)*50;const w=(a0+a)*Math.PI/180;await pg.mouse.move(c[0]+R*Math.cos(w),c[1]+R*Math.sin(w))}await sl(40);out.push((await read()).map(v=>Math.round(v)))}return out};
const PATH=[800,100,-800,0,400],small='for(const L of layers)L.sx=L.sy=.2';
if(on('view')){for(const [name,n,more,axis,k] of [['R',1,'','','L.rot'],['R, three layers',3,'','','L.rot'],['R in 3D',1,'c3Toggle(layers,true)','','L.rot'],['R then X in 3D',1,'c3Toggle(layers,true)','x','L.rx']]){
  await scene(n,small+';'+more);await sl(150);const c=await at(),read=()=>rot(k);await pg.mouse.move(c[0]+120,c[1]);await pg.keyboard.press('r');if(axis)await pg.keyboard.press(axis);
  ok(name+': whole rounds, both ways',await turn(c,120,0,PATH,read),plus(PATH,n));
  if(name==='R'){await pg.keyboard.type('90');await sl(50);ok('  typed degrees',await read(),[90]);await pg.keyboard.press('Backspace');await pg.keyboard.press('Backspace');await sl(50);ok('  back to the pointer',(await read()).map(Math.round),[400])}
  await pg.keyboard.press('Enter');await sl(80);ok('  one step, taken back',[await steps(),(await undo(),await read())],[1,plus([0],n)[0]])}
{await scene(1,small);await sl(200);const c=await at(),h=await E("(()=>{const r=cv.getBoundingClientRect();const q=shown(performance.now()),[ox,oy]=originOf(q);return HANDLES(sel).map(([u,v])=>localToWorld(sel,u,v)).map(([x,y])=>[r.left+(ox+x*q.zoom)/dpr,r.top+(oy+y*q.zoom)/dpr])})()");
  const p=h&&h[0];if(!p)ok('corner found',false,true);else{const l=Math.hypot(p[0]-c[0],p[1]-c[1]),R=l+14,a0=Math.atan2(p[1]-c[1],p[0]-c[0])*180/Math.PI,w=a0*Math.PI/180;await pg.mouse.move(c[0]+R*Math.cos(w),c[1]+R*Math.sin(w));await pg.mouse.down();
    ok('from a corner: whole rounds, both ways',await turn(c,R,a0,PATH,rot),plus(PATH,1));await pg.mouse.up();await sl(60);ok('  one step, taken back',[await steps(),(await undo(),await rot())],[1,[0]])}}}
ok('no errors',errs,[]);console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})().catch(e=>{console.log('FAIL crash',e.message);process.exit(1)});
