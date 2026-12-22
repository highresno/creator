// Effect Nodes: one Inputs node, and one number logic (black 0, white 1, every output into every value): a picture drives a
// blur's Radius per pixel, on/off and dropdowns read the average of what is visible, Average, numbers above 1 in a picture.
// Needs dist/ on 8766 (see README). "speed" as argument also prints what a Radius from a picture costs.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|WebGL/.test(m.text())&&!/Performance/.test(m.text()))errs.push(m.text())});
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(name,got,want)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',name,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
await require('./_media.js')(pg,'Test video');
const p=await pg.$eval('.tl-bar',b=>{const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(...p);await sl(300);
const add=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(250);await pg.keyboard.press('Enter');await sl(400)};
await add('effect nodes');await add('show effect nodes');await sl(400);
const build=async(fn,...a)=>{await E('(...a)=>{ngPath=[];ngShown=null;ngEdit("t",g=>{g.nodes=g.nodes.filter(n=>["in","out"].includes(n.type));g.inputs=[];const o=g.nodes.find(n=>n.type==="out"),i=g.nodes.find(n=>n.type==="in");o.inp={};('+fn+')(g,(t,v={},vin={},inp={})=>{const n=ngNewNode(g,t,300,0);Object.assign(n.values,v);n.vin=vin;n.inp=inp;return n},i,o)})}',...a);await sl(350)};
// display values (0..255) at points of the layer's picture
const px=(...at)=>E(at=>{const L=sel;return at.map(([x,y])=>{const a=new Uint8Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,L.fxOut.fb);gl.readPixels(Math.floor(L.fxOut.w*x),Math.floor(L.fxOut.h*y),1,1,gl.RGBA,gl.UNSIGNED_BYTE,a);return [...a]})},at);
const grey=async(v,name)=>{const [c]=await px([.5,.5]);ok(name,Math.abs(c[0]-v*255)<=2||c,true)};
const val=(t,pid)=>E((t,pid)=>{const g=ngTarget().g;return ngVal(ngTarget().e,g.nodes.find(n=>n.type===t),pid,g)},t,pid);

const flat=(v,to=v)=>`n('gradient_map',{ramp:{stops:[{p:0,c:'${v}'},{p:1,c:'${to}'}]}},{},{in:i.id})`;
if(process.argv[2]==='speed'){
  const time=()=>E(()=>{const L=sel;const one=()=>{for(const k in RT)if(k.startsWith('ng_')){RT[k].key=null}L.fxKey='';const t=performance.now();runEffects(L,.25);gl.readPixels(0,0,1,1,gl.RGBA,gl.UNSIGNED_BYTE,new Uint8Array(4));return performance.now()-t};one();return one()});
  for(const r of [60,250]){await build(`(g,n,i,o)=>{o.inp.in=n('gaussian_blur',{radius:${r}},{},{in:i.id}).id}`);const plain=await time();
    await build(`(g,n,i,o)=>{const m=n('math',{math_op:'multiply',math_b:${r}},{},{in:${flat('#000000','#FFFFFF')}.id});o.inp.in=n('gaussian_blur',{},{radius:m.id},{in:i.id}).id}`);console.log('radius',r,'number',plain.toFixed(1),'ms, picture',(await time()).toFixed(1),'ms, size',await E(()=>[sel.fxOut.w,sel.fxOut.h]))}
  await b.close();process.exit(0);
}

// ---------- what a value reads ----------
ok('on/off is on above 0.5',await E(()=>[0,.5,.51,1,-3,'#FFFFFF','#777777'].map(v=>ngConv(v,{type:'bool'}))),[false,false,true,true,false,true,false]);
ok('a dropdown reads the index, rounded and clamped',await E(()=>[-1,0,.4,.6,2,99,true].map(v=>ngConv(v,{type:'enum',options:['a','b','c']}))),['a','a','a','b','c','c','b']);
ok('1 = 100 %',await E(()=>{const m=SHELL_PARAMS.find(p=>p.id==='amount');return [.25,1,2,true].map(v=>ngConv(v,m)).concat(ngFlow(40,m))}),[25,100,100,100,.4]);
ok('everything into everything, but not into a curve',await E(()=>{const k=['image','value:number','value:bool','value:color','value:enum'];return [k.every(a=>k.every(b=>ngKindFit(a,b))),ngKindFit('image','value:curves'),ngKindFit('value:ramp','value:number')]}),[true,false,false]);

