// value columns: box, link, box line up in every row, in Properties, the Transform node and the timeline, at any width and with long numbers
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1400}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));let bad=0;const ok=(m,c,x='')=>{console.log((c?'PASS ':'FAIL ')+m,c?'':JSON.stringify(x));if(!c)bad++};
await pg.goto('http://localhost:8766/test.html');await sl(1200);const E=s=>pg.evaluate(s=>__ng.ev(s),s);
await addMedia(pg,'Test video');await sl(300);
const bar=()=>pg.$eval('.tl-bar',b=>{const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(...await bar());await sl(300);
const rows=q=>pg.evaluate(q=>[...document.querySelectorAll(q)].filter(r=>r.querySelector('.pair')).map(r=>{const R=n=>{const x=n.getBoundingClientRect();return [x.left,x.right]},lab=r.querySelector('.plabel')||r.querySelector(':scope>span'),k=r.querySelector('.slink');
  return {name:lab.textContent.trim(),label:R(lab),box:[...r.querySelectorAll('.nf')].map(R),link:k&&R(k),cut:[...r.querySelectorAll('.nf')].some(n=>{const v=n.querySelector('.val').getBoundingClientRect(),o=n.getBoundingClientRect();return v.left<o.left-.5||v.right>o.right+.5})}}),q);
const check=async(m,q)=>{const r=await rows(q),near=(a,b)=>Math.abs(a-b)<.6;ok(m+': four rows',r.length===4,r.length);if(!r.length)return;
  ok(m+': same columns',r.every(x=>x.box.every((v,i)=>near(v[0],r[0].box[i][0])&&near(v[1],r[0].box[i][1]))),r);
  ok(m+': the link is between the boxes, on its own',r.every(x=>!x.link||(x.link[0]>=x.box[0][1]-.5&&x.link[1]<=x.box[1][0]+.5&&near((x.link[0]+x.link[1])/2,(x.box[0][1]+x.box[1][0])/2))),r);
  ok(m+': the name never lies under a box',r.every(x=>x.label[1]<=x.box[0][0]+.5),r);ok(m+': no digit is cut',!r.some(x=>x.cut),r)};
const long=v=>E(`(()=>{for(const L of [sel]){L.x=${v?-12345.5:960};L.y=${v?-9876.5:540}}if(L.keys?.position)setKey(L,'position',T);dirty=true;panelRefresh();tlRender(true);return 1})()`);
for(const v of [false,true]){await long(v);for(const w of [300,220,200,...(v?[]:[172])]){await pg.evaluate(w=>{const l=document.querySelector('.plist');l.style.setProperty('--plist-w',(l.offsetWidth-w)+'px')},w);await sl(120);await check('Properties '+w+(v?' long':''),'.pldet .prow')}}
await long(false);await E(`(()=>{for(const k of ['position','scale','anchor','rotation','opacity'])keyGroup(sel,k,true);tlRender(true);return 1})()`);await pg.mouse.move(...await bar());await pg.keyboard.press('u');await sl(300);
for(const v of [false,true]){await long(v);for(const w of [420,280,...(v?[]:[230,190])]){await E(`(()=>{tlHost.style.setProperty('--tl-name-w','${w}px');tlRender(true);return 1})()`);await sl(150);await check('timeline '+w+(v?' long':''),'.tl-pc');
  ok('timeline '+w+(v?' long':'')+': every number is whole',await pg.evaluate(()=>[...document.querySelectorAll('.tl-pc .tl-val .val')].every(v=>v.scrollWidth<=v.clientWidth+1)));
  const one=await pg.evaluate(()=>{const p=[...document.querySelectorAll('.tl-pc')],R=n=>{const r=n.getBoundingClientRect();return [r.left,r.right].map(Math.round)+''};return [R(p.find(r=>r.querySelector('.pair')).querySelector('.pair').lastElementChild),R(p.find(r=>/Opacity/.test(r.textContent)).querySelector('.nf'))]});ok('timeline '+w+(v?' long':'')+': one number = the second column',one[0]===one[1],one)}}
await long(false);
const add=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(250);await pg.keyboard.press('Enter');await sl(400)};
await add('effect nodes');await E(`(()=>{const e=sel.effects.find(x=>x.effect==='effect_nodes');P.selected=e.uid;CreateShowEditor('nodes');ngEdit('t',g=>{ngNewNode(g,'transform',20,0)});ngCam.x=0;ngCam.y=20;ngCam.z=1;ngDraw(true);return 1})()`);await sl(400);
await check('Transform node','.ng-node .prow');
await E(`(()=>{ngEdit('t',g=>{Object.assign(g.nodes.at(-1).values,{position_x:-1234.5,position_y:-987.5})});ngDraw(true);return 1})()`);await sl(300);await check('Transform node long','.ng-node .prow');
await pg.screenshot({path:'/tmp/t/valcols.png'});
ok('no errors',!errs.length,errs);console.log(bad?bad+' failed':'all ok');await b.close();process.exit(bad?1:0)})();
