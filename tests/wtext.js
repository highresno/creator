// text layer: T, typing, spans, undo, box, Text Animator, persistence
(async()=>{const {pg,sl,X,Y,ok,search,txt,done}=await require('./_text')();const shot=n=>pg.screenshot({path:'/tmp/tx_'+n+'.png'});
  await pg.mouse.move(X(.4),Y(.5));await pg.keyboard.press('t');await sl(100);await pg.mouse.click(X(.4),Y(.5));await sl(400);
  await pg.keyboard.type('Hello text',{delay:20});await sl(900);let t=await txt();ok('typed',t&&t.kind==='Text'&&t.v.text==='Hello text'&&t.name==='Hello text',t&&[t.v.text,t.name,t.w,t.h]);await shot('1');
  await pg.keyboard.press('Shift+Control+ArrowLeft');await sl(200);await shot('2');
  await pg.keyboard.press('Escape');await sl(300);t=await txt();ok('anchor centred',Math.abs(t.ax-t.w/2)<.6,[t.ax,t.w]);
  await pg.keyboard.press('Control+z');await sl(300);t=await txt();ok('undo typing',!t||t.v.text==='',t&&t.v.text);await pg.keyboard.press('Control+Shift+z');await sl(300);t=await txt();ok('redo',t&&t.v.text==='Hello text',t&&t.v.text);
  await search('animate text: position');await sl(400);t=await txt();ok('animator',t.fx.join()==='text,text_animator',t.fx);await sl(400);await shot('3');
  await search('animate text: opacity');await sl(300);await pg.evaluate(()=>__d.setT(8));await sl(500);await shot('4');
  t=await pg.evaluate(()=>JSON.parse(JSON.stringify(__d.run('return x.sel.effects[1].values'))));ok('values on',t.on.join()==='pos,op',t);
  await sl(1500);await pg.reload();await sl(2500);t=await pg.evaluate(()=>__d.layers.map(L=>[L.name,L.kind,L.w,L.effects.length]));ok('persisted',t.length===1&&t[0][3]===2,t);await shot('5');
  await done()})();
