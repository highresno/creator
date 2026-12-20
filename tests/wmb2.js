const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
// search command
await pg.keyboard.down('Control');await pg.keyboard.press('Space');await pg.keyboard.up('Control');await sl(300);await pg.keyboard.type('media');await sl(300);
console.log(await pg.evaluate(()=>document.body.innerText.match(/Media: \w+/g)));
await pg.keyboard.press('Escape');
// ctrl+z over viewer still works after mb present
const n=await pg.evaluate(()=>__d.layers[0].x);console.log(errs.join('\n')||'no errors');await b.close()})();
