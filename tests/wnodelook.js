// What is set on a node: name, colour, width, small picture, time; and Max of an input follows what it drives. Needs dist/ on 8766.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|INVALID_|shader/i.test(m.text()))errs.push(m.text())});
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(n,got,want=true)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',n,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(800);
await require('./_media.js')(pg,'Overlay');await sl(300);
const N=id=>`#nodesHost .ng-node[data-id="${id}"]`,z=async(k='Control+z')=>{await pg.mouse.move(700,300);await pg.keyboard.press(k);await sl(300)};
const menu=async sel=>{await pg.locator(sel).first().click({button:'right'});await sl(150)},pick=async t=>{await pg.locator('.menu .mi:not([disabled])',{hasText:t}).first().click();await sl(250)};
const ids=await E(()=>{selList([layers[0]]);const L=layers[0];L.in=0;L.out=100;const g=ngNew('t'),n=(t,x,y,v={})=>{const o=ngNewNode(g,t,x,y);Object.assign(o.values,v);return o},i=g.nodes.find(n=>n.type==='in'),o=g.nodes.find(n=>n.type==='out');
  const a=n('gaussian_blur',300,0,{radius:40}),d=n('gaussian_blur',620,0,{radius:0}),v=n('value',300,300,{value:.5});a.inp.in=i.id;d.inp.in=a.id;o.inp.in=d.id;o.x=940;
  const e=newInstance('effect_nodes');e.values.graph=g.id;L.effects=[e];window.g=g;window.N=id=>ngNode(g,id);window.LA=L;setT(10);panelBuild();CreateShowEditor('nodes');ngCur=g.id;ngDraw(true);ngFrame();return {a:a.id,d:d.id,v:v.id,i:i.id}});await sl(400);
