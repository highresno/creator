const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
const st=async()=>pg.evaluate(()=>[...document.querySelectorAll('.tl-name.sub')].map(x=>x.dataset.g).join(',')+' sel='+[...__d.selSet].map(L=>L.name));
const bars=await pg.$$eval('.tl-bar',x=>x.map(b=>{const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2,b.textContent]}));
console.log(bars.map(x=>x[2]).join('|'));
const bar=async n=>{const r=await pg.$$eval('.tl-bar',(x,n)=>{const b=x.find(b=>b.textContent==n);const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]},n);return r};
const n0=bars[0][2];let p=await bar(n0);
await pg.mouse.click(p[0],p[1]);await sl(450);console.log('click',await st());
await pg.mouse.dblclick(p[0],p[1]);await sl(450);console.log('dbl',await st());
await pg.mouse.dblclick(p[0],p[1]);await sl(450);console.log('dbl again',await st());
await pg.keyboard.down('Control');await pg.mouse.click(p[0],p[1]);await sl(100);await pg.mouse.click(p[0],p[1]);await pg.keyboard.up('Control');await sl(450);console.log('ctrl dbl',await st());
// expand transform
await pg.click('.tl-name.sub.grp[data-g="grp:tf"]');await sl(300);console.log('expand tf',await st());await pg.click('.tl-name.sub.grp[data-g="grp:tf"]');await sl(300);console.log('collapse',await st());
// search "rot"
await pg.fill('.tl-q input','rot');await sl(300);console.log('search rot',await st());
await pg.fill('.tl-q input','');await sl(300);console.log('cleared',await st());
// pin track then search
await pg.evaluate(()=>{const L=__d.layers[0];__d.pinTrack(L.track)});await sl(200);
await pg.fill('.tl-q input','rot');await sl(300);console.log('pinned search scale',await st());
await pg.fill('.tl-q input','');await sl(300);console.log('pinned cleared',await st());
await pg.mouse.click(1200,860);await sl(600);console.log('deselect (pinned)',await st());
await pg.keyboard.press('KeyP');await sl(200);console.log('P does nothing',await st());
await pg.screenshot({path:'/tmp/t/rows.png'});console.log(errs.join('\n')||'no errors');await b.close()})();
