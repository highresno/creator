// Ctrl+wheel in the media browser = thumbnail size, then list; Shift+wheel = sideways (Magnus 2026-12-22)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
const URL=process.env.URL||'http://localhost:8766/test.html',SHOT=process.env.SHOT;let bad=0;
const ok=(n,got,want)=>{const a=JSON.stringify(got),b=JSON.stringify(want);if(a!==b)bad++;console.log(a===b?'ok  ':'FAIL',n,a===b?'':a+' want '+b)};
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900},deviceScaleFactor:SHOT?2:1});pg.setDefaultTimeout(5000);const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto(URL,{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1000);
await pg.evaluate(()=>{CreateShowEditor('media');for(let i=1;i<=60;i++)CreateMedia.addComp({name:'Test '+String(i).padStart(2,'0'),quiet:true})});await sl(500);
const st=()=>pg.evaluate(()=>{const B=document.getElementById('mediaHost').shadowRoot,c=B.getElementById('content'),g=B.querySelector('.grid');
  return {view:g?'grid':'list',cols:g?getComputedStyle(g).gridTemplateColumns.split(' ').length:0,left:c.scrollLeft,top:c.scrollTop,saved:JSON.parse(localStorage.getItem('create.proto.media')||'{}')}});
const wheel=async(dy,key='Control')=>{await pg.keyboard.down(key);await pg.mouse.wheel(0,dy);await sl(120);await pg.keyboard.up(key)};
ok('no slider or toggle',await pg.evaluate(()=>{const H=document.getElementById('mediaHead').shadowRoot;return [!!H.querySelector('input[type=range]'),!!H.getElementById('bViewMode')]}),[false,false]);
const box=await pg.locator('#mediaHost #content').boundingBox();const X=box.x+box.width*.4,Y=box.y+box.height*.5;await pg.mouse.move(X,Y);
await pg.mouse.wheel(0,500);await sl(200);
const under=()=>pg.evaluate(([x,y])=>{const e=document.getElementById('mediaHost').shadowRoot.elementFromPoint(x,y),t=e&&e.closest('[data-id]');return t&&t.dataset.id},[X,Y]);
const band=id=>pg.evaluate(([id,y])=>{const r=document.getElementById('mediaHost').shadowRoot.querySelector(`#content [data-id="${id}"]`).getBoundingClientRect();return r.top-1<=y&&y<=r.bottom+1},[id,Y]);
let s=await st();ok('starts as a grid',s.view,'grid');console.log('     columns',s.cols);
await pg.mouse.move(X+3,Y);await pg.mouse.move(X,Y);const id=await under();ok('pointer is over an item',!!id,true);
// down to the list: every notch shows
let n=0,last=s.cols,seen=[last];while(s.view==='grid'&&n<12){await wheel(100);n++;s=await st();if(s.view==='grid'){seen.push(s.cols);if(s.cols<=last)ok('notch '+n+' shows',s.cols,'> '+last);last=s.cols}if(id)ok('item stays at the pointer height, notch '+n,await band(id),true)}
console.log('     columns per notch',seen.join(' '),'then',s.view);ok('ends as a list',s.view,'list');if(SHOT)await pg.screenshot({path:SHOT+'/list.png'});
await wheel(100);ok('stays a list',(await st()).view,'list');
// sideways
await pg.setViewportSize({width:900,height:900});await sl(300);const b2=await pg.locator('#mediaHost #content').boundingBox();await pg.mouse.move(b2.x+b2.width/2,b2.y+b2.height/2);
const t0=(await st()).top;await wheel(100,'Shift');await sl(300);s=await st();ok('Shift+wheel goes sideways only',[s.left>0,s.top===t0,s.view],[true,true,'list']);
await pg.setViewportSize({width:1600,height:900});await sl(300);await pg.mouse.move(X,Y);
// up again
await wheel(-100);s=await st();ok('one notch up = smallest grid',[s.view,s.saved.size],['grid',96]);if(SHOT)await pg.screenshot({path:SHOT+'/small.png'});
let c=s.cols;for(let i=0;i<9;i++){await wheel(-100);s=await st()}ok('grows',s.cols<c,true);if(SHOT)await pg.screenshot({path:SHOT+'/large.png'});console.log('     largest: columns',s.cols,'size',s.saved.size);
c=s.cols;await wheel(-100);ok('stops at the largest',(await st()).cols,c);
// touchpad pinch adds up
for(let i=0;i<4;i++)await wheel(10);ok('small pinch does nothing yet',(await st()).cols,c);for(let i=0;i<2;i++)await wheel(10);for(let i=0;i<20&&(await st()).cols===c;i++)await sl(100);ok('pinch adds up to a step',(await st()).cols>c,true);
const keep=(await st()).saved;await pg.reload({waitUntil:'networkidle'});await sl(1000);const k=(await st()).saved;ok('kept after reload',[k.view,k.size],[keep.view,keep.size]);
ok('page not zoomed',await pg.evaluate(()=>visualViewport.scale),1);
ok('no page errors',errs,[]);console.log(bad?bad+' FAILED':'all ok');await b.close();process.exit(bad?1:0)})();
