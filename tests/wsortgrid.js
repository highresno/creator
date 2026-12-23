// Swatches in the colour picker (a grid) and the columns in Media are sorted with the shared component (src/reorder.js)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const SHOT=process.env.SHOT;
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let bad=0;const ok=(n,c,x)=>{console.log((c?'ok   ':'FAIL ')+n,c?'':JSON.stringify(x));if(!c)bad++};const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
const at=l=>l.evaluate(e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
const drag=async(a,b,mid)=>{await pg.mouse.move(...a);await pg.mouse.down();await pg.mouse.move(...b,{steps:12});await sl(300);const r=mid&&await mid();await pg.mouse.up();await sl(400);return r};
// ---- swatches
await ev("compNew({w:1000,h:500,fps:25,rs:0,re:99});lyNew('Solid');panelBuild();0");await sl(300);await pg.click('#props .lysw');await sl(300);
const S=pg.locator('#cpPop .lib .c-swatch'),ids=()=>S.evaluateAll(a=>a.map(e=>e.dataset.swatch)),cur=()=>ev('sel.solid');
for(let i=await S.count();i<20;i++){await pg.locator('#cpPop .lib .add').click();await sl(30)}
const i0=await ids(),n=i0.length,per=await S.evaluateAll(a=>a.filter(e=>e.getBoundingClientRect().top===a[0].getBoundingClientRect().top).length);ok('more than one row',n>per&&per>3,[n,per]);
const c0=await cur(),stay=await drag(await at(S.nth(1)),await at(S.nth(per+2)),async()=>{if(SHOT)await pg.screenshot({path:SHOT+'/swatches.png'});return [await ids(),await pg.locator('#cpPop .lib .sr-slot.on').count(),await pg.locator('#cpPop .lib .sr-lift').count()]});
ok('ghost and lifted swatch, nothing changed yet',stay[0].join()===i0.join()&&stay[1]===1&&stay[2]===1,stay);
const want=i0.filter(x=>x!==i0[1]);want.splice(per+2,0,i0[1]);ok('down to the next row',(await ids()).join()===want.join(),[await ids(),want]);
ok('a drag does not pick the colour',await cur()===c0);ok('saved',(await ev("JSON.stringify(localStorage)")).indexOf(want[0])>=0);
await drag(await at(S.nth(per+2)),await at(S.nth(1)));ok('and back',(await ids()).join()===i0.join());
await drag(await at(S.nth(n-1)),[(await at(S.nth(0)))[0]-300,(await at(S.nth(0)))[1]-300]);ok('last to first, held inside the grid',(await ids()).join()===[i0[n-1],...i0.slice(0,-1)].join(),await ids());const i1=await ids();
await drag(await at(S.nth(0)),await at(S.nth(3)),async()=>{await pg.keyboard.press('Escape');await sl(200)});ok('Esc puts it back, the picker stays open',(await ids()).join()===i1.join()&&await pg.evaluate(()=>document.getElementById('cpPop').classList.contains('open')));
await drag(await at(S.nth(0)),await at(S.nth(3)),async()=>{await pg.mouse.down({button:'right'});await pg.mouse.up({button:'right'});await sl(200)});ok('right-click too, no menu',(await ids()).join()===i1.join()&&!await pg.evaluate(()=>[...document.querySelectorAll('.menu,.c-menu')].some(m=>m.getClientRects().length)));
await sl(500);ok('cleaned up',!await pg.evaluate(()=>document.querySelectorAll('.sr-slot,.sr-item,.sr-lift,.sr-host,body.sorting').length));
await S.nth(2).click();await sl(200);ok('a click picks it',await S.nth(2).evaluate(e=>e.classList.contains('cur')));await pg.keyboard.press('Escape');await sl(200);
// ---- columns in Media
await pg.evaluate(()=>CreateShowEditor('media'));await ev("COMMANDS.find(c=>c.id==='media.list').run();0");await sl(400);const head=pg.locator('#mediaHost .lh>[data-col]');
ok('the list is shown',await head.count()>2,await head.count());const cols=()=>head.evaluateAll(a=>a.map(e=>e.dataset.col)),k0=await cols(),sorted=()=>pg.locator('#mediaHost .lh>.on').evaluateAll(a=>a.map(e=>e.dataset.col).join()),s0=await sorted();
const a=await at(head.nth(0)),q=await at(head.nth(1));const m=await drag(a,[q[0]+30,q[1]],async()=>{if(SHOT)await pg.screenshot({path:SHOT+'/columns.png'});return [await pg.locator('#mediaHost .lh .sr-slot.on').count(),await pg.locator('#mediaHost .sr-lift').count(),await pg.locator('#mediaHost .lh').evaluate(e=>getComputedStyle(e).position),await pg.locator('#mediaHost .lh .sr-slot').evaluate(e=>getComputedStyle(e).borderTopStyle)]});
ok('same ghost and look, the header stays sticky',m.join()==='1,1,sticky,dashed',m);const k1=await cols();ok('the column moved',k1.join()===[k0[1],k0[0],...k0.slice(2)].join(),k1);ok('a drag does not sort the list',await sorted()===s0,[s0,await sorted()]);
await drag(await at(head.nth(0)),[a[0]+400,a[1]],async()=>{await pg.keyboard.press('Escape');await sl(200)});ok('Esc puts it back',(await cols()).join()===k1.join());
await sl(400);await head.nth(0).click();await sl(200);ok('a click still sorts',await sorted()===k1[0],[await sorted(),k1]);
ok('no errors',!errs.length,errs);console.log(bad?bad+' failed':'all ok');process.exitCode=bad?1:0;await b.close()})();
