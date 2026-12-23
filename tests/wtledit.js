// the timeline's editing keys (src/tledit.js), pressed for real: split, trim, ripple, nudge, tracks, time, select, copy and paste.
// Usage: node wtledit.js (build with build.py --test, dist/ on port 8766)
(async()=>{const {pg,sl,ok,done,X,Y}=await require('./_text')();const ev=s=>pg.evaluate(s=>__ng.ev(s),s),key=async k=>{await pg.keyboard.press(k);await sl(60)};
  const at=async(f,tr)=>{const p=await ev(`(()=>{const r=tracks.getBoundingClientRect(),b=[...tracks.querySelectorAll('.tl-bar')].find(b=>barL(b).track===${tr});const y=b?b.getBoundingClientRect().top+8:r.bottom-6;return [r.left+fx2px(${f}),y]})()`);await pg.mouse.move(p[0]+1,p[1]);await pg.mouse.move(...p);await sl(60)};
  // three clips on T1 (A 0-20, B 20-50, C 60-80), one on T2 (D 10-70); the playhead at 30
  const fresh=async(sel='')=>{await ev(`compNew();for(const [n,a,b,t] of [['A',0,20,0],['B',20,50,0],['C',60,80,0],['D',10,70,1]]){lyNew('Solid');const L=layers.find(l=>!l.tag);L.tag=1;L.name=n;L.nameOwn=true;L.in=a;L.out=b;L.track=t}layers.forEach(l=>delete l.tag);tlSort();setT(30);comp.rs=0;comp.re=99;selList(layers.filter(l=>${JSON.stringify(sel)}.includes(l.name)));panelBuild();tlFrame&&0;tlRender(true);void 0`);await sl(80)};
  const st=()=>ev("layers.slice().sort((a,b)=>a.track-b.track||a.in-b.in).map(l=>l.name+l.track+':'+l.in+'-'+l.out).join(' ')"),T=()=>ev('T'),undo=()=>key('Control+z');
  const START='A0:0-20 B0:20-50 C0:60-80 D1:10-70';
  const step=async(name,sel,where,keys,want)=>{await fresh(sel);await at(...where);for(const k of [].concat(keys))await key(k);const got=await st();ok(name,got===want,got===want?undefined:got);await undo();const back=await st();ok('   one undo',back===START,back===START?undefined:back)};
  await fresh();ok('the scene',await st()===START,await st());
  await step('Ctrl+K: the selected clip','D',[30,0],'Control+k','A0:0-20 B0:20-50 C0:60-80 D1:10-30 D1:30-70');
  await step('Ctrl+K: none selected, the track under the pointer','',[65,0],'Control+k','A0:0-20 B0:20-30 B0:30-50 C0:60-80 D1:10-70');
  await step('Ctrl+Shift+K: every track','',[65,0],'Control+Shift+K','A0:0-20 B0:20-30 B0:30-50 C0:60-80 D1:10-30 D1:30-70');
  await step('W closes the gap','B',[30,0],'w','A0:0-20 B0:20-40 C0:50-70 D1:10-70');
  await fresh('B');await at(30,0);await key('w');ok('   the playhead follows the picture',await T()===20,await T());
  await step('E closes the gap','B',[30,0],'e','A0:0-20 B0:20-30 C0:40-60 D1:10-70');
  await step('Shift+W leaves the gap','B',[30,0],'Shift+W','A0:0-20 B0:30-50 C0:60-80 D1:10-70');
  await step('Shift+E leaves the gap','B',[30,0],'Shift+E','A0:0-20 B0:20-30 C0:60-80 D1:10-70');
  await step('Shift+X deletes and closes','B',[30,0],'Shift+X','A0:0-20 C0:30-50 D1:10-70');
  await step('Shift+X closes the gap under the pointer','',[55,0],'Shift+X','A0:0-20 B0:20-50 C0:50-70 D1:10-70');
  await step('Alt+Right','D',[30,0],'Alt+ArrowRight','A0:0-20 B0:20-50 C0:60-80 D1:11-71');
  await step('Alt+Shift+Left','D',[30,0],'Alt+Shift+ArrowLeft','A0:0-20 B0:20-50 C0:60-80 D1:0-60');
  await step('Alt+Shift+Right stops at the next clip','B',[30,0],'Alt+Shift+ArrowRight','A0:0-20 B0:30-60 C0:60-80 D1:10-70');
  await step('Alt+Up takes the nearest free track','B',[30,0],'Alt+ArrowUp','A0:0-20 C0:60-80 D1:10-70 B2:20-50');
  await fresh('B');await at(30,0);await key('Alt+ArrowLeft');ok('no room = nothing happens',await st()===START);
  await fresh('D');await at(30,0);await pg.keyboard.down('Alt');for(let i=0;i<5;i++)await pg.keyboard.down('ArrowRight');await pg.keyboard.up('ArrowRight');await pg.keyboard.up('Alt');await sl(80);
  ok('a held key goes on',(await st()).endsWith('D1:15-75'),await st());await undo();ok('   and is one undo step',await st()===START,await st());
  // keys
  await fresh('D');await ev("setT(30);keyGroup(sel,'position',true);tlKsel=new Set([kid(sel,'position',30)]);tlRender(true);void 0");await at(30,0);await key('Alt+ArrowRight');ok('selected keys move, not the clip',await ev("sel.keys.position[0].f")===31&&(await st())===START,[await ev("sel.keys.position[0].f"),await st()]);
  // time
  await fresh();await at(30,0);for(const [k,w] of [['ArrowRight',31],['ArrowLeft',30],['Shift+ArrowRight',40],['Shift+ArrowLeft',30],['ArrowDown',50],['ArrowDown',60],['ArrowUp',50],['ArrowUp',20],['Home',0],['End',99]]){await key(k);ok(k+' -> '+w,await T()===w,await T())}
  await ev('setT(12)');await key('Control+Home');await ev('setT(70)');await key('Control+End');ok('Ctrl+Home / End set the range',await ev('comp.rs+"-"+comp.re')==='12-70',await ev('comp.rs+"-"+comp.re'));await undo();await undo();ok('   undo',await ev('comp.rs+"-"+comp.re')==='0-99');
  await pg.mouse.move(X(.5),Y(.5));await ev('setT(30)');await key('Home');await key('ArrowRight');ok('Home does nothing over the viewer',await T()>=30,await T());
  // select
  const sel=()=>ev("[...selSet].map(l=>l.name).sort().join('')");
  await fresh();await at(65,0);await key('d');ok('D: the track under the pointer',await sel()==='B',await sel());await key('Control+a');ok('Ctrl+A',await sel()==='ABCD',await sel());
  // copy, cut, paste
  await fresh('BC');await at(30,0);await key('Control+c');await ev('setT(100)');await key('Control+v');ok('paste at the playhead, same tracks',await st()==='A0:0-20 B0:20-50 C0:60-80 B0:100-130 C0:140-160 D1:10-70',await st());ok('   the copies are selected',await sel()==='BC'&&await ev('[...selSet].every(l=>l.in>=100)'));await undo();ok('   one undo',await st()===START);
  await ev('setT(30)');await key('Control+v');ok('no room: together on free tracks',(await st()).includes('B2:30-60 C2:70-90'),await st());
  await fresh('B');await at(30,0);await key('Control+x');ok('cut',await st()==='A0:0-20 C0:60-80 D1:10-70',await st());await ev('compNew()');await key('Control+v');ok('paste into another comp',await ev("layers.map(l=>l.name).join()")==='B',await st());
  await fresh('AB');await ev("lyParentTo([layers.find(l=>l.name==='B')],layers.find(l=>l.name==='A').uid);void 0");await at(30,0);await key('Control+c');await ev('setT(100)');await key('Control+v');ok('a parent among the copies stays among them',await ev("(()=>{const [a,b]=['A','B'].map(n=>[...selSet].find(l=>l.name===n));return !!b.parent&&b.parent===a.uid})()"));
  // a mask comes along: to another comp, and after a cut
  for(const how of ['c','x']){await fresh('B');await ev("(()=>{const e=newInstance('mask'),M=mskAdd(mskMake({}));M.parent=sel.uid;e.values.mask=M.uid;sel.effects.push(e);panelBuild()})()");await at(30,0);await key('Control+'+how);if(how==='c')await ev('compNew()');await key('Control+v');
    const m=await ev("(()=>{const L=[...selSet][0],M=mskOf(L.effects.find(e=>e.effect==='mask'));return [L.name,!!M,!!M&&M.parent===L.uid]})()");ok('the mask comes along ('+how+')',m.join()==='B,true,true',m)}
  // from the right-click menu: the track that was under the pointer when it opened
  await fresh('');await at(65,0);await pg.mouse.click(...await ev('lastPtr'),{button:'right'});await sl(80);{const m=pg.locator('.menu .mi',{hasText:'Split at playhead'}).first();const b=await m.boundingBox();await pg.mouse.move(b.x+20,b.y+8,{steps:6});await m.click()}await sl(80);
  ok('split from the menu',await st()==='A0:0-20 B0:20-30 B0:30-50 C0:60-80 D1:10-70',await st());
  // locked
  await fresh('');await ev("tlTrkToggle([0],'locked')");await at(30,0);for(const k of ['Control+k','w','e','Shift+X'])await key(k);ok('a locked track is left alone',await st()===START,await st());await ev("tlTrkToggle([0],'locked')");
  // the editing keys work on a selected clip while the pointer is over the timeline only
  await fresh('B');await pg.mouse.move(X(.5),Y(.5));await sl(50);await key('w');await key('Shift+X');ok('not over the viewer',await st()===START,await st());
  await done()})();
