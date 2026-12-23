// Masks together with the rest: the Pen, points' feather, Adjustment layers, pre-compose, deleting. See wmask.js
(async()=>{const {pg,sl,X,Y,ok,b,errs}=await require('./_text')();
const ev=s=>pg.evaluate(s=>__ng.ev(s),s),js=async s=>JSON.parse(await ev(`JSON.stringify(${s})`)),shot=process.argv[2];let bad=0;
const ck=(n,c,v)=>{if(!c)bad++;ok(n,c,c?undefined:v)};const pic=async n=>{if(shot)await pg.screenshot({path:`${shot}/${n}.png`,clip:{x:0,y:40,width:1500,height:860}})};
const at=(x,y)=>js(`(()=>{const r=cv.getBoundingClientRect(),o=worldAt(0,0),i=worldAt(100,100);return [(${x}-o[0])/(i[0]-o[0])*100+r.left,(${y}-o[1])/(i[1]-o[1])*100+r.top]})()`);
const click=async(x,y)=>{await pg.mouse.click(...await at(x,y));await sl(100)};
const see=async(...ps)=>{await ev('dirty=true');await sl(150);return js(`(()=>{const c=shown(performance.now()),[ox,oy]=originOf(c);gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);const r=${JSON.stringify(ps)}.map(([x,y])=>{const o=new Float32Array(4);gl.readPixels(Math.round(ox+x*c.zoom),Math.round(H-1-(oy+y*c.zoom)),1,1,gl.RGBA,gl.FLOAT,o);return [...o].map(v=>Math.round(v*100))});gl.bindFramebuffer(gl.FRAMEBUFFER,null);return r})()`)};
const al=r=>r.map(p=>p[3]);
await pg.mouse.move(X(.5),Y(.5));await ev("compNew();lyNew('Solid');0");await sl(300);
// ---- the Pen draws a mask; it cuts first when it is closed
await pg.keyboard.press('p');await click(1000,500);await click(2000,500);await click(2000,1500);
let s=al(await see([1500,900],[3000,900]));ck('an open path does not cut yet',s.join()==='100,100',s);
await click(1000,1500);await click(1000,500);s=al(await see([1500,900],[3000,900]));ck('closed, it cuts',s.join()==='100,0',s);
s=await js("[layers.length,comp.masks.length,comp.masks[0].effects[0].values.sh_path.p.length,sel.effects.length]");ck('one mask, one shape, four points',s.join()==='1,1,4,1',s);
// ---- feather on picked points only
await pg.keyboard.press('a');await click(2000,500);await pg.keyboard.down('Shift');await click(2000,1500);await pg.keyboard.up('Shift');s=await js("vcSelCount(mskActive())");ck('two points picked',s===2,s);
s=await js("[...document.querySelectorAll('#props .plabel')].map(n=>n.textContent)");ck('Point feather shows in Properties',s.includes('Point feather'),s);
await ev("(()=>{const H=mskActive(),e=H.effects[0],P=e.values.sh_path;vcEdit(H,'point feather',()=>{e.values.sh_path={c:P.c,p:P.p.map((q,i)=>i===1||i===2?[...q.slice(0,6),400]:q)}})})()");
s=al(await see([2100,1000],[2390,1000],[1990,1000],[990,1000]));ck('soft on that side, sharp on the other',s[0]>50&&s[0]<100&&s[1]<8&&s[2]>90&&s[3]===0,s);await pic('p1');
// ---- a path in time
await ev("(()=>{const M=mskActive(),e=M.effects[0];e.values.sh_path={c:true,p:e.values.sh_path.p.map(q=>[...q.slice(0,6),0])};vcKg(M,e,'sh_path');const g='msk.'+M.uid+'.fx.'+e.uid+'.sh_path';setT(0);keyGroup(sel,g,true);setT(20);e.values.sh_path={c:true,p:e.values.sh_path.p.map(q=>[q[0]+1000,...q.slice(1)])};keyGroup(sel,g,true);setT(10)})()");
s=al(await see([1300,1000],[1700,1000],[2400,1000],[2600,1000]));ck('half way between two keys',s.join()==='0,100,100,0',s);
// ---- pre-compose: the same picture
const want=await see([1300,1000],[1700,1000],[2400,1000],[2600,1000]);await ev("ncPrecompose();0");await sl(300);const got=await see([1300,1000],[1700,1000],[2400,1000],[2600,1000]);ck('pre-compose keeps the picture',JSON.stringify(al(want))===JSON.stringify(al(got)),[want,got]);
s=await js("[mskAll().length,COMPS.find(c=>c.id===sel.comp).data.fields.masks.length]");ck('and takes the mask along',s.join()==='0,1',s);
await ev("AppHistory.undo();0");await sl(300);s=await js("[mskAll().length,layers[0].kind]");ck('undo brings it back',s[0]===1&&s[1]==='Solid',s);
// ---- Adjustment layer: its mask limits the effects, not the picture below
await ev("mskAll();layers[0].effects=[];lyNew('Adjustment');sel.effects.push(newInstance('invert'));mskDraw(sel,'rect',{sh_x:1000,sh_y:1000,sh_w:600,sh_h:600});0");await sl(200);
s=await see([1000,1000],[2000,1000]);ck('inside inverted, outside untouched',s[0][0]<3&&s[0][3]===100&&s[1][0]>97&&s[1][3]===100,s);await pic('p2');
await ev("sel.blend='multiply';0");s=await see([2000,1000]);ck('also in a blend mode',s[0][0]>97,s);
// ---- the layer it hangs on is deleted: a shared mask stays where it is
await ev("(()=>{const A=sel,M=mskActive(),B=layers[0],e=newInstance('mask');e.values.mask=M.uid;B.effects=[e];A.blend='normal';A.px+=300;selOnly(A);layersDelete()})()");s=al(await see([1300,1000],[1000,1000],[2000,1000]));
ck('mask stays when its parent goes',s[0]===100&&s[2]===0&&(await js("mskAll().find(M=>mskUsers(M).length).parent"))===null,s);
await ev("AppHistory.undo();0");await sl(200);ck('undo ties it again',!!(await js("mskAll().find(M=>mskUsers(M).length).parent")));
// ---- moving the shape in the viewer with V
await ev("(()=>{const L=layers.find(L=>L.kind==='Adjustment');selOnly(L);const e=L.effects.find(e=>e.effect==='mask');P.selected=e.uid;L.pick=[e.uid];panelBuild();ViewTools.set('select')})()");
{const x0=await js("mskActive().effects[0].values.sh_x"),a=await at(1300,1000),c=await at(1500,1100);await pg.mouse.move(...a);await pg.mouse.down();await pg.mouse.move((a[0]+c[0])/2,(a[1]+c[1])/2,{steps:3});await pg.mouse.move(...c,{steps:3});await pg.mouse.up();await sl(150);s=await js("[mskActive().effects[0].values.sh_x,layers.find(L=>L.kind==='Adjustment').px]");ck('V moves the shape of the mask, not the layer',Math.abs(s[0]-x0-200)<8,[x0,s])}
ck('no errors',!errs.length,errs);await b.close();process.exit(bad?1:0)})();
