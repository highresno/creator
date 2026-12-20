const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1500);
// hover a rotate zone of the selected layer, then read the cursor
const vr=await pg.evaluate(()=>{const r=document.getElementById('view').getBoundingClientRect();return [r.left,r.top]});
await pg.evaluate(()=>{const d=document.createElement('div');d.id='cur';d.style.cssText='position:fixed;left:0;top:0;z-index:99999;background:#555;display:flex;gap:8px;padding:8px';document.body.append(d)});
// find the title layer corners via the handles: hover near its top-right corner outside
const pts=[[557+12,630-12],[143-12,630-12],[557+12,713+12],[143-12,713+12]];
for(const [x,y] of pts){await pg.mouse.move(x,y);await sl(150);
 await pg.evaluate(()=>{const c=getComputedStyle(document.getElementById('view')).cursor;const m=c.match(/url\("(.*?)"\)/);const i=document.createElement('img');i.style.cssText='width:96px;height:96px;background:#888';if(m)i.src=m[1];document.getElementById('cur').append(i)})}
await sl(300);await pg.screenshot({path:'/tmp/t/cur.png',clip:{x:0,y:0,width:440,height:120}});
console.log(errs.join('\n')||'no errors');await b.close()})();
