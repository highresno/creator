// A comp inside a comp, pre-compose and the path row (src/nestcomp.js, src/nestpath.js), with a real mouse and real pixels.
// Usage: node wnest.js [draw|edit|pre|path] (none = all). SHOT=dir also saves pictures.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const SHOT=process.env.SHOT;
const T={};
async function start(tag){const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']}),cx=await b.newContext({viewport:{width:1500,height:900},deviceScaleFactor:SHOT?2:1}),pg=await cx.newPage();pg.setDefaultTimeout(4000);
  const ok=(n,c,x)=>{if(!c)process.exitCode=1;console.log((c?'ok   ':'FAIL ')+tag+' '+n+(c||x===undefined?'':'  '+JSON.stringify(x)))};
  pg.on('pageerror',e=>ok('page error '+e.message+(e.stack||'').slice(0,300),false));
  await pg.route('**/*',r=>r.request().url().startsWith('http://localhost')||SHOT?r.continue():r.abort());
  const ready=async()=>{await pg.waitForFunction(()=>window.__ng&&window.CreateMedia&&CreateMedia.list);await sl(400)};
  await pg.goto('http://localhost:8766/test.html');await ready();
  const ev=s=>pg.evaluate(s=>__ng.ev(s),s),run=s=>ev('(()=>{'+s+'})()');
  // the viewer's pixels, read right after a paint: [r,g,b] at comp points, or a whole small copy
  const px=pts=>run(`dirty=true;paint(performance.now());const c=shown(performance.now()),[ox,oy]=originOf(c),o=new Uint8Array(4);return ${JSON.stringify(pts)}.map(([x,y])=>{gl.readPixels(Math.floor(ox+x*c.zoom),H-1-Math.floor(oy+y*c.zoom),1,1,gl.RGBA,gl.UNSIGNED_BYTE,o);return [...o].slice(0,3)})`);
  const pic=()=>run(`selList([]);sel=null;dirty=true;paint(performance.now());const a=new Uint8Array(W*H*4);gl.readPixels(0,0,W,H,gl.RGBA,gl.UNSIGNED_BYTE,a);let s='';for(let i=0;i<a.length;i+=4)s+=String.fromCharCode(a[i],a[i+1],a[i+2]);return btoa(s)`);
  const diff=(a,b)=>{a=Buffer.from(a,'base64');b=Buffer.from(b,'base64');let m=0,n=0;for(let i=0;i<a.length;i++){const d=Math.abs(a[i]-b[i]);if(d>m)m=d;if(d>6)n++}return {max:m,n,share:+(n/a.length).toFixed(5)}};
  const near=(a,b,t=4)=>a.every((v,i)=>Math.abs(v-b[i])<=t);
  const shot=async n=>{if(SHOT)await pg.screenshot({path:SHOT+'/'+n+'.png'})};
  const labels=()=>pg.evaluate(()=>AppHistory.done.map(u=>u.label)),st=()=>pg.evaluate(()=>__h.state());
  const undo=async(k='Control+z')=>{await pg.keyboard.press(k);await sl(250)};
  return {b,pg,ok,ev,run,px,pic,diff,near,shot,labels,st,undo,ready}}
const names='COMPS.map((c,i)=>compNameOf(i)).join()';
// two comps: Comp 1 has a red solid over its left half; Comp 2 is open and empty
const TWO="compNew({w:1000,h:500,fps:25,rs:0,re:99});lyNew('Solid');sel.solid='#ff0000';lySolidPaint(sel);sel.sx=.5;sel.px=250;compNew({w:1000,h:500,fps:25,rs:0,re:199});";
const drop=(name,where)=>`const id=CreateMedia.list().find(m=>m.name==='${name}'&&m.type==='comp').id;const dt=new DataTransfer();dt.setData('text/x-create-media',id);CreateMedia.drag=[id];const h=${where},r=h.getBoundingClientRect();
  for(const t of ['dragover','drop'])h.dispatchEvent(new DragEvent(t,{bubbles:true,cancelable:true,dataTransfer:dt,clientX:r.left+r.width*.3,clientY:r.top+r.height*.5}));CreateMedia.drag=null;`;
const VIEW="document.getElementById('viewerHost')",LINE="tracks";

