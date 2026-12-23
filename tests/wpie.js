// the tool pie on Q (src/toolpie.js), the one pointer with its tool box, the slip tool and the ruler on a clip.
// Usage: node wpie.js (build with build.py --test, dist/ on port 8766). SHOT=folder saves pictures
(async()=>{const {pg,sl,X,Y,ok,done}=await require('./_text')();const ev=s=>pg.evaluate(s=>__ng.ev(s),s),shot=n=>process.env.SHOT&&pg.screenshot({path:process.env.SHOT+'/'+n+'.png'});
  await ev("compNew();lyNew('Solid');lyNew('Solid');layers[0].in=0;layers[0].out=60;layers[0].track=0;layers[1].in=60;layers[1].out=140;layers[1].track=0;tlSort();setT(30);tlRender(true);void 0");await sl(200);
  const tr=await ev("(()=>{const r=tracks.getBoundingClientRect();return [r.left,r.top,r.width,r.height]})()"),P=[tr[0]+tr[2]*.5,tr[1]+tr[3]*.5];
  const tool=()=>ev('tlTool'),on=()=>ev('ToolPie.on'),dir=(i,n,r)=>{const a=(-90+i*360/n)*Math.PI/180;return [r*Math.cos(a),r*Math.sin(a)]};
  const center=()=>pg.evaluate(()=>{const s=document.querySelector('.pie svg');return [parseFloat(s.style.left),parseFloat(s.style.top)]});
  // tap, then click each slot
  const ids=await ev('TL_TOOLS.map(t=>t.id)');
  for(let i=0;i<ids.length;i++){await pg.mouse.move(...P);await pg.keyboard.press('q');await sl(200);if(!i)await shot('pie');const c=await center(),d=dir(i,ids.length,85);await pg.mouse.move(c[0]+d[0],c[1]+d[1]);const hub=await pg.evaluate(()=>[...document.querySelectorAll('.pie text')].map(t=>t.textContent).join(' '));await pg.mouse.click(c[0]+d[0],c[1]+d[1]);ok('tap + click '+ids[i],await tool()===ids[i]&&!await on(),[await tool(),hub])}
  // hold, flick, let go
  await pg.mouse.move(...P);await pg.keyboard.down('q');await sl(320);let c=await center(),d=dir(4,7,80);await pg.mouse.move(c[0]+d[0],c[1]+d[1],{steps:3});await shot('hold');await pg.keyboard.up('q');ok('hold + let go = Razor',await tool()==='razor'&&!await on());
  const cs=async()=>pg.evaluate(([x,y])=>{const e=document.elementFromPoint(x,y);return [e.className.toString().slice(0,20),getComputedStyle(e).cursor.slice(0,20)+getComputedStyle(e).cursor.slice(-14),document.getElementById('toolbox').classList.contains('on')]},await ev('lastPtr'));
  for(const [k,close] of [['Escape',()=>pg.keyboard.press('Escape')],['Q',()=>pg.keyboard.press('q')],['right-click',()=>pg.mouse.click(...P,{button:'right'})]]){await pg.mouse.move(...P);await pg.keyboard.press('q');await sl(60);const was=await on();await close();await sl(60);ok(k+' closes it, the tool stays',was&&!await on()&&await tool()==='razor'&&await ev('!menuEl'))}
  // keys
  for(const [k,id] of [['a','track'],['b','ripple'],['Shift+B','roll'],['c','razor'],['y','slip'],['Shift+Y','slide'],['v','select']]){await pg.mouse.move(...P);await pg.keyboard.press(k);ok(k+' = '+id,await tool()===id,await tool())}
  // one arrow everywhere, the box only with a tool
  const bar=async(i,k)=>ev(`(()=>{const r=tracks.getBoundingClientRect();return [r.left+fx2px(layers.find(l=>l.in===${i}).in+${k}),[...tracks.querySelectorAll('.tl-bar')][0].getBoundingClientRect().top+10]})()`);
  const looks=new Set();for(const t of ids){await ev(`setTlTool('${t}')`);for(const p of [await bar(0,30),await bar(0,1),P,[tr[0]+300,tr[1]-8]]){await pg.mouse.move(...p);await sl(20);const l=await cs();looks.add(l[1]);if(l[1]==='autoauto')console.log('auto',l,p);if(p!==P&&p[1]>tr[1])ok(t+' box',l[2]===(t!=='select'),l)}}
  await pg.mouse.move(X(.5),Y(.02));looks.add((await cs())[1]);ok('one pointer',looks.size===1&&[...looks][0].includes('2 2, default'),[...looks]);
  await ev("setTlTool('razor')");await pg.mouse.move(...await bar(0,30));await sl(50);await shot('razor');ok('the clip shows its ruler',await ev("!!tracks.querySelector('.tl-bar.ruled canvas.tl-cr')&&tracks.querySelectorAll('.tl-cr').length===1"));
  await ev("setTlTool('select')");await pg.mouse.move(...await bar(0,31));await sl(50);ok('Selection: no ruler',await ev("!tracks.querySelector('.tl-cr')"));
  await ev("setTlTool('ripple')");await pg.mouse.move(...await bar(0,55));await sl(50);ok('ripple: the edge it takes lights up',await ev("!!tracks.querySelector('.tl-trim.r.hot')&&tracks.querySelectorAll('.tl-trim.hot').length===1"));await shot('ripple');
  // slip with a source of 20 s
  await ev("(()=>{const L=layers.find(l=>l.in===0);L.audioOnly=true;L.sourceStart=5;tlRender(true)})()");await ev("setTlTool('slip')");const p=await bar(0,30);await pg.mouse.move(...p);await sl(50);await pg.mouse.down();await pg.mouse.move(p[0]-60,p[1],{steps:4});await sl(50);await shot('slip');const box=await ev("document.getElementById('toolbox').classList.contains('on')");await pg.mouse.up();
  const s=await ev("(()=>{const L=layers.find(l=>l.audioOnly);return [L.sourceStart,L.in,L.out]})()");ok('slip moves the source, not the clip',s[0]>5&&s[1]===0&&s[2]===60,s);ok('the box is gone while dragging',!box);await pg.keyboard.press('Control+z');ok('   one undo',await ev("layers.find(l=>l.audioOnly).sourceStart")===5);
  await ev("for(const l of layers){l.audioOnly=true;l.sourceStart=5}selList([...layers]);tlRender(true);void 0");await pg.mouse.move(...p);await pg.mouse.down();await pg.mouse.move(p[0]-60,p[1],{steps:4});await pg.mouse.up();ok('slip takes every selected clip',await ev('layers.every(l=>l.sourceStart>5)'));await pg.keyboard.press('Control+z');
  // the viewer
  await ev("setTlTool('razor')");await pg.mouse.move(X(.5),Y(.5));await sl(50);ok("the timeline's tool has no box over the viewer",!(await cs())[2]);
  const slots=()=>ev("[...document.querySelectorAll('.pie path[data-id]:not(.sub)')].map(p=>p.dataset.id).join()");
  await pg.keyboard.press('q');await sl(200);ok('the viewer pie, in its order',await slots()==='select,direct,pen,rect,brush,eraser,text',await slots());
  c=await center();d=dir(3,7,85);await pg.mouse.move(c[0]+d[0],c[1]+d[1]);await sl(30);const n=await pg.evaluate(()=>document.querySelectorAll('.pie .sub').length);await shot('viewpie');
  const q=await pg.evaluate(()=>{const r=document.querySelector('.pie .sub[data-id=star]').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});await pg.mouse.move(...q);await pg.mouse.down();await pg.mouse.up();ok('the outer arc',n===4&&await ev('ViewTools.cur')==='star',[n,await ev('ViewTools.cur')]);
  await pg.mouse.move(X(.5),Y(.4));await pg.keyboard.press('q');await sl(60);ok('the slot shows the shape used last',(await slots()).includes('pen,star,brush'),await slots());await pg.keyboard.press('Escape');
  for(const [k,id] of [['a','direct'],['p','pen'],['b','brush'],['e','eraser']]){await pg.mouse.move(X(.5),Y(.4));await pg.keyboard.press(k);await pg.mouse.move(X(.5),Y(.45));await sl(40);const l=await cs();ok(k+' = '+id+', arrow + box',await ev('ViewTools.cur')===id&&l[2]&&l[1].includes('2 2, default')&&await tool()==='razor',l);await shot('viewer-'+id)}
  await pg.keyboard.press('v');ok('V = Selection in both',await ev('ViewTools.cur')==='select'&&await tool()==='select');
  await ev('setTlTool("razor")');await pg.keyboard.press('v');await pg.locator('#viewerHost .tl-toolbtn, .ahead .tl-toolbtn').first().click();await sl(80);ok('the button in the header opens it',await on());await pg.keyboard.press('Escape');
  // search
  await ev("COMMANDS.find(c=>c.id==='tool.menu').run()");await sl(50);ok('Tool menu is a command',await on());await pg.keyboard.press('Escape');
  await done()})();
