// text layer 5: an expression on a text value never moves the stored anchor; text as a layer input in a node graph follows its animation
(async()=>{const {pg,sl,ok,search,txt,done}=await require('./_text')();
  await search('new text');await pg.keyboard.type('Expr');await pg.keyboard.press('Escape');await sl(600);const a=await txt();
  await pg.evaluate(()=>{const L=__d.run('return x.sel');__d.ex.set(L,'fx.'+L.effects[0].uid+'.size','100+time*200')});
  for(const f of [0,25,50,10]){await pg.evaluate(f=>__d.setT(f),f);await sl(250);const t=await txt();ok('frame '+f,Math.abs(t.ax-t.w/2)<.6&&t.v.size===a.v.size,[t.ax,t.w,t.v.size])}
  await pg.screenshot({path:'/tmp/tx_expr.png'});await done()})();
