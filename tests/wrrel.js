const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Overlay');await sl(500);
await pg.evaluate(()=>{const L=__d.layers[0];L.rot=45;__d.run('x.selSet.add(__d.layers[0]);x.sel=__d.layers[0]')});
await pg.mouse.move(600,300);await pg.keyboard.press('r');await sl(100);await pg.keyboard.type('25');await pg.keyboard.press('Enter');await sl(300);
console.log('rot',await pg.evaluate(()=>__d.layers[0].rot));console.log(errs.length?errs:'no errors');await b.close()})();
