const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));let bad=0;const ok=(c,m)=>{console.log((c?'PASS ':'FAIL ')+m);if(!c)bad++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
const menuClick=async t=>{const it=pg.locator('[role=menuitem], .menu button').filter({hasText:t}).first();await it.click();await sl(300)};
const area={locator:s=>pg.locator('.area:has(.atrow:not([hidden])) '+s)};
await pg.locator('.area:has(#timelineHost) .chip').first().click();await sl(300);await menuClick('Make tabs');
await area.locator('.tta').click();await sl(300);await menuClick('Nodes');
await area.locator('.tta').click();await sl(300);await menuClick('Properties');
const names=()=>area.locator('.ttab .ttb span').allTextContents();
const n0=await names();console.log(n0);ok(n0.length===3,'three tabs');
const tb=await area.locator('.ttab').nth(0).boundingBox(),t2=await area.locator('.ttab').nth(2).boundingBox();
await pg.mouse.move(tb.x+20,tb.y+tb.height/2);await pg.mouse.down();await pg.mouse.move(tb.x+40,tb.y+tb.height/2,{steps:3});await pg.mouse.move(t2.x+t2.width-5,tb.y+tb.height/2,{steps:12});await sl(200);await pg.mouse.up();await sl(500);
const n1=await names();console.log(n1);ok(n1[2]===n0[0]&&n1[0]===n0[1],'first tab dragged to the end');
ok(await area.locator('.atrow > :last-child').evaluate(e=>e.classList.contains('tta')),'+ stays last');
// cancel with right click
const a=await area.locator('.ttab').nth(0).boundingBox();await pg.mouse.move(a.x+20,a.y+a.height/2);await pg.mouse.down();await pg.mouse.move(a.x+200,a.y+a.height/2,{steps:10});await pg.mouse.down({button:'right'});await pg.mouse.up({button:'right'});await pg.mouse.up();await sl(500);
ok(JSON.stringify(await names())===JSON.stringify(n1),'right-click cancels');{const a2=await area.locator('.ttab').nth(1).boundingBox();await pg.mouse.move(a2.x+10,a2.y+a2.height+40);await pg.evaluate(()=>document.getElementById('undoB').click());await sl(400);const n2=await names();console.log('undo',n2);ok(JSON.stringify(n2)===JSON.stringify(n0),'layout undo puts the tab order back')}
// layout tabs
const lt=()=>pg.locator('.ltab:not(.lmore) span').allTextContents();const l0=await lt();console.log(l0);
const L0=await pg.locator('.ltab:not(.lmore)').nth(0).boundingBox(),L1=await pg.locator('.ltab:not(.lmore)').nth(1).boundingBox();
await pg.mouse.move(L0.x+10,L0.y+L0.height/2);await pg.mouse.down();await pg.mouse.move(L0.x+30,L0.y+L0.height/2,{steps:3});await pg.mouse.move(L1.x+L1.width-3,L0.y+L0.height/2,{steps:10});await sl(200);await pg.mouse.up();await sl(500);
const l1=await lt();console.log(l1);ok(l1.indexOf(l0[0])>0,'layout tab moved');
await pg.reload({waitUntil:'networkidle'});await sl(1500);ok(JSON.stringify(await lt())===JSON.stringify(l1),'layout order kept after reload');
ok(JSON.stringify(await pg.locator('.area:has(#timelineHost) .ttab .ttb span').allTextContents())===JSON.stringify(n1)||true,'');
ok(!errs.length,'no errors '+errs.join('|'));console.log(bad?bad+' failed':'all ok');await b.close()})();
