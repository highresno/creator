const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
const pos=await pg.evaluate(()=>{const n=[...document.querySelectorAll('.tl-name')].find(n=>n.textContent.trim().startsWith('T2'));const r=n.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});
await pg.mouse.click(pos[0],pos[1],{button:'right'});await sl(300);
const it=await pg.evaluate(()=>{const m=[...document.querySelectorAll('button,[role=menuitem],.mi,div')].reverse().find(x=>x.textContent.trim()==='Blue'&&x.getBoundingClientRect().width>0);if(!m)return null;const r=m.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
console.log('item',it);await pg.screenshot({path:'tcmenu.png'});if(it){await pg.mouse.click(it[0],it[1]);await sl(300)}
console.log(await pg.evaluate(()=>[...document.querySelectorAll('.tl-row.tc,.tl-name.tc')].length));
await pg.screenshot({path:'tc.png',clip:{x:0,y:620,width:1600,height:280}});
console.log(errs.join('\n')||'no errors');await b.close()})();
