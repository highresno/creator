// Values inside a graph: keyframes on curves and ramps, drivers, expressions, one menu. Needs dist/ on 8766.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|INVALID_|shader/i.test(m.text()))errs.push(m.text())});
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(n,got,want=true)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',n,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(800);
await require('./_media.js')(pg,'Overlay');await sl(300);
const N=id=>`#nodesHost .ng-node[data-id="${id}"]`,row=(id,p)=>`${N(id)} [data-pid="${p}"]`,z=async()=>{await pg.mouse.move(700,300);await pg.keyboard.press('Control+z');await sl(250)};
const menu=async sel=>{await pg.locator(sel).first().click({button:'right'});await sl(150)},pick=async t=>{await pg.locator('.menu .mi:not([disabled])',{hasText:t}).first().click();await sl(250)},labels=()=>pg.$$eval('.menu .mi',a=>a.map(x=>x.textContent.replace(/(Backspace|I)$/,'').trim())),shut=async()=>{await pg.keyboard.press('Escape');await sl(80)};
const ids=await E(()=>{selList([layers[0]]);const L=layers[0];L.in=0;L.out=100;const g=ngNew('t'),n=(t,x,y,v={})=>{const o=ngNewNode(g,t,x,y);Object.assign(o.values,v);return o},i=g.nodes.find(n=>n.type==='in'),o=g.nodes.find(n=>n.type==='out');
  const c=n('curves',260,0),r=n('gradient_map',560,0),a=n('gaussian_blur',860,0,{radius:10}),d=n('gaussian_blur',860,260,{radius:0});c.inp.in=i.id;r.inp.in=c.id;a.inp.in=r.id;d.inp.in=a.id;o.inp.in=d.id;o.x=1160;
  const e=newInstance('effect_nodes');e.values.graph=g.id;L.effects=[e];window.g=g;window.N=id=>ngNode(g,id);window.LA=L;setT(10);panelBuild();CreateShowEditor('nodes');ngCur=g.id;ngDraw(true);ngFrame();return {c:c.id,r:r.id,a:a.id,d:d.id}});await sl(500);
