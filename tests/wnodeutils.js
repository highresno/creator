// Effect Nodes: utility nodes, conversion between number / on-off / colour, a picture driving Mix, a node shown in the viewer.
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
// display values (0..255) at the middle and near the left edge of the layer's picture
const px=async()=>{await sl(350);return E(()=>{const L=sel,at=(x,y)=>{const a=new Uint8Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,L.fxOut.fb);gl.readPixels(Math.floor(L.fxOut.w*x),Math.floor(L.fxOut.h*y),1,1,gl.RGBA,gl.UNSIGNED_BYTE,a);return [...a]};return L.fxOut?[at(.5,.5),at(.1,.3)]:null})};
const near=(a,c,t=3)=>!!a&&a.every((v,i)=>Math.abs(v-c[i])<=t);

await build((g,n,i,o)=>{o.inp.in=n('color',{color_v:'#FF8000'}).id});let c=await px();ok('Color fills the picture',near(c&&c[0],[255,128,0,255]),true);
await build((g,n,i,o)=>{const a=n('separate_color',{color_v:'#FF8000'}),m=n('combine_color',{},{cc_r:a.id+':b',cc_g:a.id+':g',cc_b:a.id+':r'});o.inp.in=m.id});c=await px();ok('Separate + Combine swap channels',[near(c[0],[0,128,255,255]),c[0]],[true,c[0]]);
await build((g,n,i,o)=>{const a=n('separate_color',{color_v:'#3060C0',cc_mode:'hsv'}),m=n('combine_color',{cc_mode:'hsv'},{cc_r:a.id+':r',cc_g:a.id+':g',cc_b:a.id+':b'});o.inp.in=m.id});c=await px();ok('HSV there and back',[near(c[0],[48,96,192,255]),c[0]],[true,c[0]]);
await build((g,n,i,o)=>{const a=n('compare',{cmp_a:2,cmp_b:1}),s=n('switch',{sw_a:.2,sw_b:.6},{sw_on:a.id}),m=n('map_range',{to_max:.5},{mr_value:s.id});o.inp.in=m.id});c=await px();ok('Compare > Switch > Map Range on numbers',[near(c[0],[77,77,77,255]),c[0]],[true,c[0]]);
ok('conversions',await E(()=>[ngConv('#FFFFFF',{type:'number'}),ngConv('#000000',{type:'bool'}),ngConv(true,{type:'number'}),ngConv(.5,{type:'color'})].map(v=>typeof v==='number'?+v.toFixed(3):v)),[1,false,1,'#808080']);
ok('what may be linked',await E(()=>{const g=ngTarget().g,n=t=>ngNewNode(g,t,0,900),v=n('value'),b=n('blend'),bl=n('gaussian_blur'),col=n('color'),cu=n('curves');
  const r=[ngLinkOk(g,v.id,bl,'v','blur_alpha'),ngLinkOk(g,col.id,bl,'v','radius'),ngLinkOk(g,cu.id,b,'v','amount'),ngLinkOk(g,cu.id,bl,'v','radius'),ngLinkOk(g,v.id,bl,'v','edges'),ngLinkOk(g,v.id,b,'in','a')];return r}),[true,true,true,false,false,true]);
