// Hover a renamed name + Backspace = its original name again (InlineName.reset, src/rename.js).
// node wreset.js [timeline|props|comp|media|nodes|text|shell]   no argument = all, in parallel
const run=require('./_rename.js');
const T0={
timeline:async({pg,sl,add,ok,ren,back})=>{await add(pg,'Overlay');const clip=pg.locator('.tl-bar [data-rn^="layer:"]');
  await back('clip never renamed',clip,'Overlay');await ren('clip',clip,'Alpha');await ren('clip again',clip,'Beta');await back('clip',clip,'Overlay');
  await pg.keyboard.press('Control+z');await sl(300);ok('undo brings the name back',await clip.textContent()==='Beta',await clip.textContent());
  await sl(1300);await pg.reload();await sl(2000);await back('clip after a reload',clip,'Overlay');
  const t=pg.locator('[data-rn="track:0"]');await t.click();await sl(700);await ren('track',t,'Hero');await back('track',t,'T1');
  const r=await pg.locator('.tl-ruler').boundingBox();await pg.evaluate(()=>__d.setT(20));await pg.mouse.move(r.x+r.width*.6,r.y+5);await pg.keyboard.press('Shift+M');await sl(200);await pg.keyboard.press('F2');await sl(200);await pg.keyboard.type('Drop');await pg.keyboard.press('Enter');await sl(300);
  const m=pg.locator('.mk-lane .mk-n');await back('marker',m,'');ok('marker still there',await pg.locator('.mk-lane .mk').count()===1);
  // without a pointer on the name nothing is renamed; with the clip being moved Backspace belongs to the move
  await ren('clip',clip,'Gamma');const b=await pg.locator('.tl-bar').boundingBox();await pg.mouse.move(b.x+b.width-60,b.y+8);await pg.keyboard.press('Backspace');await sl(200);ok('rest of the clip: nothing',await clip.textContent()==='Gamma');
  await pg.mouse.click(b.x+b.width-60,b.y+8);const c=await clip.boundingBox();await pg.mouse.move(c.x+5,c.y+5);await pg.keyboard.press('g');await pg.keyboard.press('1');await pg.keyboard.press('Backspace');await pg.keyboard.press('Escape');await sl(300);ok('Backspace while moving edits the number',await clip.textContent()==='Gamma',await clip.textContent());
  // Ctrl+Space over the name: the command
  await pg.mouse.move(c.x+5,c.y+5);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type('reset name');await sl(400);await pg.keyboard.press('Enter');await sl(400);ok('search command Reset name',await clip.textContent()==='Overlay',await clip.textContent())},
props:async({pg,sl,add,ok,ren,back})=>{await add(pg,'Overlay');const b=await pg.locator('.tl-bar').boundingBox();await pg.mouse.click(b.x+b.width-60,b.y+8);await sl(400);
  const ti=pg.locator('#props .srcname.ttl .lnt'),me=pg.locator('#props .lnsub');await ren('layer title',ti,'My layer');await ren('media',me,'Media X');await back('layer goes to its media name',ti,'Media X');
  await ren('media in the media list',me.or(ti).first(),'Y');await sl(200);
  const cmd=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(400);await pg.locator('.search .si').first().click();await sl(600)};
  await cmd('gaussian blur');const e=pg.locator('.plrow [data-rn^="fx:"]'),was=await e.textContent();
  await ren('effect',e,'Soft');await back('effect in the list',e,was);ok('no own name left',await pg.evaluate(()=>!__d.layers[0].effects[0].name));
  await ren('effect',e,'Soft');await sl(1300);await pg.reload();await sl(2000);const b1=await pg.locator('.tl-bar').boundingBox();await pg.mouse.click(b1.x+b1.width-60,b1.y+8);await sl(500);await back('effect after a reload',e,was);
  await ren('effect',e,'Haze');await pg.keyboard.down('Control');for(let i=0;i<2;i++){await pg.mouse.click(b1.x+b1.width-60,b1.y+8);await sl(90)}await pg.keyboard.up('Control');await sl(600);
  await back('effect group in the timeline',pg.locator('.tl-name.grp [data-rn^="fx:"]'),was);
  // values keep their Backspace
  await e.click();await sl(400);const lab=pg.locator('#props .fx .prow .plabel').first();const v0=await pg.evaluate(()=>JSON.stringify(__d.layers[0].effects[0].values));const lb=await lab.boundingBox();
  await pg.mouse.move(lb.x+10,lb.y+8);await pg.mouse.down();await pg.mouse.move(lb.x+60,lb.y+8,{steps:4});await pg.mouse.up();await sl(200);const v1=await pg.evaluate(()=>JSON.stringify(__d.layers[0].effects[0].values));
  await pg.mouse.move(lb.x+300,lb.y+200);await pg.mouse.move(lb.x+12,lb.y+8,{steps:3});await pg.keyboard.press('Backspace');await sl(200);const v2=await pg.evaluate(()=>JSON.stringify(__d.layers[0].effects[0].values));ok('value label still resets the value',v1!==v0&&v2===v0,[v0,v1,v2])},
