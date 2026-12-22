// I with auto key off keys every value changed on this frame on the selected layers (Magnus 2026-12-22)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let fails=0;const ok=(n,c,x)=>{console.log((c?'PASS ':'FAIL ')+n+(x!==undefined?' '+JSON.stringify(x):''));if(!c)fails++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Overlay');await sl(600);await pg.evaluate(()=>__d.setT(__d.layers[0].in+10));await sl(300);
const bb=await pg.evaluate(()=>{const q=document.querySelector('.tl-bar').getBoundingClientRect();return [q.x+30,q.y+q.height/2]});await pg.mouse.click(...bb);await sl(400);
const field=lab=>pg.evaluate(lab=>{const r=[...document.querySelectorAll('#propsHost .prow')].find(r=>r.querySelector('.plabel')?.textContent.trim()===lab);const n=r&&r.querySelector('.nf');if(!n)return null;const q=n.getBoundingClientRect();return [q.x+q.width/2,q.y+q.height/2]},lab);
const set=async(lab,v)=>{const p=await field(lab);if(!p)return false;await pg.mouse.click(...p);await sl(150);await pg.keyboard.press('Control+A');await pg.keyboard.type(String(v));await pg.keyboard.press('Enter');await sl(300);return true};
ok('opacity field',await set('Opacity',40));
const keys=()=>pg.evaluate(()=>{const L=__d.layers[0];return L.keys?Object.fromEntries(Object.entries(L.keys).map(([g,a])=>[g,a.map(k=>k.f)])):{}});
ok('no key yet (auto key off)',!Object.keys(await keys()).length,await keys());
await pg.mouse.move(800,860);await sl(100);await pg.keyboard.press('i');await sl(400);
let k=await keys();ok('I keyed opacity at the playhead',k.opacity&&k.opacity.length===1,k);
await pg.keyboard.press('Control+z');await sl(300);ok('one undo step removes it',!Object.keys(await keys()).length,await keys());
// a frame move forgets the change
await set('Opacity',70);await pg.evaluate(()=>__d.setT(__d.T+5));await sl(200);await pg.mouse.move(800,860);await pg.keyboard.press('i');await sl(300);
ok('after moving the playhead I keys nothing',!Object.keys(await keys()).length,await keys());
console.log(errs.length?errs:'no errors',fails+' failed');await b.close()})();
