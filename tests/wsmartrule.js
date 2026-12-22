// media search chips and smart bin rules (Magnus 2026-12-22): what the field shows is what a smart bin saves
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
const URL=process.env.URL||'http://localhost:8766/test.html',SHOT=process.env.SHOT;let bad=0;
const ok=(n,got,want)=>{const a=JSON.stringify(got),b=JSON.stringify(want);if(a!==b)bad++;console.log(a===b?'ok  ':'FAIL',n,a===b?'':a+' want '+b)};
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900},deviceScaleFactor:SHOT?2:1});pg.setDefaultTimeout(5000);const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto(URL,{waitUntil:'networkidle'});
// an old smart bin (text only) and an old type filter, as saved before chips
await pg.evaluate(()=>{localStorage.clear();localStorage.setItem('create.proto.media',JSON.stringify({view:'list',scope:'all',types:['video'],detailW:240,cols:['label','type','name','dur','res','fps','codec','bin'],smart:[{id:'s1',name:'Comp',q:'Comp'},{id:'s2',name:'Old',q:'overlay 4k'}]}))});
await pg.reload({waitUntil:'networkidle'});await sl(1200);
await pg.evaluate(()=>{CreateMedia.addComp({name:'Test'});const v=document.getElementById('mediaHost');const a=document.querySelector('.area');});
// show the Media editor in the biggest area
await pg.evaluate(()=>{const h=document.getElementById('mediaHost');if(!h.closest('.area')){const box=document.createElement('div');box.id='tbox';box.style.cssText='position:fixed;inset:60px 300px 300px 20px;z-index:50;display:flex;flex-direction:column;background:var(--bg)';box.className='area';
  box.innerHTML='<div class="ahead" style="display:flex;height:36px"><span class="asp"></span></div><div style="position:relative;flex:1" id="tbody"></div>';document.body.append(box);box.querySelector('#tbody').append(h)}});await sl(500);
const st=()=>pg.evaluate(()=>{const B=document.getElementById('mediaHost').shadowRoot,H=document.getElementById('mediaHead').shadowRoot;const vis=id=>{const e=H.getElementById(id);return !!e&&e.offsetWidth>0};
  return {chips:[...H.querySelectorAll('.c-chip')].map(c=>c.textContent),q:H.getElementById('q').value,names:[...B.querySelectorAll('#content .name span')].map(e=>e.textContent).sort(),marks:[...B.querySelectorAll('#content mark')].map(e=>e.textContent),smart:[...B.querySelectorAll('[data-smart]')].map(e=>e.textContent),save:vis('bSave'),clear:vis('bClear'),tip:H.getElementById('bSave').dataset.tip}});
