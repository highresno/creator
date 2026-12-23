// Every effect: Mix 0 and neutral values change nothing, a value does, the node gives the same picture as the effect on a layer.
// Then pictures on values (Displace Map), Set Alpha, alpha in Separate / Combine Color, Grain over time. Needs dist/ on 8766.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const pg=await b.newPage({viewport:{width:1500,height:1000}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|WebGL/.test(m.text())&&!/Performance/.test(m.text()))errs.push(m.text())});
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(name,got,want=true)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',name,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(800);
await require('./_media.js')(pg,'Test video');await sl(300);
await E(()=>{sel=layers[0];if(sel.video)sel.video.pause();
  // the picture of the selected layer with these effects, as numbers. Small: quick, and sizes in px must follow
  window.pic=list=>{sel.effects=list;sel.fxKey='';runEffects(sel,.2);const t=sel.fxOut;if(!t)return null;gl.bindFramebuffer(gl.FRAMEBUFFER,t.fb);const a=new Uint8Array(t.w*t.h*4);fxRead(0,0,t.w,t.h,a);return {w:t.w,h:t.h,a}};
  window.inst=(id,v={})=>{const e=newInstance(id);Object.assign(e.values,v);return e};
  // how different two pictures are: [largest difference, share of the values that differ by more than 3]
  window.diff=(p,q)=>{if(p.w!==q.w||p.h!==q.h)return ['size',p.w,p.h,q.w,q.h];let m=0,n=0;for(let i=0;i<p.a.length;i++){const d=Math.abs(p.a[i]-q.a[i]);if(d>m)m=d;if(d>3)n++}return [m,n/p.a.length]};
  window.graph=fn=>{const g=ngNew('t'),i=g.nodes[0],o=g.nodes[1];o.inp={};fn(g,(t,v={},vin={},inp={})=>{const n=ngNewNode(g,t,300,0);Object.assign(n.values,v);n.vin=vin;n.inp=inp;return n},i,o);const e=newInstance('effect_nodes');e.values.graph=g.id;return e};
  window.plain=pic([inst('gaussian_blur',{radius:0})])});
// neutral = the values that must change nothing ({} = the defaults), then values that must change the picture
const T={hue_saturation:[{},{hue:90}],exposure:[{},{exposure:1}],brightness_contrast:[{},{contrast:50}],color_balance:[{},null],white_balance:[{},null],invert:[null,{}],posterize:[null,{}],
  directional_blur:[null,{}],radial_blur:[null,{}],lens_blur:[null,{}],glow:[null,{}],sharpen:[null,{}],chroma_key:[null,null],luma_key:[null,{}],spill_suppressor:[null,null],shrink_grow_matte:[null,null],
  displace:[null,{}],corner_pin:[{},null],lens_distortion:[null,null],mirror_tile:[null,null],pixelate:[null,{}],crop:[{},null],gradient:[null,{}],shape:[null,{}],checker:[null,{}],voronoi:[null,{}],grain:[null,{}],gaussian_blur:[null,{}],curves:[{},{curves:{master:[[0,0],[.5,.8],[1,1]],r:[[0,0],[1,1]],g:[[0,0],[1,1]],b:[[0,0],[1,1]]}}],gradient_map:[null,{}]};
const ids=await E(()=>Object.keys(EFFECTS).filter(k=>RENDERERS[k]&&!EFFECTS[k].ownShell&&!EFFECTS[k].noShell&&!/^text/.test(k))); // noShell: no Mix (Transform: wfxtransform.js)
ok('every effect has a line in this test',ids.filter(k=>!T[k]&&k!=='map_range'),[]);
for(const id of ids.filter(k=>!process.argv[2]||process.argv[2]===k)){const [neutral,changed]=T[id]||[];
  const r=await E((id,neutral,changed)=>{const out={};const close=d=>d[0]!=='size'&&d[1]<.002&&d[0]<40;
    const off=pic([inst('gaussian_blur',{radius:0}),inst(id,{amount:0})]);out.off=close(diff(off,plain))||diff(off,plain);
    if(neutral)out.neutral=(d=>close(d)||d)(diff(pic([inst('gaussian_blur',{radius:0}),inst(id,neutral)]),plain));
    // one value at a time, until one shows
    const base=pic([inst(id)]);let hit=changed?(d=>d[0]==='size'||d[0]>8)(diff(base.w===plain.w?pic([inst(id,changed)]):base,plain)):false;
    if(!hit)for(const p of paramsOf(id)){if(['amount','blend'].includes(p.id))continue;const v=p.type==='number'?Math.min(p.hardMax??1,(p.default||0)+(p.unit==='px'?200:p.unit==='%'?40:p.unit==='°'?40:.5)):p.type==='bool'?!p.default:p.type==='enum'?p.options.find(o=>o!==p.default):p.type==='color'?'#884422':null;
      if(v===null)continue;const q=pic([inst(id,{[p.id]:v})]),d=diff(q,base);if(d[0]==='size'||d[0]>8){hit=true;break}}
    out.changes=hit;
    const v=changed||{},a=pic([inst(id,v)]),n=pic([graph((g,add,i,o)=>{o.inp.in=add(id,v,{},NODE_TYPES[id].gen?{}:{in:i.id}).id})]);out.node=close(diff(a,n))||diff(a,n);out.gl=gl.getError();return out},id,neutral||null,changed||null);
  ok(id,r,{off:true,...(neutral?{neutral:true}:{}),changes:true,node:true,gl:0})}

