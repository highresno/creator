// Clean view (N over the viewer): one switch for a clean picture. No outlines button; hidden handles can't be grabbed; N again brings it all back.
const {chromium}=require('playwright');const add=require('./_media.js');const sl=ms=>new Promise(r=>setTimeout(r,ms));let bad=0;const ok=(n,v,x)=>{if(!v)bad++;console.log((v?'ok   ':'FAIL ')+n+(v||x===undefined?'':' '+JSON.stringify(x)))};
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1500,height:900}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));
// an old project that had outlines switched off must still get its handles
await pg.goto('http://localhost:8766/test.html');await sl(1500);await pg.evaluate(()=>{for(const k of Object.keys(localStorage))try{const v=JSON.parse(localStorage[k]);if(v&&typeof v==='object'&&'snapPx' in v){v.outlines=false;localStorage[k]=JSON.stringify(v)}}catch(e){}});
await pg.reload();await sl(1500);await add(pg,'Test video');await pg.evaluate(()=>__d.setT(__d.layers[0].in+5));await sl(800);
ok('only rulers and guides in the head',await pg.evaluate(()=>!document.getElementById('searchbtn')&&!document.getElementById('outlinebtn')&&!!document.getElementById('rulerbtn')&&!!document.getElementById('guidebtn')));
const h=await pg.evaluate(()=>{const r=document.getElementById('viewerHost').getBoundingClientRect();return [r.left,r.top,r.width,r.height]}),cx=h[0]+h[2]/2,cy=h[1]+h[3]/2;
await pg.click('#guidebtn');await pg.click('.gi[data-id=thirds]');await pg.mouse.click(cx-40,cy+40);await sl(300);
const drawn=()=>pg.evaluate(()=>{const c=document.getElementById('overlay'),d=c.getContext('2d').getImageData(0,0,c.width,c.height).data;let n=0;for(let i=3;i<d.length;i+=4)if(d[i])n++;return n});
const isClean=()=>pg.evaluate(()=>document.getElementById('viewerHost').classList.contains('clean')),sx=()=>pg.evaluate(()=>__d.layers[0].sx);
const edge=()=>pg.evaluate(()=>{const L=__d.layers[0];return __d.toScr(L.w,L.h/2)});
const drag=async()=>{const q=await edge();await pg.mouse.move(q[0],q[1]);await sl(100);await pg.mouse.down();await pg.mouse.move(q[0]-80,q[1],{steps:5});await pg.mouse.up();await sl(200)};
const before=await drawn();ok('overlays drawn',before>500,before);
await pg.mouse.move(cx-40,cy+40);await sl(200);const b0=await drawn();await pg.keyboard.press('n');await sl(300);ok('N = clean',await isClean()&&await drawn()===0,await drawn());
await drag();ok('hidden handle does nothing',await sx()===1,await sx());
await pg.mouse.click(cx-40,cy+40);await sl(200);await pg.mouse.move(cx-40,cy+40);await pg.keyboard.press('n');await sl(300);ok('N again = all back',!await isClean()&&Math.abs(await drawn()-b0)<50,[await drawn(),b0]);
await drag();ok('visible handle scales',await sx()<.95,await sx());
await pg.mouse.move(cx,cy);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type('clean');await sl(300);const rows=await pg.evaluate(()=>document.body.innerText);ok('search: Clean view',/Clean view/.test(rows)&&!/Hide UI and overlays|Layer outlines/.test(rows));
await pg.keyboard.press('Enter');await sl(300);ok('search runs it',await isClean());
ok('no page errors',!errs.length,errs);console.log(bad?'FAIL '+bad:'PASS');await b.close();process.exit(bad?1:0)})().catch(e=>{console.error(e);process.exit(1)});
