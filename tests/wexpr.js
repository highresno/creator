// expressions: values, errors, circles, undo, editing under an expression, handles, drivers, =, menus, bake, rename, timeline
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.stack.slice(0,500)));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Overlay');await sl(400);let fails=0;
const ok=(n,c,x)=>{if(!c)fails++;console.log((c?'PASS ':'FAIL ')+n+(c||x===undefined?'':'  '+JSON.stringify(x)))};
await pg.mouse.move(500,300);await pg.keyboard.press('Control+Space');await sl(200);await pg.keyboard.type('New solid');await sl(200);await pg.keyboard.press('Enter');await sl(700);
const ev=(f,a)=>pg.evaluate(f,a);
await ev(()=>{window.BX=__d.layers.find(l=>l.kind==='Solid');window.OV=__d.layers.find(l=>l!==BX);BX.name='Box';__d.setT(25)});
const val=(l,g,f)=>ev(([l,g,f])=>f===null?__d.ex.vals(window[l],g):__d.ex.vals(window[l],g,f),[l,g,f??null]);const set=(l,g,s)=>ev(([l,g,s])=>__d.ex.set(window[l],g,s),[l,g,s]);const err=(l,g)=>ev(([l,g])=>__d.ex.err(window[l],g),[l,g]);
const near=(a,b)=>Math.abs(a-b)<1e-6;
// ---- values
await set('BX','rotation','time*50');ok('time*50 at frame 25 = 50',near((await val('BX','rotation'))[0],50),await val('BX','rotation'));
const p0=await ev(()=>[BX.px,BX.py]);
await set('BX','position','value+[10,-5]');let v=await val('BX','position');ok('array maths',near(v[0],p0[0]+10)&&near(v[1],p0[1]-5),v);ok('layer keeps its own value',(await ev(()=>BX.px))===p0[0]);
await set('BX','position','wiggle(2,30)');const w1=await val('BX','position',40),w2=await val('BX','position',40);ok('wiggle repeats',JSON.stringify(w1)===JSON.stringify(w2));ok('wiggle x and y differ',Math.abs((w1[0]-p0[0])-(w1[1]-p0[1]))>.01);
const ws=await ev(()=>Array.from({length:200},(_,i)=>__d.ex.vals(BX,'position',i)[0]-BX.px));ok('wiggle within ±30 and moves',Math.max(...ws)<=30&&Math.min(...ws)>=-30&&Math.max(...ws)-Math.min(...ws)>20,[Math.min(...ws),Math.max(...ws)]);
// ---- links
await set('OV','rotation','thisComp.layer("Box").transform.rotation/2');ok('reads another layer (its result)',near((await val('OV','rotation'))[0],25));
await set('OV','rotation','thisComp.layer("Box").rotation.valueAtTime(time-.5)');ok('valueAtTime half a second back',near((await val('OV','rotation'))[0],25));
await ev(()=>{__d.run("for(const l of x.selSet){}");BX.name='Card';__d.setT(24);__d.setT(25)});await sl(300);ok('rename follows',(await ev(()=>OV.exp.rotation.src)).includes('"Card"'),await ev(()=>OV.exp.rotation.src));
// ---- errors and circles
await set('BX','rotation','thisComp.layer("'+await ev(()=>OV.name)+'").rotation');await val('BX','rotation');ok('a circle is caught',/circle/.test(await err('BX','rotation')),await err('BX','rotation'));
await set('BX','rotation','while(true){}');const t0=Date.now();await val('BX','rotation');ok('endless loop stops',/never ends/.test(await err('BX','rotation'))&&Date.now()-t0<1500);
await set('BX','rotation','tiem*3');v=await val('BX','rotation');ok('error falls back to the plain value',v[0]===0&&/tiem is not defined/.test(await err('BX','rotation')));
await set('BX','rotation','');await set('OV','rotation','');ok('empty = removed',await ev(()=>!BX.exp.rotation&&!OV.exp));
// ---- keys: value, loopOut, pingpong
await ev(()=>{BX.keys=null;BX.rot=0;__d.setKey(BX,'rotation',0);BX.rot=90;__d.setKey(BX,'rotation',10)});
for(const [s,f,w] of [['loopOut()',12,18],['loopOut("pingpong")',12,72],['loopOut("offset")',12,108],['loopOut("continue")',12,108],['value',5,45],['valueAtTime(0)',5,0],['numKeys',5,2],['key(2).value',5,90],['loopIn()',-2,72]]){await set('BX','rotation',s);v=(await val('BX','rotation',f))[0];ok(s+' @'+f+' = '+w,Math.abs(v-w)<.01,v)}
await ev(()=>{BX.keys=null;BX.rot=0});await set('BX','rotation','');
// ---- after a paint nothing of the result stays on the layer
await set('BX','position','value+[100,0]');await sl(300);ok('clean after paint',await ev(p=>BX.px===p&&!__d.ex.busy,p0[0]));
// ---- undo / redo
await ev(()=>__d.undo());ok('undo = old expression',await ev(()=>BX.exp.position.src==='wiggle(2,30)'));await ev(()=>__d.redo());ok('redo',await ev(()=>BX.exp.position.src==='value+[100,0]'));
// ---- fields: Properties shows the result, editing changes the value under it
await ev(()=>{const r=[...document.querySelectorAll('.plrow')].find(x=>x.dataset.key==='transform');r&&r.dispatchEvent(new MouseEvent('mousedown',{bubbles:true,button:0}))});await sl(300);
const row=async t=>pg.evaluateHandle(t=>[...document.querySelectorAll('#props .prow')].find(r=>r.querySelector('.plabel').innerText.trim()===t),t);
const fld=async(t,i=0)=>{const h=await pg.evaluateHandle(([r,i])=>r.querySelectorAll('.nf')[i],[await row(t),i]);return h.asElement()};
const pos=async h=>{const r=await h.boundingBox();return [r.x+r.width/2,r.y+r.height/2]};
const txt=async h=>h.evaluate(e=>e.querySelector('.val').textContent);
let f=await fld('Position');ok('field shows the result',parseFloat((await txt(f)).replace(/\s/g,''))===p0[0]+100,await txt(f));
ok('code line under the row',await ev(()=>document.querySelector('#props .excode')?.textContent)==='value+[100,0]');
let c=await pos(f);await pg.mouse.click(...c);await sl(100);await pg.keyboard.type('500');await pg.keyboard.press('Enter');await sl(200);ok('typing edits the value under it',await ev(()=>BX.px===500&&__d.ex.vals(BX,'position')[0]===600));
// drag in the viewer: moves the value, no jump
const at=await ev(()=>{const cv=document.getElementById('view').getBoundingClientRect();return [cv.left+cv.width/2,cv.top+cv.height/2]});
const bx=await ev(()=>[BX.px,BX.py]);await pg.mouse.move(...at);await pg.keyboard.press('g');await pg.mouse.move(at[0]+40,at[1],{steps:4});await pg.mouse.click(at[0]+40,at[1]);await sl(200);const ax=await ev(()=>[BX.px,BX.py]);ok('G moves the value under it',ax[0]>bx[0]&&Math.abs(ax[1]-bx[1])<1,[bx,ax]);
// ---- = in a field starts one
f=await fld('Rotation');c=await pos(f);await pg.mouse.click(...c);await sl(100);await pg.keyboard.type('=ti');await sl(150);ok('= opens the code line',await ev(()=>document.activeElement.classList.contains('exta')&&document.activeElement.value==='ti'),await ev(()=>document.activeElement.className+'|'+document.activeElement.value));
ok('suggests time',await ev(()=>[...document.querySelectorAll('.exsug .mi')].map(x=>x.textContent).join()).then(s=>s.startsWith('time')));await pg.keyboard.press('Tab');await pg.keyboard.type('*10');await sl(100);ok('live while typing',near((await val('BX','rotation'))[0],10));
await pg.screenshot({path:'/tmp/t/typing.png'});await pg.keyboard.press('Escape');await sl(200);ok('Esc drops it',await ev(()=>!BX.exp.rotation&&!document.querySelector('.exsug')));
f=await fld('Rotation');c=await pos(f);await pg.mouse.click(...c);await sl(100);await pg.keyboard.type('=time*20');await pg.keyboard.press('Enter');await sl(300);ok('Enter keeps it',await ev(()=>BX.exp.rotation.src==='time*20'));
// ---- menu
f=await fld('Rotation');c=await pos(f);await pg.mouse.click(...c,{button:'right'});await sl(200);const mi=await pg.$$eval('.menu .mi',x=>x.map(e=>e.innerText.trim()));ok('menu',['Edit expression','Turn expression off','Expression to keyframes','Remove expression'].every(t=>mi.some(m=>m.startsWith(t))),mi);await pg.screenshot({path:'/tmp/t/menu.png'});
await pg.evaluate(()=>[...document.querySelectorAll('.menu .mi')].find(x=>x.innerText.startsWith('Turn expression off')).click());await sl(200);ok('off = plain value',(await val('BX','rotation'))[0]===0&&await ev(()=>BX.exp.rotation.src==='time*20'));
await pg.click('#props .exrow.off .exeq');await sl(200);ok('= turns it on',near((await val('BX','rotation'))[0],20));
// ---- pick: drag the icon onto a value
const wh=await pg.evaluateHandle(()=>[...document.querySelectorAll('#props .exrow')].find(r=>r.querySelector('.excode').textContent==='time*20').querySelector('.exwhip'));const wp=await pos(wh.asElement()),tp=await pos(await fld('Scale'));
await pg.mouse.move(...wp);await pg.mouse.down();await pg.mouse.move(...tp,{steps:5});await sl(100);ok('target lights up',await ev(()=>!!document.querySelector('.nf.expick')));await pg.mouse.up();await sl(200);ok('pick writes the address',await ev(()=>BX.exp.rotation.src==='transform.scale[0]'),await ev(()=>BX.exp.rotation.src));
await set('BX','rotation','time*20');
// ---- drivers follow the result, and take over a value that has one
await ev(()=>{OV.drv={rot:{u:BX.uid,k:'rot'}};__d.setT(50)});await sl(300);ok('driver follows the result',near(await ev(()=>OV.rot),40),await ev(()=>OV.rot));await ev(()=>{OV.drv=null});
// ---- timeline
const bar=await pg.$$eval('.tl-bar',x=>x.map(e=>{const r=e.getBoundingClientRect();return [e.dataset.uid,r.left+40,r.top+r.height/2]}));const mb=bar.find(async x=>x);const su=await ev(()=>BX.uid),B=bar.find(x=>x[0]===su);await pg.mouse.click(B[1],B[2]);await sl(600);await pg.mouse.dblclick(B[1],B[2]);await sl(500);
ok('double-click opens rows with an expression',(await ev(()=>__d.rows(BX))).join()==='position,rotation',await ev(()=>__d.rows(BX)));ok('curve in the row',await pg.$$eval('.excurve',x=>x.length)===2);await pg.screenshot({path:'/tmp/t/tl.png'});
await pg.click('.tl-name.sub[data-g="rotation"] .exeq');await sl(200);ok('box opens at the row',await ev(()=>!!document.querySelector('.exbox .exta')));await pg.keyboard.press('Control+A');await pg.keyboard.type('wiggle(1, 45)');await sl(200);await pg.screenshot({path:'/tmp/t/box.png'});await pg.keyboard.press('Enter');await sl(300);ok('box saves and closes',await ev(()=>BX.exp.rotation.src==='wiggle(1, 45)'&&!document.querySelector('.exbox')));
// ---- bake
const before=await ev(()=>[10,33,77].map(f=>__d.ex.vals(BX,'rotation',f)[0]));await ev(()=>__d.ex.bake(BX,'rotation'));await sl(200);const after=await ev(()=>[10,33,77].map(f=>{__d.setT(f);return BX.rot}));ok('to keyframes gives the same motion',before.every((x,i)=>Math.abs(x-after[i])<.01)&&await ev(()=>!BX.exp.rotation),[before,after]);
// ---- effect values
await ev(()=>{__d.run('x.sel=x.sel')});await pg.mouse.move(...at);await pg.keyboard.press('Control+Space');await sl(200);await pg.keyboard.type('Gaussian');await sl(200);await pg.keyboard.press('Enter');await sl(500);
const g=await ev(()=>{const e=BX.effects[0];return e?'fx.'+e.uid+'.'+Object.keys(e.values).find(k=>/radius/.test(k)):null});ok('blur added',!!g,g);
if(g){await set('BX',g,'10+time*2');ok('effect value',near((await val('BX',g))[0],10+77/25*2),await val('BX',g));await set('BX','opacity','effect("Gaussian Blur")(1)>0?50:100');ok('effect() reads',(await val('BX','opacity'))[0]===50,[await val('BX','opacity'),await err('BX','opacity')]);await sl(300);await pg.screenshot({path:'/tmp/t/fx.png'})}
// ---- a duplicate takes its expressions along (effects get new ids there)
await pg.evaluate(()=>{const b=document.querySelector('.tl-bar[data-uid="'+BX.uid+'"]').getBoundingClientRect();window.bb=[b.left+60,b.top+b.height/2]});{const p=await ev(()=>bb);await pg.mouse.click(...p);await sl(200);await pg.keyboard.press('Control+Space');await sl(200);await pg.keyboard.type('Duplicate');await sl(200);await pg.keyboard.press('Enter');await sl(500)}
const D=await ev(()=>{const n=__d.layers.filter(l=>l.exp&&l.exp.position);return n.map(l=>[l.name,Object.keys(l.exp),l.effects.map(e=>e.uid)])});ok('duplicate keeps them, on its own effect',D.length===2&&D.every(d=>d[1].some(k=>k.startsWith('fx.'+d[2][0]+'.'))),D);
// ---- survives a reload
await sl(1500);await pg.reload({waitUntil:'networkidle'});await sl(1800);ok('survives a reload',await ev(()=>__d.layers.some(l=>l.exp&&l.exp.position&&l.exp.position.src==='value+[100,0]')));
console.log(errs.length?errs:'no page errors',fails+' failed');await b.close()})();
