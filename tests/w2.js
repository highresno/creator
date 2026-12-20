const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(2000);
const tabs=await pg.$$eval('.ltab',t=>t.map(x=>x.textContent.trim()));console.log('tabs',tabs);
const where=()=>pg.evaluate(()=>{const v=document.getElementById('viewerHost'),q=document.getElementById('propsHost');return [v.parentElement.id||v.parentElement.className,v.getBoundingClientRect().width|0,q.parentElement.className,q.getBoundingClientRect().width|0]});
console.log('start',await where());
const clk=async i=>{const h=await pg.$$(".ltab");await h[i].click()};for(let i=1;i<tabs.length;i++){await clk(i);await sl(600);console.log('tab',tabs[i],await where());await pg.screenshot({path:`/tmp/t/L${i}.png`})}
await clk(0);await sl(600);console.log('back',await where());
// G over panel should not start a move
const pr=await pg.evaluate(()=>{const r=document.getElementById('propsHost').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height-40]});
const vr=await pg.evaluate(()=>{const r=document.getElementById('view').getBoundingClientRect();return [r.left+r.width*.6,r.top+r.height*.3]});
await pg.mouse.click(...vr);await sl(200);
await pg.mouse.move(...pr);await pg.keyboard.press('KeyG');await sl(200);
console.log('hud during G over panel',await pg.evaluate(()=>document.getElementById('hud').textContent.slice(0,60)));
await pg.keyboard.press('Escape');
await pg.mouse.move(...vr);await pg.keyboard.press('Tab');await sl(300);
console.log('clean',await pg.evaluate(()=>document.getElementById('viewerHost').classList.contains('clean')));
await pg.screenshot({path:'/tmp/t/clean.png'});await pg.keyboard.press('Tab');
console.log(errs.join('\n')||'no errors');await b.close()})();
