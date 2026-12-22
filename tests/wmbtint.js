// every media type has a subtle row tint; selected rows still stand out (Magnus 2026-12-22)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900},deviceScaleFactor:2});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await pg.evaluate(()=>CreateShowEditor('media'));await sl(900);await pg.mouse.move(800,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type('Media: List');await sl(300);await pg.keyboard.press('Enter');await sl(800);
const rows=await pg.evaluate(()=>{const out=[];const walk=r=>{for(const e of r.querySelectorAll('*')){if(e.shadowRoot)walk(e.shadowRoot)}for(const e of r.querySelectorAll('.lr'))out.push([e.className.replace(/\s+/g,' '),getComputedStyle(e).backgroundColor])};walk(document);return out});
const by={};for(const [c,bg] of rows){const t=(c.match(/t-(\w+)/)||[])[1];by[t+(c.includes('sel')?'(sel)':'')]=bg}console.log(JSON.stringify(by));
const tints=Object.entries(by).filter(([k])=>!k.includes('sel'));console.log(tints.every(([,v])=>v!=='rgba(0, 0, 0, 0)')?'PASS all tinted':'FAIL');
console.log(errs.length?'ERR '+errs:'no errors');await b.close()})();