T.draw=async()=>{const t=await start('draw'),{ok,ev,run,px,near}=t;await run(TWO);await sl(200);
  await run('setT(10);'+drop('Comp 1',VIEW));await sl(500);
  let L=await run("const L=layers[0];return L&&[L.kind,L.comp,L.w,L.h,L.sx,L.in,L.out,L.name]");ok('a comp dropped on the viewer is a layer',JSON.stringify(L)==='["Comp","c1",1000,500,1,10,110,"Comp 1"]',L);
  await run('selList([]);sel=null');let p=await px([[250,250],[750,250],[250,30],[250,470]]);ok('it shows the inner comp, right side up, see-through where it is empty',near(p[0],[255,0,0])&&p[1][0]<80&&near(p[2],[255,0,0]),p);
  await run('layers[0].rot=90;dirty=true');p=await px([[500,300],[500,100]]);ok('rotated: the left half is on top',near(p[1],[255,0,0])&&!near(p[0],[255,0,0]),p);await run('layers[0].rot=0');
  // the inner comp's own transform, order and blend
  await run("compShow('c1');lyNew('Solid');sel.solid='#00ff00';lySolidPaint(sel);sel.sx=sel.sy=.2;sel.px=100;sel.py=100;compShow('c2')");await sl(150);p=await px([[100,100],[250,300]]);ok('an edit inside shows outside',near(p[0],[0,255,0])&&near(p[1],[255,0,0]),p);
  // time: 50 fps inside, keys, trim, outside its length
  await run("compShow('c1');comp.fps=50;comp.re=199;const L=layers[1];L.px=100;setT(0);keyGroup(L,'position',true);setT(100);L.px=900;keyGroup(L,'position',true);setT(0);compShow('c2');layers[0].out=layers[0].in+200;setT(35)");
  p=await px([[500,100],[100,100]]);ok('25 frames of 25 fps = 50 frames of 50 fps',near(p[0],[0,255,0])&&near(p[1],[255,0,0]),p);
  await run('trimStart(layers[0],35);setT(59)');p=await px([[884,100]]);ok('trim start keeps the time',near(p[0],[0,255,0]),p);
  await run('setT(111)');p=await px([[250,250]]);ok('nothing after its end',p[0][0]<80,p);
  // an effect on the comp layer, and one inside; the inner layers keep their own values
  await run("setT(35);const e=newInstance('gaussian_blur');e.values.radius=90;layers[0].effects.push(e)");p=await px([[500,300]]);ok('an effect on the comp layer',p[0][0]>40&&p[0][0]<235,p);
  await run("layers[0].effects=[];COMPS[0].data.layers[1].effects.push(newInstance('gaussian_blur'));dirty=true");const was=await run('return JSON.stringify(COMPS[0].data.layers.map(projLayer))');await run('for(const f of [40,50,60]){setT(f);paint(performance.now())}');ok('drawing does not touch the inner comp',was===await run('return JSON.stringify(COMPS[0].data.layers.map(projLayer))'));
  ok('nor what is open',await ev("comp.w===1000&&comp.fps===25&&T===60&&layers.length===1&&!tlTrk.x&&ncOn===0&&!exIn"));
  // cheap when nothing changed
  ok('not drawn again when nothing changed',await run("dirty=true;paint(performance.now());const v=layers[0].srcVer;for(let i=0;i<3;i++){dirty=true;paint(performance.now())}return layers[0].srcVer===v"));
  // an adjustment layer inside works on what is inside only, and keeps it see-through
  await run("COMPS[0].data.layers[1].effects=[];compShow('c1');selList([layers[1]]);lyNew('Adjustment');const e=newInstance('gaussian_blur');e.values.radius=60;sel.effects.push(e);compShow('c2');setT(35);selList([]);sel=null");p=await px([[500,300],[950,450],[50,300]]);ok('an adjustment layer inside',p[0][0]>40&&p[0][0]<235&&p[1][0]<80&&near(p[2],[255,0,0],8),p);
  // three levels, and the layer's little picture
  await run('compNew({w:1000,h:500,fps:25,rs:0,re:199});'+drop('Comp 2',LINE)+'');await sl(500);await run('layers[0].in=0;layers[0].out=200;setT(35)');p=await px([[50,300]]);ok('a comp in a comp in a comp',near(p[0],[255,0,0],8),p);
  await sl(500);ok('the clip has a picture',await run("const c=tracks.querySelector('.tl-bar .tl-th').getContext('2d').getImageData(0,0,128,128).data;let n=0;for(let i=0;i<c.length;i+=4)if(c[i]>200&&c[i+1]<60)n++;return n>1000"));await t.shot('nested');
  // the inner comp gets another size
  await run("compShow('c2');comp.w=2000;compShow('c3');paint(performance.now())");ok('the layer follows the size of its comp',await ev('layers[0].w===2000&&layers[0].ax===1000'));
  // video inside
  await run("compNew({w:1000,h:500,fps:25,rs:0,re:99});const m=CreateMedia.list().find(m=>m.type==='video');window.__v=m&&m.id;if(m)tlPlaceMedia(tlMediaPlanViewer(tlMediaItems([m.id])))");await sl(1500);
  if(await ev('!!layers[0]&&!!layers[0].video')){await run("compNew({w:1000,h:500,fps:25,rs:0,re:99});"+drop('Comp 4',VIEW));await sl(500);await run('setT(0)');await sl(1200);const a=await t.pic();await run('setT(30)');let d;for(let i=0;i<20;i++){await sl(300);d=t.diff(a,await t.pic());if(d.share>.005)break}ok('a video inside follows the playhead',d.share>.005,d);
    await run('play(true)');await sl(900);const on=await run('return [...ncVids].map(S=>S.video&&!S.video.paused)');await run('play(false)');await sl(200);const off=await run('return [...ncVids].map(S=>S.video&&S.video.paused)');ok('and plays and stops with it',on.includes(true)&&off.every(Boolean),[on,off])}
  else console.log('ok   draw (no video in the browser)');
  await t.b.close()};