// ---------- curves and ramps ----------
await E(id=>{setT(10);keyGroup(null,ngKeyId(g,N(id),'curves'),true);setT(20);ngEdit('c',()=>{N(id).values.curves={...N(id).values.curves,master:[[0,0],[.5,1],[1,1]]}});keyGroup(null,ngKeyId(g,N(id),'curves'),true)},ids.c);
ok('a curve has two keys',await E(id=>N(id).keys.curves.map(k=>[k.f,k.v.v.master.length]),ids.c),[[10,2],[20,3]]);
ok('halfway the shapes are mixed',await E(id=>{setT(15);return N(id).values.curves.master.map(p=>p.map(v=>+v.toFixed(2)))},ids.c),[[0,0],[.5,.75],[1,1]]);
ok('on a key it is that key',await E(id=>{setT(20);return N(id).values.curves.master},ids.c),[[0,0],[.5,1],[1,1]]);
ok('the row shows it',await pg.$eval(row(ids.c,'curves'),r=>r.classList.contains('keyed')));
await menu(row(ids.r,'ramp')+' .fxr-strip');ok('right-click on a ramp: its own lines, then the usual menu',await labels().then(l=>['Delete stop','Flip','Reset','Copy value','Add keyframe','Clear keyframes','Expose'].filter(x=>!l.includes(x))),[]);
await pick('Add keyframe');await E(id=>{setT(30);ngEdit('c',()=>{N(id).values.ramp={stops:[{p:0,c:'#FF0000'},{p:1,c:'#FFFFFF'}]}})},ids.r);await pg.mouse.move(700,1300);await pg.keyboard.press('i');await sl(200);
ok('I keys a changed ramp',await E(id=>N(id).keys.ramp.map(k=>k.f),ids.r),[20,30]);ok('its colours are mixed',await E(id=>{setT(25);return N(id).values.ramp.stops[0].c},ids.r),'#800000');
ok('on the timeline',await E(()=>ngKeyRows(LA.effects[0]).length),2);
// on a layer's own effect, with the small picture on the row
await E(()=>{const e=newInstance('curves');LA.effects.push(e);window.e2=e;const k='fx.'+e.uid+'.curves';fxKReg(k,'Curves');setT(0);keyGroup(LA,k,true);setT(10);e.values.curves={...e.values.curves,r:[[0,1],[1,1]]};keyGroup(LA,k,true);tlRowSet(LA).add(k);setT(5);panelBuild();CreateShowEditor('timeline');tlRender(true)});await sl(400);
ok('the same on an effect',await E(()=>e2.values.curves.r),[[0,.5],[1,1]]);
await pg.locator('#timelineHost .fxc-mini').first().click();await sl(250);ok('the row opens the control',await pg.locator('.fxc-pop .fxc-graph').count(),1);await pg.screenshot({path:'/tmp/wnodedrive1.png'});await shut();ok('Esc closes it',await pg.locator('.fxc-pop').count(),0);
await E(()=>{LA.effects.pop();panelBuild();CreateShowEditor('nodes');ngDraw(true)});await sl(300);
// ---------- drivers ----------
const v=id=>E(id=>+ngVal(LA.effects[0],N(id),'radius',g).toFixed(3),id);
await menu(row(ids.a,'radius')+' .nf');await pick('Copy value');await menu(row(ids.d,'radius')+' .nf');await pick('Paste as driver');
ok('a node drives a node',await v(ids.d),10);await E(id=>ngEdit('x',()=>{N(id).values.radius=33}),ids.a);await sl(150);ok('it follows',await v(ids.d),33);
ok('the field says so',await pg.$eval(row(ids.d,'radius')+' .nf',f=>f.classList.contains('drv')));await pg.screenshot({path:'/tmp/wnodedrive2.png'});
await z();ok('undo the edit',await v(ids.d),10);await z();ok('undo the driver',await E(id=>N(id).drv??null,ids.d),null);
await E(id=>{LA.rot=42;drvPaste(ngAddr(g,N(id),'radius'),{u:LA.uid,k:'rot'})},ids.d);await sl(100);ok('a layer drives a node',await v(ids.d),42);
await E(id=>{drvRemove(ngAddr(g,N(id),'radius'));drvPaste({u:LA.uid,k:'rot'},ngAddr(g,N(id),'radius'));N(id).values.radius=12;drvApply()},ids.a);await sl(100);ok('a node drives a layer',await E(()=>LA.rot),12);
await E(()=>drvRemove({u:LA.uid,k:'rot'}));
// ---------- expressions ----------
const ex=(id,s)=>E((id,s)=>{exSet(ngKeyHolder(g.id),'fx.'+id+'.radius',s)},id,s),er=id=>E(id=>exErr.get('ng:'+g.id+'|fx.'+id+'.radius')||'',id);
await E(()=>setT(25));await menu(row(ids.a,'radius')+' .nf');await pick('Add expression');await pg.keyboard.type('time*20');await pg.keyboard.press('Enter');await sl(300);
ok('typed from the menu',[await v(ids.a),await pg.$eval(row(ids.a,'radius')+' .nf',f=>f.classList.contains('ex')),(await pg.locator(row(ids.a,'radius')+' span.val').textContent()).trim()],[20,true,'20']);
ok('the node keeps its own value',await E(id=>N(id).values.radius,ids.a),12);
const pic=()=>E(()=>{dirty=true;paint(performance.now());return LA.fxOut.w&&LA.fxKey});const k1=await pic();await E(()=>setT(50));const k2=await pic();ok('the picture is drawn again when it moves',k1!==k2);
await ex(ids.d,'node("Gaussian Blur")("Radius")/2');ok('reads another node',[await v(ids.d),await er(ids.d)],[20,'']);
await ex(ids.d,'thisLayer.rotation+index');ok('knows the layer',await v(ids.d),13);
await E(()=>{const M=layerClone(LA);M.track=1;M.rot=100;M.in=0;M.out=100;layers.push(M);tlSort();window.M=M});
ok('each layer its own result',await E(id=>layers.map(l=>ngVal(l.effects[0],N(id),'radius',g)).sort((a,b)=>a-b),ids.d).then(a=>a[0]!==a[1]&&a[1]>100));
await ex(ids.d,'wiggle(2,10)+50');ok('wiggle is the same every time',await v(ids.d)===await v(ids.d)&&await v(ids.d)!==50);
await ex(ids.d,'node("Gaussian Blur")("Nope")');await v(ids.d);ok('an error keeps the value',[await v(ids.d)===await E(id=>N(id).values.radius,ids.d),/no Nope/.test(await er(ids.d))],[true,true]);
await E(()=>{exSet(LA,'rotation','nodes("'+g.name+'").node("Gaussian Blur")("Radius")')});ok('a layer reads a node',await E(()=>exVals(LA,'rotation')[0]),40);
await ex(ids.d,'time*10');await E(id=>{tlRowSet(LA).add(ngKeyId(g,N(id),'radius'));CreateShowEditor('timeline');tlRender(true)},ids.d);await sl(300);ok('its row on the timeline: = and the curve',[await pg.locator('#timelineHost .tl-pb.exeq').count(),await pg.locator('.excurve').count()],[1,1]);await E(()=>{CreateShowEditor('nodes');ngDraw(true)});await sl(200);await E(id=>exBake(ngKeyHolder(g.id),'fx.'+id+'.radius'),ids.d);ok('to keyframes',await E(id=>[N(id).exp??null,N(id).keys.radius.length],ids.d),[null,2]);
// ---------- groups ----------
await E(ids=>{exSet(LA,'rotation','');exSet(ngKeyHolder(g.id),'fx.'+ids.a+'.radius','');delete N(ids.d).keys;drvPaste(ngAddr(g,N(ids.d),'radius'),ngAddr(g,N(ids.a),'radius'));ngSel=new Set([ids.a,ids.d]);ngMakeGroup()},ids);await sl(300);
ok('grouped nodes keep their driver',await E(()=>{const c=ngById(g.nodes.find(n=>n.group).group),d=c.nodes.find(n=>n.drv);return [Object.values(d.drv)[0].u==='ng:'+c.id,!!drvOf(ngAddr(c,d,'radius'))]}),[true,true]);
await z();ok('undo takes it back',await E(id=>N(id).drv.radius.u==='ng:'+g.id,ids.d));
await E(ids=>{ngCur=g.id;ngSel=new Set([ids.a,ids.d]);const o=ngPutNodes(g,ngTakePicked(g),0,500);window.o=o},ids);ok('copies drive each other',await E(()=>o.some(n=>n.drv&&o.some(m=>n.drv.radius.k==='fx.'+m.id+'.radius'))));
ok('it saves',await E(()=>{const s=JSON.stringify(g);return JSON.parse(s).nodes.some(n=>n.drv)}));
ok('no errors',errs,[]);console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})().catch(e=>{console.log('FAIL crashed '+e.message.slice(0,300));process.exit(1)});