// ---------- pictures hold any number ----------
await build(`(g,n,i,o)=>{const w=${flat('#FFFFFF')},m=n('math',{math_op:'multiply',math_b:128},{},{in:w.id}),d=n('math',{math_op:'divide',math_b:256},{},{in:m.id});o.inp.in=d.id}`);await grey(.5,'white x 128 / 256 = 0.5');
await build(`(g,n,i,o)=>{const w=${flat('#FFFFFF')},m=n('map_range',{to_max:400},{},{in:w.id}),d=n('map_range',{from_max:800},{},{in:m.id});o.inp.in=d.id}`);await grey(.5,'Map Range to 400 and back');
await build(`(g,n,i,o)=>{const w=${flat('#808080')},m=n('math',{math_op:'subtract',math_b:1},{},{in:w.id}),d=n('math',{math_op:'add',math_b:.75},{},{in:m.id});o.inp.in=d.id}`);await grey(.252,'below 0 and back');

// ---------- a picture on Radius ----------
// stripes: black and white columns. The map is black on the left half and white on the right
const scene=`const st=n('map_range',{clamp:true,from_min:.5,from_max:.50001},{},{in:n('noise',{noise_scale:40,noise_detail:0}).id});
  const map=n('compare',{cmp_op:'greater_than',cmp_b:.5},{cmp_a:n('noise',{noise_scale:1.2,noise_detail:0,noise_seed:3}).id});`;
const read=()=>E(()=>{const L=sel,w=L.fxOut.w,h=L.fxOut.h,a=new Uint8Array(w*h*4);gl.bindFramebuffer(gl.FRAMEBUFFER,L.fxOut.fb);gl.readPixels(0,0,w,h,gl.RGBA,gl.UNSIGNED_BYTE,a);window.__was=window.__pics||[];return window.__pic=a,a.length});
await build(`(g,n,i,o)=>{${scene}o.inp.in=map.id}`);await read();await E(()=>{window.__map=window.__pic});
await build(`(g,n,i,o)=>{${scene}o.inp.in=st.id}`);await read();await E(()=>{window.__sharp=window.__pic});
await build(`(g,n,i,o)=>{${scene}o.inp.in=n('gaussian_blur',{radius:60},{},{in:st.id}).id}`);await read();await E(()=>{window.__soft=window.__pic});
await build(`(g,n,i,o)=>{${scene}const m=n('math',{math_op:'multiply',math_b:60},{},{in:map.id});o.inp.in=n('gaussian_blur',{},{radius:m.id},{in:st.id}).id}`);await read();
const diff=()=>E(()=>{let s=[0,0],k=[0,0];for(let i=0;i<__pic.length;i+=4){const on=__map[i]>250?1:__map[i]<5?0:-1;if(on<0)continue;k[on]++;s[on]+=Math.abs(__pic[i]-(on?__soft:__sharp)[i])}return [s[0]/k[0]<1.5,s[1]/k[1]<1.5,Math.min(...k)/__pic.length*4>.1,s[0]/k[0],s[1]/k[1]]});
let d=await diff();ok('Radius per pixel: black sharp, white x 60 = a 60 px blur '+d.slice(3).map(v=>v.toFixed(2)),d.slice(0,3),[true,true,true]);await pg.screenshot({path:'/tmp/wnodevalues.png'});
// in between: a flat map of 0.5 x 60 is a 30 px blur, also when the picture around it holds other numbers
await build(`(g,n,i,o)=>{${scene}o.inp.in=n('gaussian_blur',{radius:37},{},{in:st.id}).id}`);await read();await E(()=>{window.__soft=window.__pic});
await build(`(g,n,i,o)=>{${scene}const m=n('map_range',{to_min:80,to_max:37,clamp:false},{},{in:map.id});o.inp.in=n('gaussian_blur',{},{radius:m.id},{in:st.id}).id}`);await read();
d=await E(()=>{let s=0,k=0;for(let i=0;i<__pic.length;i+=4)if(__map[i]>250){k++;s+=Math.abs(__pic[i]-__soft[i])}return s/k});ok('a radius between two levels '+d.toFixed(2),d<2.5,true);
ok('its field shows no number',await E(()=>{const r=[...ngWorld.querySelectorAll('.ng-pic[data-pid="radius"] .nf')];return r.map(x=>getComputedStyle(x).visibility)}),['hidden']);
// the buffer grows for the largest radius in the picture
await build(`(g,n,i,o)=>{const w=${flat('#FFFFFF')},m=n('math',{math_op:'multiply',math_b:200},{},{in:w.id});o.inp.in=n('gaussian_blur',{edges:'transparent'},{radius:m.id},{in:i.id}).id}`);
const grown=await E(()=>sel.fxGrow[0]);await build(`(g,n,i,o)=>{o.inp.in=n('gaussian_blur',{edges:'transparent',radius:200},{},{in:i.id}).id}`);ok('Transparent edges grow as for the same number',grown,await E(()=>sel.fxGrow[0]));