// ---------- name ----------
const name=id=>pg.$eval(N(id)+' .ng-nm',e=>e.textContent);
await E((a,d)=>{const h=ngKeyHolder(g.id);exSet(h,'fx.'+d+'.radius','node("Gaussian Blur")("Radius")/4')},ids.a,ids.d);await sl(150);
const src=()=>E(d=>N(d).exp.radius.src,ids.d),val=()=>E(d=>+ngVal(LA.effects[0],N(d),'radius',g).toFixed(2),ids.d);
ok('the expression reads the first one',await val(),10);
await pg.locator(N(ids.a)+' .ng-nm [data-rn]').dblclick();await sl(200);await pg.keyboard.type('Glow');await pg.keyboard.press('Enter');await sl(300);
ok('double-click names it',await name(ids.a),'Glow');ok('only that node',await name(ids.d),'Gaussian Blur');
ok('the expression follows',[await src(),await val()],['node("Glow")("Radius")/4',10]);
await z();ok('undo: name and expression',[await name(ids.a),await src(),await val()],['Gaussian Blur','node("Gaussian Blur")("Radius")/4',10]);
await z('Control+Shift+Z');ok('redo',[await name(ids.a),await src(),await val()],['Glow','node("Glow")("Radius")/4',10]);
await E(()=>{InlineName.kind;const G=g.name;ngRenamed(g,'x',g,'Look')});await sl(100);
await menu(N(ids.a)+' .ng-hd');await pick('Rename');await pg.keyboard.press('Control+a');await pg.keyboard.type('Gaussian Blur');await pg.keyboard.press('Enter');await sl(300);
ok('the type name back = no own name',await E(a=>N(a).name??null,ids.a),null);ok('and the code follows by id',[await val()],[10]);
await E((a,d)=>{ngSel=new Set([a,d]);ngDraw(true);COMMANDS.find(c=>c.id==='nodes.rename').run()},ids.a,ids.d);await sl(200);await pg.keyboard.press('Control+a');await pg.keyboard.type('Blur #');await pg.keyboard.press('Enter');await sl(300);
ok('several at once, numbered',[await name(ids.a),await name(ids.d),await val()],['Blur 1','Blur 2',10]);await z();ok('one undo step',[await name(ids.a),await name(ids.d)],['Gaussian Blur','Gaussian Blur']);
await E(d=>ngEdit('x',()=>{delete N(d).exp}),ids.d);
// ---------- colour ----------
await E(()=>{ngSel.clear();ngDraw(true)});
await menu(N(ids.a)+' .ng-hd');await pick('Node colour');await pick('Green');
ok('label colour',await E(a=>N(a).col,ids.a),'green');const bg=id=>pg.$eval(N(id)+' .ng-hd',e=>getComputedStyle(e).backgroundColor);ok('on the header',await bg(ids.a)!==await bg(ids.d));
await z();ok('undo colour',await E(a=>N(a).col??null,ids.a),null);await z('Control+Shift+Z');
// ---------- width ----------
const wid=id=>pg.$eval(N(id),e=>e.offsetWidth),box=await pg.locator(N(ids.a)).boundingBox(),k=box.width/await wid(ids.a);
await E((a,d)=>{ngSel=new Set([a,d]);ngDraw(true)},ids.a,ids.d);
await pg.mouse.move(box.x+box.width,box.y+box.height-8);await pg.mouse.down();await pg.mouse.move(box.x+box.width+40*k,box.y+box.height-8,{steps:4});await pg.mouse.move(box.x+box.width+96*k,box.y+box.height-8,{steps:4});await pg.mouse.up();await sl(200);
const w1=await wid(ids.a);ok('the edge makes it wider',w1>250&&w1<310);ok('all picked get the same',await wid(ids.d),w1);ok('stored',await E((a,d)=>N(a).w===N(d).w&&ngWOf(N(a))===N(a).w,ids.a,ids.d));
await z();ok('undo width',await wid(ids.a),188);await z('Control+Shift+Z');await E(()=>COMMANDS.find(c=>c.id==='nodes.reset_width').run());ok('reset width',await wid(ids.a),188);await z();
// ---------- picture ----------
const draw=()=>E(()=>{dirty=true;paint(performance.now());return LA.fxKey}),stat=id=>pg.$eval(N(id)+' .ng-pic',c=>{const d=c.getContext('2d').getImageData(0,0,c.width,c.height).data;let s=0,a=0;for(let i=0;i<d.length;i+=4){s+=d[i];a+=d[i+3]}return [Math.round(s/d.length*4),Math.round(a/d.length*4)]});
const res0=await E(()=>{const b=new Uint8Array(4);return LA.fxOut?.w});
ok('off by default',await pg.locator('.ng-pic,.ng-ms').count(),0);
await E((a,v,i)=>{ngSel=new Set([a,v,i]);ngDraw(true);COMMANDS.find(c=>c.id==='nodes.picture').run()},ids.a,ids.v,ids.i);await draw();await sl(500);
ok('three pictures',await pg.locator('.ng-pic').count(),3);const s1=await stat(ids.a),sv=await stat(ids.v);ok('the blur has a picture',s1[1]>5);ok('a number is a grey',sv,[127,255]);
await pg.screenshot({path:'/tmp/wnodelook1.png'});
await E(v=>ngEdit('x',()=>{N(v).values.value=1}),ids.v);await draw();await sl(400);ok('it follows',await stat(ids.v),[255,255]);
await E(a=>{ngSel=new Set([a]);ngFold()},ids.a);await sl(200);ok('folded = no picture',await pg.locator(N(ids.a)+' .ng-pic').count(),0);await z();await sl(200);
// ---------- time ----------
await E((a,d,v)=>{ngSel=new Set([a,d,v]);ngDraw(true);COMMANDS.find(c=>c.id==='nodes.time').run()},ids.a,ids.d,ids.v);await draw();await sl(300);
const ms=id=>pg.$eval(N(id)+' .ng-ms',e=>e.textContent);const t1=await ms(ids.a);ok('time of a blur',/ ms$/.test(t1)&&t1!=='< 0.1 ms');console.log('     ',t1,'|',await ms(ids.d),'|',await ms(ids.v));
ok('a number takes no time',await ms(ids.v),'< 0.1 ms');await pg.screenshot({path:'/tmp/wnodelook2.png'});
await draw();ok('not drawn again: the time stays',await ms(ids.a),t1);
// a group: its picture and the time of all in it
await E((a,d)=>{ngSel=new Set([a,d]);ngMakeGroup()},ids.a,ids.d);await sl(300);await E(()=>{while(ngPath.length)ngLeave()});
const gid=await E(()=>g.nodes.find(n=>n.group).id);await E(id=>{ngSel=new Set([id]);ngDraw(true);COMMANDS.find(c=>c.id==='nodes.time').run();COMMANDS.find(c=>c.id==='nodes.picture').run()},gid);await draw();await sl(500);
ok('a group has both',[(await stat(gid))[1]>5,/ ms$/.test(await ms(gid))],[true,true]);
await E(id=>{ngEnter(N(id));ngDraw(true)},gid);await draw();await sl(500);ok('inside: its own nodes',[await pg.locator('.ng-pic').count(),(await pg.locator('.ng-ms').count())],[1,2]);ok('drawn',(await pg.$eval('.ng-pic',c=>c.getContext('2d').getImageData(0,0,c.width,c.height).data.some(x=>x>0))));
await pg.screenshot({path:'/tmp/wnodelook3.png'});await E(()=>{while(ngPath.length)ngLeave()});
// ---------- the look does not change the key ----------
await E(()=>ngEdit('x',()=>{for(const n of g.nodes){delete n.pic;delete n.time}}));const k0=await draw();await E(id=>ngEdit('x',()=>{N(id).col='red'}),ids.v);ok('colour does not redraw the picture',await draw(),k0);
// ---------- Min / Max ----------
const x=await E(v=>{let id;ngEdit('x',g=>{const p=ngMNum('value',50);const x=ngNewInput(g,{name:'Amount',type:'number',p,def:900});x.p.own=true;x.p.min=-20;x.p.hardMax=1000;id=x.id});return id},ids.v);
ok('free before it is wired',await E(x=>{const p=ngInput(g,x).p;return [p.min,p.hardMax]},x),[-20,1000]);
const q=await E((x,i)=>{let id;ngEdit('link',g=>{const n=ngNewNode(g,'noise',300,600);id=n.id;n.vin.noise_detail=i+':'+x});const p=ngInput(g,x).p,q=nodeParams(N(id)).find(p=>p.id==='noise_detail');return [[p.min,p.hardMax,ngInput(g,x).def],[q.min,q.hardMax]]},x,ids.i);
ok('wired: stops where the value stops',[q[0][0],q[0][1]],q[1]);ok('default too',q[0][2],q[1][1]);await z();ok('undo gives it back',await E(x=>{const p=ngInput(g,x).p;return [p.min,p.hardMax]},x),[-20,1000]);
ok('no errors',errs,[]);console.log(bad?bad+' FAIL':'ALL OK');await b.close();process.exit(bad?1:0)})().catch(e=>{console.log('FAIL',e.message.slice(0,600));process.exit(1)});
