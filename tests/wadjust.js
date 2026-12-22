// Adjustment layers: only inside their own shape, the comp is the effects' frame, up is up, the same at every zoom. Needs dist/ on 8766 (or PORT).
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1300,height:800}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|INVALID_|shader/i.test(m.text()))errs.push(m.text())});
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(n,got,want=true)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',n,g===w?'':g+' wanted '+w)};
await pg.goto(`http://localhost:${process.env.PORT||8766}/test.html`,{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(800);
await require('./_media.js')(pg,'Test video');
await E(()=>{const v=document.createElement('canvas');v.width=1920;v.height=1080;const x=v.getContext('2d'),g=x.createLinearGradient(0,0,1920,1080);g.addColorStop(0,'#c86428');g.addColorStop(1,'#2878dc');x.fillStyle=g;x.fillRect(0,0,1920,1080);
  layers.length=0;comp.w=3840;comp.h=2160;const p=addLayer('Photo',v,1920,1080,960,540);p.sx=p.sy=2;p.in=0;p.out=100;
  window.mk=()=>{const L=addLayer('Adj',lyCanvas(1,1,null),3840,2160,0,0);L.kind='Adjustment';L.in=0;L.out=100;return L};window.A=mk();
  window.fx=(t,v={},L=A)=>{const e=newInstance(t);Object.assign(e.values,v);L.effects=[e]};window.put=(rot,s,op=1,bl='normal')=>Object.assign(A,{rot,sx:s,sy:s,op,blend:bl});
  T=0;evalAll();window.C0={...cam};window.view=(k,cx=1920,cy=1080)=>{fitMode=false;anim=null;cam={zoom:C0.zoom*k,cx,cy}};
  window.at=(x,y)=>{dirty=true;paint(performance.now());const c=shown(performance.now()),o=originOf(c),a=new Float32Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);gl.readPixels(Math.floor(o[0]+x*c.zoom),H-1-Math.floor(o[1]+y*c.zoom),1,1,gl.RGBA,gl.FLOAT,a);return [...a]};
  window.near=(a,b,d=.012)=>a.every((v,i)=>Math.abs(v-b[i])<=d);
  // inside, and a point in the upright box of the turned layer but outside its shape
  const G=ngNew('t'),n=ngNewNode(G,'invert',0,0);n.inp.in=G.nodes.find(x=>x.type==='in').id;G.nodes.find(x=>x.type==='out').inp.in=n.id;window.__g=G.id});
const IN=[1920,1080],OUT=[1000,1500];
const cases={blur:['gaussian_blur',{radius:600}],invert:['invert'],'invert, Mix 50':['invert',{amount:50}],'invert, own blend mode':['invert',{blend:'multiply'}],pixelate:['pixelate',{pixel_size:700}],glow:['glow',{threshold:0}],gradient:['gradient'],nodes:['effect_nodes',{graph:'G'}],
  'layer opacity 50':['invert',{},.5],'layer multiply':['invert',{},1,'multiply'],'layer overlay':['invert',{},1,'overlay']};
for(const [k,c] of Object.entries(cases)){const r=await E((c,I,O)=>{const out=[];if(c[1]?.graph)c[1].graph=__g;for(const v of [[1],[2.5,1500,1300]]){view(...v);A.effects=[];const i=at(...I),o=at(...O);put(45,.62,c[2],c[3]);fx(c[0],c[1]);out.push(!near(at(...I),i,.0005),near(at(...O),o,.0005))}put(0,1);return out},c,IN,OUT);
  ok(k+': acts inside, not outside; also zoomed in',r,[true,true,true,true])}
ok('half opacity is half way',await E(()=>{view(1);put(45,.62);A.effects=[];const a=at(1920,1080);fx('invert');const b=at(1920,1080);A.op=.5;const c=at(1920,1080);put(0,1);return near(c,a.map((v,i)=>(v+b[i])/2),.003)}));
ok('up is up: Crop Top cuts the top, Left the left',await E(()=>{const r=[];for(const v of [[1],[2,1000,600]]){view(...v);fx('crop',{crop_t:700,crop_l:900});r.push(...[[1500,500],[600,900],[1500,900]].map(p=>at(...p)[3]>.5))}return r}),[false,false,true,false,false,true]);
ok('Edges: solid at the comp edge with Extend and Mirror, faded with Transparent',await E(()=>{const r=[];for(const v of [[1],[3,600,400]]){view(...v);for(const e of ['extend','mirror','transparent']){fx('gaussian_blur',{radius:300,edges:e});r.push(at(20,600)[3]>.99)}}return r}),[true,true,false,true,true,false]);
for(const [t,v] of [['gradient',{}],['corner_pin',{pin_tl_x:900,pin_tl_y:500}],['radial_blur',{}],['lens_distortion',{}],['mirror_tile',{tile_x:2,tile_y:2}],['gaussian_blur',{radius:300}]])
  ok(t+': the same at every zoom and pan',await E((t,v)=>{const P=[[1400,900],[1100,700]];fx(t,v);put(0,1);view(1);const a=P.map(p=>at(...p));return [[.6,2600,900],[2.5,1300,800],[4.5,1250,800]].every(w=>{view(...w);return P.every((p,i)=>near(at(...p),a[i],.03))})},t,v));
ok('two Adjustment layers, zoomed in: both act, in order',await E(()=>{const B=mk();fx('invert');fx('exposure',{exposure:-2},B);view(1);const a=at(1400,900);view(3,1400,900);const b=at(1400,900);layers.pop();const c=at(1400,900);return [near(a,b,.01),near(b,c,.01)]}),[true,false]);
ok('a parent turns the shape too',await E(()=>{view(1);const P=addLayer('E',lyCanvas(1,1,null),100,100,1870,1030);P.kind='Empty';P.in=0;P.out=100;put(0,.62);lySetParent(A,P.uid);A.parent=P.uid;P.rot=45;A.effects=[];const o=at(1000,1500),i=at(1920,1080);fx('invert');const r=[near(at(1000,1500),o,.0005),near(at(1920,1080),i,.01)];A.parent=null;layers.splice(layers.indexOf(P),1);put(0,1);return r}),[true,false]);
ok('scale 0 does nothing and breaks nothing',await E(()=>{A.effects=[];const o=at(1920,1080);fx('invert');A.sx=0;const r=near(at(1920,1080),o,.0005);put(0,1);return r}));
ok('inside a nested comp the same picture, zoomed too',await E(()=>{put(45,.62);fx('corner_pin',{pin_tl_x:900,pin_tl_y:500});const P=[[1920,1080],[1000,1500],[1700,700]],V=[[1],[2.5,1500,1000]],shots=()=>V.flatMap(v=>{view(...v);return P.map(p=>at(...p))}),a=shots();selList(layers);ncPrecompose();const b=shots();return [layers.length,a.map((x,i)=>near(x,b[i],.02))]}),[1,Array(6).fill(true)]);
ok('no errors',errs,[]);console.log(bad?bad+' FAILED':'all ok');await b.close();process.exit(bad?1:0)})();
