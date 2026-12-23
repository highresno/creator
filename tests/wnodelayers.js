// Nodes on special layers: a comp with Time Offset, a 3D layer with a Transform, an Image node with a log profile, and how fast a big graph is.
// Needs dist/ on 8766.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1000}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|INVALID_|shader/i.test(m.text()))errs.push(m.text())});
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(n,got,want=true)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',n,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(600);
await E(()=>{window.pic=()=>{dirty=true;paint(performance.now());const o=sel.fxOut,a=new Float32Array(o.w*o.h*4);gl.bindFramebuffer(gl.FRAMEBUFFER,o.fb);gl.readPixels(0,0,o.w,o.h,gl.RGBA,gl.FLOAT,a);return {w:o.w,h:o.h,a}};
  window.where=()=>{const P=pic();let s=0,n=0;const y=P.h>>1;for(let x=0;x<P.w;x++)if(P.a[(y*P.w+x)*4+3]>.5){s+=x;n++}return n?+(s/n/P.w).toFixed(2):null}; // the middle of what is seen on the middle line
  window.graph=fn=>{const g=ngNew('t'),n=(t,v={},x=0)=>{const o=ngNewNode(g,t,x,0);Object.assign(o.values,v);return o};fn(g,n,g.nodes.find(n=>n.type==='in'),g.nodes.find(n=>n.type==='out'));const e=newInstance('effect_nodes');e.values.graph=g.id;sel.effects=[e];window.g=g;panelBuild();return g}});
const settle=async()=>{for(let i=0;i<8;i++){await E(()=>{dirty=true});await sl(60)}};
// ---------- a comp layer, 10 frames back ----------
await E(()=>{compNew({w:400,h:200,fps:25,rs:0,re:99});lyNew('Solid');sel.sx=.2;sel.sy=.5;setT(0);sel.px=40;keyGroup(sel,'position',true);setT(40);sel.px=360;keyGroup(sel,'position',true);
  compNew({w:400,h:200,fps:25,rs:0,re:99});const id=CreateMedia.list().find(m=>m.name==='Comp 1'&&m.type==='comp').id;const dt=new DataTransfer();dt.setData('text/x-create-media',id);CreateMedia.drag=[id];const h=document.getElementById('viewerHost'),r=h.getBoundingClientRect();
  for(const t of ['dragover','drop'])h.dispatchEvent(new DragEvent(t,{bubbles:true,cancelable:true,dataTransfer:dt,clientX:r.left+r.width*.3,clientY:r.top+r.height*.5}));CreateMedia.drag=null});await sl(400);
await E(()=>{sel=layers[0];selList([sel]);sel.in=0;sel.out=100;graph((g,n,i,o)=>{const f=n('time_offset',{to_frames:0});window.F=f;f.inp.in=i.id;o.inp.in=f.id});setT(20)});await settle();
const now=await E(()=>where());await E(()=>{F.values.to_frames=-10});await settle();const back=await E(()=>where());await E(()=>{F.values.to_frames=0;setT(10)});await settle();const ten=await E(()=>where());
ok('a comp layer moves',now!==ten&&now!=null&&ten!=null);ok('10 frames back = frame 10',back,ten);
// ---------- a 3D layer ----------
await E(()=>{lyNew('Solid');sel.in=0;sel.out=100;c3Toggle([sel],true);sel.ry=40;graph((g,n,i,o)=>{const x=n('transform',{position_x:150});x.inp.in=i.id;o.inp.in=x.id});setT(10)});await settle();
ok('room for what a Transform moves out of a 3D layer',await E(()=>{const P=pic();return P.w>sel.w*.5&&sel.fxGrow[0]>=150}));
// ---------- Image with a log profile ----------
const mid=()=>E(()=>{const P=pic(),i=((P.h>>1)*P.w+(P.w>>1))*4;return +P.a[i].toFixed(3)});
await E(()=>{const G=document.createElement('canvas');G.width=G.height=64;const x=G.getContext('2d');x.fillStyle='#696969';x.fillRect(0,0,64,64);window.M={id:'t1',name:'Grey',url:G.toDataURL(),kind:'image'};lyNew('Solid');sel.in=0;sel.out=100;graph((g,n,i,o)=>{const m=n('image',{media:M});window.IM=m;o.inp.in=m.id;if(!('media' in Object.fromEntries(nodeParams(m).map(p=>[p.id,1]))))window.IMP=nodeParams(m).map(p=>p.id);const p=nodeParams(m).find(p=>p.type==='media');m.values[p.id]=M})});await settle();
const plain=await mid();await E(()=>{const p=nodeParams(IM).find(p=>p.type==='media');IM.values[p.id]={...M,id:'t2',cp:{pick:'slog3_sgamut3cine'}}});await settle();const log=await mid();
console.log('     ',plain,log);ok('an ordinary grey is itself',Math.abs(plain-.141)<.01);ok('S-Log3 41 % = 18 % grey',Math.abs(log-.18)<.02);
// ---------- speed: 80 nodes ----------
const t=await E(()=>{lyNew('Solid');graph((g,n,i,o)=>{let p=i.id;for(let k=0;k<80;k++){const x=n('exposure',{},(k%10)*220);x.y=(k/10|0)*260;x.inp.in=p;p=x.id}o.inp.in=p});CreateShowEditor('nodes');ngCur=g.id;const m=(f,k=5)=>{const t=performance.now();for(let i=0;i<k;i++)f();return +((performance.now()-t)/k).toFixed(1)};ngDraw(true);return {draw:m(()=>ngDraw(true)),idle:m(()=>ngDraw(),50),key:m(()=>ngKey(sel.effects[0]),50)}});
console.log('     ',JSON.stringify(t));ok('80 nodes: still = next to nothing',t.idle+t.key<6);ok('80 nodes: drawn in one go, the board is laid out once and not once per cable',t.draw<600);
ok('no errors',errs,[]);console.log(bad?bad+' FAIL':'ALL OK');await b.close();process.exit(bad?1:0)})().catch(e=>{console.log('FAIL',e.message.slice(0,700));process.exit(1)});
