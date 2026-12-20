const p=require('puppeteer-core');
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});
await pg.keyboard.down('Control');await pg.keyboard.press('Space');await pg.keyboard.up('Control');
console.log(await pg.evaluate(()=>{const out=[];for(const ch of 'abcdefghijklmnopqrstuvwxyz'){const i=document.querySelector('.search input');i.value=ch;i.dispatchEvent(new Event('input'));}return 1}));
await b.close()})();
