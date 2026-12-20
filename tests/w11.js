const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1500);
await pg.mouse.click(300,680);await sl(300); // the title layer
const dd=await pg.$$('#propsHost .dd');console.log('dds',dd.length);await dd[0].click();await sl(300);
await pg.screenshot({path:'/tmp/t/bm1.png'});
const items=await pg.$$('.menu .mi, .c-menu .c-menuitem');console.log('items',items.length);
await items[2].click();await sl(600);
await pg.screenshot({path:'/tmp/t/bm2.png'});
await pg.keyboard.down('Control');await pg.keyboard.press('KeyZ');await pg.keyboard.up('Control');await sl(300);
console.log('after undo',await pg.$eval('#propsHost .dd span',e=>e.textContent));
console.log(errs.join('\n')||'no errors');await b.close()})();
