// markers: add (ruler = comp, tracks = selected clip), select, drag, G, X, F2 rename, length, menu, undo
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Overlay');await sl(500);
const cm=()=>pg.evaluate(()=>__d.run('return JSON.stringify((x.comp.markers||[]).map(m=>[m.f,m.d,m.name]))'));
const lm=()=>pg.evaluate(()=>JSON.stringify((__d.layers[0].markers||[]).map(m=>[m.f,m.d,m.name])));
const ok=(n,c)=>console.log((c?'PASS ':'FAIL ')+n);
const rr=await pg.evaluate(()=>{const r=document.querySelector('.tl-ruler').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
await pg.evaluate(()=>__d.setT(20));
// over the ruler: comp marker even with the clip selected
const bar=await pg.$$eval('.tl-bar',x=>{const r=x[0].getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(bar[0],bar[1]);await sl(200);
await pg.mouse.move(rr[0]+rr[2]*.6,rr[1]+5);await pg.keyboard.press('Shift+M');await sl(200);
ok('ruler Shift+M = comp marker at 20',await cm()==='[[20,0,""]]');ok('no layer marker',await lm()==='[]');
await pg.keyboard.press('Shift+M');await sl(200);ok('again = no toggle delete',await cm()==='[[20,0,""]]');
// over tracks with the clip selected: layer marker
const lin=await pg.evaluate(()=>__d.layers[0].in);await pg.evaluate(l=>__d.setT(l+10),lin);await pg.mouse.move(bar[0]+200,bar[1]+60);await pg.keyboard.press('Shift+M');await sl(200);
ok('tracks Shift+M = layer marker',await lm()===JSON.stringify([[10,0,'']]));ok('comp unchanged',await cm()==='[[20,0,""]]');
// click + drag the comp marker
await pg.evaluate(()=>__d.setT(0));await sl(200);
let mk=await pg.$eval('.mk-lane .mk .mk-t',e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
const ppf=await pg.evaluate(()=>__d.f2x(1)-__d.f2x(0));
await pg.mouse.move(mk[0],mk[1]);await pg.mouse.down();await pg.mouse.move(mk[0]+ppf*5,mk[1],{steps:5});await pg.mouse.up();await sl(200);
ok('drag moves +5 -> 25',await cm()==='[[25,0,""]]');ok('stays selected',await pg.$$eval('.mk-lane .mk.sel',x=>x.length)===1);
// G + click
mk=await pg.$eval('.mk-lane .mk .mk-t',e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.move(mk[0],mk[1]+60);await pg.keyboard.press('g');await pg.mouse.move(mk[0]+ppf*10,mk[1]+60,{steps:4});await sl(100);await pg.mouse.click(mk[0]+ppf*10,mk[1]+60);await sl(200);
ok('G moves +10 -> 35',await cm()==='[[35,0,""]]');
// G + right-click cancels
await pg.keyboard.press('g');await pg.mouse.move(mk[0]+ppf*20,mk[1]+60,{steps:4});await pg.mouse.click(mk[0]+ppf*20,mk[1]+60,{button:'right'});await sl(300);
ok('G right-click cancels',await cm()==='[[35,0,""]]');ok('no menu after cancel',await pg.$$eval('.menu',x=>x.length)===0);
// F2 rename
await pg.keyboard.press('F2');await sl(150);await pg.keyboard.type('Drop');await pg.keyboard.press('Enter');await sl(200);
ok('F2 renames',await cm()==='[[35,0,"Drop"]]');
// undo
await pg.keyboard.press('Control+z');await sl(200);ok('undo rename',await cm()==='[[35,0,""]]');await pg.keyboard.press('Control+Shift+z');await sl(200);ok('redo rename',await cm()==='[[35,0,"Drop"]]');
// dbl-click the name = inline rename
const nm=await pg.$eval('.mk-lane .mk .mk-n',e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(nm[0],nm[1]);await sl(80);await pg.mouse.click(nm[0],nm[1]);await sl(200);ok('dbl-click name opens field',await pg.$$eval('.c-rename',x=>x.length)===1);
await pg.keyboard.press('Control+a');await pg.keyboard.type('Beat 1');await pg.keyboard.press('Enter');await sl(200);ok('inline rename',await cm()==='[[35,0,"Beat 1"]]');
// dbl-click the triangle = playhead to it
mk=await pg.$eval('.mk-lane .mk .mk-t',e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(mk[0],mk[1]);await sl(80);await pg.mouse.click(mk[0],mk[1]);await sl(200);ok('dbl-click = go to',await pg.evaluate(()=>__d.T)===35);
// length: drag the end handle (selected point marker)
const eh=await pg.$eval('.mk-lane .mk.sel .mk-e',e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.move(eh[0],eh[1]);await pg.mouse.down();await pg.mouse.move(mk[0]+ppf*12,eh[1],{steps:5});await pg.mouse.up();await sl(200);
ok('length 12',await cm()==='[[35,12,"Beat 1"]]');
// right-click menu
mk=await pg.$eval('.mk-lane .mk .mk-t',e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(mk[0],mk[1],{button:'right'});await sl(200);const items=await pg.$$eval('.menu .ml',x=>x.map(e=>e.textContent));ok('menu: '+items.join(' | '),items.includes('Set Start/End from marker'));
await pg.getByText('Set Start/End from marker').click();await sl(200);ok('Start/End from range',await pg.evaluate(()=>__d.run('return x.comp.rs+","+x.comp.re'))==='35,46');
await pg.screenshot({path:'/tmp/mk1.png',clip:{x:0,y:rr[1]-40,width:1600,height:260}});
// X deletes the selected marker (pointer over the timeline)
await pg.mouse.move(mk[0],mk[1]+80);await pg.keyboard.press('x');await sl(200);ok('X deletes',await cm()==='[]');ok('layer marker kept',await lm()!=='[]');
// layer marker: click it, Delete
const lmk=await pg.$eval('.tl-bar .mk .mk-t',e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(lmk[0],lmk[1]);await sl(150);ok('layer marker selected, clip kept',await pg.$$eval('.tl-bar .mk.sel',x=>x.length)===1);
await pg.keyboard.press('Delete');await sl(200);ok('Delete removes layer marker',await lm()==='[]');ok('clip still there',await pg.evaluate(()=>__d.layers.length)===1);
console.log(errs.length?errs:'no errors');await b.close()})();
