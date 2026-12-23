// Nodes: the Transform node. Its own transform on top of the layer's, the rows of Properties, sockets per field, nothing cut.
// Needs dist/ on 8766 (see README).
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|WebGL/.test(m.text())&&!/Performance/.test(m.text()))errs.push(m.text())});
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(name,got,want)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',name,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
await require('./_media.js')(pg,'Test video');
const p=await pg.$eval('.tl-bar',b=>{const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(...p);await sl(300);
const add=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(250);await pg.keyboard.press('Enter');await sl(400)};
await add('effect nodes');await add('show effect nodes');await sl(400);
const build=async(fn,...a)=>{await E('(...a)=>{ngPath=[];ngShown=null;ngEdit("t",g=>{g.nodes=g.nodes.filter(n=>["in","out"].includes(n.type));g.inputs=[];const o=g.nodes.find(n=>n.type==="out"),i=g.nodes.find(n=>n.type==="in");o.inp={};('+fn+')(g,(t,v={},vin={},inp={})=>{const n=ngNewNode(g,t,300,0);Object.assign(n.values,v);n.vin=vin;n.inp=inp;return n},i,o)})}',...a);await sl(350)};
// display values (0..255) at points of the layer's picture
const px=(...at)=>E(at=>{const L=sel;return at.map(([x,y])=>{const a=new Uint8Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,L.fxOut.fb);fxRead(Math.floor(L.fxOut.w*x),Math.floor(L.fxOut.h*y),1,1,a);return [...a]})},at);
const grey=async(v,name)=>{const [c]=await px([.5,.5]);ok(name,Math.abs(c[0]-v*255)<=2||c,true)};
const val=(t,pid)=>E((t,pid)=>{const g=ngTarget().g;return ngVal(ngTarget().e,g.nodes.find(n=>n.type===t),pid,g)},t,pid);

