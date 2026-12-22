// Nodes: Coordinates, Number Curve, Random, Boolean Math, Menu Switch: as numbers, per pixel, and in the panel.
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
const px=async()=>{await sl(350);return E(()=>{const L=sel,at=(x,y)=>{const a=new Uint8Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,L.fxOut.fb);gl.readPixels(Math.floor(L.fxOut.w*x),Math.floor(L.fxOut.h*y),1,1,gl.RGBA,gl.UNSIGNED_BYTE,a);return [...a]};return L.fxOut?[at(.5,.5),at(.1,.3)]:null})};
const near=(a,c,t=3)=>!!a&&a.every((v,i)=>Math.abs(v-c[i])<=t);
const val=type=>E(t=>{const {e,g}=ngTarget();return ngValOf(e,g,g.nodes.find(n=>n.type===t).id)},type);
const at=async(...pts)=>{await drawn();return E(pts=>{const L=sel;return pts.map(([x,y])=>{const a=new Uint8Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,L.fxOut.fb);gl.readPixels(Math.min(L.fxOut.w-1,Math.floor(L.fxOut.w*x)),Math.floor(L.fxOut.h*y),1,1,gl.RGBA,gl.UNSIGNED_BYTE,a);return [...a]})},pts)};
const like=(a,b,t=4)=>a.every((c,i)=>near(c,b[i],t))||a;
const G=v=>[v,v,v,255];
// ---------- Coordinates ----------
const co=async(mode,sock,pts)=>{await build(`(g,n,i,o)=>{o.inp.in=n('coordinates',{co_mode:'${mode}'}).id+':${sock}'}`);return at(...pts)};
ok('X from 0 to 1',like(await co('normalized','x',[[0,.5],[.5,.5],[.999,.5]]),[G(0),G(128),G(255)]),true);
ok('Y goes down',like(await co('normalized','y',[[.5,0],[.5,.5],[.5,.999]]),[G(0),G(128),G(255)]),true);
ok('X and Y as red and green',like(await co('normalized','xy',[[.999,0],[0,.999]]),[[255,0,0,255],[0,255,0,255]]),true);
ok('Distance: 0 in the middle, 1 in the corner',like(await co('normalized','dist',[[.5,.5],[0,0]]),[G(0),G(255)]),true);
ok('-1 to 1 is 0 in the middle',like(await co('uniform','y',[[.5,.5],[.5,.75],[.5,.999]]),[G(0),G(128),G(255)]),true);
await build("(g,n,i,o)=>{const x=n('coordinates',{co_mode:'pixels'}),m=n('compare',{cmp_b:100},{cmp_a:x.id+':x'});o.inp.in=m.id}");{const w=await E(()=>sel.w);ok('Pixels from the middle',like(await at([.5+95/w,.5],[.5+105/w,.5]),[G(0),G(255)]),true)}
// ---------- Number Curve ----------
const curve="{master:[[0,0],[.5,.9],[1,1]],r:[[0,0],[1,1]],g:[[0,0],[1,1]],b:[[0,0],[1,1]]}";
await build(`(g,n,i,o)=>{o.inp.in=n('number_curve',{nc_value:.5,nc_curve:${curve}}).id}`);ok('Number Curve on a number',+(await val('number_curve')).toFixed(3),.9);
await build(`(g,n,i,o)=>{o.inp.in=n('number_curve',{nc_curve:${curve}},{nc_value:n('coordinates').id+':x'}).id}`);ok('  and per pixel',like(await at([0,.5],[.5,.5],[.999,.5]),[G(0),G(230),G(255)]),true);
ok('its curve has no channels',await E(()=>{const d=ngEl({id:ngTarget().g.nodes.find(n=>n.type==='number_curve').id});return [d.querySelectorAll('.fxc-chip').length,d.querySelectorAll('canvas').length]}),[0,1]);
// ---------- Random ----------
const rnd=v=>build(`(g,n,i,o)=>{o.inp.in=n('random',${JSON.stringify(v)}).id}`);const seen=[];
for(const v of [{rnd_id:1},{rnd_id:1},{rnd_id:2},{rnd_seed:5},{rnd_min:5,rnd_max:6}]){await rnd(v);seen.push(await val('random'))}
ok('Random: same ID the same, another ID or seed another, inside Min and Max',[seen[0]===seen[1],seen[0]!==seen[2],seen[2]!==seen[3],seen[4]>=5&&seen[4]<=6],[true,true,true,true]);
await rnd({rnd_anim:true});{const a=await val('random');await E(()=>{T=7;evalAll()});ok('New every frame',a!==await val('random'),true);await E(()=>{T=0;evalAll()})}
ok('spread evenly',await E(()=>{const a=Array.from({length:4000},(_,i)=>ngRandom(i,0,0)),h=[0,0,0,0];a.forEach(x=>h[Math.min(3,Math.floor(x*4))]++);return h.every(n=>n>850&&n<1150)||h}),true);
await build("(g,n,i,o)=>{const c=n('voronoi',{vor_out:'color'});o.inp.in=n('random',{},{rnd_id:c.id}).id}");ok('a picture on ID = random per pixel',await E(()=>{const L=sel,a=new Uint8Array(L.fxOut.w*L.fxOut.h*4);gl.bindFramebuffer(gl.FRAMEBUFFER,L.fxOut.fb);gl.readPixels(0,0,L.fxOut.w,L.fxOut.h,gl.RGBA,gl.UNSIGNED_BYTE,a);const s=new Set();for(let i=0;i<a.length;i+=404)s.add(a[i]);return s.size>30}),true);
// ---------- Boolean Math ----------
const tab={and:'0001',or:'0111',not:'1100',xor:'0110',xnor:'1001',nand:'1110',nor:'1000',nimply:'0010',imply:'1101'};
ok('every operation',await E(()=>Object.fromEntries(Object.keys(NG_BOOLS).map(k=>[k,[[false,false],[false,true],[true,false],[true,true]].map(([a,b])=>+NODE_TYPES.boolean_math.value(p=>({bm_op:k,bm_a:a,bm_b:b})[p])).join('')]))),tab);
await build("(g,n,i,o)=>{const x=n('coordinates'),a=n('compare',{cmp_b:.3},{cmp_a:x.id+':x'}),b=n('compare',{cmp_b:.7,cmp_op:'less_than'},{cmp_a:x.id+':x'});o.inp.in=n('boolean_math',{},{bm_a:a.id,bm_b:b.id}).id}");
ok('And of two masks, per pixel',like(await at([.1,.5],[.5,.5],[.9,.5]),[G(0),G(255),G(0)]),true);
// ---------- Menu Switch ----------
await build("(g,n,i,o)=>{i.x=-400;o.x=900;const m=n('menu_switch',{ms_m1:.2,ms_m2:.8});window.__m=m.id;o.inp.in=m.id}");ok('Menu Switch: the picked item',[await val('menu_switch'),await E(()=>{ngEdit('p',g=>{ngNode(g,__m).values.ms_pick='m2'});return ngValOf(null,ngTarget().g,__m)})],[.2,.8]);
await E(()=>ngFrame());await sl(200);await pg.click(`.ng-node[data-id="${await E(()=>__m)}"] .ng-blockbtn`);await sl(250);
ok('Add item',await E(()=>[...ngEl({id:__m}).querySelectorAll('.prow .plabel')].map(x=>x.innerText.trim())),['Item','Item 1','Item 2','Item 3']);
await E(()=>ngEdit('l',g=>{const n=ngNode(g,__m),c=ngNewNode(g,'color',0,400);c.values.color_v='#FF0000';n.vin.ms_m3=c.id;n.values.ms_pick='m3'}));await sl(350);ok('a colour stays a colour',like(await at([.5,.5]),[[255,0,0,255]]),true);
{const q=await E(()=>{const r=ngEl({id:__m}).querySelectorAll('.prow')[1].querySelector('[data-rename],.plabel span:last-child, .plabel').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});await pg.mouse.dblclick(...q);await sl(200);await pg.keyboard.press('Control+a');await pg.keyboard.type('Day');await pg.keyboard.press('Enter');await sl(250)}
ok('double-click renames an item',await E(()=>ngItems(ngNode(ngTarget().g,__m)).map(x=>x.name)),['Day','Item 2','Item 3']);
await E(()=>{ngEdit('x',g=>{const n=ngNode(g,__m);ngExpose(g,n,nodeParams(n)[0])})});await sl(200);
ok('exposed: the layer has the same dropdown, also after a new item',await E(()=>{const e=ngTarget().e,g=ngTarget().g;ngItemAdd(ngNode(g,__m));const p=ngExposedParams(e)[0];return [p.type,p.options.map(o=>enumName(p,o))]}),['enum',['Day','Item 2','Item 3','Item 4']]);
await E(()=>ngItemDrop(ngNode(ngTarget().g,__m),'m3'));await sl(200);ok('Delete item takes its link too',await E(()=>{const n=ngNode(ngTarget().g,__m);return [ngItems(n).length,'ms_m3' in n.vin,'ms_m3' in n.values]}),[3,false,false]);
ok('  a layer that had it picked falls back to the first',await E(()=>{const {e,g}=ngTarget(),p=ngExposedParams(e)[0];return [enumName(p,'m3'),ngVal(e,ngNode(g,__m),'ms_pick',g)]}),['Day','m1']);await pg.screenshot({path:'/tmp/wnodenumbers.png'});await pg.keyboard.press('Control+z');await sl(200);ok('undo',await E(()=>[ngItems(ngNode(ngTarget().g,__m)).length,!!ngNode(ngTarget().g,__m).vin.ms_m3]),[4,true]);
ok('page errors',errs,[]);
console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})();