// ---------- one for the whole picture ----------
for(const [c,on] of [['#909090',true],['#707070',false]]){await build(`(g,n,i,o)=>{const w=${flat(c)};o.inp.in=n('gaussian_blur',{radius:20,blur_alpha:!${on}},{blur_alpha:w.id},{in:i.id}).id}`);await sl(200);ok('Blur alpha from a picture of '+c,await val('gaussian_blur','blur_alpha'),on)}
await build(`(g,n,i,o)=>{const w=${flat('#FFFFFF')},m=n('math',{math_op:'multiply',math_b:2.2},{},{in:w.id});o.inp.in=n('gaussian_blur',{radius:20},{edges:m.id},{in:i.id}).id}`);ok('a dropdown from a picture',await val('gaussian_blur','edges'),await E(()=>EFFECTS.gaussian_blur.params.find(p=>p.id==='edges').options[2]));
ok('  and its field shows it',await E(()=>ngWorld.querySelector('[data-pid="edges"] .dd').textContent.trim()),await E(()=>lbl('enum.edges.'+EFFECTS.gaussian_blur.params.find(p=>p.id==='edges').options[2])));
await build(`(g,n,i,o)=>{const w=${flat('#808080')},a=n('average',{},{},{in:w.id}),m=n('math',{math_op:'multiply',math_b:.5},{math_a:a.id});o.inp.in=m.id}`);await grey(.251,'Average is a number');
ok('  of kind number',await E(()=>{const g=ngTarget().g;return ngOutKind(g,g.nodes.find(n=>n.type==='math').id)}),'value:number');
// transparent pixels do not count: a small layer picture in a grown buffer, and a mask that shows a third
await build(`(g,n,i,o)=>{const w=${flat('#C0C0C0')},bl=n('gaussian_blur',{edges:'transparent',radius:300},{},{in:i.id}),a=n('average',{},{},{in:w.id});g.nodes=g.nodes.filter(x=>x!==bl||true);const mix=n('blend',{amount:100},{},{a:bl.id,b:n('math',{math_op:'multiply',math_b:1},{math_a:a.id}).id});o.inp.in=mix.id}`);await grey(.753,'only what is visible counts');
await build(`(g,n,i,o)=>{const s=n('switch',{sw_on:true},{},{a:i.id});o.inp.in=n('math',{math_op:'add',math_b:.25},{math_a:n('average',{},{},{in:s.id}).id}).id}`);await grey(.25,'an empty picture is 0');
// colour, percent
await build(`(g,n,i,o)=>{const w=${flat('#3060C0')},c=n('color',{},{color_v:w.id});o.inp.in=c.id}`);{const [c]=await px([.5,.5]);ok('a colour takes the average colour',[48,96,192].every((v,k)=>Math.abs(c[k]-v)<3)||c,true)}
await build(`(g,n,i,o)=>{const v=n('value',{value:.25}),bl=n('blend',{},{amount:v.id},{a:n('color',{color_v:'#000000'}).id,b:n('color',{color_v:'#FFFFFF'}).id});o.inp.in=bl.id}`);ok('0.25 into Mix = 25 %',await val('blend','amount'),25);
// Noise and Map Range read their numbers from pictures too
await build(`(g,n,i,o)=>{const w=${flat('#808080')};const m=n('map_range',{},{to_max:w.id},{in:n('color',{color_v:'#FFFFFF'}).id});o.inp.in=m.id}`);await grey(.502,'Map Range: To max from a picture');
await build(`(g,n,i,o)=>{const w=${flat('#808080')};const m=n('map_range',{mr_value:1},{to_max:w.id});o.inp.in=m.id}`);await grey(.502,'  with a plain number in Value');
await build(`(g,n,i,o)=>{o.inp.in=n('noise',{noise_scale:7}).id}`);const n1=await px([.5,.5],[.2,.7],[.8,.1]);await build(`(g,n,i,o)=>{const m=n('math',{math_op:'multiply',math_b:7},{},{in:${flat('#FFFFFF')}.id});o.inp.in=n('noise',{},{noise_scale:m.id}).id}`);ok('Noise: Scale from a picture',(await px([.5,.5],[.2,.7],[.8,.1])).every((c,k)=>Math.abs(c[0]-n1[k][0])<4),true);
await build(`(g,n,i,o)=>{const w=${flat('#606060')};o.inp.in=n('value',{},{value:w.id}).id}`);await grey(.376,'Value passes a picture on');
// a new effect with nothing special about it: its number follows a picture per pixel
await E(()=>{if(!NODE_TYPES.t_gain){FX_FS.t_gain='uniform sampler2D u_t;uniform float u_g;void main(){vec4 c=texture(u_t,uv);o=vec4(toLin(toSrgb(c.rgb)*u_g),c.a);}';fxTri=null;registerEffect('t_gain',{version:1,category:'color',main:null,aliases:[],params:[fxcNum('t_g',1)],render:(inT,e,w,h,k)=>fxcRun('t_gain',{u_g:e.values.t_g},inT,e,w,h,k)})}});
await build(`(g,n,i,o)=>{const m=n('noise',{noise_scale:1.2});o.inp.in=n('t_gain',{},{t_g:m.id},{in:n('color',{color_v:'#FFFFFF'}).id}).id}`);const g1=await px([.5,.5],[.2,.7],[.8,.1]);await build(`(g,n,i,o)=>{o.inp.in=n('noise',{noise_scale:1.2}).id}`);const g2=await px([.5,.5],[.2,.7],[.8,.1]);ok('a new effect follows by itself',g1.every((c,k)=>Math.abs(c[0]-g2[k][0])<4)||[g1,g2],true);