comp:async({pg,sl,add,ok,ren,back})=>{await add(pg,'Overlay');const media=()=>pg.evaluate(()=>CreateMedia.list().find(m=>m.type==='comp').name);await pg.evaluate(()=>{__d.selSet.clear();__d.run('x.sel=null;x.panelBuild()')});await sl(300);
  const ti=pg.locator('#props .srcname.ttl .lnt'),vh=pg.locator('.vh-comp b');await ren('comp',ti,'Intro');await back('comp in Properties',ti,'Comp 1');ok('media follows',await media()==='Comp 1',await media());
  await ren('comp',vh,'Main');await sl(1500);await pg.reload();await sl(2000);await back('comp over the viewer after a reload',vh,'Comp 1');ok('media follows 2',await media()==='Comp 1',await media());
  await ren('comp',vh,'Main');await sl(1500);await pg.reload();await sl(2000);await pg.evaluate(()=>CreateShowEditor('media'));await sl(900);const it=pg.locator('#mediaHost #content [data-rn^="media:"]').filter({hasText:'Main'}).first(),k=await it.getAttribute('data-rn');
  await back('comp in media after a reload',pg.locator(`#mediaHost #content [data-rn="${k}"]`).first(),'Comp 1');await sl(400);ok('viewer follows',await vh.textContent()==='Comp 1',await vh.textContent())},
media:async({pg,sl,add,ok,ren,back})=>{await add(pg,'Overlay');await pg.evaluate(()=>CreateShowEditor('media'));await sl(900);
  for(const view of ['grid','list']){await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type('Media: '+view);await sl(300);await pg.keyboard.press('Enter');await sl(500);
    const k=await pg.locator('#mediaHost #content [data-rn^="media:"]').filter({hasText:'Test video'}).first().getAttribute('data-rn'),it=pg.locator(`#mediaHost #content [data-rn="${k}"]`).first();
    await back(view+': never renamed',it,'Test video');await ren(view,it,'Zed');await back(view+': video',it,'Test video')}
  await pg.locator('#bNewBin').first().click();await sl(300);await pg.keyboard.type('Stock');await pg.keyboard.press('Enter');await sl(400);const k=await pg.locator('[data-rn^="bin:"]').filter({hasText:'Stock'}).getAttribute('data-rn');await back('bin',pg.locator(`[data-rn="${k}"]`),'New bin')},
nodes:async({pg,sl,add,ok,ren,back})=>{await add(pg,'Overlay');const b=await pg.locator('.tl-bar').boundingBox();await pg.mouse.click(b.x+b.width-60,b.y+8);await sl(400);
  const cmd=async(q,x=600,y=300)=>{await pg.mouse.move(x,y);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(400);await pg.locator('.search .si').first().click();await sl(600)};
  await cmd('effect nodes');await pg.evaluate(()=>CreateShowEditor('nodes'));await sl(900);const G=pg.locator('#props [data-rn^="graph:"]'),H=pg.locator('.ng-head [data-rn^="graph:"]'),g0=await G.textContent();
  await ren('graph',G,'Look');await back('graph in the panel head',H,g0);ok('Properties follows',await G.textContent()===g0);await ren('graph',H,'Look');await back('graph in Properties',G,g0);
  const v=await pg.locator('.ng-view').boundingBox();await cmd('gaussian',v.x+v.width*.5,v.y+50);await pg.locator('.ng-p .plabel').first().click({button:'right'});await sl(200);await pg.locator('.menu .ml',{hasText:'Expose'}).click();await sl(500);
  const S=pg.locator('.ng-ins [data-rn^="input:"]'),N=pg.locator('.ng-node [data-rn^="input:"]'),i0=await S.textContent();
  await ren('input',S,'Soft');await back('input in the side list',S,i0);await ren('input',N,'Soft');await back('input on its node',N,i0);
  await cmd('add frame',v.x+v.width*.3,v.y+60);await pg.mouse.move(v.x+20,v.y+v.height-20);await pg.keyboard.press('f');await sl(400);const F=pg.locator('.ng-fhd [data-rn]');await ren('frame',F,'Part');await back('frame',F,'Frame')},
text:async({pg,sl,ok,ren,back})=>{const cmd=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(400);await pg.keyboard.press('Enter');await sl(900)};
  await cmd('new text');await pg.keyboard.type('Hello');await pg.keyboard.press('Escape');await sl(500);const c=pg.locator('.tl-bar [data-rn^="layer:"]').first();await ren('text clip',c,'Title');await back('text clip = its text',c,'Hello');
  await cmd('new solid');await sl(300);const s=pg.locator('.tl-bar [data-rn^="layer:"]').filter({hasText:'Solid'}).first(),k=await s.getAttribute('data-rn'),S=pg.locator(`.tl-bar [data-rn="${k}"]`);await ren('solid',S,'Back');await back('solid',S,'Solid 1')},
shell:async({pg,sl,ok,ren,back})=>{const L=pg.locator('.ltab [data-rn]').nth(1),l0=await L.textContent();await ren('layout tab',L,'Wide');await back('layout tab',L,l0);
  await pg.locator('.ltab [data-rn]').first().click();await sl(600);await pg.evaluate(()=>CreatePicker.open({anchor:document.querySelector('.vh-comp'),hex:'#808080',onChange(){},onClose(){}}));await sl(500);
  const F=pg.locator('.lib-folder [data-rn]'),f0=await F.textContent();await ren('swatch folder',F,'Brand');await back('swatch folder',F,f0);
  const sw=pg.locator('.lib [data-swatch]').first(),head=async()=>{await sw.click({button:'right'});await sl(200);return (await pg.locator('.c-menu-picker .c-menu-head').first().textContent()).split(' · ')[0]},menu=t=>pg.locator('.c-menu-picker .c-menuitem',{hasText:t});
  const n0=await head();ok('never renamed: no Reset name',await menu('Reset name').count()===0);await menu('Rename').click();await sl(250);await pg.keyboard.type('Zed');await pg.keyboard.press('Enter');await sl(200);await head();await menu('Reset name').click();await sl(200);const n1=await head();ok('swatch menu Reset name',n1===n0,[n0,n1])},
};
const want=process.argv.slice(2);Promise.all(Object.keys(T0).filter(k=>!want.length||want.includes(k)).map(k=>run(k,T0[k])));