T.edit=async()=>{const t=await start('edit'),{pg,ok,ev,run}=t;await run(TWO);await sl(200);
  const s0=await t.st(),n0=(await t.labels()).length;await run(drop('Comp 1',LINE));await pg.waitForFunction(()=>__d.layers[0]&&__d.layers[0].color);const s1=await t.st();ok('dropped on the timeline, one step',await ev('layers.length')===1&&(await t.labels()).length===n0+1&&s1!==s0);
  await t.undo();ok('undo',await t.st()===s0);await t.undo('Control+Shift+z');ok('redo',await t.st()===s1);
  // never into itself
  await run(drop('Comp 2',LINE));await sl(300);ok('not into itself',await ev('layers.length')===1);ok('it says why',(await ev("document.getElementById('vtoast')?.textContent||document.getElementById('toast')?.textContent")).includes('contain itself'));
  await run("compShow('c1');"+drop('Comp 2',VIEW));await sl(300);ok('not through another one either',await ev('layers.length')===1);
  ok('no ghost for it',await run("compShow('c1');return tlMediaPlanViewer(tlMediaItems([CreateMedia.list().find(m=>m.name==='Comp 2').id])).length===0"));
  await run("compShow('c2');selList([layers[0]]);const id=CreateMedia.list().find(m=>m.name==='Comp 2').id;tlReplaceSource(layers[0],tlMediaItems([id])[0])");await sl(200);ok('nor by replacing a source',await ev("layers[0].comp")==='c1');
  // duplicate, split, names
  await run('layers[0].in=10;layers[0].out=110;setT(30)');
  await run('selList([layers[0]]);layersDuplicate()');await run('dirty=true;paint(performance.now())');ok('a copy shows the same comp',await ev("layers.length===2&&layers.every(L=>L.comp==='c1'&&ncInst.get(L))"));await t.undo();
  await run("compShow('c1');compField(0).name='Logo';compNamesSync();compShow('c2')");await sl(500);ok('the clip follows the name of the comp',await ev('layers[0].name')==='Logo');
  // double-click = in, in the timeline and the viewer
  await run('setT(30);tl.fit=true;tlFit()');await sl(200);const bar=await pg.locator('.tl-bar').first().boundingBox();const bx=bar.x+bar.width*.8,by=bar.y+bar.height/2;await pg.mouse.click(bx,by);await sl(600);ok('one click only selects',await ev("COMPS[compCur].id==='c2'&&sel===layers[0]"));
  await sl(500);await pg.mouse.dblclick(bx,by);await sl(400);const inT=await ev('[COMPS[compCur].id,T]');ok('double-click on the clip goes in, same moment',inT[0]==='c1'&&inT[1]===20,inT);
  await run("compShow('c2');selList([layers[0]])");await sl(300);const v=await run("const c=shown(performance.now()),[ox,oy]=originOf(c),r=cv.getBoundingClientRect();return [r.left+(ox+300*c.zoom)/dpr,r.top+(oy+200*c.zoom)/dpr]");await pg.mouse.move(...v);await sl(500);await pg.mouse.dblclick(...v);await sl(400);ok('double-click in the viewer goes in',await ev('COMPS[compCur].id')==='c1');
  await run("compShow('c2');selList([layers[0]])");await sl(200);await pg.mouse.click(...v,{button:'right'});await sl(250);const m=await pg.$$eval('.menu .ml',a=>a.map(x=>x.textContent));ok('right-click has Open comp and Pre-compose',m.includes('Open comp')&&m.includes('Pre-compose'),m);await pg.keyboard.press('Escape');
  // reload
  const s2=await t.st();await run('projSave()');await pg.reload();await t.ready();await sl(600);ok('it comes back after a reload',JSON.stringify(await run("return [layers[0].kind,layers[0].comp,layers[0].mid===COMPS[0].mid]"))==='["Comp","c1",true]');const p=await t.px([[250,250]]);ok('with its picture',t.near(p[0],[255,0,0]),p);
  // removed in the media browser
  await run("lyNew('Empty');sel.parent=layers.find(L=>L.kind==='Comp').uid;const c=layers.find(L=>L.kind==='Comp');c.px+=40;compNew();"+drop('Logo',VIEW));await pg.waitForFunction(()=>__d.layers[0]&&__d.layers[0].color);const s3=await t.st(),n3=(await t.labels()).length;
  await run("AppHistory.group('remove media',()=>{const id=COMPS[0].mid;compRemoveMedia([id])})");await sl(200);ok('a removed comp is gone everywhere, one step',await run("return COMPS.every(c=>!ncLayers(c).some(ncIs))")&&(await t.labels()).length===n3+1);
  ok('its child stays where it was',await run("const E=ncLayers(COMPS[0]).find(L=>L.kind==='Empty');return !E.parent&&E.px===540||[E.parent,E.px]")===true,await run("const E=ncLayers(COMPS[0]).find(L=>L.kind==='Empty');return [E.parent,E.px]"));
  await t.undo();{const s=await t.st();let i=0;while(i<s.length&&s[i]===s3[i])i++;ok('undo puts all of it back',s===s3,[s3.slice(i-80,i+60),s.slice(i-80,i+60)])};await t.b.close()};

