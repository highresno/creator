const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
// 1 new comp from media
const ids=await pg.evaluate(()=>CreateMedia.list().map(m=>m.id+':'+m.name+':'+m.type));console.log('media',ids);
await pg.evaluate(()=>{const v=CreateMedia.list().find(m=>m.name==='Test video');CreateMedia.onNewComp([v.id])});await sl(1500);
console.log('after newcomp',JSON.stringify(await pg.evaluate(()=>({comp:__d.run('return x.comp.name+" "+x.comp.w+" re"+x.comp.re'),layers:__d.layers.map(l=>l.name+' '+l.in+'-'+l.out),comps:CreateMedia.list().filter(m=>m.type=='comp').map(m=>m.name)}))));
// tile exists
console.log('tile',await pg.evaluate(()=>{for(const h of document.querySelectorAll('*')){if(h.shadowRoot){const z=h.shadowRoot.getElementById('bNewComp');if(z){const r=z.getBoundingClientRect();return [r.right,r.bottom,r.width]}}}return null}));
// 2 media row in properties
await pg.evaluate(()=>{__d.run('x.selSet.add(__d.layers[0]);x.sel=__d.layers[0];x.panelBuild()')});await sl(500);
console.log('props rows',await pg.evaluate(()=>[...document.querySelectorAll('.lname .srcname')].map(r=>r.textContent)));
// 3 replace source
await pg.evaluate(async()=>{__d.run('const o=CreateMedia.list().find(m=>m.name==="Overlay");x.tlReplaceSource(__d.layers[0],x.tlMediaItems([o.id])[0])')});await sl(1500);
console.log('after replace',JSON.stringify(await pg.evaluate(()=>__d.layers.map(l=>[l.name,l.kind,l.in,l.out,l.uid]))));
await pg.keyboard.press('Control+z');await sl(300);
// 4 remove comp
await pg.evaluate(()=>{const c=CreateMedia.list().find(m=>m.type=='comp');CreateMedia.onRemove([c.id])});await sl(500);
console.log('after remove',await pg.evaluate(()=>[__d.run('return x.COMPS.length+" "+x.compCur'),document.body.classList.contains('nocomp'),__d.layers.length]));
await pg.screenshot({path:'/tmp/t/m5.png'});
console.log(errs.length?errs:'no errors');await b.close()})();
