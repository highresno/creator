// text layer 2: values on a part, fonts, boxes, timings, effects on top
(async()=>{const {pg,sl,X,Y,ok,search,txt,box,done}=await require('./_text')();const shot=n=>pg.screenshot({path:'/tmp/tx_'+n+'.png'});
  const row=l=>pg.evaluate(l=>{const r=[...document.querySelectorAll('#propsHost .row,#propsHost [class*=row]')].find(r=>{const n=r.querySelector('.name,.rl,label,span');return n&&n.textContent.trim()===l});if(!r)return null;const c=r.querySelector('.num,.dd,button,input')||r;c.scrollIntoView({block:'center'});const b=c.getBoundingClientRect();return [b.left+b.width/2,b.top+b.height/2,r.className]},l);
  // a dragged box wraps
  await pg.mouse.move(X(.2),Y(.2));await pg.keyboard.press('t');await pg.mouse.down();await pg.mouse.move(X(.35),Y(.3),{steps:4});await shot('b0');await pg.mouse.move(X(.5),Y(.5),{steps:4});await pg.mouse.up();await sl(300);
  await pg.keyboard.type('The quick brown fox jumps over the lazy dog');await sl(900);let t=await txt();ok('box',t.v.box==='auto'&&t.h>400,[t.v.box,t.w,t.h]);
  // style a word: double-click selects it, weight via the timeline-independent hook
  const at=(fx,fy)=>[X(.2)+(X(.5)-X(.2))*fx,Y(.2)+ (Y(.5)-Y(.2))*fy];let p=at(.1,.1);
  await pg.mouse.dblclick(p[0],p[1]);await sl(300);let r=await row('Weight');ok('weight row',!!r,r);
  if(r){await pg.mouse.move(r[0],r[1]);await pg.mouse.down();await pg.mouse.move(r[0]+60,r[1],{steps:5});await pg.mouse.up();await sl(500)}t=await txt();ok('span weight',t.v.spans.some(s=>s.k==='ax_wght'),t.v.spans);await shot('b1');
  // escape, drag the right edge: rewrap, left edge stays
  await pg.keyboard.press('Escape');await sl(300);t=await txt();
  const cor=async()=>pg.evaluate(()=>{const L=__d.run('return x.sel'),c=__d.cam,v=document.getElementById('view').getBoundingClientRect();return [v.left+v.width/2,v.top+v.height/2,JSON.parse(JSON.stringify(c)),L.px-L.ax*L.sx,L.py-L.ay*L.sy,L.w,L.h]});
  const c0=await cor(),z=c0[2].zoom,sc=(x,y)=>[X(.2)+(x-c0[3])*z,Y(.2)+(y-c0[4])*z];const e=sc(c0[3]+c0[5],c0[4]+c0[6]/2);console.log('zoom',z);
  await pg.mouse.move(...e);await pg.mouse.down();await pg.mouse.move(e[0]+80,e[1],{steps:5});await pg.mouse.up();await sl(400);const c1=await cor();ok('edge rewraps',c1[5]>c0[5]+50&&Math.abs(c1[3]-c0[3])<.6,[c0[5],c1[5],c0[3],c1[3],c1[6]]);await shot('b2');
  await pg.keyboard.press('Control+z');await sl(300);const c2=await cor();ok('undo box',Math.abs(c2[5]-c0[5])<.6,[c2[5]]);
  // timings
  await search('animate text: font weight');await sl(300);await pg.evaluate(()=>{const e=__d.run('return x.sel').effects[1];Object.assign(e.values,{timing:'range',start:10,end:60,unit:'char',a_ax_wght:900,a_fill:'#FF5577',on:[...e.values.on,'fill','pos'],a_y:-80});__d.fx('')});await sl(600);await shot('range');
  await pg.evaluate(()=>{const e=__d.run('return x.sel').effects[1];e.values.timing='wave';__d.fx('');__d.setT(20)});await sl(500);await shot('wave');
  await pg.evaluate(()=>{const e=__d.run('return x.sel').effects[1];e.values.timing='wiggle';e.values.a_rot=40;e.values.on.push('rot');__d.fx('');__d.setT(30)});await sl(500);await shot('wiggle');
  await search('gaussian blur');await sl(500);await shot('blur');t=await txt();ok('effect stack',t.fx.join()==='text,text_animator,gaussian_blur',t.fx);
  // text can't be deleted as an effect
  await done()})();
