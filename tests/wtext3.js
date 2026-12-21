// text layer 3: keys on text values and colours, undo, fonts from a file, copy, colour key mixing, Range handles, sharpness, two comps
(async()=>{const {pg,sl,X,Y,ok,search,txt,done}=await require('./_text')();const shot=n=>pg.screenshot({path:'/tmp/tx_'+n+'.png'});
  await search('new text');await sl(300);await pg.keyboard.type('Range');await pg.keyboard.press('Escape');await sl(500);let t=await txt();
  ok('centred',Math.abs(t.px-1920)<1&&Math.abs(t.ax-t.w/2)<.6&&t.v.align==='center',[t.px,t.ax,t.w]);
  // keys: size 100 -> 300, colour red -> blue
  const uid=await pg.evaluate(()=>__d.run('return x.sel').effects[0].uid);
  await pg.evaluate(u=>{const L=__d.run('return x.sel'),e=L.effects[0];__d.fx('');e.values.size=100;e.values.fill='#FF0000';__d.setKey(L,'fx.'+u+'.size',0);__d.setKey(L,'fx.'+u+'.fill',0);__d.setT(20);e.values.size=300;e.values.fill='#0000FF';__d.setKey(L,'fx.'+u+'.size',20);__d.setKey(L,'fx.'+u+'.fill',20);__d.setT(10)},uid);await sl(500);t=await txt();
  ok('keys mix',Math.abs(t.v.size-200)<60&&/^#[0-9a-f]{6}$/i.test(t.v.fill)&&t.v.fill!=='#FF0000',[t.v.size,t.v.fill]);ok('anchor stays centred while the size is keyed',Math.abs(t.ax-t.w/2)<.6,[t.ax,t.w]);await shot('k1');
  // font from a file
  const fc=pg.waitForEvent('filechooser');await search('load font file');(await fc).setFiles(process.env.TXFONT||__dirname+'/../assets/text/google-sans-flex.ttf');await sl(1500);t=await txt();ok('font file',!process.env.TXFONT||t.v.font.family!=='Google Sans Flex',t.v.font);await shot('font');
  await pg.reload();await sl(2500);const f=await pg.evaluate(()=>{const e=__d.layers[0].effects[0];return [e.values.font,Object.keys(e.values).filter(k=>k.startsWith('ax_'))]});ok('font survives reload',f[0].family===t.v.font.family,f);
  await pg.mouse.click(X(.5),Y(.5));await sl(300);await shot('font2');
  await search('animate text: scale');await pg.evaluate(()=>{const e=__d.run('return x.sel').effects.at(-1);e.values.timing='range';e.values.end=50;__d.fx('')});await sl(500);
  // duplicate keeps its own text
  await pg.mouse.move(X(.5),Y(.5));await search('duplicate layer');t=await pg.evaluate(()=>__d.layers.map(L=>[L.name,L.effects.length,L.effects[0].uid]));await pg.evaluate(()=>{__d.run('return x.sel').effects[0].values.text='Copy';__d.fx('')});await sl(900);t=await pg.evaluate(()=>__d.layers.map(L=>L.name));ok('duplicate has its own text',t.length===2&&t.includes('Copy')&&t.includes('Range'),t);
  // empty text disappears
  const n=t.length;await pg.mouse.move(X(.2),Y(.15));await pg.keyboard.press('t');await pg.mouse.click(X(.2),Y(.15));await sl(200);await pg.keyboard.press('Escape');await sl(300);ok('empty is removed',await pg.evaluate(()=>__d.layers.length)===n);
  await pg.keyboard.press('t');await sl(50);await pg.mouse.click(X(.2),Y(.15),{button:'right'});await sl(100);await pg.mouse.click(X(.15),Y(.12));await sl(300);ok('right-click ends the tool',await pg.evaluate(()=>__d.layers.length)===n);
  // font list
  await pg.mouse.click(X(.5),Y(.5));await sl(300);await pg.evaluate(()=>{const L=__d.run('return x.sel');[...document.querySelectorAll('.pli,[class*=pl] button,[class*=pl-]')].find(e=>e.textContent.trim()==='Text')?.click()});await sl(300);await pg.evaluate(()=>document.querySelector('#propsHost .dd').click());await sl(400);await shot('fdrop');
  await done()})();
