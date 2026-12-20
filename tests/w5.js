const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1500);
const vr=await pg.evaluate(()=>{const r=document.getElementById('view').getBoundingClientRect();return [r.left+r.width*.6,r.top+r.height*.3]});
await pg.mouse.move(...vr);await pg.keyboard.press('Escape');await sl(400);
console.log(await pg.evaluate(()=>{const d=document.querySelector('#propsHost .dd');const s=d.firstChild;const cs=getComputedStyle(s);return [d.className,d.getBoundingClientRect().width,s.getBoundingClientRect().width,cs.textAlign,cs.fontFamily,cs.flexGrow]}));
await pg.screenshot({path:'/tmp/t/c.png',clip:{x:1180,y:60,width:420,height:200}});
console.log(errs.join('\n')||'no errors');await b.close()})();
