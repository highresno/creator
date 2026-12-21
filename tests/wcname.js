const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
const names=()=>pg.evaluate(()=>CreateMedia.list().filter(m=>m.type=='comp').map(m=>m.name).join(','));
await pg.evaluate(()=>{const c=COMPSNEW=0});
for(let i=0;i<3;i++){await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(200);await pg.keyboard.type('New comp');await sl(200);await pg.keyboard.press('Enter');await sl(400)}
console.log('3 made',await names());
await pg.evaluate(()=>{const cs=CreateMedia.list().filter(m=>m.type=='comp');CreateMedia.onRemove(cs.map(c=>c.id))});await sl(300);
await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(200);await pg.keyboard.type('New comp');await sl(200);await pg.keyboard.press('Enter');await sl(400);
console.log('after removing all (app side only)',await pg.evaluate(()=>__d.run('return x.comp.name')));
console.log(errs.length?errs:'no errors');await b.close()})();