// ---------- groups ----------
await build(`(g,n,i,o)=>{const w=${flat('#FFFFFF')};const bl=n('gaussian_blur',{radius:5},{},{in:i.id});o.inp.in=bl.id;ngSel=new Set([bl.id])}`);
await E(()=>{ngMakeGroup();const g=ngTarget().g,n=g.nodes.find(n=>n.type==='gaussian_blur');for(const id of ['radius','blur_alpha','amount'])ngExpose(g,n,nodeParams(n).find(p=>p.id===id));ngLeave()});
const group=()=>E(()=>{const e=ngTarget().e,x=ngExpanded(ngOf(e)),n=x.nodes.find(n=>n.type==='gaussian_blur');return ['radius','blur_alpha','amount'].map(p=>ngImgLink(x,n,p)?'picture':ngVal(e,n,p,x))});
ok('a group has one Inputs node of the same type',await E(()=>ngById(ngTarget().g.nodes.find(n=>n.group).group).nodes.filter(ngIsIo).map(n=>n.type)),['in']);
ok('group values as they are',await group(),[5,true,100]);
await E(()=>ngEdit('t',g=>{const n=g.nodes.find(n=>n.group),w=g.nodes.find(n=>n.type==='gradient_map'),[r,a,m]=nodeParams(n).map(p=>p.id);n.vin[r]=w.id;n.vin[m]=ngNewNode(g,'value',0,300).id}));await sl(300);
ok('a picture and a number through a group',await group(),['picture',true,50]);