// a picture (black left, white right) drives Mix on Blend and on an effect
const half=`(g,n)=>{const q=n('noise',{noise_scale:1});return n('compare',{cmp_op:'greater_than',cmp_b:.5},{cmp_a:q.id})}`;
await build(`(g,n,i,o)=>{const m=(${half})(g,n);const bl=n('blend',{},{amount:m.id},{a:n('color',{color_v:'#FF0000'}).id,b:n('color',{color_v:'#0000FF'}).id});o.inp.in=bl.id}`);
await sl(400);
const seen=await E(()=>{const L=sel,w=L.fxOut.w,h=L.fxOut.h,a=new Uint8Array(w*h*4);gl.bindFramebuffer(gl.FRAMEBUFFER,L.fxOut.fb);gl.readPixels(0,0,w,h,gl.RGBA,gl.UNSIGNED_BYTE,a);let r=0,b=0;for(let i=0;i<a.length;i+=4)if(a[i]>250&&a[i+2]<5)r++;else if(a[i]<5&&a[i+2]>250)b++;return [r/(w*h)>.15,b/(w*h)>.15,(r+b)/(w*h)>.95]});
ok('a picture drives Mix per pixel',seen,[true,true,true]);
await build((g,n,i,o)=>{const m=n('math',{math_op:'multiply'},{math_a:n('color',{color_v:'#808080'}).id,math_b:n('noise').id});o.inp.in=m.id});
ok('Math takes a picture in B',await E(()=>ngOutKind(ngTarget().g,ngTarget().g.nodes.find(n=>n.type==='math').id)),'image');c=await px();ok('  and draws it',c[0][3]===255&&c[0][0]<130,true);
await build((g,n,i,o)=>{const t=n('scene_time'),m=n('math',{math_op:'multiply',math_b:.1},{math_a:t.id+':sec'});o.inp.in=m.id});
c=await px();await E(()=>{T=5*comp.fps;evalAll()});const c2=await px();ok('Scene Time follows the playhead',[c[0][0]<5,near(c2[0],[128,128,128,255])],[true,true]);await E(()=>{T=0;evalAll()});
// inside a group: a picture on the group's own Mix value
await build(`(g,n,i,o)=>{const cu=n('gradient_map',{ramp:{stops:[{p:0,c:'#00FF00'},{p:1,c:'#00FF00'}]}});cu.inp.in=n('color',{color_v:'#FF0000'}).id;o.inp.in=cu.id;ngSel=new Set([cu.id])}`);
await E(()=>{ngMakeGroup();const g=ngTarget().g;ngExpose(g,g.nodes.find(n=>n.type==='gradient_map'),nodeParams({type:'gradient_map'}).find(p=>p.id==='amount'));ngLeave()});
await E(`()=>ngEdit('t',g=>{const n=(t,v={},vin={},inp={})=>{const x=ngNewNode(g,t,300,0);Object.assign(x.values,v);x.vin=vin;x.inp=inp;return x};const m=(${half})(g,n),gr=g.nodes.find(x=>x.group),pid=nodeParams(gr)[0].id;window.__fits=ngLinkOk(g,m.id,gr,'v',pid);gr.vin[pid]=m.id})`);
await sl(500);ok('a picture into a group value',await E(()=>{const L=sel,w=L.fxOut.w,h=L.fxOut.h,a=new Uint8Array(w*h*4);gl.bindFramebuffer(gl.FRAMEBUFFER,L.fxOut.fb);gl.readPixels(0,0,w,h,gl.RGBA,gl.UNSIGNED_BYTE,a);let r=0,b=0;for(let i=0;i<a.length;i+=4)if(a[i]>250)r++;else if(a[i+1]>250)b++;return [window.__fits,r>0,b>0]}),[true,true,true]);
// Ctrl+Shift+click: a node in the viewer, at the top and inside a group
await E(()=>{ngFrame()});await sl(300);const before=await px();
const click=async id=>{const q=await E(id=>{const r=ngEl({id}).querySelector('.ng-nm').getBoundingClientRect();return [r.left+4,r.top+r.height/2]},id);await pg.keyboard.down('Control');await pg.keyboard.down('Shift');await pg.mouse.click(...q);await pg.keyboard.up('Shift');await pg.keyboard.up('Control');await sl(300)};
const saved=await E(()=>JSON.stringify(NG));
await E(()=>ngTarget().g.nodes.forEach((n,i)=>{n.x=i*260;n.y=0})||ngDraw(true)||ngFrame());await sl(300);
const red=await E(()=>ngTarget().g.nodes.find(n=>n.type==='color').id);await click(red);c=await px();ok('Ctrl+Shift+click shows the node',[near(c[0],[255,0,0,255]),near(c[1],[255,0,0,255])],[true,true]);
ok('marked with an eye',await E(id=>!!ngEl({id}).querySelector('.ng-eye'),red),true);await pg.screenshot({path:'/tmp/wnodeutils.png'});
await click(red);ok('again = off',await E(()=>ngShown),null);c=await px();ok('  and the picture is back',c,before);
await E(()=>ngEnter(ngTarget().g.nodes.find(n=>n.group)));await sl(300);const inner=await E(()=>ngTarget().g.nodes.find(n=>n.type==='gradient_map').id);await E(()=>ngFrame());await sl(200);await click(inner);
ok('shows a node inside a group',await E(()=>[!!ngShown,!!ngExpanded(ngOf(sel.effects.find(e=>e.effect==='effect_nodes')),true).view]),[true,true]);
await pg.mouse.move(...await E(()=>{const r=ngView.getBoundingClientRect();return [r.left+60,r.bottom-20]}));await pg.keyboard.press('Tab');await sl(300);await E(()=>ngShowEnd());c=await px();ok('ended from outside',c,before);
// the lists
await pg.mouse.move(...await E(()=>{const r=ngView.getBoundingClientRect();return [r.left+60,r.bottom-20]}));await pg.keyboard.press('Shift+A');for(const t of ['value','noise','scene time','separate color']){await pg.keyboard.press('Control+a');await pg.keyboard.type(t);await sl(120);ok('Shift+A finds '+t,(await pg.locator('.si .t b').first().textContent()).toLowerCase(),t)}await pg.keyboard.press('Escape');
ok('page errors',errs,[]);
console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})();
