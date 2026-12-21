const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Test video');await sl(500);
await pg.evaluate(()=>{__d.layers[0].name='My shot';__d.layers[0].nameOwn=true;__d.run('x.selSet.add(__d.layers[0]);x.sel=__d.layers[0];x.panelBuild()')});await sl(300);
console.log(await pg.evaluate(()=>[...document.querySelectorAll('.lname .srcname')].map(r=>r.className+' | '+r.textContent)));
const r=await pg.evaluate(()=>{const b=document.querySelector('.lname').getBoundingClientRect();return [b.left,b.top,b.width,b.height]});
await pg.screenshot({path:'/tmp/t/ttl.png',clip:{x:r[0]-60,y:r[1]-5,width:r[2]+70,height:r[3]+10}});
const t=await pg.evaluate(()=>{const v=document.querySelector('.srcname.ttl .v');const b=v.getBoundingClientRect();return [b.left+10,b.top+b.height/2]});await pg.mouse.dblclick(t[0],t[1]);await sl(200);await pg.keyboard.type('Renamed');await pg.keyboard.press('Enter');await sl(300);
console.log('renamed',await pg.evaluate(()=>__d.layers[0].name));console.log(errs.length?errs:'no errors');await b.close()})();