const near=(a,c,t=4)=>a.every((v,i)=>Math.abs(v-c[i])<=t)||a;
const size=await E(()=>[sel.w,sel.h]);const [W,H]=size;
const RED=[255,0,0,255],BLUE=[0,0,255,255],CLEAR=[0,0,0,0];
// where the red is, as fractions of the layer
const at=async(name,v,pts)=>{await build(`(g,n,i,o)=>{o.inp.in=n('transform',${JSON.stringify(v)},{},{in:n('color',{color_v:'#FF0000'}).id}).id}`);const c=await px(...pts.map(p=>[p[0],p[1]]));ok(name,c.map((x,i)=>near(x,pts[i][2]?RED:CLEAR)).every(x=>x===true)||c,true)};
await build(`(g,n,i,o)=>{o.inp.in=i.id}`);const plain=await px([.5,.5],[.1,.2],[.9,.7]);
await build(`(g,n,i,o)=>{o.inp.in=n('transform',{},{},{in:i.id}).id}`);ok('untouched = nothing changes',await px([.5,.5],[.1,.2],[.9,.7]),plain);
ok('its values',await E(()=>{const n=ngTarget().g.nodes.find(n=>n.type==='transform');return nodeParams(n).map(p=>[p.id,p.default])}),[['opacity',100],['anchor_x',0],['anchor_y',0],['position_x',0],['position_y',0],['scale_x',100],['scale_y',100],['rotation',0]]);
await at('Scale 50 around the middle',{scale_x:50,scale_y:50},[[.5,.5,1],[.27,.27,1],[.23,.5,0],[.5,.77,0]]);
await at('Position in layer pixels',{scale_x:50,scale_y:50,position_x:W/4},[[.75,.5,1],[.98,.5,1],[.48,.5,0]]);
await at('Position down',{scale_x:50,scale_y:50,position_y:H/4},[[.5,.98,1],[.5,.48,0]]);
await at('Anchor is a pivot: does not move the picture',{anchor_x:300,anchor_y:-200},[[.02,.02,1],[.98,.98,1]]);
await at('Anchor in a corner, scaled',{anchor_x:-W/2,anchor_y:-H/2,scale_x:50,scale_y:50},[[.02,.02,1],[.48,.48,1],[.52,.5,0]]);
await at('Rotation 90',{rotation:90,scale_x:50,scale_y:50},[[.5,.5,1],[.5+.23*H/W,.5,1],[.5+.27*H/W,.5,0]]);
await build(`(g,n,i,o)=>{o.inp.in=n('transform',{opacity:50},{},{in:n('color',{color_v:'#FF0000'}).id}).id}`);ok('Opacity 50',(await px([.5,.5]))[0][3],128);
// the same picture as the layer's own Transform
await build(`(g,n,i,o)=>{o.inp.in=n('transform',{scale_x:20,scale_y:20},{},{in:i.id}).id}`);const small=await px([.5,.5]);ok('made small without skipping pixels',small[0][3],255);
// outside the layer: grows by what the comp can show, comes back uncut after a second Transform
await E(()=>{sel.sx=sel.sy=.25;sel.px=comp.w/2;sel.py=comp.h/2;dirty=true});
await build(`(g,n,i,o)=>{o.inp.in=n('transform',{position_x:${W}},{},{in:n('color',{color_v:'#FF0000'}).id}).id}`);
ok('moved a whole width: the buffer grows',await E(()=>sel.fxGrow[0]>=sel.w*.9),true);{const g=await E(()=>sel.fxGrow[0]/(sel.w+2*sel.fxGrow[0]));const c=await px([.5,.5],[1-g/2,.5]);ok('  and it is all there',[near(c[0],CLEAR),near(c[1],RED)],[true,true])}
await E(()=>{sel.sx=sel.sy=1;dirty=true});
await build(`(g,n,i,o)=>{const a=n('transform',{position_x:${W*.8}},{},{in:i.id});o.inp.in=n('transform',{position_x:${-W*.8}},{},{in:a.id}).id}`);{const g=await E(()=>sel.fxGrow[0]/sel.w),x=u=>(g+u)/(1+2*g);ok('out and back: nothing cut',[g>.7,...(await px([x(.02),.5],[x(.98),.5])).map(c=>c[3])],[true,255,255])};
await build(`(g,n,i,o)=>{o.inp.in=n('transform',{position_x:400},{},{in:i.id}).id}`);ok('a layer that fills the comp does not grow for what cannot be seen',await E(()=>sel.fxGrow),await E(()=>{const c=ngSeenPast(sel);return c.map(v=>Math.ceil(v/32)*32)}));
// the layer's own Transform is left alone
ok('the layer is not touched',await E(()=>[sel.px===comp.w/2,sel.rot,sel.sx]),[true,0,1]);
// ---------- the rows ----------
await build(`(g,n,i,o)=>{const t=n('transform',{},{},{in:i.id});i.x=0;t.x=400;t.y=0;o.x=900;o.inp.in=t.id}`);await E(()=>{const t=ngTarget().g.nodes.find(n=>n.type==='transform');window.__t=t.id;ngFrame()});await sl(300);
ok('rows, fields and sockets',await E(()=>[...ngEl({id:__t}).querySelectorAll('.prow')].map(r=>[r.querySelector('.plabel').innerText.trim(),r.querySelectorAll('.nf').length,r.querySelectorAll('.slink').length,[...r.querySelectorAll('.ng-sock')].map(s=>s.dataset.n).join()])),
  [['Opacity',1,0,'opacity'],['Anchor',2,1,'anchor_x,anchor_y'],['Position',2,1,'position_x,position_y'],['Scale',2,1,'scale_x,scale_y'],['Rotation',2,0,'rotation']]);
await pg.screenshot({path:'/tmp/wnodetransform.png'});
const vals=()=>E(()=>{const n=ngNode(ngTarget().g,__t);return Object.values(n.values)});
const type=async(row,i,v)=>{const q=await E((row,i)=>{const r=ngEl({id:__t}).querySelectorAll('.prow')[row].querySelectorAll('.nf')[i].getBoundingClientRect();return [r.right-8,r.top+r.height/2]},row,i);await pg.mouse.click(...q);await sl(120);await pg.keyboard.press('Control+a');await pg.keyboard.type(String(v));await pg.keyboard.press('Enter');await sl(200)};
await type(3,0,50);ok('Scale is linked',await vals(),[100,0,0,0,0,50,50,0]);
await type(2,0,120);ok('Position is not',await vals(),[100,0,0,120,0,50,50,0]);
await type(4,0,1);await type(4,1,45);ok('one turn and 45 degrees',await vals(),[100,0,0,120,0,50,50,405]);
{const q=await E(()=>{const r=ngEl({id:__t}).querySelectorAll('.prow')[4].querySelectorAll('.nf')[1].getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]}),got=[];await pg.mouse.move(...q);await pg.mouse.down(); // past a round and back again: one angle
  let c=0;for(const t of [800,-900,0]){while(c!==t){c+=Math.sign(t-c)*50;await pg.mouse.move(q[0]+c,q[1])}got.push(await E(()=>ngNode(ngTarget().g,__t).values.rotation))}await pg.mouse.up();await sl(100);ok('dragging the degrees past a round and back',got,[805,-45,405])}
