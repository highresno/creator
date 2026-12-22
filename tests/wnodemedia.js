// Nodes: Image (picture and video from Media) and Time Offset.
// Needs dist/ on 8766 (see README).
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(name,got,want)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',name,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
await require('./_media.js')(pg,'Test video');
const p=await pg.$eval('.tl-bar',b=>{const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(...p);await sl(300);
const add=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(250);await pg.keyboard.press('Enter');await sl(400)};
await add('effect nodes');await add('show effect nodes');await sl(400);
// build: fn(g, new node, in, out) edits a graph holding only Input and Output
const build=(fn,...a)=>E('(...a)=>{ngPath=[];ngShown=null;ngEdit("t",g=>{g.nodes=g.nodes.filter(n=>["in","out"].includes(n.type));const o=g.nodes.find(n=>n.type==="out"),i=g.nodes.find(n=>n.type==="in");o.inp={};('+fn+')(g,(t,v={},vin={},inp={})=>{const n=ngNewNode(g,t,300,0);Object.assign(n.values,v);n.vin=vin;n.inp=inp;return n},i,o)})}',...a);
const drawn=()=>pg.evaluate(()=>new Promise(r=>{let k=4;const f=()=>k--?requestAnimationFrame(f):r();f()})); // some frames later, however slow they are
// display values (0..255) at the middle and near the left edge of the layer's picture
const at=async(...pts)=>{await drawn();return E(pts=>{const L=sel;return pts.map(([x,y])=>{const a=new Uint8Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,L.fxOut.fb);gl.readPixels(Math.min(L.fxOut.w-1,Math.floor(L.fxOut.w*x)),Math.floor(L.fxOut.h*y),1,1,gl.RGBA,gl.UNSIGNED_BYTE,a);return [...a]})},pts)};
const near=(a,c,t=3)=>!!a&&a.every((v,i)=>Math.abs(v-c[i])<=t);
const like=(a,b,t=4)=>a.every((c,i)=>near(c,b[i],t))||a;
// the whole picture as a short list of numbers
const sig=async()=>{await drawn();return E(()=>{const t=sel.fxOut,a=new Uint8Array(t.w*t.h*4);gl.bindFramebuffer(gl.FRAMEBUFFER,t.fb);gl.readPixels(0,0,t.w,t.h,gl.RGBA,gl.UNSIGNED_BYTE,a);const o=[];for(let i=0;i<a.length;i+=4*9973)o.push(a[i],a[i+1],a[i+2]);return o})};
const far=(a,b)=>a.reduce((s,v,i)=>s+Math.abs(v-b[i]),0)/a.length;
// until every video stands on its frame: decoding is slow here
const still=async()=>{for(let i=0,ok=0;i<60&&ok<3;i++){await sl(100);await drawn();ok=await E(()=>[sel.video,...[...ngPlayers.values()].filter(p=>performance.now()-p.used<3000).map(p=>p.video)].every(v=>!v||!v.seeking&&v.readyState>=2))?ok+1:0}};
const go=async f=>{await E(f=>{T=f;evalAll()},f);await still()};
await E(()=>{const n=sel.out-sel.in;sel.in=0;sel.out=n;evalAll();tlRender(true)});
await E(()=>{const G=document.createElement('canvas');G.width=200;G.height=200;const x=G.getContext('2d');x.fillStyle='#00FF00';x.fillRect(0,0,200,200);window.__img={id:'t1',name:'Green',url:G.toDataURL(),kind:'image'}});
// ---------- Image ----------
const img=async fit=>{await build(`(g,n,i,o)=>{o.inp.in=n('image',{im_src:__img,im_fit:'${fit}'}).id}`);await sl(300);return at([.5,.5],[.25,.5],[.02,.5])};
const N=[0,255,0,255],C=[0,0,0,0];
ok('Image: Fit',like(await img('fit'),[N,N,C]),true);ok('Fill',like(await img('fill'),[N,N,N]),true);ok('Stretch',like(await img('stretch'),[N,N,N]),true);ok('Original size',like(await img('original'),[N,C,C]),true);
ok('the field lists media',await E(()=>{const n=ngTarget().g.nodes.find(n=>n.type==='image');return (CreateMedia.list().map(x=>CreateMedia.item(x.id)).filter(ngMediaOk).length>0)&&!!ngEl({id:n.id}).querySelector('.ng-lf')}),true);
await build("(g,n,i,o)=>{const m=CreateMedia.list().map(x=>CreateMedia.item(x.id)).find(m=>m.kind==='video');window.__v=ngMediaVal(m);const x=n('image',{im_src:__v});for(const p of nodeParams(x))x.values[p.id]??=p.default;o.inp.in=x.id}");await sl(700);await go(0);
const v0=await sig();await go(40);const v40=await sig();ok('a video follows the playhead',[far(v0,v40)>1,await E(()=>{const p=[...ngPlayers.values()].find(p=>p.video);return Math.abs(p.video.currentTime-40.5/comp.fps)<.03})],[true,true]);
await E(()=>play(true));await sl(700);ok('  plays while the comp plays',await E(()=>[...ngPlayers.values()].some(p=>p.video&&!p.video.paused)),true);await E(()=>play(false));await sl(500);
ok('  and stops with it',await E(()=>[...ngPlayers.values()].every(p=>!p.video||p.video.paused)),true);
// ---------- Time Offset ----------
await build("(g,n,i,o)=>{o.inp.in=i.id}");await go(40);const real40=await sig();await go(10);const real10=await sig();
await build("(g,n,i,o)=>{o.inp.in=n('time_offset',{to_frames:-30},{},{in:i.id}).id}");await go(40);await E(()=>{dirty=true});await still();const off=await sig();
ok('Time Offset: the layer\'s own video 30 frames earlier',[far(off,real10)<1.5||far(off,real10),far(real10,real40)>1],[true,true]);
ok('the layer itself is where it was',await E(()=>[T,Math.abs(sel.video.currentTime-40.5/comp.fps)<.05]),[40,true]);
await build("(g,n,i,o)=>{const s=n('scene_time'),m=n('math',{math_op:'multiply',math_b:.01},{math_a:s.id+':frame'}),c=n('combine_color',{},{cc_r:m.id}),f=n('time_offset',{to_frames:20},{},{in:c.id});o.inp.in=f.id}");await go(30);
ok('numbers and time inside the graph',like(await at([.5,.5]),[[128,0,0,255]]),true);
await build("(g,n,i,o)=>{const c=n('color'),x=n('exposure',{},{},{in:c.id});x.keys={exposure:[{f:0,v:{v:-20}},{f:50,v:{v:0}}]};o.inp.in=n('time_offset',{to_frames:50},{},{in:x.id}).id}");await go(0);
ok('keyframes in the graph',[like(await at([.5,.5]),[[255,255,255,255]]),await E(()=>ngTarget().g.nodes.find(n=>n.type==='exposure').values.exposure)],[true,-20]);
await build("(g,n,i,o)=>{const c=n('color'),x=n('exposure',{},{},{in:c.id});x.keys={exposure:[{f:0,v:{v:-20}},{f:50,v:{v:0}}]};const a=n('time_offset',{to_frames:25},{},{in:x.id});o.inp.in=n('time_offset',{to_frames:25},{},{in:a.id}).id}");await go(0);
ok('two after each other add up',like(await at([.5,.5]),[[255,255,255,255]]),true);
await E(()=>{const e=newInstance('invert');sel.effects.unshift(e);e.values.amount=0;sel.keys={...sel.keys};panelBuild();dirty=true});
await build("(g,n,i,o)=>{o.inp.in=n('time_offset',{to_frames:-30},{},{in:i.id}).id}");await go(40);await still();ok('with an effect above',far(await sig(),real10)<1.5,true);
await E(()=>{sel.effects[0].values.amount=100;dirty=true});await still();ok('  which is part of it',far((await sig()).map(v=>255-v),real10)<2.5,true);
ok('page errors',errs,[]);
console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})();
