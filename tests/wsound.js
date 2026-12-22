// a clip with sound shows a speaker; click = sound off/on (all selected), crossed + faded wave, undo, command, persists
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let fails=0;const ok=(n,c)=>{console.log((c?'PASS ':'FAIL ')+n);if(!c)fails++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Test video');await sl(400);await addMedia(pg,'Overlay');await sl(600);
const st=()=>pg.evaluate(()=>__d.layers.map(L=>({n:L.name,audio:!!L.audio,off:!!L.soundOff,btn:!!document.querySelector(`.tl-bar[data-uid="${L.uid}"] .tl-snd`)})));
let s=await st();console.log(JSON.stringify(s));
ok('speaker only on the clip with sound',s.every(x=>x.btn===x.audio)&&s.some(x=>x.btn));
const btn=async()=>pg.evaluate(()=>{const r=document.querySelector('.tl-snd').getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]});
let p=await btn();await pg.mouse.click(...p);await sl(300);s=await st();
ok('click = sound off',s.find(x=>x.audio).off);
ok('crossed speaker',await pg.evaluate(()=>document.querySelector('.tl-snd').classList.contains('off')));
ok('M untouched',await pg.evaluate(()=>__d.layers.every(L=>!L.muted)));
await pg.mouse.move(800,800);await pg.keyboard.press('Control+z');await sl(300);ok('undo = on again',!(await st()).find(x=>x.audio).off);
// command over the selected clip
const bar=await pg.evaluate(()=>{const L=__d.layers.find(L=>L.audio);const r=document.querySelector(`.tl-bar[data-uid="${L.uid}"]`).getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]});
await pg.mouse.click(...bar);await sl(200);await pg.keyboard.press('Control+Space');await sl(250);await pg.keyboard.type('Mute sound');await sl(300);await pg.keyboard.press('Enter');await sl(400);
ok('command Mute sound',(await st()).find(x=>x.audio).off);
await sl(1500);await pg.reload({waitUntil:'networkidle'});await sl(2500);ok('kept after reload',(await st()).find(x=>x.audio)?.off===true);
const r=await pg.evaluate(()=>{const b=document.querySelector('.tl-snd').closest('.tl-bar').getBoundingClientRect();return [b.x,b.y,Math.min(b.width,500),b.height]});await pg.screenshot({path:'sound.png',clip:{x:r[0]-5,y:r[1]-5,width:r[2]+10,height:r[3]+10}});
console.log(errs.length?errs:'no errors',fails+' failed');await b.close()})();