// a picture on a value, per pixel
ok('Displace: the picture on Map moves the pixels',await E(()=>{const at=m=>pic([graph((g,add,i,o)=>{const n=add('displace',{},{disp_map:add(m,m==='value'?{value:.5}:{}).id},{in:i.id});o.inp.in=n.id})]);const x=at('value'),mid=p=>{const o=((p.h>>1)*p.w+(p.w>>1))*4;return p.a.slice(o,o+3).join()};return [diff(at('noise'),x)[1]>.1,mid(x)===mid(plain)]}),[true,true]);
ok('Exposure from a gradient, per pixel',await E(()=>{const p=pic([graph((g,add,i,o)=>{o.inp.in=add('exposure',{},{exposure:add('gradient',{}).id},{in:add('color',{color_v:'#808080'}).id}).id})]);const at=x=>p.a[(Math.floor(p.h/2)*p.w+Math.floor(p.w*x))*4];return [Math.abs(at(.02)-128)<4||at(.02),Math.abs(at(.98)-175)<6||at(.98)]}),[true,true]);
// alpha
const alpha=(fn)=>E('()=>{const p=pic([graph('+fn+')]);const at=x=>[...p.a.slice((Math.floor(p.h/2)*p.w+Math.floor(p.w*x))*4,(Math.floor(p.h/2)*p.w+Math.floor(p.w*x))*4+4)];return [at(.02),at(.5),at(.98)].map(c=>[c[0]>0?1:0,Math.round(c[3]/16)])}');
const R="{in:add('color',{color_v:'#FF0000'}).id}";
ok('Set Alpha from a shape',await alpha(`(g,add,i,o)=>{o.inp.in=add('set_alpha',{},{sa_alpha:add('shape',{}).id},${R}).id}`),[[0,0],[1,16],[0,0]]);
ok('Set Alpha inverted',await alpha(`(g,add,i,o)=>{o.inp.in=add('set_alpha',{sa_invert:true},{sa_alpha:add('shape',{}).id},${R}).id}`),[[1,16],[0,0],[1,16]]);
ok('Set Alpha from a number',await alpha(`(g,add,i,o)=>{o.inp.in=add('set_alpha',{sa_alpha:.5},{},${R}).id}`),[[1,8],[1,8],[1,8]]);
ok('Separate Color > Alpha, into Combine Color > Alpha',await alpha(`(g,add,i,o)=>{const s=add('separate_color',{},{},{in:add('shape',{}).id});o.inp.in=add('combine_color',{cc_r:1},{cc_a:s.id+':a'}).id}`),[[0,0],[1,16],[0,0]]);
// time
ok('Grain is new on every frame, and stands still without Animate',await E(()=>{const was=T,at=(t,v)=>{T=t;return pic([inst('grain',v)])};const a=diff(at(1,{}),at(2,{}))[0]>3,b=diff(at(1,{grain_anim:false}),at(2,{grain_anim:false}))[0];
  const g=graph((g,add,i,o)=>{o.inp.in=add('grain',{},{},{in:i.id}).id}),c=(T=1,pic([g])),d=(T=2,pic([g]));T=was;return [a,b,diff(c,d)[0]>3]}),[true,0,true]);
ok('no errors',errs,[]);console.log(bad?bad+' FAILED':'all ok');await b.close();process.exit(bad?1:0)})();