const link=row=>E(row=>{ngEl({id:__t}).querySelectorAll('.prow')[row].querySelector('.slink').click()},row);
await link(3);await sl(200);await type(3,0,80);ok('unlinked',await vals(),[100,0,0,120,0,80,50,405]);await pg.keyboard.press('Control+z');await sl(150);await pg.keyboard.press('Control+z');await sl(200);
ok('undo takes the value, then the link',await E(()=>{const n=ngNode(ngTarget().g,__t);return [n.values.scale_x,n.links?.scale??true]}),[50,true]);
await link(2);await sl(200);await type(2,1,30);ok('Position linked moves by the same',await vals(),[100,0,0,150,30,50,50,405]);
// one of a pair from a cable, the other by hand; a picture counts as its average
await E(()=>ngEdit('t',g=>{const v=ngNewNode(g,'value',0,300);v.values.value=2;ngNode(g,__t).vin.scale_x=v.id}));await sl(250);
ok('2 into Scale X = 200 %, Y keeps its own',await E(()=>{const n=ngNode(ngTarget().g,__t);return [ngVal(null,n,'scale_x',ngTarget().g),ngVal(null,n,'scale_y',ngTarget().g)]}),[200,50]);
await type(3,1,70);ok('  Y can still be typed',(await vals()).slice(5,7),[50,70]);await pg.screenshot({path:'/tmp/wnodetransform2.png'});
await E(()=>{ngSel=new Set([__t]);ngHideUnused()});await sl(200);ok('Ctrl+H keeps the linked row',await E(()=>[...ngEl({id:__t}).querySelectorAll('.prow')].map(r=>[...r.querySelectorAll('.ng-sock')].map(s=>s.dataset.n).join())),['scale_x']);await E(()=>ngHideUnused());
await E(()=>ngEdit('t',g=>{const w=ngNewNode(g,'color',0,500);w.values.color_v='#808080';const m=ngNewNode(g,'noise',0,600),x=ngNewNode(g,'gradient_map',0,700);x.values.ramp={stops:[{p:0,c:'#808080'},{p:1,c:'#808080'}]};x.inp.in=m.id;ngNode(g,__t).vin.opacity=x.id}));await sl(400);
ok('a picture into Opacity = its average',await E(()=>Math.round(ngVal(ngTarget().e,ngNode(ngTarget().g,__t),'opacity',ngTarget().g))),50);
// exposed, keyed
await E(()=>ngEdit('t',g=>{const n=ngNode(g,__t);n.vin={};ngExpose(g,n,nodeParams(n).find(p=>p.id==='position_x'))}));await sl(200);ok('one field as an input',await E(()=>ngTarget().g.inputs.map(i=>[i.name,i.p.row??null])),[['Position X',null]]);
await E(()=>{const n=ngNode(ngTarget().g,__t);keyGroup(sel,ngKeyId(ngTarget().g,n,'rotation'),true);T=20;evalAll();keyGroup(sel,ngKeyId(ngTarget().g,n,'rotation'),true)});ok('Rotation can be keyed',await E(()=>ngNode(ngTarget().g,__t).keys.rotation.length),2);
await pg.mouse.move(...await E(()=>{const r=ngView.getBoundingClientRect();return [r.left+60,r.bottom-20]}));await pg.keyboard.press('Shift+A');await sl(150);await pg.keyboard.type('transform');await sl(150);ok('Shift+A finds it',(await pg.locator('.si .t b').first().textContent()),'Transform');await pg.keyboard.press('Escape');
ok('page errors',[...new Set(errs)].slice(0,4),[]);
console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})();
