// Transform as an effect: the same picture as the Transform node, on a layer, before a blur and on an Adjustment layer. Needs dist/ on 8766.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1500,height:1100}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|INVALID_|shader/i.test(m.text()))errs.push(m.text())});
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(n,got,want=true)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',n,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(800);
await require('./_media.js')(pg,'Overlay');await sl(300);
await E(()=>{comp.w=640;comp.h=360;compChanged();const v=document.createElement('canvas');v.width=200;v.height=100;const x=v.getContext('2d');x.fillStyle='#ff0000';x.fillRect(0,0,100,100);x.fillStyle='#00ff00';x.fillRect(100,0,100,100);
  layers.length=0;const L=addLayer('two',v,200,100,220,130);L.in=0;L.out=100;selList([L]);setT(0);window.LA=L;window.e1=newInstance('transform');L.effects=[e1];panelBuild();
  // a comp pixel, straight linear light + alpha
  window.cpx=(x,y)=>{S.view={...S.view};dirty=true;paint(performance.now());const z=SCENE,c=worldToS(x,y),a=new Float32Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);gl.readPixels(Math.round(c[0]),SCENE.h-1-Math.round(c[1]),1,1,gl.RGBA,gl.FLOAT,a);return [...a].map(v=>+v.toFixed(2))};
  window.worldToS=(x,y)=>{const o=worldAt(0,0),p=worldAt(100,100);return [(x-o[0])/(p[0]-o[0])*100,(y-o[1])/(p[1]-o[1])*100]}});await sl(400);
const px=(x,y)=>E((x,y)=>cpx(x,y),x,y),set=v=>E(v=>{Object.assign(e1.values,{anchor_x:0,anchor_y:0,position_x:0,position_y:0,scale_x:100,scale_y:100,rotation:0,opacity:100},v);panelRefresh()},v);
ok('nothing changed = the layer as it is',[await px(270,180),await px(370,180),await px(150,180)],[[1,0,0,1],[0,1,0,1],[0,0,0,0]]);
await set({position_x:-120});ok('Position moves it, nothing is cut',[await px(120,180),await px(230,180),await px(330,180)],[[1,0,0,1],[0,1,0,1],[0,0,0,0]]);
await set({scale_x:200,scale_y:200});ok('Scale from the middle',[await px(140,100),await px(500,260)],[[1,0,0,1],[0,1,0,1]]);
await set({rotation:90});ok('Rotation',[await px(320,100),await px(320,260),await px(250,180)],[[1,0,0,1],[0,1,0,1],[0,0,0,0]]);
await set({opacity:50});ok('Opacity',await px(270,180),[.5,0,0,.5]);
// the same as the node
const v={position_x:40,position_y:-20,scale_x:140,scale_y:80,rotation:30,anchor_x:20,opacity:80},pts=[[270,180],[330,120],[400,170],[250,120],[340,230]];
await set(v);const A=[];for(const p of pts)A.push(await px(...p));
await E(v=>{const g=ngNew('t'),n=ngNewNode(g,'transform',200,0);Object.assign(n.values,v);n.inp.in=g.nodes[0].id;g.nodes[1].inp.in=n.id;const e=newInstance('effect_nodes');e.values.graph=g.id;LA.effects=[e]},v);
const B=[];for(const p of pts)B.push(await px(...p));ok('the same picture as the node',A,B);ok('and there is one',A.some(p=>p[3]>0));
// a blur after it does not cut at the layer's old edge; two in a row
await E(()=>{const f=newInstance('gaussian_blur');f.values.radius=20;LA.effects=[e1,f]});await set({position_x:-120});ok('a blur after it is not cut',await px(98,180).then(p=>p[3]>.1&&p[3]<.9));
await E(()=>{const f=newInstance('transform');f.values.position_x=120;LA.effects=[e1,f]});ok('two of them: there and back',[await px(270,180),await px(370,180)],[[1,0,0,1],[0,1,0,1]]);
// an Adjustment layer: everything below, seen inside its own shape
await E(()=>{LA.effects=[];const J=lyNew('Adjustment')||layers.at(-1);window.J=layers.find(l=>l.kind==='Adjustment');J.in=0;J.out=100;J.effects=[e1];setT(0);selList([J]);panelBuild()});await sl(300);
await set({opacity:30});ok('fades everything below',await px(270,180),[.3,0,0,.3]);
await set({scale_x:50,scale_y:50});ok('scales it around the middle of the comp',[await px(290,180),await px(240,180),await px(360,180)],[[1,0,0,1],[0,0,0,0],[0,1,0,1]]);
await set({position_x:-120});await E(()=>{J.px+=320});ok('only inside its shape',[await px(270,180),await px(250,180),await px(370,180)],[[1,0,0,1],[1,0,0,1],[0,0,0,0]]);await E(()=>{J.px-=320});
// the panel: the rows of the node, keys, driver, link
await E(()=>{selList([LA]);LA.effects=[e1];LA.fxExp=e1.uid;LA.pick=[e1.uid];LA.view=P.selected=e1.uid;panelBuild()});await sl(300);
ok('its rows',await pg.$$eval('#props .prow .plabel',a=>a.map(x=>x.textContent).slice(-5)),['Opacity','Anchor','Position','Scale','Rotation']);await pg.screenshot({path:'/tmp/wfxtransform.png'});
const f=pg.locator('#props .prow:has(.plabel>span:text-is("Scale")) .nf').last();await f.hover();await pg.keyboard.press('i');await sl(200);ok('I keys it',await E(()=>Object.keys(LA.keys||{}).map(k=>k.split('.').pop()).sort()),['scale_x','scale_y']);
await E(()=>{LA.keys=null;drvPaste({u:LA.uid,k:'fx.'+e1.uid+'.rotation'},{u:LA.uid,k:'px'})});await sl(150);ok('a driver on it',await E(()=>[Math.round(e1.values.rotation),Math.round(LA.px)]).then(a=>a[0]===a[1]));
ok('in the search',await E(()=>!!COMMANDS.find(c=>/transform/i.test(c.id+c.name)&&/fx|effect/.test(c.id))||Object.keys(EFFECTS).includes('transform')));
ok('no errors',errs,[]);console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})().catch(e=>{console.log('FAIL crashed '+e.message.slice(0,400));process.exit(1)});
