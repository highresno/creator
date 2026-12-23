// Gaussian Blur while the radius grows: the blurred edge changes smoothly, with no jump where the blur goes over to a smaller picture
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let bad=0;const ok=(n,c,x)=>{console.log((c?'ok   ':'FAIL ')+n,c?'':JSON.stringify(x));if(!c)bad++};const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
// a white layer over a black one
await ev("compNew({w:1000,h:500,fps:25,rs:0,re:99});lyNew('Solid');sel.solid='#000000';lySolidPaint(sel);lyNew('Solid');sel.name='edge';sel.solid='#ffffff';lySolidPaint(sel);sel.px=-200;0");await pg.evaluate(()=>{__ng.sel([__d.layers.find(l=>l.name==='edge')]);__ng.addFx(['gaussian_blur'])});await ev("Object.assign(layers.find(l=>l.name==='edge').effects[0].values,{edges:'transparent',clip:false});selList([]);0");await sl(300);
// 300 comp px across the layer's edge, read from the screen
const box=await ev("(()=>{const r=document.getElementById('view').getBoundingClientRect(),f=vcScr(),a=f(150,250),b=f(450,250);return [r.left+a[0]/dpr,r.left+b[0]/dpr,r.top+a[1]/dpr]})()");
const read=async()=>{const s=(await pg.screenshot({clip:{x:Math.round(box[0]),y:Math.round(box[2]),width:Math.round(box[1]-box[0]),height:1}})).toString('base64');
  return pg.evaluate(async s=>{const i=new Image();i.src='data:image/png;base64,'+s;await i.decode();const c=document.createElement('canvas');c.width=i.width;c.height=1;const g=c.getContext('2d');g.drawImage(i,0,0);const d=g.getImageData(0,0,i.width,1).data;return [...Array(i.width)].map((_,x)=>d[x*4])},s)};
const out=[];for(let r=4;r<=120;r+=r<32?2:4){await ev(`layers.find(l=>l.name==='edge').effects[0].values.radius=${r};dirty=true;0`);await sl(250);out.push([r,await read()])}
const F=out[0][1];ok('the edge is in the strip',Math.max(...F)>240&&Math.min(...F)<40,[Math.max(...F),Math.min(...F)]);
// how much the row changes per px of radius; neighbours must be alike, and the edge itself never runs the wrong way
const ch=out.slice(1).map(([r,v],i)=>[r,v.reduce((a,x,k)=>a+Math.abs(x-out[i][1][k]),0)/v.length/(r-out[i][0])]);
const jump=ch.slice(1).filter(([r,c],i)=>c>2.5*Math.max(ch[i][1],.15));ok('no jump between two radii',!jump.length,{jump,ch});
const back=out.filter(([r,v])=>v.some((x,i)=>i&&x-v[i-1]>4));ok('every step across the edge goes the same way',!back.length,back.map(x=>x[0]));
ok('no errors',!errs.length,errs);console.log(bad?bad+' failed':'all ok');process.exitCode=bad?1:0;await b.close()})();
