const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));pg.on('console',m=>errs.push('LOG '+m.text()));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
await pg.mouse.move(800,760);await pg.mouse.move(805,765);await pg.keyboard.down('KeyQ');await sl(250);
console.log(await pg.evaluate(()=>document.querySelector('.pie')?.outerHTML.replace(/<svg.*?<\/svg>/g,'').slice(0,600)));
console.log(errs.join('\n')||'no errors');await b.close()})();
