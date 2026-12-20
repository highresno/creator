const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const st=()=>pg.evaluate(()=>[...document.querySelectorAll('.tl-name')].map(n=>n.textContent).join(' | ')+'  || '+[...document.querySelectorAll('.tl-bar')].map(x=>x.textContent+':'+x.style.left+'/'+x.style.width).join(' '));
const R=sel=>pg.$$eval(sel,es=>es.map(e=>{const r=e.getBoundingClientRect();return [r.left,r.top,r.width,r.height]}));
console.log('0',await st());
let bars=await R('.tl-bar'); // star, square, portrait
// trim star out to ~40%, square in from ~50%
const [s,q]=bars;
await pg.mouse.move(s[0]+s[2]-2,s[1]+s[3]/2);await pg.mouse.down();await pg.mouse.move(s[0]+s[2]*.4,s[1]+s[3]/2,{steps:6});await pg.mouse.up();
await pg.mouse.move(q[0]+2,q[1]+q[3]/2);await pg.mouse.down();await pg.mouse.move(q[0]+q[2]*.5,q[1]+q[3]/2,{steps:6});await pg.mouse.up();await sl(200);
console.log('1',await st());
// drag star bar down onto square's track
bars=await R('.tl-bar');await pg.mouse.move(bars[0][0]+20,bars[0][1]+bars[0][3]/2);await pg.mouse.down();await pg.mouse.move(bars[0][0]+25,bars[1][1]+bars[1][3]/2,{steps:6});await sl(100);await pg.screenshot({path:'t1.png'});await pg.mouse.up();await sl(200);
console.log('2',await st());
// reorder: drag bottom header (portrait) to top
let hs=await R('.tl-name');const last=hs[hs.length-1];
await pg.mouse.move(last[0]+60,last[1]+last[3]/2);await pg.mouse.down();await pg.mouse.move(last[0]+60,hs[0][1]+1,{steps:6});await pg.mouse.up();await sl(200);
console.log('3',await st());
// colour via right-click
bars=await R('.tl-bar');await pg.mouse.click(bars[1][0]+10,bars[1][1]+5,{button:'right'});await sl(200);
await pg.evaluate(()=>[...document.querySelectorAll('.menu .mi')].find(x=>/Blue/.test(x.textContent)).click());await sl(200);
await pg.screenshot({path:'t2.png'});
// ctrl+wheel over viewer
const v=await R('#view');await pg.mouse.move(v[0][0]+200,v[0][1]+200);await pg.keyboard.down('Control');for(let i=0;i<3;i++){await pg.mouse.wheel({deltaY:100});await sl(50)}await pg.keyboard.up('Control');await sl(200);
console.log('tc',await pg.$eval('.tl-tc',e=>e.textContent));
// plain wheel over tracks = zoom
const t=await R('.tl-tracks');await pg.mouse.move(t[0][0]+300,t[0][1]+20);await pg.mouse.wheel({deltaY:-300});await sl(200);
console.log('4',await st());
// undo x3
for(let i=0;i<3;i++){await pg.keyboard.down('Control');await pg.keyboard.press('KeyZ');await pg.keyboard.up('Control');await sl(150)}
console.log('5',await st());
console.log(errs.join('\n')||'no errors');await b.close()})();
