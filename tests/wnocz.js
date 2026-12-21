const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
const st=()=>pg.evaluate(()=>{const z=document.querySelector('.tl-nocomp');if(!z)return 'none';const r=z.getBoundingClientRect();return getComputedStyle(z).display+' '+Math.round(r.width)+'x'+Math.round(r.height)});
console.log('empty',await st());await pg.screenshot({path:'/tmp/t/nocz.png'});
// simulate drop
await pg.evaluate(()=>{const z=document.querySelector('.tl-nocomp');const dt=new DataTransfer();dt.setData('text/x-create-media',CreateMedia.list().find(m=>m.name==='Test video').id);z.dispatchEvent(new DragEvent('drop',{dataTransfer:dt,bubbles:true,cancelable:true}))});await sl(1500);
console.log('after drop',await st(),await pg.evaluate(()=>__d.run('return x.COMPS.length+" "+x.comp.name')),await pg.evaluate(()=>__d.layers.length));
console.log(errs.length?errs:'no errors');await b.close()})();
