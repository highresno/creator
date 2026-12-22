const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch();const pg=await b.newPage({viewport:{width:1600,height:900}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));let bad=0;const ok=(c,m)=>{console.log((c?'PASS ':'FAIL ')+m);if(!c)bad++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await pg.evaluate(()=>__ng.ev('openSettings()'));await sl(300);
const size=()=>pg.evaluate(()=>{const r=document.querySelector('.settings').getBoundingClientRect();return Math.round(r.width)+'x'+Math.round(r.height)});
const tabs=await pg.locator('.set-tab').allTextContents();const sizes=[];
for(let i=0;i<tabs.length;i++){await pg.locator('.set-tab').nth(i).click();await sl(200);sizes.push(tabs[i]+':'+await size())}
console.log(sizes);ok(new Set(sizes.map(s=>s.split(':')[1])).size===1,'same size on every tab');
const sb=await pg.evaluate(()=>{const e=document.querySelector('.set-body');const cs=getComputedStyle(e);return cs.scrollbarWidth+' '+cs.scrollbarColor});console.log(sb);ok(sb.startsWith('thin'),'Settings body thin scrollbar');
await pg.screenshot({path:'/tmp/setkeys.png'});
await pg.setViewportSize({width:900,height:600});await sl(300);const s2=await size();console.log(s2);ok(+s2.split('x')[0]<=900&&+s2.split('x')[1]<=600,'fits a small window');
await pg.keyboard.press('Escape');
const mb=await pg.evaluate(()=>{for(const h of document.querySelectorAll('*'))if(h.shadowRoot){const c=h.shadowRoot.querySelector('#content');if(c)return getComputedStyle(c).scrollbarWidth}return 'none found'});console.log('media',mb);
const menu=await pg.evaluate(()=>{const m=document.createElement('div');m.className='menu';document.body.append(m);const v=getComputedStyle(m).scrollbarWidth;m.remove();return v});ok(menu==='none','menus stay hidden: '+menu);
ok(!errs.length,'no errors '+errs.join('|'));console.log(bad?bad+' failed':'all ok');await b.close()})();
