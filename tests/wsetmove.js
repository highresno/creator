// Settings moves by its title bar; one name column per block of rows in Settings, Properties and Nodes
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));let bad=0;const ok=(m,c,x='')=>{console.log((c?'PASS ':'FAIL ')+m,c?'':JSON.stringify(x));if(!c)bad++};
await pg.goto('http://localhost:8766/test.html');await sl(1200);const E=s=>pg.evaluate(s=>__ng.ev(s),s);
const pos=()=>pg.evaluate(()=>{const s=document.querySelector('.settings');return s&&[s.offsetLeft,s.offsetTop,s.offsetWidth,s.offsetHeight]});
const open=async()=>{await E('openSettings()');await sl(150)};
await open();const p0=await pos();ok('opens in the middle',Math.abs(p0[0]*2+p0[2]-1600)<2&&Math.abs(p0[1]*2+p0[3]-900)<2,p0);
const grab=async()=>{const p=await pos();const x=p[0]+200,y=p[1]+15;await pg.mouse.move(x,y);await pg.mouse.down();return [x,y]};
let [x,y]=await grab();await pg.mouse.move(x+150,y-60,{steps:4});await pg.mouse.up();let p=await pos();ok('moves with the pointer, same size',p[0]===p0[0]+150&&p[1]===p0[1]-60&&p[2]===p0[2]&&p[3]===p0[3],p);const kept=p;
[x,y]=await grab();await pg.mouse.move(x-90,y+90,{steps:3});await pg.keyboard.press('Escape');p=await pos();ok('Esc while dragging puts it back, still open',p&&p+''===kept+'',p);await pg.mouse.up();ok('the release after Esc does nothing',await pos()+''===kept+'');
[x,y]=await grab();await pg.mouse.move(x-90,y+90,{steps:3});await pg.mouse.down({button:'right'});await sl(50);p=await pos();ok('right-click while dragging puts it back',p&&p+''===kept+'',p);
await pg.mouse.up({button:'right'});await pg.mouse.up();ok('no menu opened',await pg.evaluate(()=>!document.querySelector('.menu,.c-menu:not([hidden])')||![...document.querySelectorAll('.menu,.c-menu')].some(m=>m.offsetWidth)));
await pg.locator('.set-tab').nth(2).click();ok('another tab stays in place',await pos()+''===kept+'');await pg.locator('.set-tab').nth(0).click();
await pg.locator('.set-x').click();ok('X closes',await pos()===null);await open();ok('opens where it was dropped',await pos()+''===kept+'');
await pg.keyboard.press('Escape');ok('Esc closes',await pos()===null);await pg.reload();await sl(1200);await open();ok('also after a reload',await pos()+''===kept+'',await pos());
for(const [tx,ty] of [[-3000,-3000],[3000,3000]]){[x,y]=await grab();await pg.mouse.move(tx<0?0:1599,ty<0?0:899,{steps:4});await pg.mouse.up();p=await pos();ok('the title bar stays on screen',p[1]>=0&&p[1]<=900-20&&p[0]+p[2]>=80&&p[0]<=1520,p)}
await pg.setViewportSize({width:900,height:600});await sl(200);p=await pos();ok('still reachable in a smaller window',p[0]<=820&&p[1]<=580,p);await pg.setViewportSize({width:1600,height:900});await sl(100);
const set=await pg.evaluate(()=>[...document.querySelectorAll('.set-row')].map(r=>{const l=r.querySelector('label');return [r.offsetHeight,l.scrollWidth<=l.clientWidth,Math.round(r.querySelector('.set-slider').getBoundingClientRect().left)]}));
ok('Settings: names on one line, sliders start together',set.length===2&&set[0][0]===set[1][0]&&set.every(s=>s[1]&&s[2]===set[0][2]),set);
await pg.mouse.click(5,890);await sl(50);ok('a click outside closes',await pos()===null);
// Properties
await addMedia(pg,'Test video');await sl(300);const bar=await pg.$eval('.tl-bar',b=>{const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(...bar);await sl(300);
const add=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(250);await pg.keyboard.press('Enter');await sl(400)};
const rows=q=>pg.evaluate(q=>[...document.querySelectorAll(q)].filter(r=>r.offsetWidth&&r.querySelector('.plabel')&&!r.matches('.pwide')).map(r=>{const l=r.querySelector('.plabel'),t=l.lastElementChild||l,R=n=>{const x=n.getBoundingClientRect();return [x.left,x.right]},v=[...r.children].filter(c=>c!==l&&!c.matches('.ng-sock')&&c.offsetWidth)[0];
  return {name:l.textContent.trim(),cut:t.scrollWidth>t.clientWidth+1,label:R(l),v:v&&R(v),row:R(r),slider:!!r.querySelector(':scope>.nf:not(.plain)')}}),q);
const check=async(m,q,whole)=>{const r=await rows(q),s=r.filter(x=>x.slider);ok(m+': sliders start together ('+s.length+')',s.length&&s.every(x=>Math.abs(x.v[0]-s[0].v[0])<.6),s);
  ok(m+': no name under its value, nothing outside',r.every(x=>x.v&&x.label[1]<=x.v[0]+.5&&x.v[1]<=x.row[1]+.5),r);if(whole)ok(m+': whole names',!r.some(x=>x.cut),r.filter(x=>x.cut))};
const width=w=>pg.evaluate(w=>{const l=document.querySelector('.plist');l.style.setProperty('--plist-w',(l.offsetWidth-w)+'px')},w);
await pg.screenshot({path:'/tmp/t/nc-transform.png'});await check('Transform','.pldet .prow',true);
await add('map range');for(const w of [300,220,195,150]){await width(w);await sl(120);await check('Map Range '+w,'.pldet .prow',w>=195);if(w===195)await pg.screenshot({path:'/tmp/t/nc-map.png'})}
await add('effect nodes');await E(`(()=>{const e=sel.effects.find(x=>x.effect==='effect_nodes');P.selected=e.uid;CreateShowEditor('nodes');ngEdit('t',g=>{ngNewNode(g,'map_range',20,0);ngNewNode(g,'transform',320,0)});ngCam.x=0;ngCam.y=20;ngCam.z=1;ngDraw(true);return 1})()`);await sl(400);
const n=await pg.evaluate(()=>[...document.querySelectorAll('.ng-node')].map((e,i)=>{e.dataset.tst=i;return e.querySelector('.prow .nf:not(.plain)')?i:-1}).filter(i=>i>=0));ok('nodes with sliders',n.length>=2,n);
for(const i of n)await check('node '+i,`.ng-node[data-tst="${i}"] .prow`,true);await pg.screenshot({path:'/tmp/t/nc-nodes.png'});
ok('no errors',!errs.length,errs);console.log(bad?bad+' failed':'all ok');await b.close();process.exit(bad?1:0)})();
