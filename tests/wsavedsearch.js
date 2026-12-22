// Saved searches in the timeline header (src/savedsearch.js). Build with build.py --test, dist/ on port 8766
const {chromium}=require('playwright');const assert=require('assert');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1500,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await sl(1200);const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
await ev("compNew();lyNew('Solid');lyNew('Solid');layers[0].effects.push(newInstance('gaussian_blur'),newInstance('exposure'));layers[1].effects.push(newInstance('gaussian_blur'));selList([layers[0]]);panelBuild();tlRender(true)");await sl(400);
const chips=()=>pg.evaluate(()=>[...document.querySelectorAll('.ss-b')].map(x=>x.textContent+(x.getAttribute('aria-pressed')==='true'?'*':'')+(x.getAttribute('aria-disabled')==='true'?'-':'')+(x.hidden?'^':'')).join('|'));
const rows=i=>ev(`[...tlRowSet(layers[${i}])].filter(x=>!x.startsWith('exp:')).map(x=>x.replace(/fx\\d+/,'')).sort().join()`);
const c=(n,o)=>pg.locator('.ss-b').nth(n).click(o),key=async k=>{await pg.keyboard.press(k);await sl(200)},is=async(t,a,e)=>{await sl(250);const v=typeof a==='function'?await a():a;assert.equal(v,e,t);console.log('ok',t)};
await is('nothing saved from the start',chips,'');
// save a combination
await pg.click('.ss-find');await sl(200);await is('nothing to save yet',()=>pg.locator('.ss-save').isHidden(),true);
for(const t of ['position','scale']){await pg.keyboard.type(t);await sl(100);await key('Shift+Enter');assert.equal(await pg.inputValue('.search input'),'')}
await is('chips',()=>pg.locator('.ss-chips').innerText().then(t=>t.replace(/\s+/g,' ').trim()),'Position Scale');
await pg.click('.ss-save');await is('saved and on',chips,'Position, Scale*');
// text
await pg.click('.ss-find');await key('Backspace');await key('Backspace');await is('Backspace closes the last chip',()=>rows(0),'');
await pg.keyboard.type('blur');await pg.click('.ss-save');await is('text saved',chips,'Position, Scale|“blur”*');await is('opens the effect',()=>rows(0),'grp:fx:');
// only this / add / close
await c(0);await is('press = only this',()=>rows(0),'position,scale');await sl(400);await c(1,{modifiers:['Shift']});await is('Shift adds',chips,'Position, Scale*|“blur”*');
await sl(400);await c(1);await is('press again closes it alone',chips,'Position, Scale*|“blur”');
// command, edit, rename, sort, delete
await ev("tlValuePick(tlValueEntries(ssScope()).find(x=>x.name==='Exposure'&&x.group))");await ev("COMMANDS.find(c=>c.id==='timeline.save_search').run()");await is('command saves what is open',chips,'Position, Scale*|“blur”|Position, Scale, Exposure*');
await is('and is grey after that',()=>ev("kmWhy('timeline.save_search','timeline')"),'Already saved');
await sl(400);await pg.locator('.ss-b').nth(0).dblclick();await sl(300);await key('Control+A');await pg.keyboard.type('Move');await key('Enter');await is('rename keeps the rows',chips,'Move*|“blur”|Position, Scale, Exposure*');
await c(0,{button:'right'});await pg.locator('.mi',{hasText:'Edit search'}).click();await sl(200);const more=await pg.locator('.ss-chips .c-chip').count();for(let i=1;i<more;i++)await key('Backspace');await pg.click('.ss-save');await is('edit keeps the name',()=>ev("ssText(ssList[0])+'/'+ssList[0].name"),'Position/Move');
const A=await pg.locator('.ss-b').nth(0).boundingBox(),C=await pg.locator('.ss-b').nth(1).boundingBox();await pg.mouse.move(A.x+9,A.y+9);await pg.mouse.down();await pg.mouse.move(C.x+C.width-4,A.y+9,{steps:8});await sl(250);await pg.mouse.up();await sl(500);
await is('sorted',()=>ev("ssList.map(s=>s.name).join('|')"),'“blur”|Move|Position, Scale, Exposure');
await c(1,{button:'right'});await pg.locator('.mi',{hasText:'Delete'}).click();await is('deleted',()=>ev("ssList.map(s=>s.name).join('|')"),'“blur”|Position, Scale, Exposure');
// one history
const names="ssList.map(s=>s.name+':'+ssText(s)).join('|')",want=['“blur”:“blur”|Move:Position|Position, Scale, Exposure:Position, Scale, Exposure','Move:Position|“blur”:“blur”|Position, Scale, Exposure:Position, Scale, Exposure','Move:Position, Scale|“blur”:“blur”|Position, Scale, Exposure:Position, Scale, Exposure','Position, Scale:Position, Scale|“blur”:“blur”|Position, Scale, Exposure:Position, Scale, Exposure','Position, Scale:Position, Scale|“blur”:“blur”'];
for(const w of want){await key('Control+Z');await is('undo',()=>ev(names),w)}
for(let i=0;i<5;i++)await key('Control+Shift+Z');await is('redo all',()=>ev(names),'“blur”:“blur”|Position, Scale, Exposure:Position, Scale, Exposure');
// other layers, kept after a reload, narrow
await ev('selList([layers[1]]);panelBuild()');await is('Exposure is only half there',chips,'“blur”|Position, Scale, Exposure');
await ev("layers[1].effects=[];panelBuild();tlRender(true)");await is('grey without the effect',chips,'“blur”-|Position, Scale, Exposure');
await pg.screenshot({path:'/tmp/ss.png'});
await is('header still drags and has its menu',()=>pg.evaluate(()=>{const a=document.querySelector('.ahead:has(.tl-lead) .asp').getBoundingClientRect();return a.width>200}),true);
await ev("ssChange('x',[...ssList,...[1,2,3,4,5,6,7,8].map(i=>({id:'n'+i,name:'Search number '+i,items:[{k:'layer|rotation',name:'Rotation'}],q:''}))])");await pg.setViewportSize({width:900,height:700});await sl(400);
await pg.click('.ss-more');await is('the rest is behind the arrow',()=>pg.locator('.menu .mi',{hasText:'Search number 8'}).count(),1);await pg.screenshot({path:'/tmp/ss2.png'});
await pg.locator('.menu .mi',{hasText:'Search number 8'}).click({button:'right'});await pg.locator('.mi',{hasText:'Rename'}).click();await sl(300);await key('Control+A');await pg.keyboard.type('Last');await key('Enter');await is('a hidden one can be renamed',()=>ev('ssList[9].name'),'Last');
await ev('tlValuePick(tlValueEntries(ssScope()).find(x=>x.k==="layer|opacity"));ssEdit(ssList[0])');await is('edit holds only that search',()=>ev('[...document.querySelectorAll(".ss-chips .c-chip")].length+document.querySelector(".search input").value'),'0blur');await key('Escape');
await pg.setViewportSize({width:1500,height:900});await sl(400);await is('wider again shows more',async()=>!(await chips()).split('|').slice(0,8).some(x=>x.endsWith('^')),true);
await sl(1200);await pg.reload({waitUntil:'networkidle'});await sl(1200);await is('kept after reload',()=>ev('ssList.length'),10);
assert.deepEqual(errs,[]);console.log('all ok');await b.close()})().catch(e=>{console.error(e);process.exit(1)});