// ---------- one Inputs node ----------
await build(`(g,n,i,o)=>{const b=n('gaussian_blur',{},{},{in:i.id});b.x=400;o.x=800;o.inp.in=b.id;ngExpose(g,b,nodeParams(b)[0]);ngExpose(g,b,nodeParams(b).find(p=>p.id==='blur_alpha'))}`);
const socks=()=>E(()=>ngTarget().g.nodes.filter(ngIsIo).map(n=>[...ngEl(n).querySelectorAll('.ng-sock')].map(s=>s.dataset.n).join()));
await E(()=>{const c=COMMANDS.find(c=>c.id==='nodes.add_inputs');lastPtr=[5,5];c.run()});await sl(200);
ok('Add Inputs node gives the same node again',await socks(),['out,i1,i2,+','out,i1,i2,+'].map(s=>s.replace(/i1/,'i1')));
await E(()=>ngEdit('t',g=>{const v=ngInputView(g,g.inputs[0],0,300);window.__one=v.id}));await sl(150);
ok('a single input = the same type, the rest hidden',[await E(()=>ngTarget().g.nodes.filter(ngIsIo).map(n=>n.type)),(await socks())[2]],[['in','in','in'],(await E(()=>ngTarget().g.inputs[0].id))]);
await E(()=>{ngSel=new Set([__one]);ngHideUnused()});await sl(150);ok('Ctrl+H opens it, only this copy',(await socks()).map(s=>s.split(',').length),[4,4,4]);
await E(()=>{ngSel=new Set([ngTarget().g.nodes.filter(ngIsIo)[1].id]);ngHideUnused()});await sl(150);ok('  and hides on another',(await socks()).map(s=>s?s.split(',').length:0),[4,0,4]);
await E(()=>{ngSel=new Set(ngTarget().g.nodes.filter(ngIsIo).map(n=>n.id));ngDeletePicked()});await sl(150);ok('X leaves one Inputs node',await socks(),['out,i1,i2,+']);
ok('old graphs: every Inputs is the one node',await E(()=>{const g={id:'old',iN:2,inputs:[{id:'i1',pid:'a',type:'number',p:{},def:1}],nodes:[{id:'n1',type:'in',values:{},inp:{},vin:{}},{id:'n2',type:'inputs',onlyInput:'i1',values:{},inp:{},vin:{}},{id:'n3',type:'inputs',compact:true,values:{},inp:{},vin:{}},{id:'n4',type:'gaussian_blur',values:{},inp:{in:'n1'},vin:{radius:'n2:i1'}}]};ngMigrate(g);const h={id:'grp',outputs:[],iN:0,inputs:[],nodes:[{id:'n1',type:'inputs',values:{},inp:{},vin:{}}]};ngMigrate(h);return [g.nodes.map(n=>n.type),g.nodes[3].vin.radius,h.nodes[0].type]}),[['in','in','in','gaussian_blur'],'n2:i1','in']);

// ---------- by hand: a cable from a Gradient Map to the Radius socket ----------
await build(`(g,n,i,o)=>{const m=n('gradient_map',{},{},{in:i.id}),b=n('gaussian_blur',{},{},{in:i.id});i.x=0;m.x=300;m.y=250;b.x=700;b.y=0;o.x=1100;o.inp.in=b.id}`);await E(()=>ngFrame());await sl(300);
const at=(t,k,n)=>E((t,k,n)=>{const r=ngEl(ngTarget().g.nodes.find(x=>x.type===t)).querySelector(`.ng-sock[data-k="${k}"][data-n="${n}"]`).getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]},t,k,n);
await pg.mouse.move(...await at('gradient_map','out','out'));await pg.mouse.down();await pg.mouse.move(700,700,{steps:4});await pg.mouse.move(...await at('gaussian_blur','v','radius'),{steps:6});await pg.mouse.up();await sl(400);
ok('dragged from Gradient Map to Radius',await E(()=>{const g=ngTarget().g;return ngRefNode(g,g.nodes.find(n=>n.type==='gaussian_blur').vin.radius)?.type}),'gradient_map');await pg.screenshot({path:'/tmp/wnodevalues2.png'});

ok('page errors',[...new Set(errs)].slice(0,4),[]);
console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})();