T.pre=async()=>{const t=await start('pre'),{pg,ok,ev,run}=t;
  await run("compNew({w:1000,h:500,fps:25,rs:0,re:199});const add=(c,x,y,s,a,b)=>{lyNew('Solid');const L=sel;L.solid=c;lySolidPaint(L);L.sx=L.sy=s;L.px=x;L.py=y;L.in=a;L.out=b;selList([]);sel=null;return L};"+
    "add('#2040ff',500,250,1,0,200);const A=add('#ff0000',300,200,.3,20,120),B=add('#00ff00',400,260,.3,40,150);B.op=.6;B.rot=20;const e=newInstance('gaussian_blur');e.values.radius=40;A.effects.push(e);setT(30);keyGroup(A,'position',true);setT(90);A.px=600;keyGroup(A,'position',true);const C=add('#ffff00',800,100,.1,0,200);lySetParent(C,B.uid);setT(60);{const X=txNew(null);txValues(X).text='Hello there';txEd=null;txTa.blur();X.in=30;X.out=160}tlTrk[1]={name:'Reds',color:'red'};mkAdd&&0");await sl(700);
  // (the edges fall a part of a pixel differently in a picture of their own)
  const a=[];for(const f of [25,60,100,155]){await run('setT('+f+')');a.push(await t.pic())}
  const s0=await t.st(),n0=(await t.labels()).length;await run("setT(60);selList(layers.filter(L=>L.solid==='#ff0000'||L.solid==='#00ff00'||L.kind==='Text'))");
  const r=await pg.locator('#timelineHost').boundingBox();await pg.mouse.move(r.x+r.width*.6,r.y+r.height-14);await pg.keyboard.press('Control+g');await sl(500);
  ok('Ctrl+G = one step',(await t.labels()).length===n0+1&&(await t.labels()).at(-1)==='pre-compose',(await t.labels()).slice(n0));
  const N=await run("const c=COMPS[1],N=layers.find(ncIs);return {names:"+names+",open:compCur,sel:sel===N,N:[N.comp,N.name,N.in,N.out,N.track],f:[c.data.fields.w,c.data.fields.h,c.data.fields.rs,c.data.fields.re],in:c.data.layers.map(L=>[L.in,L.out,L.track]),trk:JSON.stringify(c.data.trk),tabs:compTabs().length,left:layers.length}");
  ok('a new comp as long as the layers, in their place, still in this comp',N.names==='Comp 1,Comp 2'&&N.open===0&&N.sel&&N.N.slice(0,4).join()==='c2,Comp 2,20,160'&&N.f.join()==='1000,500,0,139'&&N.left===3&&N.tabs===1,N);
  ok('in and out follow, tracks with their settings too',JSON.stringify(N.in)==='[[0,100,0],[20,130,1],[10,140,2]]'&&N.trk.includes('Reds'),N);
  ok('the link to a layer outside is gone',await ev("!layers.find(L=>L.solid==='#ffff00').parent"));
  let i=0;for(const f of [25,60,100,155]){await run('setT('+f+')');const d=t.diff(a[i++],await t.pic());ok('same picture at frame '+f,d.share<.01,d)}
  await t.shot('precomposed');const s1=await t.st();await t.undo();ok('undo',await t.st()===s0,(()=>{return 0})());await run('setT(61);setT(60)');ok('the picture is back',t.diff(a[1],await t.pic()).share<.001);
  await t.undo('Control+Shift+z');ok('redo',await t.st()===s1);{await run('setT(61);setT(60)');const d=t.diff(a[1],await t.pic());ok('same picture after redo',d.share<.01,d)}
  // one layer with a blend mode: the mode moves out
  await t.undo();await run("setT(60);layers[2].blend='multiply'");const m=await t.pic();await run("selList([layers[2]]);ncPrecompose()");await sl(200);const d=t.diff(m,await t.pic());ok('one layer keeps its blend mode',d.share<.004&&await ev("layers.find(ncIs).blend")==='multiply',d);await t.undo();
  // code counts in the comp's time: the frame numbers stay
  await run("const L=layers[2];L.blend='normal';exPut(L,'position',{src:'[time*200, 250]',on:true});setT(60)");const x=await t.pic();await run("selList([layers[2]]);ncPrecompose()");await sl(200);{const d=t.diff(x,await t.pic());ok('with an expression too',d.share<.004,d)}await t.undo();
  // locked and nothing selected
  await run("exPut(layers[2],'position',null);tlTrkToggle([layers[2].track],'locked');selList([layers[2]])");const n=await ev('COMPS.length');await run('ncPrecompose()');ok('a locked layer stays',await ev('COMPS.length')===n&&await ev("kmWhy('layer.precompose','timeline')")==='Track is locked');
  // in the viewer, and in Nodes it still groups
  await run("tlTrkToggle([layers[2].track],'locked');selList([layers[2]])");const v=await pg.locator('#viewerHost').boundingBox();await pg.mouse.move(v.x+v.width/2,v.y+v.height/2);await pg.keyboard.press('Control+g');await sl(300);ok('Ctrl+G over the viewer',await ev('COMPS.length')===n+1);await t.b.close()};

