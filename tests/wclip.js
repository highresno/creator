// Clip to layer in the four blurs: on = cut where the layer ends, off = runs on until it has faded. Needs dist/ on 8766 (or PORT).
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1300,height:800}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|INVALID_|shader/i.test(m.text()))errs.push(m.text())});
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(n,got,want=true)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',n,g===w?'':g+' wanted '+w)};
await pg.goto(`http://localhost:${process.env.PORT||8766}/test.html`,{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(800);
await require('./_media.js')(pg,'Test video');
// B = one layer of 960 x 540 on an empty comp, its left edge at x = 480
const help=()=>{S.grid=false;T=0;evalAll();window.C0={...cam};window.view=(k,cx=960,cy=540)=>{fitMode=false;anim=null;cam={zoom:C0.zoom*k,cx,cy}};
  window.at=(x,y)=>{dirty=true;paint(performance.now());const c=shown(performance.now()),o=originOf(c),a=new Float32Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);gl.readPixels(Math.floor(o[0]+x*c.zoom),H-1-Math.floor(o[1]+y*c.zoom),1,1,gl.RGBA,gl.FLOAT,a);return [...a]};
  window.near=(a,b,d=.012)=>a.every((v,i)=>Math.abs(v-b[i])<=d);window.fx=(t,v={},L=layers[0])=>{const e=newInstance(t);Object.assign(e.values,v);L.effects=[e];return e}};
await E(()=>{const v=document.createElement('canvas');v.width=960;v.height=540;const x=v.getContext('2d'),g=x.createLinearGradient(0,0,960,540);g.addColorStop(0,'#c86428');g.addColorStop(1,'#2878dc');x.fillStyle=g;x.fillRect(0,0,960,540);
  layers.length=0;comp.w=1920;comp.h=1080;const p=addLayer('Photo',v,960,540,480,270);p.in=0;p.out=100;window.pic=v});await E(help);
const BLUR={gaussian_blur:{radius:90},directional_blur:{length:120},lens_blur:{radius:45},radial_blur:{strength:20}},EDGES=['extend','mirror','transparent'];
ok('every blur has it, on from the start',await E(ids=>ids.map(id=>newInstance(id).values.clip),Object.keys(BLUR)),[true,true,true,true]);
for(const [t,v] of Object.entries(BLUR)){
  // alpha: 12 px outside, 4 px inside, the middle
  ok(t+': on = nothing outside; Extend and Mirror solid inside, Transparent fades inwards',await E((t,v,D)=>D.map(edges=>{fx(t,{...v,edges});return [at(468,540)[3]<.002,at(484,540)[3]>.99,at(960,540)[3]>.99]}),t,v,EDGES),[[true,true,true],[true,true,true],[true,false,true]]);
  ok(t+': off = runs on, soft, gone further out, the same for every Edges',await E((t,v,D)=>{let a;return D.map(edges=>{fx(t,{...v,edges,clip:false});const p=[at(468,540),at(484,540),at(960,540),at(330,540)];a=a||p;return [p[0][3]>.05&&p[0][3]<p[1][3],p[1][3]<.95,p[2][3]>.99,p[3][3]<.002,p.every((x,i)=>near(x,a[i],1e-4))]})},t,v,EDGES),Array(3).fill([true,true,true,true,true]));}
ok('radial spin turns the corners out past the layer, at any zoom',await E(()=>{const r=[];for(const w of [[1],[3,960,300]]){view(...w);for(const clip of [true,false]){fx('radial_blur',{radial_type:'spin',strength:60,clip});r.push(at(1240,225)[3]>.03)}}view(1);return r}),[false,true,false,true]);
ok('Blur alpha off keeps the edge',await E(()=>{fx('gaussian_blur',{radius:90,clip:false,blur_alpha:false});return [at(468,540)[3]<.002,at(484,540)[3]>.99]}),[true,true]);
ok('a Transform before it: the moved picture is not cut',await E(()=>{const L=layers[0];fx('gaussian_blur',{radius:90});const t=newInstance('transform');t.values.position_x=-200;L.effects.unshift(t);return at(270,540)[3]>.05}));
// before Clip to layer: values without it draw as they did, and get the value that says so
ok('old values: Transparent ran on (not radial), the rest was cut; keys on Edges follow',await E((B,D)=>{const L=layers[0],r=[];for(const t in B)for(const edges of D){const e=fx(t,{...B[t],edges});delete e.values.clip;const a=[at(468,540),at(484,540)];fxClipOld(L);r.push(+e.values.clip,+a.every((x,i)=>near(x,[at(468,540),at(484,540)][i],1e-4)),+(a[0][3]>.002))}
  const e=fx('gaussian_blur');delete e.values.clip;L.keys={['fx.'+e.uid+'.edges']:[{f:0,v:{v:'extend'}},{f:9,v:{v:'transparent'}}]};fxClipOld(L);const k=L.keys['fx.'+e.uid+'.clip'].map(k=>[k.f,k.v.v]);L.keys=null;return [r.join(''),k]},BLUR,EDGES),['110110011110110011110110011110110110',[[0,true],[9,false]]]);
ok('old values in Nodes and on an Adjustment layer',await E(()=>{const g={id:'x',iN:0,inputs:[],nodes:[{id:'a',type:'gaussian_blur',x:0,y:0,values:{edges:'transparent'}},{id:'b',type:'lens_blur',x:0,y:0,values:{edges:'mirror'}}]};ngMigrate(g);
  const L={kind:'Adjustment',effects:[{uid:'fx1',effect:'gaussian_blur',values:{edges:'transparent'}}]};fxClipOld(L);return [...g.nodes.map(n=>n.values.clip),L.effects[0].values.clip]}),[false,true,true]);
// Nodes: the same blur, the same picture
ok('in Nodes the same picture',await E((B)=>{const r=[],P=[[468,540],[484,540],[700,300]];for(const t in B)for(const clip of [true,false]){fx(t,{...B[t],clip});const a=P.map(p=>at(...p));
  const G=ngNew('t'),n=ngNewNode(G,t,0,0);Object.assign(n.values,B[t],{clip});n.inp.in=G.nodes.find(x=>x.type==='in').id;G.nodes.find(x=>x.type==='out').inp.in=n.id;fx('effect_nodes',{graph:G.id});r.push(P.every((p,i)=>near(at(...p),a[i],.02)))}return r},BLUR),Array(8).fill(true));
// ---------- Adjustment layer ----------
await E(()=>{layers.length=0;const p=addLayer('Photo',pic,960,540,480,270);p.sx=p.sy=2;p.in=0;p.out=100;const L=addLayer('Adj',lyCanvas(1,1,null),1920,1080,0,0);L.kind='Adjustment';L.in=0;L.out=100;window.A=L;
  window.half=()=>Object.assign(A,{rot:0,sx:.5,sy:.5});window.full=()=>Object.assign(A,{sx:1.1,sy:1.1})}); // half = its left edge at x = 480
await E(()=>{const I=newInstance('exposure');I.values.exposure=-3;window.inv=(t,v,clip)=>{fx(t,{...v,clip},A);A.effects.push(I)}}); // Exposure after it shows how much of the layer counts at a place
for(const [t,v] of Object.entries(BLUR))ok(t+' on an Adjustment layer: on = sharp shape, off = soft and gone further out',await E((t,v)=>{half();A.effects=[];const P=[468,484,330,960].map(x=>[x,540]),o=P.map(p=>at(...p)),r=[];
  for(const clip of [true,false]){inv(t,v,clip);const d=P.map((p,i)=>Math.max(...at(...p).map((x,k)=>Math.abs(x-o[i][k]))));r.push([d[0]>.02,d[0]<d[1]*.95,d[2]>.002,d[3]>.1])}return r},t,v),[[false,true,false,true],[true,true,false,true]]);
ok('covers the whole comp: off = on, also at the comp edge',await E((B)=>{full();const r=[];for(const t in B){const g=clip=>{inv(t,B[t],clip);return [[2,540],[1917,3],[960,1077],[960,540]].map(p=>at(...p))},a=g(true),b=g(false);r.push(a.every((x,i)=>near(x,b[i],.004)))}return r},BLUR),[true,true,true,true]);
ok('Edges still counts at the comp edge with Clip off',await E(D=>{full();return D.map(edges=>{fx('gaussian_blur',{radius:200,edges,clip:false},A);return at(4,540)[3]>.99})},EDGES),[true,true,false]);
ok('Blur alpha off keeps the shape sharp',await E(()=>{half();A.effects=[];const o=at(468,540);inv('gaussian_blur',{radius:90,blur_alpha:false},false);return near(at(468,540),o,.0005)}));
ok('the same at every zoom, turned',await E(()=>{Object.assign(A,{rot:30,sx:.5,sy:.4});inv('gaussian_blur',{radius:150},false);const P=[[600,400],[560,300],[900,500]];view(1);const a=P.map(p=>at(...p));return [[.6,1300,500],[2.5,700,400],[4,650,380]].map(w=>{view(...w);return P.every((p,i)=>near(at(...p),a[i],.02))})}),[true,true,true]);
ok('and inside a nested comp',await E(()=>{const P=[[600,400],[560,300],[900,500]],V=[[1],[2.5,700,400]],shots=()=>V.flatMap(v=>{view(...v);return P.map(p=>at(...p))}),a=shots();selList(layers);ncPrecompose();const b=shots();return [layers.length,a.map((x,i)=>near(x,b[i],.02))]}),[1,Array(6).fill(true)]);
// ---------- the rows ----------
const grey=()=>pg.evaluate(()=>[...document.querySelectorAll('.prow')].filter(r=>r.querySelector('.plabel')?.textContent.trim()==='Edges').map(r=>!!r.querySelector(':scope>.idle')));
const show=(kind,clip)=>E((kind,clip)=>{layers.length=0;if(kind==='Adjustment'){lyNew('Adjustment')}else{const p=addLayer('Photo',pic,960,540,480,270);p.in=0;p.out=100;selOnly(p)}const L=layers[0],e=fx('gaussian_blur',{clip},L);L.view=P.selected=e.uid;panelBuild();window.__e=e},kind,clip);
await show('Photo',true);ok('Clip on: Edges counts',await grey(),[false]);
await E(()=>{__e.values.clip=false;panelRefresh()});ok('Clip off: Edges is grey',await grey(),[true]);
await show('Adjustment',false);ok('on an Adjustment layer it never is',await grey(),[false]);
ok('no errors',errs,[]);console.log(bad?bad+' FAILED':'all ok');await b.close();process.exit(bad?1:0)})();
