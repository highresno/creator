// radius sweep: the blurred edge must change smoothly (no jumps between pyramid levels)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
const p=await pg.$$eval('.tl-bar',x=>{const b=x.find(b=>b.textContent=='Square');const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(p[0],p[1]);await sl(300);
await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type('blur');await pg.keyboard.press('Enter');await sl(500);
await pg.evaluate(()=>__d.fx("sel.effects[0].values.edges='transparent'"));
await pg.mouse.move(700,400);await pg.keyboard.press('KeyF');await sl(800);await pg.screenshot({path:'/tmp/t/sw0.png'});
const box=await pg.evaluate(()=>{const r=document.getElementById('view').getBoundingClientRect();return [r.left,r.top]});
const out=[];
for(let r=4;r<=200;r+=r<30?1:5){await pg.evaluate(r=>__d.fx('sel.effects[0].values.radius='+r),r);await sl(450);
  const buf=await pg.screenshot({clip:{x:250,y:350,width:200,height:1}});out.push([r,buf.toString('base64')])}
require('fs').writeFileSync('/tmp/t/sweep.json',JSON.stringify(out));await b.close()})();
