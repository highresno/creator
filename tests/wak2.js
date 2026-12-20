const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const r=await pg.evaluate(()=>{const L=__d.layers[0],o=[];__d.ak(true);__d.setT(10);__d.commit(L,{sx:2,sy:2});o.push('unkeyed scale edit: '+JSON.stringify(L.keys));
 __d.commit(L,{px:L.px});__d.setKey(L,'position',0);__d.setT(40);__d.commit(L,{px:L.px+100});o.push('keyed position edit: '+JSON.stringify(L.keys&&Object.fromEntries(Object.entries(L.keys).map(([g,a])=>[g,a.map(k=>k.f)]))));return o.join('\n')});
console.log(r);console.log(errs.join('\n')||'no errors');await b.close()})();
