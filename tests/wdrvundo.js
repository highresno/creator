// Undo of drivers gives back the number itself, and G on a value with an expression starts from what is seen
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));let bad=0;const ok=(m,c,x='')=>{console.log((c?'ok   ':'FAIL ')+m,x);if(!c)bad++};const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1000);
await ev("compNew();lyNew('Solid');lyNew('Solid');lyNew('Solid');[window.A,window.B,window.C]=layers;A.rot=30;B.rot=5;C.rot=7;A.op=.4;B.op=.9;B.effects.push(newInstance('gaussian_blur'));A.effects.push(newInstance('gaussian_blur'));A.effects[0].values.radius=44;B.effects[0].values.radius=12;window.fx=L=>'fx.'+L.effects[0].uid+'.radius';selOnly(B);evalAll();0");
const undo=()=>ev("COMMANDS.find(c=>c.id==='edit.undo').run();0"),redo=()=>ev("COMMANDS.find(c=>c.id==='edit.redo').run();0");
for(const [name,k,m,get] of [['rotation',"'rot'","'rot'",'B.rot'],['opacity',"'op'","'op'",'B.op'],['blur','fx(B)','fx(A)','B.effects[0].values.radius'],['anchor X',"'ax'","'rot'",'[B.ax,B.px,B.py].join()']]){
  const was=await ev(get);await ev(`drvPaste({u:B.uid,k:${k}},{u:A.uid,k:${m}});0`);await sl(80);const on=await ev(get);await undo();await sl(80);const back=await ev(get);
  ok(name+': undo of Paste as driver gives the number back',on!==was&&back===was&&!(await ev('!!B.drv')),[was,on,back].join(' > '));
  await redo();await sl(80);ok(name+': redo follows again',await ev(get)===on,await ev(get));
  await ev(`drvRemove({u:B.uid,k:${k}});0`);await ev('A.rot=60;A.op=.2;A.effects[0].values.radius=70;evalAll();0');const own=await ev(get);await undo();await sl(80);const f=await ev(get);await redo();await sl(80);
  ok(name+': Remove driver keeps the number, redo too',own===on&&f!==on&&await ev(get)===on,[own,f,await ev(get)].join(' > '));
  await undo();await undo();await ev('A.rot=30;A.op=.4;A.effects[0].values.radius=44;evalAll();0');ok(name+': back at the start',await ev(get)===was,await ev(get))}
// keys of the value come back too
await ev("selOnly(B);setT(0);keyGroup(B,'rotation',true);setT(20);B.rot=50;keyGroup(B,'rotation',true);setT(10);0");const mid=await ev('B.rot');
await ev("drvPaste({u:B.uid,k:'rot'},{u:A.uid,k:'rot'});0");await undo();await sl(80);ok('a value with keys: keys and number back',await ev('B.rot')===mid&&await ev('B.keys.rotation.length')===2,[mid,await ev('B.rot')].join());
// several selected layers, one step
await ev("B.keys=null;B.rot=5;selList([C,B]);sel=B;evalAll();0");await ev("drvPaste({u:B.uid,k:'rot'},{u:A.uid,k:'rot'});0");await sl(80);const two=await ev('[B.rot,C.rot].join()');await undo();await sl(80);ok('two selected: both numbers back in one undo',two==='30,30'&&await ev('[B.rot,C.rot].join()')==='5,7',await ev('[B.rot,C.rot].join()'));
// G with an expression on Position: the ghost lies on the layer where it was, the number is how far it moved
await ev("B.rot=0;B.ax=B.w/2;B.ay=B.h/2;B.sx=B.sy=.2;B.px=600;B.py=500;exPut(B,'position',{src:'value+[400,100]',on:true});selOnly(B);0");await sl(200);
await ev("window.__tx=[];const _t=oc.fillText.bind(oc);oc.fillText=(...a)=>{__tx.push(a[0]);_t(...a)};window.__gh=[];const _c=cornersOf;0");
const r=await ev("(()=>{const r=cv.getBoundingClientRect(),c=shown(performance.now()),[ox,oy]=originOf(c);return [r.left+(ox+1000*c.zoom)/dpr,r.top+(oy+600*c.zoom)/dpr,c.zoom/dpr]})()");
await pg.mouse.move(r[0],r[1]);await pg.keyboard.press('g');await pg.mouse.move(r[0]+200*r[2],r[1],{steps:6});await sl(150);
const t=await ev("__tx.filter(x=>String(x).includes('Δ')).at(-1)"),d=t&&t.match(/-?\d+/g).map(Number);ok('the number by the pointer is how far it moved',d&&Math.abs(d[0]-200)<=3&&Math.abs(d[1])<=1,t);
ok('the ghost starts where it was seen',await ev('mv.seen.px===1000&&mv.seen.py===600&&mv.start.px===600'));
await pg.screenshot({path:'/tmp/t/gexpr.png'});await pg.mouse.click(r[0]+200*r[2],r[1]);await sl(100);ok('the value under the expression moved',Math.abs(await ev('B.px')-800)<=3&&await ev('B.py')===500,await ev('[B.px,B.py].join()'));
await undo();ok('undo',await ev('B.px')===600);
ok('no errors',!errs.length,errs.join('|'));console.log(bad?bad+' failed':'all ok');process.exitCode=bad?1:0;await b.close()})();
