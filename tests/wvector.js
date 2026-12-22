// Vector layer, shape tools, paths (src/vec*.js). python3 build.py --test, tests/rserve.py on 8766, then: node tests/wvector.js
(async()=>{const {pg,sl,X,Y,ok,done,b,errs}=await require('./_text')();
const ev=s=>pg.evaluate(s=>__ng.ev(s),s),js=async s=>JSON.parse(await ev(`JSON.stringify(${s})`));
const shot=process.argv[2]; // a folder: pictures of each step
const pic=async n=>{if(shot)await pg.screenshot({path:`${shot}/${n}.png`,clip:{x:0,y:40,width:1500,height:585}})};
const at=async(x,y)=>{const [a,c]=await js(`(()=>{const r=cv.getBoundingClientRect(),o=worldAt(0,0),i=worldAt(100,100);return [(${x}-o[0])/(i[0]-o[0])*100+r.left,(${y}-o[1])/(i[1]-o[1])*100+r.top]})()`);return [a,c]};
const drag=async(x0,y0,x1,y1,o={})=>{const a=await at(x0,y0),c=await at(x1,y1);await pg.mouse.move(...a);for(const k of o.keys||[])await pg.keyboard.down(k);await pg.mouse.down();await pg.mouse.move((a[0]+c[0])/2,(a[1]+c[1])/2,{steps:3});await pg.mouse.move(...c,{steps:3});await pg.mouse.up();for(const k of o.keys||[])await pg.keyboard.up(k);await sl(120)};
const click=async(x,y,o)=>{await pg.mouse.click(...await at(x,y),o);await sl(120)};
const near=(a,b,t=8)=>Math.abs(a-b)<=t;
await pg.mouse.move(X(.5),Y(.5));await ev('compNew()');await sl(200);
// ---- shapes with the tools
await ev("ViewTools.set('rect')");await drag(400,400,1400,1000);
let s=await js("{k:layers[0].kind,n:layers[0].effects[0].name,v:layers[0].effects[0].values,t:ViewTools.cur}");
ok('rectangle on nothing = a new Vector layer',s.k==='Vector'&&s.n==='Rectangle 1'&&near(s.v.sh_w,1000)&&near(s.v.sh_h,600)&&near(s.v.sh_x,900)&&near(s.v.sh_y,700));
ok('the tool stays',s.t==='rect',s.t);
await ev("ViewTools.set('ellipse')");await drag(1600,400,2200,700,{keys:['Shift']});
s=await js("{n:layers.length,s:vcShapes(layers[0]).map(e=>[e.name,e.values.sh_w,e.values.sh_h]),p:vcPicked(layers[0]).length}");
ok('Shift = a circle, on the same layer',s.n===1&&s.s.length===2&&near(s.s[1][1],s.s[1][2],1)&&s.p===1,s);
await ev("ViewTools.set('star')");await drag(2500,300,3100,900);await ev("ViewTools.set('polygon')");await drag(2500,1200,3100,1800);
ok('star and polygon',(await js("vcShapes(sel).length"))===4);await pic('shapes');
// ---- V moves whole shapes
await ev("ViewTools.set('select')");await drag(900,700,1100,800);
s=await js("{x:vcShapes(sel)[0].values.sh_x,y:vcShapes(sel)[0].values.sh_y,p:vcPicked(sel),px:sel.px,ax:sel.ax,u:AppHistory.done.at(-1).label}");
ok('V moves the shape, not the layer',near(s.x,1100)&&near(s.y,800)&&s.px===s.ax&&s.p.length===1,s);
await pg.keyboard.press('Control+z');await sl(150);ok('one undo puts it back',near(await ev("vcShapes(sel)[0].values.sh_x"),900));
await click(3700,2000);ok('beside the shapes = nothing selected',await ev('!sel'));
await click(900,700);ok('first click picks the layer',(await js("[!!sel,vcPicked(sel).length]")).join()==='true,0');
await click(900,700);ok('next click picks the shape',(await ev("vcPicked(sel).length"))===1);
await pg.keyboard.down('Shift');await click(2800,600);await pg.keyboard.up('Shift');
ok('Shift picks several',(await ev("vcPicked(sel).length"))>=2,await js("vcPicked(sel)"));
// ---- X deletes the picked shape, not the layer
await click(2800,1500);await click(2800,1500);s=await ev("vcShapes(sel).length");await pg.keyboard.press('x');await sl(150);
ok('X deletes the shape',(await js("[layers.length,vcShapes(sel).length]")).join()===`1,${s-1}`,s);
// ---- Pen
await ev('selOnly(null)');await pg.keyboard.press('p');await sl(80);ok('P = Pen',(await ev("ViewTools.cur"))==='pen');
await click(400,1300);await click(1000,1300);await drag(1000,1900,700,2000);await click(400,1900);await click(400,1300);
s=await js("{n:layers.length,k:sel.kind,p:vcShapes(sel)[0].values.sh_path}");
ok('Pen: 4 points, closed, one with handles',s.n===2&&s.p.c===true&&s.p.p.length===4&&s.p.p[2].slice(2,6).some(v=>v),s);await pic('pen');
// ---- A picks points
await pg.keyboard.press('a');await sl(80);ok('A = Direct selection',(await ev("ViewTools.cur"))==='direct');
const p0=await js("(()=>{const e=vcShapes(sel)[0],p=e.values.sh_path.p[1];return [p[0]+e.values.sh_x,p[1]+e.values.sh_y]})()");
await drag(...p0,p0[0]+300,p0[1]-100);const p1=await js("(()=>{const e=vcShapes(sel)[0],p=e.values.sh_path.p[1];return [p[0]+e.values.sh_x,p[1]+e.values.sh_y]})()");
ok('A drags one point',near(p1[0],p0[0]+300)&&near(p1[1],p0[1]-100),[p0,p1]);
// ---- the whole path has one key; a new point goes into every key
await ev("setT(0);P.selected=vcShapes(sel)[0].uid;0");await ev("keyGroup(sel,'fx.'+vcShapes(sel)[0].uid+'.sh_path',true);setT(20);0");await sl(100);
await drag(...p1,p1[0]+200,p1[1]-200);
await pg.keyboard.press('i');await sl(200);s=await js("Object.entries(sel.keys).map(([g,k])=>[g,k.length])");
const mid=await js("(()=>{setT(10);const p=vcShapes(sel)[0].values.sh_path.p[1];setT(0);const a=vcShapes(sel)[0].values.sh_path.p[1];setT(20);const b=vcShapes(sel)[0].values.sh_path.p[1];return [a[0],p[0],b[0]]})()");
ok('path moves between two keys',mid[0]<mid[1]&&mid[1]<mid[2],[s,mid]);
await ev("setT(20);ViewTools.set('pen');0");const e1=await js("(()=>{const e=vcShapes(sel)[0],p=e.values.sh_path.p;return [(p[0][0]+p[3][0])/2+e.values.sh_x,(p[0][1]+p[3][1])/2+e.values.sh_y]})()");
await click(...e1);const cnt=await js("(()=>{const r=[];for(const t of [0,10,20]){setT(t);r.push(vcShapes(sel)[0].values.sh_path.p.length)}return r})()");
ok('Pen on the line = a new point in every key',cnt.join()==='5,5,5',cnt);await pic('point');
// ---- trim, repeat, offset, to path from the command list
await ev("setT(0);ViewTools.set('select');selOnly(null);0");await click(900,700);await click(900,700);
for(const c of ['shape.trim','shape.repeat','shape.offset'])await ev(`COMMANDS.find(x=>x.id==='${c}').run();0`).catch(e=>ok(c,false,String(e).slice(0,200)));
await sl(200);s=await js("(()=>{const e=vcShapes(sel).find(e=>vcPicked(sel).includes(e.uid));return e.values})()");
ok('Trim path, Repeater and Offset path are on',s.sh_mods.join()==='trim,repeat,offset',s.sh_mods);await pic('mods');
ok('no errors',!errs.length,errs);await b.close();process.exit(0)})();
