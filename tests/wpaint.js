// paint (src/paintstroke.js, paintlayer.js, brushtool.js): strokes, new layer over a picture, drawings in time, eraser, keys of
// the brush, settings, self-drawing strokes, onion skin, undo, nested comp, reload. Real pointer on the real page.
(async()=>{const {pg,sl,X,Y,ok,search,done}=await require('./_text')();const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
  const px=async(x,y)=>ev(`new Promise(r=>{requestAnimationFrame(()=>{dirty=true;pdPicking=[${x},${y}].map((v,i)=>(v-cv.getBoundingClientRect()[i?'top':'left'])*dpr);requestAnimationFrame(()=>requestAnimationFrame(()=>{const keep=pdSet.color;pdPicking=null;r(keep)}))})})`);
  const see=async(x,y)=>{const c=await ev('pdSet.color'),v=await px(x,y);await ev(`void(pdSet.color='${c}')`);return v};
  const drag=async(...ps)=>{await pg.mouse.move(...ps[0]);await pg.mouse.down();for(const p of ps.slice(1))await pg.mouse.move(...p,{steps:6});await pg.mouse.up();await sl(120)};
  const n=()=>ev('layers.length'),undo=async()=>{await pg.keyboard.press('Control+z');await sl(150)},v=k=>ev(`pdOf(sel).values.${k}`);
  await ev("localStorage.removeItem('create.proto.brush');compNew();autoKeyOn=false;setT(10);lyNew('Solid');sel.in=5;sel.out=80;sel.sx=sel.sy=.5;sel.solid='#0000FF';lySolidPaint(sel);tlRender(true);undefined");
  await pg.mouse.move(X(.5),Y(.5));await pg.keyboard.press('b');await sl(80);ok('B = Brush',await ev("ViewTools.cur")==='brush');
  ok('ring around the tip',await ev(`(()=>{const r=pdRing.getBoundingClientRect(),z=shown(0).zoom/dpr;return !pdRing.hidden&&Math.abs(r.left+r.width/2-${X(.5)})<1.5&&Math.abs(r.width-24*z)<1.5})()`));
  await ev("void(pdSet.color='#FF0000')");await drag([X(.4),Y(.5)],[X(.6),Y(.5)]);
  let L=await ev("({k:sel.kind,name:sel.name,p:sel.parent,in:sel.in,out:sel.out,tr:sel.track,below:layers[0].uid,btr:layers[0].track})");
  ok('first stroke = a paint layer right above, on the clip, following it',L.k==='Paint'&&L.p===L.below&&L.in===5&&L.out===80&&L.tr===L.btr+1,L);
  ok('one stroke kept',(await v("drawings['@1'].length"))===1);ok('it shows where it was painted',await see(X(.5),Y(.5))==='#FF0000',await see(X(.5),Y(.5)));ok('not beside it',await see(X(.5),Y(.5)+40)==='#0000FF',await see(X(.5),Y(.5)+40));
  await pg.screenshot({path:'/tmp/pd1.png'});
  await undo();ok('Ctrl+Z takes the stroke and its layer in one step',await n()===1&&await ev("sel&&sel.kind")==='Solid');await pg.keyboard.press('Control+Shift+z');await sl(150);ok('redo',await n()===2);
  await ev("selOnly(layers.find(pdIs))");await drag([X(.5),Y(.4)],[X(.5),Y(.6)]);ok('second stroke on the same layer',await n()===2&&(await v("drawings['@1'].length"))===2);
  // eraser
  await pg.keyboard.press('e');await drag([X(.5)-60,Y(.5)],[X(.5)+60,Y(.5)]);ok('E erases',await see(X(.5),Y(.5))==='#0000FF',await see(X(.5),Y(.5)));ok('only there',await see(X(.42),Y(.5))==='#FF0000');await undo();ok('erasing is one step',await see(X(.5),Y(.5))==='#FF0000');
  // modifier keys
  await pg.keyboard.press('b');await pg.keyboard.down('Shift');await pg.mouse.move(X(.3),Y(.3));await pg.mouse.down();await pg.mouse.move(X(.4),Y(.2),{steps:4});await pg.mouse.move(X(.7),Y(.3),{steps:4});await pg.mouse.up();await pg.keyboard.up('Shift');await sl(100);
  ok('Shift = straight',await see(X(.5),Y(.3))==='#FF0000'&&await see(X(.4),Y(.2)+3)!=='#FF0000');
  await pg.keyboard.down('Shift');await pg.mouse.click(X(.7),Y(.7));await pg.keyboard.up('Shift');await sl(100);ok('Shift+click goes on from the last stroke',await see(X(.7),Y(.5))==='#FF0000');
  const c0=await n();await pg.keyboard.down('Alt');await pg.mouse.click(X(.45),Y(.55));await pg.keyboard.up('Alt');await sl(120);ok('Alt+click picks the colour',await ev('pdSet.color')==='#0000FF'&&await n()===c0,await ev('pdSet.color'));
  const rd=async(key,dx)=>{await pg.keyboard.down(key);await pg.mouse.move(X(.5),Y(.5));await pg.mouse.down({button:'right'});await pg.mouse.move(X(.5)+dx,Y(.5),{steps:4});const t=await ev('pdRing.lastChild.textContent');await pg.mouse.up({button:'right'});await pg.keyboard.up(key);await sl(60);return t};
  const t1=await rd('Alt',30),z=await ev('shown(0).zoom/dpr');ok('Alt+right-drag = size',Math.abs(await ev('pdSet.brush.size')-(24+60/z))<1.5,[await ev('pdSet.brush.size'),t1]);
  await rd('Control',-154);ok('Ctrl+right-drag = hardness',Math.abs(await ev('pdSet.brush.hard')-60)<=1,await ev('pdSet.brush.hard'));ok('no menu after it',await ev('!pdPop&&!menuEl'));
  await sl(900);await pg.mouse.click(X(.5),Y(.5),{button:'right'});await sl(100);ok('right-click = the settings',await ev('!!pdPop&&!menuEl')&&(await ev("[...pdPop.querySelectorAll('.plabel')].map(x=>x.textContent).join()"))==='Colour,Size,Hardness,Opacity,Flow,Smoothing');await pg.screenshot({path:'/tmp/pd2.png'});
  const nf=await pg.locator('.pdpop .nf').nth(2).boundingBox();await pg.mouse.move(nf.x+nf.width-10,nf.y+8);await pg.mouse.down();await pg.mouse.move(nf.x+nf.width-60,nf.y+8,{steps:5});await pg.mouse.up();ok('a slider in it',await ev('pdSet.brush.op')<100,await ev('pdSet.brush.op'));
  const st=await ev('AppHistory.done.length');await pg.mouse.click(X(.2),Y(.8));await sl(80);ok('a click outside only closes it',await ev('!pdPop')&&await ev('AppHistory.done.length')===st);
  // opacity counts once per stroke (half white in linear light = BC), however often it crosses itself
  await ev("Object.assign(pdSet.brush,{size:80,hard:100,op:50,flow:100});void(pdSet.color='#FFFFFF')");await drag([X(.35),Y(.6)],[X(.45),Y(.6)],[X(.35),Y(.6)],[X(.45),Y(.6)]);const half=await see(X(.4),Y(.6));ok('opacity is per stroke',/^#B[BCD]B[BCD]FF$/.test(half),half);
  await ev("Object.assign(pdSet.brush,{size:24,op:100});void(pdSet.color='#FF0000')");await pg.keyboard.press('Escape');await sl(60);
  await pg.mouse.move(X(.2),Y(.2));await ev("ViewTools.set('brush')");await pg.mouse.down();await pg.mouse.move(X(.3),Y(.3),{steps:3});const s1=await ev('AppHistory.done.length');await pg.keyboard.press('Escape');await pg.mouse.up();await sl(60);ok('Esc drops the stroke',await ev('AppHistory.done.length')===s1&&await ev('!pdLive'));
  // drawings in time
  await ev("autoKeyOn=true;setT(30);undefined");const before=await v("drawings['@1'].length");await drag([X(.4),Y(.4)],[X(.6),Y(.4)]);
  let D=await ev("({m:pdMarks(sel).map(k=>[k.f,k.v.v]),n:Object.fromEntries(Object.entries(pdOf(sel).values.drawings).map(([k,a])=>[k,a.length]))})");ok('auto key: a new empty drawing here, the old one starts with the clip',JSON.stringify(D.m)==='[[5,"@1"],[30,"@2"]]'&&D.n['@2']===1&&D.n['@1']===before,D);
  await ev('setT(20)');await sl(100);ok('before it the first drawing shows',await see(X(.5),Y(.3))==='#FF0000');await ev('setT(40)');await sl(100);ok('after it the second, held',await see(X(.5),Y(.4))==='#FF0000'&&await see(X(.5),Y(.3))==='#0000FF');
  await pg.keyboard.press('e');await drag([X(.5)-20,Y(.4)],[X(.5)+20,Y(.4)]);D=await ev("pdMarks(sel).map(k=>[k.f,pdIds(sel,k.v.v).length])");ok('the eraser on a new frame works on a copy',JSON.stringify(D)===JSON.stringify([[5,before],[30,1],[40,2]]),D);await undo();
  await pg.keyboard.press('b');await ev("autoKeyOn=false;setT(50);undefined");await drag([X(.4),Y(.6)],[X(.6),Y(.6)]);ok('auto key off: on the drawing that shows',JSON.stringify(await ev("pdMarks(sel).map(k=>[k.f,pdIds(sel,k.v.v).length])"))===JSON.stringify([[5,before],[30,2]]));
  // marks on the clip
  const mk=pg.locator('.tl-key.drw').nth(1),m0=await mk.boundingBox();await pg.screenshot({path:'/tmp/pd3.png'});await pg.mouse.move(m0.x+m0.width/2,m0.y+m0.height/2);await pg.mouse.down();await pg.mouse.move(m0.x+m0.width/2+60,m0.y+m0.height/2,{steps:5});await pg.mouse.up();await sl(120);
  const f2=await ev('pdMarks(sel)[1].f');ok('a mark is dragged in time, the clip stays',f2>30&&await ev('sel.in')===5,f2);await undo();ok('one step back',await ev('pdMarks(sel)[1].f')===30);
  await ev('setT(60)');const m1=await mk.boundingBox();await sl(900);await pg.mouse.click(m1.x+m1.width/2,m1.y+m1.height/2,{button:'right'});await sl(120);ok('a mark has its menu',(await ev("menuEl?[...menuEl.querySelectorAll('.ml')].map(x=>x.textContent).join():''")).includes('Delete drawing'));await pg.locator('.menu .mi').first().click();await sl(150);
  ok('copy to the playhead',JSON.stringify(await ev("pdMarks(sel).map(k=>[k.f,pdIds(sel,k.v.v).length])"))===JSON.stringify([[5,before],[30,2],[60,2]]));
  await pg.locator('.tl-key.drw').nth(2).click();await pg.keyboard.press('x');await sl(120);ok('X deletes the picked drawing',await ev('pdMarks(sel).length')===2&&await n()===2);
  await ev('setT(65)');await search('new drawing');ok('New drawing from search',await ev('pdMarks(sel).length')===3&&await ev('pdIds(sel,pdAt(sel)).length')===0);
  // onion skin: on the overlay, not in the picture
  await ev('setT(30)');await sl(80);const at=[X(.4)+20,Y(.7)],oc=()=>ev(`(()=>{let s=0;const d=oc.getImageData(0,0,W,H).data;for(let i=3;i<d.length;i+=4)s+=d[i]>0;return s})()`);const o0=await oc();await search('onion');await sl(150);const o1=await oc();ok('onion skin shows the neighbours',o1>o0+500,[o0,o1]);await pg.screenshot({path:'/tmp/pd4.png'});await ev("void COMMANDS.find(c=>c.id==='paint.onion').run()");
  // strokes that draw themselves
  await ev("autoKeyOn=false;const u=pdOf(sel);tlKsel.clear();sel.keys=null;pdStep(sel,'t',()=>{pdOf(sel).values.drawing='@1';pdOf(sel).values.drawings={'@1':pdIds(sel,'@1').slice(0,1)}});setT(10);const g='fx.'+u.uid+'.end';fxKReg(g,'End');u.values.end=0;setKey(sel,g,10);u.values.end=100;setKey(sel,g,20);evalAll();undefined");
  await sl(100);const pt=k=>[X(.4)+(X(.6)-X(.4))*k,Y(.5)];ok('End 0 = nothing',await see(...pt(.1))==='#0000FF');await ev('setT(15)');await sl(100);ok('End 50 % = the first half',await see(...pt(.4))==='#FF0000'&&await see(...pt(.6))==='#0000FF',[await see(...pt(.4)),await see(...pt(.6))]);await ev('setT(25)');await sl(100);ok('End 100 % = all',await see(...pt(.95))==='#FF0000');
  await ev('P.selected=pdOf(sel).uid;panelBuild()');await sl(100);ok('Start and End in Properties',(await ev("[...document.querySelectorAll('#propsHost .plabel')].map(x=>x.textContent.trim()).join()")).includes('Start,End'));
  // a pen: pressure = size; a turned and scaled layer: the paint lands where the pointer is
  await ev("Object.assign(pdSet.brush,{size:200,hard:100,op:100,flow:100,smooth:0});ViewTools.set('brush');setT(25);undefined");
  const pen=async(...ps)=>pg.evaluate(ps=>{const v=document.getElementById('view');ps.forEach(([x,y,p],i)=>v.dispatchEvent(new PointerEvent(i?i===ps.length-1?'pointerup':'pointermove':'pointerdown',{bubbles:true,cancelable:true,clientX:x,clientY:y,pressure:p,pointerType:'pen',pointerId:7,button:i&&i<ps.length-1?-1:0,buttons:1})))},ps);
  await pen([X(.4),Y(.6),.2],[X(.45),Y(.6),.2],[X(.5),Y(.6),.2],[X(.55),Y(.6),1],[X(.6),Y(.6),1],[X(.6),Y(.6),1]);await sl(120);const q=await ev("(()=>{const s=Strokes.get(pdIds(sel,pdAt(sel)).at(-1));return [s.pts[2],s.pts.at(-1)].map(v=>+v.toFixed(2))})()");ok('pen pressure = size',q[0]===.2&&q[1]===1,q);await undo();
  await ev("sel.rot=30;sel.sx=sel.sy=1.3;evalAll();undefined");await drag([X(.45),Y(.62)],[X(.55),Y(.62)]);ok('on a turned, scaled layer it lands under the pointer',await see(X(.5),Y(.62))==='#FF0000');await undo();await ev("sel.rot=0;sel.sx=sel.sy=2;evalAll();undefined");
  // split, duplicate, nested comp, reload
  await ev('selOnly(layers.find(pdIs));setT(40);layersSplit()');await sl(150);ok('split keeps the paint',await see(...pt(.5))==='#FF0000');await undo();
  await ev('setT(25);selList([...layers]);ncPrecompose()');await sl(400);ok('inside a nested comp',await ev('layers.length')===1&&await see(...pt(.5))==='#FF0000',await see(...pt(.5)));
  await sl(1300);await pg.reload();await sl(2500);const back=await see(...pt(.5));ok('paint is back after a reload',back==='#FF0000',back);
  await ev("compTabClose(compTabs().map(c=>c.id));autoKeyOn=true;ViewTools.set('brush');undefined");await sl(200);await drag([X(.4),Y(.5)],[X(.6),Y(.5)]);ok('no comp open: the stroke makes one, its first drawing is marked',await n()===1&&await ev("pdIs(sel)&&pdMarks(sel).length")===1);await undo();
  await done()})();
