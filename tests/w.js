const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));pg.on('console',m=>{if(m.type()==='error')errs.push(m.text())});
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(2500);
await pg.screenshot({path:'/tmp/t/w1.png'});
const vr=await pg.evaluate(()=>{const r=document.getElementById('view').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});console.log('view',vr);
const cx=vr[0]+vr[2]*0.6,cy=vr[1]+vr[3]*0.3;
await pg.mouse.move(cx,cy);await pg.keyboard.press('Escape');await sl(500);
await pg.screenshot({path:'/tmp/t/w2.png'});
await pg.mouse.click(cx,cy);await sl(300);
await pg.keyboard.down('Control');await pg.keyboard.press('KeyK');await pg.keyboard.up('Control');await sl(200);await pg.keyboard.type('blur 30');await sl(300);await pg.keyboard.press('Enter');await sl(1000);
// hover radius and backspace
const nb=await pg.evaluate(()=>{const r=document.querySelector('.fx .nf').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.move(...nb);await sl(100);await pg.keyboard.press('Backspace');await sl(800);
const val=await pg.evaluate(()=>document.querySelector('.fx .nf .val').textContent);console.log('radius after backspace',val);
await pg.screenshot({path:'/tmp/t/w3.png'});
// Ctrl+Z
await pg.keyboard.down('Control');await pg.keyboard.press('KeyZ');await pg.keyboard.up('Control');await sl(500);
console.log('after undo',await pg.evaluate(()=>document.querySelector('.fx .nf .val')?.textContent));
console.log(errs.join('\n')||'no errors');await b.close()})();
