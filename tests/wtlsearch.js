// Shift+A over the timeline: the value search (src/tlsearch.js)
const {chromium}=require('playwright');const assert=require('assert');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1000}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Overlay');await addMedia(pg,'Test video');
const at=await pg.evaluate(()=>{const r=document.querySelector('.tl-tracks').getBoundingClientRect();return [r.left+r.width*.6,r.top+20]});
const pick=ids=>pg.evaluate(ids=>{__ng.sel(ids.map(i=>__d.layers[i]))},ids);
const open=async()=>{await pg.mouse.move(at[0]+3,at[1]);await pg.mouse.move(...at);await pg.keyboard.press('Shift+A');await sl(150)};
const list=()=>pg.evaluate(()=>[...document.querySelectorAll('.search .si')].map(x=>x.querySelector('b').textContent+' | '+x.querySelector('small').textContent+(x.classList.contains('open')?' *':'')));
const rows=()=>pg.evaluate(()=>__d.layers.map(L=>__d.rows(L).join(',')));
const type=async t=>{await pg.keyboard.type(t);await sl(100)};const key=async k=>{await pg.keyboard.press(k);await sl(150)};
const isOpen=()=>pg.evaluate(()=>!!document.querySelector('.search'));
assert.equal(await pg.evaluate(()=>!!document.querySelector('.tl-q')),false);
// two blurs on layer 0, one on layer 1
await pick([0]);await pg.evaluate(()=>__ng.addFx(['gaussian_blur','gaussian_blur']));await pick([1]);await pg.evaluate(()=>__ng.addFx(['gaussian_blur']));
const names=await pg.evaluate(()=>__d.layers.map(L=>L.name));
// one layer: Properties order
await pick([0]);await open();let l=await list();console.log(l);
assert.deepEqual(l.slice(0,3),['Transform | All values','Blend mode | Transform','Opacity | Transform']);assert(l.includes('Gaussian Blur 2 | All values'));assert(!l.some(x=>x.endsWith('Layer')));
await pg.screenshot({path:'/tmp/tlsearch.png'});
// a value opens its row and the popup closes; the next is added; again = closed
await type('rot');await key('Enter');assert.equal(await isOpen(),false);assert.equal((await rows())[0],'rotation');
await open();await type('position');await key('Enter');assert.equal((await rows())[0],'position,rotation');
await open();l=await list();assert(l.includes('Rotation | Transform *'));await type('rot');await key('Enter');assert.equal((await rows())[0],'position');
// Shift+Enter and Shift+click keep it open
await open();await type('scale');await key('Shift+Enter');assert.equal(await isOpen(),true);assert((await list()).includes('Scale | Transform *'));assert.equal(await pg.inputValue('.search input'),'');
await pg.keyboard.press('Control+A');await type('opacity');await pg.click('.search .si',{modifiers:['Shift']});await sl(100);assert.equal(await isOpen(),true);await key('Escape');
assert.equal((await rows())[0],'opacity,position,scale');
// an effect opens as a whole; closing one value keeps the others
await open();await type('gaussian blur 2');await key('Enter');let r=(await rows())[0];console.log(r);const fx=r.split(',').filter(x=>x.startsWith('fx.'));assert(/grp:fx:/.test(r)&&fx.length>1);
await open();const amt=(await list()).find(x=>/\| Gaussian Blur 2 \*/.test(x)).split(' | ')[0];await type('gaussian blur 2 '+amt.toLowerCase());await key('Enter');
assert.equal((await rows())[0].split(',').filter(x=>x.startsWith('fx.')).length,fx.length-1);
// two layers: merged, partial ones name the layer, a half-open value opens on the rest
await pick([0,1]);await open();l=await list();console.log(l);assert.equal(l.filter(x=>x.startsWith('Position')).length,1);assert(l.includes('Gaussian Blur | All values'));assert(l.includes('Gaussian Blur 2 | All values · '+names[0]));
await type('position');await key('Enter');assert((await rows()).every(x=>x.includes('position')));
await open();await type('position');await key('Enter');assert((await rows()).every(x=>!x.includes('position')));
// nothing selected: every layer, plus the layers themselves
await pick([]);await sl(600);await open();l=await list();assert(names.every(n=>l.includes(n+' | Layer')));
await type('rotation');await key('Enter');await sl(600);assert((await rows()).some(x=>x==='rotation')); // rows from before stay open now (no close on deselect, 2026-12-22)assert.equal(await pg.evaluate(()=>__d.selSet.size),2);
await pick([]);await sl(600);await open();await type(names[1]);await pg.locator('.search .si',{hasText:'Layer'}).first().click();await sl(200);assert.deepEqual(await pg.evaluate(()=>[...__d.selSet].map(L=>L.name)),[names[1]]);
// the command runs from Ctrl+Space, and picks leave its recent list alone
await pg.mouse.move(...at);await pg.keyboard.press('Control+Space');await sl(200);assert(!(await list()).some(x=>x.startsWith('Rotation')));await type('search layer values');await key('Enter');assert((await list()).includes('Transform | All values'));await key('Escape');
assert.deepEqual(errs,[]);console.log('ok');await b.close()})().catch(e=>{console.error(e);process.exit(1)});
