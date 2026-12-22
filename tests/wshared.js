// ONE value component: Properties and timeline rows share units, link, rotation fields; Blend + Opacity lead Transform
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let fails=0;const ok=(n,c)=>{console.log((c?'PASS ':'FAIL ')+n);if(!c)fails++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Test video');await sl(600);
// Properties: no Layer section, Transform starts with Blend then Opacity
const plist=await pg.evaluate(()=>[...document.querySelectorAll('.pllist .plrow')].map(r=>r.textContent.trim()));ok('no Layer section in the list '+JSON.stringify(plist),!plist.includes('Layer'));
const prows=await pg.evaluate(()=>[...document.querySelectorAll('#props .prow .plabel')].map(x=>x.textContent.trim()));ok('Transform rows '+JSON.stringify(prows),prows[0]==='Blend mode'&&prows[1]==='Opacity'&&prows.includes('Anchor'));
// timeline: open Transform expanded
const p=await pg.$$eval('.tl-bar',x=>{const r=x[0].getBoundingClientRect();return [r.left+30,r.top+r.height/2]});
await pg.mouse.click(p[0],p[1]);await sl(150);await pg.keyboard.press('u');await sl(60);await pg.keyboard.press('u');await sl(600);
const hdr=await pg.evaluate(()=>{const h=[...document.querySelectorAll('.tl-name.grp')].find(n=>/Transform/.test(n.textContent));const r=h.querySelector('.tl-chev').getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]});
await pg.mouse.click(...hdr);await sl(600);
const tl=await pg.evaluate(()=>[...document.querySelectorAll('.tl-name.sub[data-g]')].filter(n=>!n.classList.contains('grp')).map(n=>[n.dataset.g,n.querySelectorAll('.slink').length,n.querySelectorAll('.nf').length,n.querySelectorAll('.dd').length,[...n.querySelectorAll('.unit')].map(u=>u.textContent).join('/')]));
console.log(JSON.stringify(tl));
const row=g=>tl.find(r=>r[0]===g)||[];
ok('timeline Blend row first with a dropdown',tl[0]&&tl[0][0]==='blend'&&tl[0][3]===1);
ok('timeline Opacity second',tl[1]&&tl[1][0]==='opacity');
ok('timeline link on anchor/position/scale',row('anchor')[1]===1&&row('position')[1]===1&&row('scale')[1]===1&&row('rotation')[1]===0);
ok('timeline rotation units x/°',row('rotation')[4]==='x/°');
// link: toggle in timeline shows in Properties too
const lb=await pg.evaluate(()=>{const b=document.querySelector('.tl-name.sub[data-g="position"] .slink').getBoundingClientRect();return [b.x+b.width/2,b.y+b.height/2]});
await pg.mouse.click(...lb);await sl(400);
const st=await pg.evaluate(()=>({tl:document.querySelector('.tl-name.sub[data-g="position"] .slink').getAttribute('aria-pressed'),pr:[...document.querySelectorAll('#props .prow')].find(r=>/Position/.test(r.textContent)).querySelector('.slink').getAttribute('aria-pressed'),plink:__d.layers[0].plink}));
ok('timeline link click = linked in both panels '+JSON.stringify(st),st.tl==='true'&&st.pr==='true'&&st.plink===true);
// type in timeline position X: Y follows (linked)
const fx=await pg.evaluate(()=>{const n=document.querySelector('.tl-name.sub[data-g="position"] .nf');const r=n.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]});
const before=await pg.evaluate(()=>[__d.layers[0].px,__d.layers[0].py]);
await pg.mouse.click(...fx);await sl(200);await pg.keyboard.press('Control+a');await pg.keyboard.type('+100');await pg.keyboard.press('Enter');await sl(400);
const after=await pg.evaluate(()=>[__d.layers[0].px,__d.layers[0].py]);ok('timeline +100 moves X and Y '+JSON.stringify([before,after]),after[0]===before[0]+100&&after[1]===before[1]+100);
// hover + Backspace resets in the timeline too
await pg.mouse.move(...fx);await sl(100);await pg.keyboard.press('Backspace');await sl(400);
const reset=await pg.evaluate(()=>[__d.layers[0].px,__d.run('return x.comp.w/2')]);ok('hover+Backspace in the timeline resets '+JSON.stringify(reset),reset[0]===reset[1]);
// blend from the timeline
await pg.evaluate(()=>{const n=document.querySelector('.tl-name.sub[data-g="blend"] .dd');n.click()});await sl(300);
const mi=await pg.evaluate(()=>{const m=[...document.querySelectorAll('.mi')].find(x=>/Multiply/.test(x.textContent));if(!m)return null;const r=m.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]});
if(mi){await pg.mouse.click(...mi);await sl(400)}ok('blend set from the timeline',await pg.evaluate(()=>__d.layers[0].blend)==='multiply');
const r1=await pg.evaluate(()=>{const r=document.querySelector('#timelineHost').getBoundingClientRect();return [r.x,r.y,r.width,r.height]});await pg.screenshot({path:'shared_tl.png',clip:{x:r1[0],y:r1[1]-0,width:700,height:r1[3]}});
const r2=await pg.evaluate(()=>{const r=document.querySelector('#props').getBoundingClientRect();return [r.x,r.y,r.width,Math.min(r.height,330)]});await pg.screenshot({path:'shared_pr.png',clip:{x:r2[0],y:r2[1],width:r2[2],height:r2[3]}});
console.log(errs.length?errs:'no errors',fails+' failed');await b.close()})();
