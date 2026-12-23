// Double-click on a solid's thumbnail in the timeline = its colour; copies get the lowest free number
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let fails=0;const ok=(n,c,x)=>{console.log((c?'PASS ':'FAIL ')+n,c?'':JSON.stringify(x));if(!c)fails++};const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
await ev("compNew();lyNew('Solid');lyNew('Solid');lyNew('Solid');lyNew('Adjustment');['#ff0000','#00ff00','#0000ff'].forEach((c,i)=>{const L=layers.find(o=>o.name==='Solid '+(i+1));L.solid=c;lySolidPaint(L)});selList([]);tlFit();0");await sl(400);
const th=n=>ev(`(()=>{const L=layers.find(o=>o.name===${JSON.stringify(n)}),r=tracks.querySelector('.tl-bar[data-uid="'+L.uid+'"] .tl-th').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2,r.height]})()`);
const cols=()=>ev("['Solid 1','Solid 2','Solid 3'].map(n=>layers.find(o=>o.name===n).solid.toLowerCase()).join()");
const open=()=>pg.evaluate(()=>document.getElementById('cpPop').classList.contains('open'));
const dbl=async n=>{const p=await th(n);await pg.mouse.dblclick(p[0],p[1]);await sl(300)};
const drag=async(fx,fy)=>{const r=await pg.evaluate(()=>{const e=[...document.querySelectorAll('#cpPop *')].filter(e=>e.getBoundingClientRect().height>80&&e.getBoundingClientRect().width>150).pop().getBoundingClientRect();return [e.left,e.top,e.width,e.height]});
  await pg.mouse.move(r[0]+r[2]*.5,r[1]+r[3]*.5);await pg.mouse.down();await pg.mouse.move(r[0]+r[2]*fx,r[1]+r[3]*fy,{steps:4});await pg.mouse.up();await sl(200)};
const px=n=>ev(`(()=>{const L=layers.find(o=>o.name===${JSON.stringify(n)});return [...tracks.querySelector('.tl-bar[data-uid="'+L.uid+'"] .tl-th').getContext('2d').getImageData(64,64,1,1).data].slice(0,3).map(v=>v.toString(16).padStart(2,'0')).join('')})()`);
const near=(a,b)=>[0,2,4].every(i=>Math.abs(parseInt(a.slice(i,i+2),16)-parseInt(b.slice(i,i+2),16))<4);
const out=async()=>{await pg.mouse.click(900,300);await sl(300)};
const c0='#ff0000,#00ff00,#0000ff';

{const p=await th('Solid 2');await pg.mouse.click(p[0],p[1]);await sl(600);ok('one click only selects',!(await open()));}
await dbl('Solid 2');ok('double-click opens the picker',await open());
{const [r,p]=[await pg.evaluate(()=>{const r=document.getElementById('cpPop').getBoundingClientRect();return [r.left,r.top,r.right,r.bottom]}),await th('Solid 2')];const d=Math.max(r[0]-p[0],p[0]-r[2],r[1]-p[1],p[1]-r[3]);ok('beside the thumbnail',d<60,[r,p]);}
await drag(.6,.3);let c=(await cols()).split(',');ok('live, only that solid',c[1]!=='#00ff00'&&c[0]==='#ff0000'&&c[2]==='#0000ff',c);ok('the thumbnail follows live',near(await px('Solid 2'),c[1].slice(1)),[await px('Solid 2'),c]);
ok('Colour row follows live',await ev("document.querySelector('#props .lysw').style.getPropertyValue('--sw')===sel.solid"));await pg.screenshot({path:'/tmp/solidthumb.png'});
await pg.keyboard.press('Escape');await sl(300);ok('Esc = as before',await cols()===c0&&near(await px('Solid 2'),'00ff00'),[await cols(),await px('Solid 2')]);