T.path=async()=>{const t=await start('path'),{pg,ok,ev,run}=t;
  const row=()=>pg.$$eval('.ncpath:not([hidden]) .ncp',a=>a.map(p=>(p.classList.contains('cur')?'*':'')+p.querySelector('.ncp-n').textContent).join(' ')),lines=()=>pg.locator('.ncpath:not([hidden]) .ncp-line').count();
  const is=async(n,want,k)=>{await sl(250);const g=await row(),l=await lines();ok(n,g===want&&(k===undefined||l===k),[g,l])},pill=n=>pg.locator('.ncp-n').filter({hasText:n}),at=()=>pg.$$eval('.ncp',a=>a.map(p=>{const r=p.getBoundingClientRect();return [r.left,r.top,r.width].map(Math.round)}).join('|'));
  const put=(into,c,from)=>`compShow('${into}');{const L=addLayer('x',lyCanvas(1,1,null),comp.w,comp.h,0,0);ncMark(L,'${c}');L.in=${from};L.out=${from}+100;L.name=''}`;
  await run("compNew({name:'Main film',rs:0,re:299});compNew({name:'Scene 1',rs:0,re:199});compNew({name:'Title card',rs:0,re:199});compNew({name:'Logo',rs:0,re:199});compNew({name:'Scene 2',rs:0,re:199});");await is('hidden with nothing round it','');
  await run(put('c1','c2',50)+put('c1','c5',0)+put('c2','c3',10)+put('c3','c4',20)+"compShow('c1');compTabClose(['c2','c3','c4']);setT(100)");await is('outermost: itself and a line to what is inside','*Main film',1);
  await pg.locator('.ncp-line').click();await sl(200);const m=await pg.$$eval('.menu .ml',a=>a.map(x=>x.textContent));ok('the line lists the comps at that level',m.join()==='Scene 2,Scene 1',m);await pg.locator('.menu .mi').filter({hasText:'Scene 1'}).click();
  await is('picked: goes there in a new tab','Main film *Scene 1',2);ok('same moment, and it has a tab',await ev("T===50&&compTabs().some(c=>c.id==='c2')"),await ev('T'));
  await run('ncEnter(layers[0])');await sl(200);await run('ncEnter(layers[0])');await is('all the way in','Main film Scene 1 Title card *Logo',3);ok('100 out there is 20 in here',await ev('T')===20,await ev('T'));
  const a=await at(),v=await pg.locator('#view').boundingBox();await t.shot('path');await pill('Main film').click();await is('a click goes out, the row stands still','*Main film Scene 1 Title card Logo',3);ok('nothing moved',a===await at()&&JSON.stringify(v)===JSON.stringify(await pg.locator('#view').boundingBox()),[a,await at()]);ok('back at 100',await ev('T')===100,await ev('T'));
  await run('setT(95)');await sl(500);await pill('Title card').click();await is('and in again, past a comp','Main film Scene 1 *Title card Logo',3);ok('at the same moment',await ev('T')===35,await ev('T'));
  const n=await ev('compTabs().length');await sl(500);await pill('Scene 1').click();await sl(300);ok('an open comp keeps its one tab',await ev('compTabs().length')===n);ok('no undo step for going around',!(await t.labels()).some(l=>/open|go/.test(l||'')));
  // by a tab: the same route, same row
  await run("compShow('c4')");await is('by its tab: same row','Main film Scene 1 Title card *Logo');
  // several ways in
  await run(put('c5','c3',0));await run("compShow('c5')");await is('another branch','Main film *Scene 2');await run('ncEnter(layers[0])');await is('the row shows the way in','Main film Scene 2 *Title card');ok('other ways in on the outermost pill',await pg.locator('.ncp-w').count()===1);
  await pg.locator('.ncp-w').click();await sl(200);const w=await pg.$$eval('.menu .ml',a=>a.map(x=>x.textContent));ok('they are listed',w.length===2&&w.includes('Main film / Scene 1 / Title card'),w);await pg.locator('.menu .mi').filter({hasText:'Scene 1'}).click();await is('and picked','Main film Scene 1 *Title card');
  // renamed, removed, undo
  await pill('Title card').dblclick();await sl(200);await pg.keyboard.type('Titles');await pg.keyboard.press('Enter');await is('double-click renames','Main film Scene 1 *Titles');
  await run("compShow('c2');selList([layers[0]]);layersDelete()");await is('a layer taken out: the row ends there','Main film *Scene 1');await t.undo();await is('undo brings it back','Main film *Scene 1',2);
  // wheel, clean view
  await run("compShow('c4')");await sl(200);const z=await ev('cam.zoom'),b=await pill('Main film').boundingBox();await pg.mouse.move(b.x+10,b.y+8);await pg.mouse.wheel(0,-300);await sl(400);ok('a plain wheel still zooms the canvas',await ev('shown(performance.now()).zoom')>z);
  await run("for(const i of [0,1,2,3])compField(i).name='A very long name for this comp, long enough to fill the row, number '+i;compNamesSync()");await sl(300);const sc=()=>pg.$eval('.ncpath',e=>[e.scrollLeft,e.scrollWidth>e.clientWidth]);const s0=await sc();ok('too long: the open one is in view',s0[1]&&s0[0]>0,s0);
  const h=await pg.locator('.ncpath').boundingBox();await pg.mouse.move(h.x+60,h.y+17);await pg.keyboard.down('Control');await pg.mouse.wheel(0,-2000);await pg.keyboard.up('Control');await sl(200);ok('Ctrl+wheel scrolls it',(await sc())[0]===0,await sc());await t.shot('long');
  await run('cleanToggle()');await sl(200);ok('gone in the clean view',!await pg.locator('.ncpath').isVisible());await t.b.close()};
(async()=>{const w=process.argv.slice(2);await Promise.all((w.length?w:Object.keys(T)).map(k=>T[k]().catch(e=>{process.exitCode=1;console.log('FAIL '+k+' '+e.message.slice(0,400))})));process.exit()})();
