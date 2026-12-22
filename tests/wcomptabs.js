// open comps as tabs (src/comptabs.js), with a real mouse: open, switch, close, sort, rename, menu, Alt+1..9, overflow, reload
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const SHOT=process.env.SHOT; // SHOT=dir also saves pictures
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900},deviceScaleFactor:SHOT?2:1});let bad=0;
const ok=(n,v,x)=>{if(!v){bad++;process.exitCode=1}console.log((v?'ok   ':'FAIL ')+n+(x===undefined?'':' '+JSON.stringify(x)))};pg.on('pageerror',e=>ok('page error '+e.message,false));
await pg.route('**/*',r=>r.request().url().startsWith('http://localhost')||SHOT?r.continue():r.abort());
const ready=()=>pg.waitForFunction(()=>window.__ng&&window.CreateMedia&&CreateMedia.list);
await pg.goto('http://localhost:8766/test.html');await ready();await sl(600);
const ev=s=>pg.evaluate(s=>__ng.ev(s),s),shot=async(n,h=220)=>{if(SHOT)await pg.screenshot({path:SHOT+'/'+n+'.png',clip:{x:0,y:0,width:1000,height:h}})};
const tabs=()=>pg.$$eval('.ctab:not([hidden])',a=>a.map(t=>(t.classList.contains('cur')?'*':'')+t.querySelector('span').textContent).join(' '));
const tab=n=>pg.locator('.ctab:not([hidden])').filter({hasText:n}),media=()=>pg.evaluate(()=>CreateMedia.list().filter(m=>m.type==='comp').length),title=()=>pg.locator('.vh-comp').innerText();
const is=async(n,want)=>{await sl(120);const got=await tabs();ok(n,got===want,got)};
await is('no comp, no tab','');ok('row and plus are there',await pg.locator('.ctabs [data-act=new]').isVisible());
const plus=pg.locator('.ctabs [data-act=new]');for(let i=0;i<4;i++){await plus.click();await sl(450)}
await is('plus makes comps','Comp 1 Comp 2 Comp 3 *Comp 4');ok('title is only text',/^Comp 4\s+\d+ × \d+ · \d+ fps$/.test((await title()).replace(/\n/g,' '))&&await pg.locator('.vh-comp svg').count()===0,await title());
await pg.locator('.vh-comp').click();await sl(500);ok('title opens no list',await pg.locator('.menu').count()===0);
// each comp keeps zoom, timeline zoom and selection
await tab('Comp 1').click();await is('click switches','*Comp 1 Comp 2 Comp 3 Comp 4');
await ev("lyNew('Solid');lyNew('Solid');selList([layers[0]]);sel=layers[0];anim=null;cam={zoom:.77,cx:100,cy:200};fitMode=false;tl.fit=false;tl.z=1.9;tl.f0=12;setT(33)");await sl(200);
const st="JSON.stringify([cam,fitMode,tl.z,tl.f0,[...selSet].map(L=>L.uid),sel&&sel.uid,T])",was=await ev(st);
await tab('Comp 2').click();await sl(500);ok('another comp has its own view',await ev('fitMode&&!sel&&!selSet.size&&tl.fit')===true);
await pg.mouse.move(700,300);await pg.keyboard.press('Alt+1');await sl(500);ok('Alt+1 comes back to the same place',await ev(st)===was,[was,await ev(st)]);
await pg.keyboard.press('Alt+9');await is('Alt+9 without a tab does nothing','*Comp 1 Comp 2 Comp 3 Comp 4');
// one line: app icon, comp tabs, layouts at the far right; the icon opens File and Edit
const L=await pg.evaluate(()=>{const r=q=>document.querySelector(q).getBoundingClientRect(),m=r('.lmore'),c=r('.ctab'),b=r('.brand');return [Math.abs(c.top+c.height/2-m.top-m.height/2)<1,innerWidth-m.right<=8,c.left-b.right<20,r('#ws').top<=44]});ok('one line, layouts at the far right',L.every(Boolean),L);
const rows=()=>pg.locator('.c-menu .c-menu-head,.c-menu .c-menuitem').allInnerTexts();await pg.locator('.brand').click();await sl(150);await shot('app-menu',300);const r0=(await rows()).map(x=>x.split('\n')[0].trim());ok('icon opens File and Edit',r0.length===7&&r0[0]==='File'&&r0[3]==='Edit',r0);
await pg.locator('.brand').click();await sl(150);ok('a second click closes it',(await rows()).length===0);await pg.locator('.brand').click();await sl(150);await pg.locator('.c-menuitem',{hasText:'Settings'}).click();await sl(200);ok('a row runs',await ev('!!settingsEl'));await ev('closeSettings()');
// closing
await shot('tabs');await tab('Comp 3').locator('.ctx').click();await is('x closes a tab beside','*Comp 1 Comp 2 Comp 4');ok('the comps are still in media',await media()===4&&await ev('COMPS.length')===4);
await tab('Comp 1').click({button:'middle'});await is('middle click closes the open one, right neighbour takes over','*Comp 2 Comp 4');
await ev("CreateMedia.onOpenComp(CreateMedia.list().find(m=>m.name==='Comp 1').id)");await is('opening from media brings the tab back','Comp 2 Comp 4 *Comp 1');ok('with its layers and view',await ev('layers.length')===2&&await ev(st)===was);
await ev("CreateMedia.onOpenComp(CreateMedia.list().find(m=>m.name==='Comp 2').id)");await is('open already = goes to its tab','*Comp 2 Comp 4 Comp 1');
// sorting
const box=async n=>{const r=await tab(n).boundingBox();return [r.x+20,r.y+r.height/2,r.width]};
let a=await box('Comp 2'),c=await box('Comp 1');await pg.mouse.move(a[0],a[1]);await pg.mouse.down();await pg.mouse.move(c[0]+30,a[1],{steps:10});await sl(250);await shot('tabs-drag');
const g=await pg.evaluate(()=>{const s=document.querySelector('.ctabs .sr-slot'),l=[...document.querySelectorAll('.ctab')].map(x=>x.getBoundingClientRect()),r=s.getBoundingClientRect();return [Math.round(r.left-l[2].right),Math.round(r.width-l[0].width)]});ok('ghost: one gap after the last tab, as wide as the tab',g[0]===4&&g[1]===0,g);
await pg.mouse.up();await sl(400);await is('dragged to the end','Comp 4 Comp 1 *Comp 2');
a=await box('Comp 4');await pg.mouse.move(a[0],a[1]);await pg.mouse.down();await pg.mouse.move(a[0]+200,a[1],{steps:8});await pg.keyboard.press('Escape');await pg.mouse.up();await sl(400);await is('Esc cancels a drag','Comp 4 Comp 1 *Comp 2');
// names
await sl(500);await tab('Comp 4').locator('span').dblclick();await sl(200);await pg.keyboard.type('Intro');await pg.keyboard.press('Enter');await sl(300);await is('double-click renames','*Intro Comp 1 Comp 2');ok('media and title follow',await pg.evaluate(()=>CreateMedia.list().some(m=>m.name==='Intro'))&&(await title()).startsWith('Intro'));
// menu
await tab('Comp 2').click({button:'right'});await sl(150);await shot('tabs-menu');ok('menu rows',(await pg.locator('.menu .ml').allInnerTexts()).join()==='Rename comp,Close,Close others,Close all');
await pg.locator('.menu .mi',{hasText:'Close others'}).click();await is('close others keeps the clicked one','*Comp 2');
await tab('Comp 2').click({button:'right'});await sl(150);ok('close others is grey with one tab',await pg.locator('.menu .mi',{hasText:'Close others'}).isDisabled());await pg.keyboard.press('Escape');await pg.mouse.click(700,300);
// undo opens the comp the step was made in, a closed tab otherwise stays closed
await sl(500);await tab('Comp 2').locator('.ctx').click();await is('last tab closed','');ok('empty view',await ev("compCur===-1&&document.body.classList.contains('nocomp')&&!layers.length&&COMPS.length===4"));
await sl(1300);await pg.reload();await ready();await sl(900);await is('all closed after a reload too','');ok('nothing lost',await ev('COMPS.length')===4&&await media()===4);
await ev('lyNew("Solid")');await sl(300);ok('a new layer with every tab closed makes a comp',await ev('COMPS.length')===5&&await ev('layers.length')===1,await tabs());
const five=await tabs();await ev('AppHistory.undo()');await ev('AppHistory.undo()');await sl(200);await is('undo takes that comp and its tab away','');await ev('AppHistory.redo()');await is('redo brings them back',five);
await ev("compShow(COMPS[0].id)");await ev("compTabMenu(0,0,COMPS[0].id,'.ctabs');closeMenu()");await sl(200);const two=await tabs();await sl(1300);await pg.reload();await ready();await sl(900);await is('tabs and the open comp survive a reload',two);
// more tabs than there is room for
await ev("for(let i=0;i<20;i++)compNew()");await sl(400);const fit=await pg.evaluate(()=>{const c=document.getElementById('ctabs');return [c.scrollWidth<=c.clientWidth,[...c.querySelectorAll('.ctab:not([hidden])')].length,!!c.querySelector('.ctab.cur:not([hidden])'),c.querySelectorAll('.ctab').length]});ok('the rest is behind the arrow, the open one is shown',fit[0]&&fit[1]<fit[3]&&fit[2],fit);
await shot('tabs-many');await pg.locator('.ctmore').click();await sl(150);ok('arrow lists the hidden ones',await pg.locator('.menu .mi').count()===fit[3]-fit[1]);const nm=await pg.locator('.menu .ml').first().innerText();await pg.locator('.menu .mi').first().click();await sl(400);ok('picking one opens it in the row',(await tabs()).split('*')[1]===nm,nm);
// removing a comp in media: next tab, or empty
await ev("compTabClose(compTabOthers(COMPS[compCur].id));0");await ev("compRemoveMedia([COMPS[compCur].mid])");await sl(200);await is('the only open comp removed: empty, no closed comp pops up','');await ev('AppHistory.undo()');await is('undo brings comp and tab back','*'+nm);
if(SHOT)await pg.screenshot({path:SHOT+'/full.png'});
console.log(bad?bad+' failed':'all ok');await b.close()})();
