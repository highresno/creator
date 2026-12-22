// Masks (src/mask.js, src/maskui.js). python3 build.py --test, tests/rserve.py on 8766, then: node tests/wmask.js [folder for pictures]
(async()=>{const {pg,sl,X,Y,ok,b,errs}=await require('./_text')();
const ev=s=>pg.evaluate(s=>__ng.ev(s),s),js=async s=>JSON.parse(await ev(`JSON.stringify(${s})`)),shot=process.argv[2];let bad=0;
const ck=(n,c,v)=>{if(!c)bad++;ok(n,c,c?undefined:v)};
const pic=async n=>{if(shot)await pg.screenshot({path:`${shot}/${n}.png`,clip:{x:0,y:40,width:1500,height:860}})};
const at=(x,y)=>js(`(()=>{const r=cv.getBoundingClientRect(),o=worldAt(0,0),i=worldAt(100,100);return [(${x}-o[0])/(i[0]-o[0])*100+r.left,(${y}-o[1])/(i[1]-o[1])*100+r.top]})()`);
const drag=async(x0,y0,x1,y1)=>{const a=await at(x0,y0),c=await at(x1,y1);await pg.mouse.move(...a);await pg.mouse.down();await pg.mouse.move((a[0]+c[0])/2,(a[1]+c[1])/2,{steps:3});await pg.mouse.move(...c,{steps:3});await pg.mouse.up();await sl(150)};
// what is seen at a comp point: [r,g,b,a] 0..255, from the scene as it was painted
const see=async(...ps)=>{await ev('dirty=true');await sl(120);const [ox,oy]=await js("(()=>{const c=shown(performance.now());return [...originOf(c),c.zoom]})()");return js(`(()=>{const c=shown(performance.now()),[ox,oy]=originOf(c);gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);const r=${JSON.stringify(ps)}.map(([x,y])=>{const o=new Float32Array(4);gl.readPixels(Math.round(ox+x*c.zoom),Math.round(H-1-(oy+y*c.zoom)),1,1,gl.RGBA,gl.FLOAT,o);return Math.round(o[3]*100)});gl.bindFramebuffer(gl.FRAMEBUFFER,null);return r})()`)};
const fx=k=>`sel.effects.find(e=>e.effect==='${k}')`;
await pg.mouse.move(X(.5),Y(.5));await ev("compNew();lyNew('Solid');0");await sl(300);
// ---- drawing on a picked layer = a mask on it
await ev("ViewTools.set('ellipse')");await drag(1000,500,2000,1500);
let s=await js("{n:layers.length,m:comp.masks.map(M=>[M.name,M.effects.length,M.parent===sel.uid]),fx:sel.effects.map(e=>e.effect),act:!!mskActive()}");
ck('an ellipse on a layer = a mask and a Mask effect',s.n===1&&s.m.length===1&&s.m[0][0]==='Mask 1'&&s.m[0][2]&&s.fx.join()==='mask'&&s.act,s);
s=await see([1500,1000],[1050,550],[3000,1000]);ck('inside seen, outside gone',s[0]>99&&s[1]===0&&s[2]===0,s);await pic('m1');
await pg.keyboard.press('Control+z');await sl(150);s=await js("[comp.masks.length,sel.effects.length]");ck('one undo takes both away',s.join()==='0,0',s);
await pg.keyboard.press('Control+Shift+z');await sl(150);s=await js("[comp.masks.length,sel.effects.length]");ck('redo',s.join()==='1,1',s);
await ev("P.selected=sel.effects[0].uid;sel.pick=[P.selected];panelBuild();0");
// ---- a second shape goes into the same mask; its mode
await ev("ViewTools.set('rect')");await drag(1400,900,1600,1100);
s=await js("comp.masks.map(M=>M.effects.map(e=>e.values.sh_combine))");ck('while it is active the next shape goes into it',JSON.stringify(s)==='[["add","add"]]',s);
for(const [m,want] of [['subtract',[0,100,0]],['intersect',[100,0,0]],['exclude',[0,100,0]],['add',[100,100,0]]]){await ev(`mskActive().effects[1].values.sh_combine='${m}';0`);s=await see([1500,1000],[1200,1000],[3000,1000]);ck(m,s.every((v,i)=>Math.abs(v-want[i])<2),s)}
await ev("mskActive().effects[1].values.sh_combine='subtract';panelBuild();0");await sl(100);await pic('m2');
// ---- this user's own values
await ev(`${fx('mask')}.values.mask_invert=true`);s=await see([1500,1000],[1200,1000],[3000,1000]);ck('Invert',s.join()==='100,0,100',s);
await ev(`${fx('mask')}.values.mask_invert=false;${fx('mask')}.values.mask_op=50`);s=await see([1200,1000]);ck('Opacity',Math.abs(s[0]-50)<2,s);
await ev(`${fx('mask')}.values.mask_op=100;${fx('mask')}.values.mask_expand=60`);s=await see([950,1000],[920,1000],[1430,1000],[1500,1000]);ck('Expand reaches 60 px, also into the hole',s[0]>95&&s[1]<5&&s[2]>95&&s[3]<5,s);
await ev(`${fx('mask')}.values.mask_expand=-60`);s=await see([1050,1000],[1075,1000]);ck('and shrinks',s[0]<5&&s[1]>95,s);
await ev(`${fx('mask')}.values.mask_expand=0;${fx('mask')}.values.mask_feather=200`);s=await see([1000,1000],[930,1000],[1080,1000]);ck('Feather is soft around the edge',Math.abs(s[0]-48)<8&&s[1]>5&&s[1]<35&&s[2]>65&&s[2]<95,s);await pic('m3');
await ev(`${fx('mask')}.values.mask_feather=0`);
// ---- it follows its layer
await ev("sel.px+=500;0");s=await see([1700,1000],[1050,1000],[2300,1000]);ck('the mask follows the layer',s[0]>99&&s[1]===0&&s[2]>99,s);await ev("sel.px-=500;0");
await ev("mskParent(mskActive(),null);sel.px+=500;0");s=await see([1200,1000],[2300,1000]);ck('unlinked, it stays in the comp',s[0]>99&&s[1]===0,s);await ev("sel.px-=500;0");
// ---- shared by an effect on another layer
await ev("lyNew('Solid');sel.solid='#ff0000';lySolidPaint(sel);const e=newInstance('invert');sel.effects.push(e);e.values.mask=comp.masks[0].uid;P.selected=e.uid;sel.pick=[e.uid];panelBuild();0").catch(async()=>{});await sl(150);
s=await js("{fx:Object.keys(EFFECTS).filter(k=>/inv/.test(k)),e:sel.effects.map(e=>e.effect),users:mskUsers(comp.masks[0]).length}");ck('two users of one mask',s.users===2,s);
s=await js("(()=>{const c=shown(performance.now());return 1})()");await see([0,0]);
s=await js(`(()=>{const c=shown(performance.now()),[ox,oy]=originOf(c);gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);const r=[[1200,1000],[3000,1000]].map(([x,y])=>{const o=new Float32Array(4);gl.readPixels(Math.round(ox+x*c.zoom),Math.round(H-1-(oy+y*c.zoom)),1,1,gl.RGBA,gl.FLOAT,o);return [...o].map(v=>+v.toFixed(2))});gl.bindFramebuffer(gl.FRAMEBUFFER,null);return r})()`);
ck('the effect works only inside the mask',s[0][0]<.05&&s[0][1]>.9&&s[1][0]>.9&&s[1][1]<.05,s);await pic('m4');
// ---- keys: rows on every user
await ev("setT(0);const M=comp.masks[0];keyGroup(sel,'msk.'+M.uid+'.fx.'+M.effects[0].uid+'.sh_x',true);0").catch(async e=>{await ev("(()=>{setT(0);const M=comp.masks[0],g='fx.'+M.effects[0].uid+'.sh_x';fxKReg(g,'Position X');fxKReg('msk.'+M.uid+'.'+g,'Position X');keyGroup(sel,'msk.'+M.uid+'.'+g,true)})()")});
s=await js("[comp.masks[0].keys&&Object.keys(comp.masks[0].keys).length,layers.map(L=>tlKeyed(L).length)]");ck('one key, a row under both layers',s[0]===1&&s[1].join()==='1,1',s);
await pg.mouse.move(X(.5),950>900?850:850);await ev("selList([...layers]);tlDblOpen([...layers]);0");await sl(200);await pic('m5');
s=await js("[...document.querySelectorAll('.tl-name.sub')].map(n=>n.textContent)");ck('the rows are named after the shape',s.filter(t=>/Ellipse 1/.test(t)).length===2,s);
await pg.keyboard.press('Control+z');await sl(150);s=await js("comp.masks[0].keys");ck('undo takes the key',!s,s);
// ---- gradient and layer as sources
await ev("selOnly(layers[0]);P.selected=null;sel.pick=['transform'];sel.effects=[];layers.splice(1);0");await ev("COMMANDS.find(c=>c.id==='mask.gradient').run();0");
s=await see([200,1000],[1920,1000],[3700,1000],[1300,1000]);ck('a gradient fades from seen to gone',s[0]>98&&Math.abs(s[1]-50)<4&&s[2]<2&&s[3]>70,s);await pic('m6');
await ev("sel.effects=[];P.selected=null;lyNew('Text',L=>{L.w=10});0").catch(()=>{});
await ev("layers.splice(1);lyNew('Vector');vcAddShape(sel,'rect',()=>({sh_x:1000,sh_y:1000,sh_w:600,sh_h:600,sh_fill:'color',sh_color:'#808080'}),'x');sel.muted=true;const o=sel;selOnly(layers.find(L=>L!==o));COMMANDS.find(c=>c.id==='mask.layer').run();mskActive().effects[0].values.sh_layer=o.uid;panelBuild();0");await sl(200);
s=await see([1000,1000],[1400,1000]);ck('a hidden layer as mask: alpha',s[0]>98&&s[1]===0,s);
await ev("mskActive().effects[0].values.sh_use='luma'");s=await see([1000,1000],[1400,1000]);ck('brightness',Math.abs(s[0]-50)<4&&s[1]===0,s);await pic('m7');
// ---- unused masks
s=await js("mskFree().length");await ev("COMMANDS.find(c=>c.id==='mask.purge').run();0");const n2=await js("[mskFree().length,mskAll().length]");ck('purge leaves only the used ones',s>0&&n2[0]===0&&n2[1]===1,[s,n2]);
// ---- copies and saving
await ev("mskDraw(sel,'rect',{sh_x:500,sh_y:500});layersDuplicate();0");s=await js("[mskAll().length,mskAll().filter(M=>M.parent===sel.uid).length,sel.effects.every(e=>mskOf(e))]");ck('a copy of the layer gets a copy of its mask',s[1]>=1&&s[2],s);
await ev("projSave();0");await sl(300);const m0=await js("mskAll()");await pg.reload();await sl(2500);s=await js("mskAll()");ck('masks come back after a reload',JSON.stringify(s)===JSON.stringify(m0)&&s.length>0,[m0.length,s.length]);
await pg.mouse.move(X(.5),Y(.5));await ev("0");
ck('no errors',!errs.length,errs);await b.close();process.exit(bad?1:0)})();
