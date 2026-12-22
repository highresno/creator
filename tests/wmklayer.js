// layer (clip) markers behave exactly like comp markers: same right-click menu, F2, double-click name, drag, length, X
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Overlay');await sl(500);
const ok=(n,c)=>console.log((c?'PASS ':'FAIL ')+n);
const lm=()=>pg.evaluate(()=>JSON.stringify((__d.layers[0].markers||[]).map(m=>[m.f,m.d,m.name,m.color])));
await pg.evaluate(()=>{__d.layers[0].markers=[{id:'a',f:20,d:0,name:'Hit',color:null}];__d.run("x.comp.markers=[{id:'c',f:5,d:0,name:'C',color:null}]")});await sl(600);
const at=sel=>pg.$eval(sel,e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
const menu=async p=>{await pg.mouse.click(p[0],p[1],{button:'right'});await sl(250);const it=await pg.$$eval('.menu',ms=>ms.map(m=>[...m.querySelectorAll('.ml')].map(e=>e.textContent)));await pg.keyboard.press('Escape');await sl(150);return it};
const cmenu=await menu(await at('.mk-lane div.mk .mk-t')),lmenu=await menu(await at('.tl-bar div.mk .mk-t'));
console.log(' comp:',cmenu.join(' / '));console.log(' clip:',lmenu.join(' / '));
ok('one menu on a clip marker',lmenu.length===1);
ok('same items (only the delete-all wording differs)',JSON.stringify(cmenu[0].slice(0,-1))===JSON.stringify(lmenu[0].slice(0,-1))&&lmenu[0].at(-1)==='Delete all markers on this layer');
ok('clip menu did not open',!lmenu.flat().includes('Split at playhead'));
// colour from the menu
let p=await at('.tl-bar div.mk .mk-t');await pg.mouse.click(p[0],p[1],{button:'right'});await sl(200);await pg.getByText('Colour…').click();await sl(200);await pg.locator('.menu .ml',{hasText:/^Red$/}).click();await sl(200);
ok('colour',await lm()==='[[20,0,"Hit","red"]]');
// F2 rename (pointer over the timeline)
p=await at('.tl-bar div.mk .mk-t');await pg.mouse.click(p[0],p[1]);await sl(150);await pg.mouse.move(p[0],p[1]-40);await pg.keyboard.press('F2');await sl(200);
await pg.keyboard.press('Control+a');await pg.keyboard.type('Boom');await pg.keyboard.press('Enter');await sl(250);ok('F2 renames clip marker',await lm()==='[[20,0,"Boom","red"]]');
// double-click its name
const n=await at('.tl-bar div.mk .mk-n');await pg.mouse.click(n[0],n[1]);await sl(80);await pg.mouse.click(n[0],n[1]);await sl(250);
await pg.keyboard.press('Control+a');await pg.keyboard.type('Bang');await pg.keyboard.press('Enter');await sl(250);ok('double-click name renames clip marker',await lm()==='[[20,0,"Bang","red"]]');
// double-click the marker = playhead to it
p=await at('.tl-bar div.mk .mk-t');await pg.mouse.click(p[0],p[1]);await sl(80);await pg.mouse.click(p[0],p[1]);await sl(250);
ok('double-click = go to',await pg.evaluate(()=>__d.T===__d.layers[0].in+20));
// drag + length
const ppf=await pg.evaluate(()=>__d.f2x(1)-__d.f2x(0));p=await at('.tl-bar div.mk .mk-t');
await pg.mouse.move(p[0],p[1]);await pg.mouse.down();await pg.mouse.move(p[0]+ppf*6,p[1],{steps:5});await pg.mouse.up();await sl(200);ok('drag +6',await lm()==='[[26,0,"Bang","red"]]');
const e=await at('.tl-bar div.mk.sel .mk-e');await pg.mouse.move(e[0],e[1]);await pg.mouse.down();await pg.mouse.move(p[0]+ppf*16,e[1],{steps:5});await pg.mouse.up();await sl(200);await sl(200);ok('length 10',await lm()==='[[26,10,"Bang","red"]]');
// X deletes it, the clip stays
await pg.mouse.move(p[0],p[1]-40);await pg.keyboard.press('x');await sl(200);ok('X deletes clip marker',await lm()==='[]');ok('clip kept',await pg.evaluate(()=>__d.layers.length)===1);
console.log(errs.length?errs:'no errors');await b.close()})();
