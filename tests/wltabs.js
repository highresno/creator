const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
const tabs=()=>pg.evaluate(()=>[...document.querySelectorAll('.ltab')].map(t=>(t.classList.contains('cur')?'*':'')+t.textContent));
console.log('tabs',await tabs());
const t2=await pg.evaluate(()=>{const t=document.querySelectorAll('.ltab')[1];const r=t.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(t2[0],t2[1]);await sl(400);console.log('after click',await tabs());
await pg.mouse.dblclick(t2[0],t2[1]);await sl(200);await pg.keyboard.type('Grade');await pg.keyboard.press('Enter');await sl(300);console.log('after rename',await tabs());
// no arrow and no dot: right-click a tab, also one that is not chosen, has everything; unsaved changes show there
const ok=(n,v,x)=>{if(!v)process.exitCode=1;console.log((v?'ok   ':'FAIL ')+n,x===undefined?'':x)};
const menu=async i=>{await pg.locator('.ltab').nth(i).click({button:'right'});await sl(300);const m=await pg.evaluate(()=>[...document.querySelectorAll('.c-menu .c-menuitem')].filter(x=>x.getClientRects().length).map(x=>(x.disabled?'-':'')+x.querySelector('span:not(.ph)').textContent));return m};
const m1=await menu(0);ok('right-click chooses the tab and opens its menu',m1.length===5&&(await tabs())[0][0]==='*',m1);ok('nothing changed = Save is grey',m1[0][0]==='-');await pg.keyboard.press('Escape');
const sash=await pg.evaluate(()=>{const v=document.querySelector('.dv.x')?.getBoundingClientRect();return v&&[v.left+v.width/2,v.top+v.height/2]});ok('found an edge to drag',!!sash);
if(sash){await pg.mouse.move(sash[0],sash[1]);await pg.mouse.down();await pg.mouse.move(sash[0]-90,sash[1],{steps:5});await pg.mouse.up();await sl(300)}
const m2=await menu(0);ok('a changed layout can be saved and reverted from the menu',m2[0][0]!=='-'&&m2[1][0]!=='-',m2);if(process.env.SHOT)await pg.screenshot({path:process.env.SHOT+'/ltabs.png',clip:{x:1000,y:0,width:600,height:240}});await pg.keyboard.press('Escape');
ok('no arrow, no dot',await pg.evaluate(()=>[...document.querySelectorAll('.ltab')].every(t=>!t.querySelector('i,svg'))));
await pg.screenshot({path:'/tmp/t/ltabs.png',clip:{x:0,y:0,width:900,height:44}});console.log(errs.length?errs:'no errors');await b.close()})();
