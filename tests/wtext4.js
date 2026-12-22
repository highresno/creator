// text layer 4: Range handles, font list, timeline rows, sharp at 1:1, speed of a long animated text
(async()=>{const {pg,sl,X,Y,ok,search,txt,done}=await require('./_text')();const shot=n=>pg.screenshot({path:'/tmp/tx_'+n+'.png'});
  await search('new text');await pg.keyboard.type('Handles');await pg.keyboard.press('Escape');await sl(900);let t=await txt();
  await pg.evaluate(()=>[...document.querySelectorAll('#propsHost .dd')][0].click());await sl(500);await shot('fonts');await pg.keyboard.press('Escape');await sl(200);
  await search('animate text: fill');await pg.evaluate(()=>{const e=__d.run('return x.sel').effects[1];e.values.timing='range';e.values.end=50;e.values.a_fill='#FF5577';__d.fx('')});await sl(400);
  const R=await pg.evaluate(()=>{const r=__d.txr;return r&&__d.toScr(r.at.x,r.at.y0+(r.at.y1-r.at.y0)*.2)}),z=await pg.evaluate(()=>__d.cam.zoom);console.log(R);const [x,y]=R;await pg.mouse.move(x,y);await sl(100);await pg.mouse.down();await pg.mouse.move(x+t.w*z*.25,y,{steps:5});await pg.mouse.up();await sl(300);
  let e=await pg.evaluate(()=>__d.run('return x.sel').effects[1].values.end);ok('range handle',Math.abs(e-75)<9,e);await pg.keyboard.press('Control+z');await sl(300);e=await pg.evaluate(()=>__d.run('return x.sel').effects[1].values.end);ok('undo handle',e===50,e);
  // timeline: every value as rows
  const bar=await pg.evaluate(()=>{const r=document.querySelector('.tl-bar').getBoundingClientRect();return [r.left+200,r.top+6]});await pg.mouse.click(...bar);await sl(150);await pg.keyboard.press('u');await sl(60);await pg.keyboard.press('u');await sl(500);await shot('rows0');
  const g=await pg.evaluate(()=>{const g=[...document.querySelectorAll('.tl-names *')].filter(e=>e.children.length===0&&e.textContent.trim()==='Text').pop().getBoundingClientRect();return [g.left+4,g.top+5]});await pg.mouse.click(...g);await sl(500);await shot('rows');
  await pg.mouse.move(X(.5),Y(.2));await search('actual pixels');await sl(900);await shot('sharp');
  // speed
  await pg.evaluate(()=>{const L=__d.run('return x.sel');L.effects[0].values.text='The quick brown fox jumps over the lazy dog and runs on. '.repeat(3);Object.assign(L.effects[0].values,{box:'auto',box_w:3000});const v=L.effects[1].values;v.timing='wave';v.on=['pos','ax:wght'];v.a_y=60;v.a_ax_wght=800;__d.fx('')});await sl(800);
  const ms=await pg.evaluate(async()=>{const o=[];for(let i=0;i<40;i++){__d.setT(i);await new Promise(r=>requestAnimationFrame(r));const t0=performance.now();await new Promise(r=>requestAnimationFrame(r));o.push(performance.now()-t0)}return o.sort((a,b)=>a-b)[20]});console.log('median frame ms (software GPU)',ms);
  await done()})();
