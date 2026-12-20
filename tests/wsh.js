const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const rows=()=>pg.evaluate(()=>[...document.querySelectorAll('.tl-name.sub')].map(n=>n.textContent).join()+' show='+__d.tlShow+' sel='+[...__d.selSet].map(L=>L.name));
// viewer drag: no box, selection unchanged
await pg.mouse.click(900,450);await sl(200);console.log('click',await rows());
await pg.mouse.move(300,150);await pg.mouse.down();await pg.mouse.move(700,500,{steps:8});await sl(100);await pg.screenshot({path:'nobox.png'});await pg.mouse.up();await sl(200);console.log('after drag',await rows());
await pg.mouse.move(800,800);for(const k of ['KeyP','KeyS','KeyR','KeyT','KeyG','KeyG']){await pg.keyboard.press(k);await sl(250);console.log(k,await rows())}
await pg.keyboard.press('KeyS');await sl(200);await pg.keyboard.press('Escape');await sl(200);console.log('esc',await rows());
await pg.mouse.move(900,450);await pg.keyboard.press('KeyG');await sl(200);console.log('viewer G modal?',await pg.evaluate(()=>document.body.className));await pg.keyboard.press('Escape');
await pg.screenshot({path:'show.png'});console.log(errs.join('\n')||'no errors');await b.close()})();