await ev("selList(['Solid 1','Solid 3','Adjustment 1'].map(n=>layers.find(o=>o.name===n)));tlRender(true);0");
await dbl('Solid 1');ok('the selection is kept',await ev('selSet.size')===3&&await ev('sel.name')==='Solid 1',await ev('selSet.size'));
await pg.keyboard.press('Enter');await sl(200);if(await open())await out();ok('opened and closed: nothing changes',await cols()===c0,await cols());
await ev("selList(['Solid 1','Solid 3','Adjustment 1'].map(n=>layers.find(o=>o.name===n)));tlRender(true);0");await sl(500);
await dbl('Solid 1');await drag(.6,.3);await out();c=(await cols()).split(',');ok('both selected solids, not the third',!(await open())&&c[0]===c[2]&&c[0]!=='#ff0000'&&c[1]==='#00ff00',c);
await pg.keyboard.press('Control+z');await sl(400);ok('one undo',await cols()===c0,await cols());ok('thumbnails too',near(await px('Solid 1'),'ff0000')&&near(await px('Solid 3'),'0000ff'),[await px('Solid 1'),await px('Solid 3')]);
ok('Properties thumbnail too',await pg.evaluate(()=>{const c=document.querySelector('#props .thumb canvas,#props canvas.thumb');const d=c.getContext('2d').getImageData(c.width/2,c.height/2,1,1).data;return d[0]>250&&d[1]<5&&d[2]<5}));
await pg.keyboard.press('Control+Shift+z');await sl(400);ok('redo',(await cols())===c.join(),await cols());await pg.keyboard.press('Control+z');await sl(400);
ok('no leftover anchors',await ev("document.querySelectorAll('.tl-pickat').length")===0);

await ev("for(let i=0;i<20;i++)lyNew('Empty');selList([]);tlFit();0");await sl(400);{const p=await th('Solid 1');await dbl('Solid 1');ok('lowest rows ('+Math.round(p[2])+' px)',p[2]<20&&await open(),p);await pg.keyboard.press('Escape');await sl(300)}
{const p=await ev("(()=>{const L=layers.find(o=>o.name==='Solid 1'),r=tracks.querySelector('.tl-bar[data-uid=\"'+L.uid+'\"] [data-rn]').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]})()");await pg.mouse.dblclick(p[0],p[1]);await sl(300);ok('the name still renames',await ev('InlineName.active')&&!(await open()));await pg.keyboard.press('Escape');await sl(200)}

const names=()=>ev("layers.filter(o=>o.kind==='Solid').map(o=>o.name).sort().join()");
await ev("layers.splice(0,layers.length);lyNew('Solid');layersDuplicate();0");ok('Duplicate = Solid 2',await names()==='Solid 1,Solid 2',await names());
await ev("selList([...layers]);layersDuplicate();0");ok('two at once = 3 and 4',await names()==='Solid 1,Solid 2,Solid 3,Solid 4',await names());
await ev("layers.splice(0,layers.length);lyNew('Solid');renameLayer(sel,'Sky');layersDuplicate();0");ok('a name of your own is kept',await names()==='Sky,Sky',await names());
await ev("layers.splice(0,layers.length);lyNew('Solid');sel.in=0;sel.out=100;splitLayersAt([sel],50);0");ok('a split keeps the name',await names()==='Solid 1,Solid 1',await names());
await ev("layers.splice(0,layers.length);lyNew('Solid');tlFit();0");await sl(300);
for(const [how,key] of [['Shift+D','Shift+D'],['Alt+drag','']]){const p=await ev("(()=>{const r=[...tracks.querySelectorAll('.tl-bar')].map(b=>b.getBoundingClientRect()).sort((a,b)=>a.top-b.top)[0];return [r.left+r.width*.6,r.top+r.height/2,r.height]})()"),n=await ev('layers.length');await pg.mouse.move(p[0],p[1]);
  if(key){await pg.keyboard.press(key);await sl(150);await pg.mouse.move(p[0],p[1]-p[2]*1.3,{steps:5});await sl(200);await pg.mouse.down();await pg.mouse.up()}
  else{await pg.keyboard.down('Alt');await pg.mouse.down();await pg.mouse.move(p[0],p[1]-p[2]*1.3,{steps:6});await sl(200);await pg.mouse.up();await pg.keyboard.up('Alt')}
  await sl(300);const s=await names();ok(how+' takes the next number',await ev('layers.length')===n+1&&new Set(s.split(',')).size===n+1&&s.startsWith('Solid 1,Solid 2'),s);await ev('selList([]);tlFit();0');await sl(200)}
console.log(errs.length?errs:'no errors',fails+' failed');await b.close();process.exit(fails||errs.length?1:0)})();
