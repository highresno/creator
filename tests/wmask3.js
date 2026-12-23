// Painting straight into a mask (src/maskui.js, src/mask.js). python3 build.py --test, tests/rserve.py on 8766, then: node tests/wmask3.js [folder for pictures]
(async()=>{const {pg,sl,X,Y,ok,b,errs}=await require('./_text')();
const ev=s=>pg.evaluate(s=>__ng.ev(s),s),js=async s=>JSON.parse(await ev(`JSON.stringify(${s})`)),shot=process.argv[2];let bad=0;
const ck=(n,c,v)=>{if(!c)bad++;ok(n,c,c?undefined:v)};
const pic=async n=>{if(shot)await pg.screenshot({path:`${shot}/${n}.png`,clip:{x:0,y:40,width:1500,height:860}})};
const at=(x,y)=>js(`(()=>{const r=cv.getBoundingClientRect(),o=worldAt(0,0),i=worldAt(100,100);return [(${x}-o[0])/(i[0]-o[0])*100+r.left,(${y}-o[1])/(i[1]-o[1])*100+r.top]})()`);
const down=async(x0,y0,x1,y1)=>{const a=await at(x0,y0),c=await at(x1,y1);await pg.mouse.move(...a);await pg.mouse.down();await pg.mouse.move(...c,{steps:8});await sl(80)};
const paint=async(...p)=>{await down(...p);await pg.mouse.up();await sl(150)};
// how bright (0..100) the comp is at some points, in the scene as it was painted
const see=async(...ps)=>{await ev('dirty=true');await sl(120);return js(`(()=>{const c=shown(performance.now()),[ox,oy]=originOf(c);gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);const o=${JSON.stringify(ps)}.map(([x,y])=>{const p=new Float32Array(4);gl.readPixels(Math.round(ox+x*c.zoom),Math.round(H-1-(oy+y*c.zoom)),1,1,gl.RGBA,gl.FLOAT,p);return Math.round(p[0]*100)});gl.bindFramebuffer(gl.FRAMEBUFFER,null);return o})()`)};
await pg.mouse.move(X(.5),Y(.5));await ev("compNew();lyNew('Solid');pdSet.brush={size:300,hard:100,op:100,flow:100,smooth:0};pdSet.eraser={size:200,hard:100,op:100,flow:100,smooth:0};0");await sl(300);
// ---- the command, then painting
await ev("COMMANDS.find(c=>c.id==='mask.brush').run();0");let s=await js("[ViewTools.cur,comp.masks.length,comp.masks[0].effects.length]");ck('Brush mask: an empty mask and the Brush',s.join()==='brush,1,0',s);
s=await see([1500,1000]);ck('an empty mask hides nothing',s[0]>98,s);
await down(1000,1000,2000,1000);s=await see([1500,1000],[1500,1300]);ck('it shows while you paint',s[0]>98&&s[1]===0,s);await pg.mouse.up();await sl(150);
s=await see([1500,1000],[1500,1130],[1500,1170],[1140,1100]);ck('one stroke: seen where it was painted',s[0]>98&&s[1]>98&&s[2]===0,s);await pic('mb1');
s=await js("[layers.length,comp.masks[0].effects.map(e=>[e.name,e.values.sh_ids.length]),vcPicked(comp.masks[0]).length]");ck('no paint layer, one brush in the mask',s[0]===1&&JSON.stringify(s[1])==='[["Brush 1",1]]'&&s[2]===1,s);
await paint(1500,600,1500,900);s=await js("comp.masks[0].effects.map(e=>e.values.sh_ids.length)");ck('the next stroke goes in the same brush',s.join()==='2',s);
await ev("ViewTools.set('eraser')");await down(1300,1000,1300,1001);s=await see([1300,1000],[1500,1000]);ck('the eraser shows while you erase',s[0]===0&&s[1]>98,s);await pg.mouse.up();await sl(150);
s=await see([1300,1000],[1500,1000]);ck('erased',s[0]===0&&s[1]>98,s);
await pg.keyboard.press('Control+z');await sl(150);s=await see([1300,1000]);ck('one undo per stroke',s[0]>98,s);
await pg.keyboard.press('Control+Shift+z');await sl(150);s=await see([1300,1000]);ck('redo',s[0]===0,s);
// ---- how much is painted, move, scale
await ev("comp.masks[0].effects[0].values.sh_t1=20;0");s=await see([1000,1000],[1900,1000],[1500,700]);ck('Trim end draws it in',s[0]>98&&s[1]===0&&s[2]===0,s);await ev("comp.masks[0].effects[0].values.sh_t1=100;0");
await ev("comp.masks[0].effects[0].values.sh_y+=600;0");s=await see([1800,1000],[1800,1600]);ck('it moves as a whole',s[0]===0&&s[1]>98,s);
await ev("comp.masks[0].effects[0].values.sh_y-=600;comp.masks[0].effects[0].values.sh_sx=200;0");await ev("ViewTools.set('brush')");await paint(2600,400,2700,400);s=await see([2650,400],[2650,520],[2650,570]);ck('a stroke in a scaled brush lands under the pointer',s[0]>98,s);
// ---- eraser and brush over drawn shapes
await ev("P.selected=null;sel.effects=[];mskDraw(sel,'rect',{sh_x:1500,sh_y:1000,sh_w:1000,sh_h:1000});ViewTools.set('eraser');0");await paint(1500,1000,1501,1000);
s=await see([1500,1000],[1200,1000],[2500,1000]);ck('the eraser cuts a drawn shape',s[0]===0&&s[1]>98&&s[2]===0,s);
await ev("ViewTools.set('brush')");await paint(2400,1000,2600,1000);s=await see([1500,1000],[1200,1000],[2500,1000]);ck('the brush adds beside it',s[0]===0&&s[1]>98&&s[2]>98,s);await pic('mb2');
s=await js("mskActive().effects.map(e=>[e.name,e.values.sh_ids.length])");ck('both in one brush',JSON.stringify(s)==='[["Rectangle 1",0],["Brush 1",2]]',s);
await ev("mskActive().effects[1].values.sh_combine='subtract';0");s=await see([2500,1000],[1200,1000]);ck('mode Subtract',s[0]===0&&s[1]>98,s);await ev("mskActive().effects[1].values.sh_combine='add';0");
// the same over a layer as source (the other way to put sources together)
await ev("const o=sel;lyNew('Solid');sel.muted=true;sel.sx=.5;sel.sy=.5;const n=sel;selOnly(o);P.selected=o.effects[0].uid;const M=mskActive(),l=vcMakeShape(M,'layer',{sh_layer:n.uid});M.effects=[l,...M.effects.slice(1)];0");
s=await see([1500,1000],[1200,1000],[2500,1000],[200,200]);ck('the eraser cuts a layer source too',s[0]===0&&s[1]>98&&s[2]>98&&s[3]===0,s);
// ---- picked Mask effect without a mask; eraser with nothing
await ev("const e=newInstance('mask');sel.effects=[e];P.selected=e.uid;sel.pick=[e.uid];panelBuild();ViewTools.set('eraser');0");let n0=await js("mskAll().length");await paint(1000,1000,1100,1000);s=await js("mskAll().length");ck('nothing to erase',s===n0,s);
await ev("ViewTools.set('brush')");await paint(1000,1000,1400,1000);s=await see([1200,1000],[2500,1000]);ck('painting fills an empty Mask effect',s[0]>98&&s[1]===0&&await js("layers.length===2&&!!mskActive()"),s);
// ---- layer that is turned and scaled
await ev("sel.sx=.5;sel.sy=.5;sel.rot=30;0");await paint(1920,1080,2100,1080);s=await see([2000,1080],[2000,1200],[2000,1270]);ck('on a turned, scaled layer: right place and size',s[0]>98&&s[1]>98&&s[2]===0,s);await pic('mb3');
await ev("ViewTools.set('select');0");s=await js("(()=>{const M=mskActive(),e=M.effects[0],q=lyApply(vcSM(M,e),0,0);return [vcShapeAt(M,...worldToLocal(M,2000,1080),5)?.uid===e.uid]})()");ck('Selection hits the paint',s[0],s);
// ---- saved
await ev("projSave();0");await sl(400);const seen=await see([2000,1080],[2000,1270]);await pg.reload();await sl(2500);await pg.mouse.move(X(.5),Y(.5));s=await see([2000,1080],[2000,1270]);ck('the paint is back after a reload',s.join()===seen.join()&&s[0]>98,[seen,s]);
ck('no errors',!errs.length,errs);await b.close();process.exit(bad?1:0)})();
