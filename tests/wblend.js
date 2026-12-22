// Blend modes: the same result on a layer, an effect and the Blend node, against the formulas, also half see-through. Needs dist/ on 8766.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1300,height:800}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|INVALID_|shader/i.test(m.text()))errs.push(m.text())});
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(n,got,want=true)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',n,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(800);
await require('./_media.js')(pg,'Test video');await sl(200);
const A=[200,90,40],B=[70,130,220]; // bottom, top
await E((A,B)=>{const fill=c=>{const v=document.createElement('canvas');v.width=v.height=64;const x=v.getContext('2d');x.fillStyle=`rgb(${c})`;x.fillRect(0,0,64,64);return v};
  layers.length=0;for(const c of [A,B]){const L=addLayer('c',fill(c),64,64,comp.w/2-32,comp.h/2-32);L.sx=L.sy=20;L.in=0;L.out=100}sel=layers[1];T=0;evalAll();
  // a pixel of a target as straight linear light + alpha
  window.pix=(fb,x,y)=>{const a=new Float32Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,fb);gl.readPixels(x,y,1,1,gl.RGBA,gl.FLOAT,a);return [a[0]/(a[3]||1),a[1]/(a[3]||1),a[2]/(a[3]||1),a[3]]};
  window.frame=()=>{dirty=true;paint(performance.now())};
  window.onLayer=(mode,op)=>{layers[1].blend=mode;layers[1].op=op;layers[1].effects=[];frame();return pix(SCENE.fb,SCENE.w>>1,SCENE.h>>1)};
  const hex=c=>'#'+c.map(v=>v.toString(16).padStart(2,'0')).join('');
  window.__g=ngNew('t');const g=__g,n=(t,v,inp={})=>{const x=ngNewNode(g,t,0,0);Object.assign(x.values,v);x.inp=inp;return x};
  const a=n('color',{color_v:hex(A)}),b=n('set_alpha',{},{in:n('color',{color_v:hex(B)}).id});window.__a=b;window.__bl=n('blend',{},{a:a.id,b:b.id});g.nodes.find(x=>x.type==='out').inp.in=__bl.id;window.__e=newInstance('effect_nodes');__e.values.graph=g.id;
  window.onNode=(mode,op)=>{__bl.values.blend=mode;__a.values.sa_alpha=op;const L=layers[1];L.effects=[__e];L.fxKey='';runEffects(L,1);return pix(L.fxOut.fb,L.fxOut.w>>1,L.fxOut.h>>1)}},A,B);
// the formulas once more, by hand
const lin=c=>c<=.04045?c/12.92:((c+.055)/1.055)**2.4,srgb=c=>c<=.0031308?c*12.92:1.055*c**(1/2.4)-.055,cl=x=>Math.min(1,Math.max(0,x));
const a=A.map(v=>v/255),t=B.map(v=>v/255),la=a.map(lin),lb=t.map(lin),lum=c=>c[0]*.2126+c[1]*.7152+c[2]*.0722,sat=c=>Math.max(...c)-Math.min(...c);
const L1=f=>la.map((x,i)=>f(x,lb[i])),D=f=>a.map((x,i)=>lin(cl(f(x,t[i])))),burn=(x,y)=>x>=1?1:1-Math.min(1,(1-x)/y),dodge=(x,y)=>x<=0?0:Math.min(1,x/(1-y)),hard=(x,y)=>y<.5?2*x*y:1-2*(1-x)*(1-y);
const setlum=(c,l)=>{c=c.map(x=>x+l-lum(c));const n=Math.min(...c),x=Math.max(...c);if(n<0)c=c.map(v=>l+(v-l)*l/(l-n));if(x>1)c=c.map(v=>l+(v-l)*(1-l)/(x-l));return c.map(v=>lin(cl(v)))},setsat=(c,s)=>{const n=Math.min(...c),d=sat(c);return c.map(x=>(x-n)*s/d)};
const W={normal:lb,darken:L1(Math.min),multiply:L1((x,y)=>x*y),color_burn:D(burn),linear_burn:D((x,y)=>x+y-1),darker_color:lum(la)<lum(lb)?la:lb,add:L1((x,y)=>x+y),lighten:L1(Math.max),screen:L1((x,y)=>x+y-x*y),color_dodge:D(dodge),lighter_color:lum(la)>lum(lb)?la:lb,
  overlay:D((x,y)=>hard(y,x)),soft_light:D((x,y)=>y<.5?2*x*y+x*x*(1-2*y):Math.sqrt(x)*(2*y-1)+2*x*(1-y)),hard_light:D(hard),linear_light:D((x,y)=>x+2*y-1),vivid_light:D((x,y)=>y<.5?burn(x,2*y):dodge(x,2*y-1)),pin_light:D((x,y)=>y<.5?Math.min(x,2*y):Math.max(x,2*y-1)),hard_mix:D((x,y)=>x+y>=1?1:0),
  difference:L1((x,y)=>Math.abs(x-y)),exclusion:L1((x,y)=>x+y-2*x*y),subtract:L1((x,y)=>Math.max(0,x-y)),divide:L1((x,y)=>x/y),hue:setlum(setsat(t,sat(a)),lum(a)),saturation:setlum(setsat(a,sat(t)),lum(a)),color:setlum(t,lum(a)),luminosity:setlum(a,lum(t))};
ok('every mode is in this test',await E(()=>BLEND_IDS),Object.keys(W));
const near=(p,q)=>p.every((v,i)=>Math.abs(v-q[i])<=.004+.012*Math.abs(q[i]));
for(const [m,w] of Object.entries(W)){const half=w.map((v,i)=>v*.5+la[i]*.5),r=await E(m=>[onLayer(m,1),onNode(m,1),onLayer(m,.5),onNode(m,.5)],m);
  ok(m,[0,1,2,3].map(i=>near(r[i],[...(i>1?half:w),1])||r[i].map(v=>+v.toFixed(3))),[true,true,true,true])}
// where nothing lies below, a mode shows the layer as it is
ok('over nothing',await E(()=>{layers[0].op=0;const o=['multiply','overlay','difference','color'].map(m=>onLayer(m,1));layers[0].op=1;return o}).then(o=>o.map(p=>near(p,[...lb,1]))),[true,true,true,true]);
// an effect's own Blend mode: Invert laid over the layer it came from
{const p=await E(()=>{const e=newInstance('invert');e.values.blend='difference';const L=layers[1];L.effects=[e];L.fxKey='';runEffects(L,1);return pix(L.fxOut.fb,3,3)});ok('an effect',near(p,[...t.map((x,i)=>Math.abs(lb[i]-lin(1-x))),1]))}
// an adjustment layer with a mode: the comp mixed with itself
{const p=await E(()=>{const L=layers[1];L.kind='Adjustment';L.blend='multiply';L.op=1;const e=newInstance('invert');e.values.amount=0;L.effects=[e];frame();const o=pix(SCENE.fb,SCENE.w>>1,SCENE.h>>1);L.kind='Image';return o});ok('an adjustment layer',near(p,[...la.map(x=>x*x),1])||p)}
// the menu: the same list with lines, on the layer
await E(()=>{layers[1].effects=[];layers[1].blend='normal';selList([layers[1]]);panelBuild();dirty=true});await sl(300);
await pg.click('#props .prow .dd');await sl(250);ok('one list in the menu, with lines',await E(()=>[document.querySelectorAll('.menu .mi').length,document.querySelectorAll('.menu .msep').length]),[26,5]);await pg.screenshot({path:'/tmp/wblend.png'});
ok('no errors',errs,[]);console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})();