const q=pg.locator('#mediaHead #q');const smart=n=>pg.locator('#mediaHost [data-smart]').nth(n);const sug=()=>pg.locator('#mediaPop #sug .c-menuitem').allTextContents();
const pick=async t=>{await pg.locator('#mediaPop #sug .c-menuitem',{hasText:t}).first().click();await sl(150)};
let s=await st();ok('old type filter became a chip',s.chips,['Type: Video']);
await pg.locator('#mediaHead #bClear').click();s=await st();ok('clear',[s.chips,s.names.length,s.clear],[[],3,false]);
await smart(1).click();s=await st();ok('old rule split',[s.chips,s.q,s.names],[['Resolution: 4K'],'overlay',['Overlay']]);
await smart(0).click();await sl(100);s=await st();ok('smart bin shows its rule',[s.chips,s.q,s.names,s.save,s.clear],[['Type: Comp'],'',['Test'],false,false]);
if(SHOT)await pg.screenshot({path:SHOT+'/smart.png'});
// trial inside the smart bin
await q.click();await q.pressSequentially('zzz');await sl(150);s=await st();ok('trial narrows, bin untouched',[s.names,s.smart[0],s.save,s.tip],[[],'Comp1',true,'Update smart bin']);
await q.press('Escape');await sl(50);await q.press('Escape');await sl(100);s=await st();ok('Esc puts the rule back',[s.chips,s.q,s.names],[['Type: Comp'],'',['Test']]);
// same field = or, saved with the button, undone as one step
await q.click();await q.pressSequentially('vid');await sl(150);ok('suggestion',(await sug())[0].startsWith('Type: Video'),true);await pick('Type: Video');
s=await st();ok('same field = or',[s.chips,s.names],[['Type: Comp','Type: Video'],['Test','Test video']]);
await pg.locator('#mediaHead #bSave').click();await sl(150);s=await st();ok('update',[s.smart[0],s.save],['Comp2',false]);
await pg.keyboard.press('Escape');await pg.keyboard.press('Control+z');await sl(200);s=await st();ok('undo update reloads the field',[s.smart[0],s.chips],['Comp1',['Type: Comp']]);
// leaving
await pg.locator('#mediaHost [data-scope=all]').click();await sl(100);s=await st();ok('leaving empties the field',[s.chips,s.q,s.names.length],[[],'',3]);
// text stays text, and shows where it hit
await q.click();await q.pressSequentially('comp');await sl(150);s=await st();ok('typed word is text',[s.chips,s.names,s.marks],[[],['Test'],['Comp']]);
ok('fully typed word is still offered',(await sug()).some(t=>t.startsWith('Type: Comp')),true);if(SHOT)await pg.screenshot({path:SHOT+'/text.png'});
await pick('Type: Comp');s=await st();ok('pick',[s.chips,s.q],[['Type: Comp'],'']);
await q.press('Backspace');await sl(100);s=await st();ok('Backspace takes the last chip',s.chips,[]);
await q.pressSequentially('3840x2160');await sl(100);s=await st();ok('resolution is marked',s.marks[0],'3840×2160');await q.press('Escape');await q.press('Escape');
// different fields = and, type button, save
await pg.locator('#mediaHead #bTypes').click();await pg.locator('#mediaPop .c-menuitem',{hasText:'Video'}).first().click();await q.click();await q.pressSequentially('4k');await sl(100);await pick('Resolution: 4K');
s=await st();ok('and',[s.chips,s.names],[['Type: Video','Resolution: 4K'],['Test video']]);
await pg.locator('#mediaHead #bSave').click();await sl(150);s=await st();ok('saved with every chip',[s.smart[2],s.chips],['Video 4K1',['Type: Video','Resolution: 4K']]);
// save as new from the right-click menu
await q.click();await q.pressSequentially('test');await sl(200);await pg.locator('#mediaHead #bSave').click({button:'right'});await sl(100);if(SHOT)await pg.screenshot({path:SHOT+'/menu.png'});await pg.locator('#mediaPop .c-menuitem',{hasText:'Save as new'}).click();await sl(150);
s=await st();ok('save as new',s.smart.slice(2),['Video 4K1','Video 4K test1']);
// a bin comes along
await pg.locator('#mediaHost #bNewBin').click();await pg.keyboard.type('Shots');await pg.keyboard.press('Enter');await sl(200);await pg.locator('#mediaHost [data-bin]').click();await sl(100);
await q.click();await q.pressSequentially('x');await sl(150);await pg.locator('#mediaHead #bSave').click();await sl(150);s=await st();ok('bin is saved too',s.chips,['Bin: Shots']);
await pg.reload({waitUntil:'networkidle'});await sl(1200);s=await pg.evaluate(()=>JSON.parse(localStorage.getItem('create.proto.media')).smart.map(s=>[s.name,s.q,s.chips.length]));ok('kept after reload',s,[['Comp','',1],['Old','overlay',1],['Video 4K','',2],['Video 4K test','test',2],['Shots x','x',1]]);
ok('no page errors',errs,[]);console.log(bad?bad+' FAILED':'all ok');await b.close();process.exit(bad?1:0)})();
