// Row height follows the zoom (README "Row height in the timeline")
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1000}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));let bad=0;const ok=(c,m,x='')=>{console.log((c?'PASS ':'FAIL ')+m,x);if(!c)bad++};
const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
const wheel=async(n,d)=>{for(let i=0;i<n;i++){await pg.mouse.wheel(0,d);await sl(25)}await sl(60)};
const H=()=>pg.evaluate(()=>document.querySelector('.tl-bar').closest('.tl-row').getBoundingClientRect().height);
const fonts=()=>pg.evaluate(()=>[getComputedStyle(document.querySelector('.tl-bn')).fontSize,document.querySelector('.tl-ti svg').getBoundingClientRect().height].join());
await ev("compNew();0");await sl(300);await ev("for(let i=0;i<3;i++)lyNew('Solid');0");await sl(300);
// few tracks: tallest at F F, lowest further out, tallest again further in
await ev('tlFit()');await sl(150);const box=await ev('(()=>{const r=tracks.getBoundingClientRect();return [r.left,r.top,r.width,r.height]})()'),x=box[0]+300,y=box[1]+box[3]/2;await pg.mouse.move(x,y);
const f0=await fonts();ok(await H()===48,'few tracks: tallest when the comp fits',await H());
const hs=[];for(let i=0;i<9;i++){await wheel(1,100);hs.push(Math.round(await H()))}
ok(hs[8]===22&&hs.every((h,i)=>!i||h<=hs[i-1])&&new Set(hs).size>6,'zooming out lowers them smoothly to 22',hs.join(' '));
const btn=await pg.evaluate(()=>{const r=document.querySelector('.tl-bar').closest('.tl-row'),n=document.querySelector(`.tl-name[data-track="${r.dataset.track}"]`).getBoundingClientRect(),q=document.querySelector('.tl-name:not(.empty) .tl-pb').getBoundingClientRect();return n.height>=q.height});ok(btn,'track buttons fit in the lowest row');
ok(await fonts()===f0,'text and icons keep their size',await fonts());await wheel(30,-100);ok(await H()===48&&await fonts()===f0,'zooming in: never over 48, same text');
// many tracks: lower already at F F
await ev("for(let i=0;i<17;i++)lyNew('Solid');0");await sl(200);await ev('tlFit()');await sl(150);ok(await H()===22,'20 tracks: lowest when the comp fits',await H());
await wheel(9,-100);ok(await H()===48,'20 tracks: tallest again zoomed in');
// what is under the pointer stays there, on a clip row and on an open value row
const under=()=>pg.evaluate(([x,y])=>{const e=document.elementsFromPoint(x,y).find(e=>e.classList.contains('tl-row')),r=e.getBoundingClientRect();return [(e.dataset.track||e.dataset.uid+e.dataset.g),(y-r.top)/r.height]},[x,y]);
const same=(a,b)=>a[0]===b[0]&&Math.abs(a[1]-b[1])<.04;
let u=await under();await wheel(7,100);let v=await under();ok(same(u,v),'the clip row under the pointer stays',u+' '+v);
await ev("const _s=layers.slice(0,20);for(const L of _s)tlRowSet(L).add('opacity');selList(_s);tlRender(true);0");await sl(200);
{const r=await pg.evaluate(([x,y])=>[...document.querySelectorAll('.tl-row.sub')].map(e=>e.getBoundingClientRect()).sort((a,b)=>Math.abs(a.top-y)-Math.abs(b.top-y))[0].top,[x,y]);await pg.mouse.move(x,r+6);
const u2=()=>pg.evaluate(([x,y])=>{const e=document.elementsFromPoint(x,y).find(e=>e.classList.contains('tl-row')),q=e.getBoundingClientRect();return [e.dataset.uid+e.dataset.g,(y-q.top)/q.height,q.height]},[x,r+6]);
const a=await u2();await wheel(8,-100);const c=await u2();ok(same(a,c)&&a[2]===22&&c[2]===22,'the value row under the pointer stays, same height',a+' '+c)}
// a drag onto a new track does not change the height until it is dropped
await ev("for(const L of layers)tlRowSet(L).clear();for(const L of [...layers])if(L.track>5){selOnly(L);break}0");
await ev("layers.splice(0,layers.length,...layers.filter(L=>L.track<6));selOnly(null);tlFit();0");await sl(200);const h6=await H();
const bar=await pg.evaluate(()=>[...document.querySelectorAll('.tl-bar')].map(e=>e.getBoundingClientRect()).sort((a,b)=>a.top-b.top).map(r=>[r.left,r.top,r.width,r.height])[0]);
await pg.mouse.move(bar[0]+200,bar[1]+bar[3]/2);await pg.mouse.down();await pg.mouse.move(bar[0]+202,bar[1]+bar[3]/2-h6,{steps:6});await sl(100);const hd=await H(),M=await ev('usedMax()');
ok(M===7&&hd===h6,'dragging up a track keeps the height',[M,h6,hd].join(' '));await pg.mouse.up();await sl(150);ok(await H()<h6,'then the rows follow the new number of tracks',await H());
// a long film: the time you see decides, tallest up to 1 minute and lowest from 10
await ev("layers.splice(2);comp.rs=0;comp.re=7200*comp.fps-1;0");const see=async m=>{await ev(`tl.z=tlW()/(${m}*60*comp.fps)/TL_PPF;tlRender(true);0`);await sl(80);return H()};
{const h=[];for(const m of [.5,.99,3,10,60])h.push(Math.round(await see(m)));ok(h[0]===48&&h[1]===48&&h[2]<48&&h[2]>22&&h[3]===22&&h[4]===22,'long film: 48 px up to 1 minute, 22 px from 10',h.join(' '))}
await ev('tlFit()');await sl(150);ok(await H()===22,'long film: F F is lowest, also with two tracks',await H());
await ev('openSettings()');await sl(200);ok(await pg.locator('#setRowH').count()===0,'no row height in Settings');
ok(!errs.length,'no errors '+errs.join('|'));console.log(bad?bad+' failed':'all ok');await b.close()})();
