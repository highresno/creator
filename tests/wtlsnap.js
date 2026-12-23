// Ctrl while dragging in the timeline = snap: clips to clip ends and the playhead, clip ends too, keys to keys; the guide line shows it
(async()=>{const {pg,sl,ok,done}=await require('./_text')();const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
  const fresh=async()=>{await ev("compNew();for(const [n,a,b,t] of [['A',0,20,0],['B',40,60,1]]){lyNew('Solid');const L=layers.find(l=>!l.tag);L.tag=1;L.name=n;L.nameOwn=true;L.in=a;L.out=b;L.track=t}layers.forEach(l=>delete l.tag);tlSort();comp.rs=0;comp.re=99;setT(80);selList([]);tlKsel.clear();tlFit();tlRender(true);0");await sl(350)};
  const L=n=>`layers.find(l=>l.name==='${n}')`,io=n=>ev(`${L(n)}.in+'-'+${L(n)}.out`),px=f=>ev(`tracks.getBoundingClientRect().left+fx2px(${f})`),y=async n=>ev(`(()=>{const r=tracks.querySelector('.tl-bar[data-uid="'+${L(n)}.uid+'"]').getBoundingClientRect();return r.top+r.height/2})()`);
  const guide=()=>pg.evaluate(()=>getComputedStyle(document.querySelector('.tl-snapline')).display!=='none');
  const drag=async(x,Y,df,ctrl)=>{const w=await px(1)-await px(0);await pg.mouse.move(x,Y);await pg.mouse.down();await pg.mouse.move(x+8,Y,{steps:2});if(ctrl)await pg.keyboard.down('Control');await pg.mouse.move(x+df*w,Y,{steps:6});await sl(100);const g=await guide();await pg.mouse.up();if(ctrl)await pg.keyboard.up('Control');await sl(250);return g};
  await fresh();let g=await drag(await px(12),await y('A'),19.4,false);ok('without Ctrl it lands where it is dropped',await io('A')==='19-39'&&!g,[await io('A'),g]);
  await fresh();g=await drag(await px(12),await y('A'),19.4,true);ok('Ctrl: the end of A meets the start of B',await io('A')==='20-40',await io('A'));ok('the guide line shows while dragging',g);ok('and goes away',!await guide());
  await pg.evaluate(()=>__d.undo());await sl(100);ok('one undo',await io('A')==='0-20',await io('A'));
  await fresh();await drag(await px(52),await y('B'),19.4,true);ok('Ctrl: B ends at the playhead',await io('B')==='60-80',await io('B'));
  await fresh();const e=(await px(20))-3;await drag(e,await y('A'),19.5,true);ok('Ctrl: a clip end that is dragged',await io('A')==='0-40',await io('A'));
  await fresh();await ev(`${L('A')}.keys={opacity:[{f:5,v:1}]};${L('B')}.keys={opacity:[{f:45,v:1}]};sel=${L('A')};selList([sel]);tlRowSet(sel).add('opacity');tlRender(true);0`);await sl(400);
  const k=await pg.evaluate(()=>{const r=document.querySelector('.tl-row.sub .tl-key').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});await drag(k[0],k[1],39.4,true);
  ok('Ctrl: a key meets a key on another layer',await ev(`${L('A')}.keys.opacity[0].f`)===45,await ev(`${L('A')}.keys.opacity[0].f`));
  await done()})();
