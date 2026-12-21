// start page for the text layer tests: fresh project, engine loaded
const {chromium}=require('playwright');
module.exports=async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader','--ignore-gpu-blocklist']});
  const pg=await b.newPage({viewport:{width:1500,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(String(e.stack||e).slice(0,400)));pg.on('console',m=>{if(m.type()==='error'&&!/Failed to load resource|ERR_/.test(m.text()))errs.push(m.text().slice(0,300))});
  const sl=ms=>new Promise(r=>setTimeout(r,ms));
  await pg.goto('http://localhost:8766/test.html');await pg.evaluate(()=>localStorage.clear());await pg.reload();await sl(2500);
  const box=await pg.evaluate(()=>{const r=document.getElementById('view').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
  const X=k=>box[0]+box[2]*k,Y=k=>box[1]+box[3]*k;let fails=0;
  const ok=(n,c,v)=>{if(!c)fails++;console.log((c?'ok   ':'FAIL ')+n+(v===undefined?'':'  '+JSON.stringify(v)))};
  const search=async q=>{await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(300);await pg.keyboard.press('Enter');await sl(500)};
  const txt=()=>pg.evaluate(()=>{const L=__d.run('return x.sel');if(!L)return null;const e=L.effects.find(e=>e.effect==='text');return {kind:L.kind,name:L.name,w:L.w,h:L.h,ax:L.ax,ay:L.ay,px:L.px,py:L.py,txg:L.txg,n:__d.layers.length,v:e&&JSON.parse(JSON.stringify(e.values)),fx:L.effects.map(e=>e.effect),keys:L.keys}});
  return {b,pg,errs,sl,box,X,Y,ok,search,txt,done:async()=>{ok('no errors',!errs.length,errs.length?errs:undefined);await b.close();process.exit(fails?1:0)}}};
