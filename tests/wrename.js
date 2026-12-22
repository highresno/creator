// Every name the user can change: double-click = the inline field, left aligned where the text stood (src/rename.js).
// node wrename.js [timeline|props|media|nodes|shell]   no argument = all, in parallel
const run=require('./_rename.js');
const T={
timeline:async({pg,sl,add,ok,ren})=>{await add(pg,'Overlay');const L=()=>pg.evaluate(()=>__d.layers.map(l=>l.name).join());const nm=()=>pg.locator('[data-rn^="layer:"]').filter({visible:true});
  const clip=pg.locator('.tl-bar [data-rn^="layer:"]');await ren('clip name',clip,'Alpha',{shot:'clip'});ok('clip renamed',await L()==='Alpha',await L());
  ok('no rows opened',await pg.locator('.tl-name.sub').count()===0);
  await ren('clip name, click outside keeps',clip,'Beta',{key:'out'});ok('outside keeps',await L()==='Beta',await L());
  await ren('clip name, Esc',clip,'Nope',{key:'Escape'});ok('Esc cancels',await L()==='Beta',await L());
  const b=await pg.locator('.tl-bar').boundingBox();await pg.evaluate(()=>{__d.setT(100);__d.setKey(__d.layers[0],'position',100)});
  await pg.mouse.dblclick(b.x+b.width-60,b.y+b.height/2,{delay:30});await sl(500);ok('rest of the clip still opens its rows',await pg.locator('.tl-name.sub').count()>0);
  await pg.mouse.dblclick(b.x+b.width-60,b.y+b.height/2,{delay:30});await sl(500);
  await pg.mouse.move(b.x+b.width-60,b.y+8);await pg.keyboard.press('F2');await sl(200);const at=await pg.evaluate(()=>[!!document.querySelector('.c-rename'),!!document.querySelector('.dlg')]);ok('F2 inline, no dialog',at[0]&&!at[1],at);await pg.keyboard.type('Gamma');await pg.keyboard.press('Enter');await sl(300);ok('F2 renamed',await L()==='Gamma',await L());
  await pg.keyboard.press('Control+z');await sl(300);ok('undo',await L()==='Beta',await L());
  const b2=await pg.locator('.tl-bar').boundingBox();await pg.mouse.click(b2.x+b2.width-60,b2.y+8,{button:'right'});await sl(200);await pg.locator('.menu .ml',{hasText:'Rename'}).click();await sl(250);ok('clip menu Rename inline',await pg.locator('.c-rename').count()===1);await pg.keyboard.press('Escape');
  const tr=await pg.evaluate(()=>__d.layers[0].track);await ren('track name',pg.locator(`[data-rn="track:${tr}"]`),'Hero');const t=pg.locator(`[data-rn="track:${tr}"]`);ok('track renamed',await t.textContent()==='Hero');
  await pg.mouse.move(b.x+20,b.y+60);await pg.keyboard.press('Control+z');await sl(300);ok('track undo',await t.textContent()==='T'+(tr+1),await t.textContent());
  await ren('empty track',pg.locator('.tl-name.empty [data-rn^="track:"]').first(),'Spare');ok('empty track renamed',await pg.locator('.tl-tn',{hasText:'Spare'}).count()===1);
  const r=await pg.locator('.tl-ruler').boundingBox();await pg.evaluate(()=>__d.setT(20));await pg.mouse.move(r.x+r.width*.6,r.y+5);await pg.keyboard.press('Shift+M');await sl(200);
  await pg.keyboard.press('F2');await sl(200);await pg.keyboard.type('Drop');await pg.keyboard.press('Enter');await sl(300);await ren('marker name',pg.locator('.mk-lane .mk-n'),'Beat');ok('marker renamed',await pg.locator('.mk-lane .mk-n').textContent()==='Beat');
  // zoomed / playing: the field survives a timeline that rebuilds under it
  await pg.mouse.dblclick((await clip.boundingBox()).x+8,(await clip.boundingBox()).y+6,{delay:30});await sl(200);await pg.evaluate(()=>{for(let i=0;i<5;i++)__d.setT(30+i)});await sl(300);ok('survives rebuild',await pg.locator('.c-rename').count()===1);await pg.keyboard.press('Escape')},
props:async({pg,sl,add,ok,ren})=>{await add(pg,'Overlay');const b=await pg.locator('.tl-bar').boundingBox();await pg.mouse.click(b.x+b.width-60,b.y+8);await sl(400);
  await ren('layer title',pg.locator('#props .srcname.ttl .lnt'),'My layer',{shot:'title'});ok('layer renamed',await pg.evaluate(()=>__d.layers[0].name)==='My layer');
  await ren('media name beside it',pg.locator('#props .lnsub'),'Media X');ok('media renamed, layer kept',await pg.evaluate(()=>CreateMedia.list().some(m=>m.name==='Media X')&&__d.layers[0].name==='My layer'));
  const cmd=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(400);await pg.locator('.search .si').first().click();await sl(600)};
  await cmd('gaussian blur');const fx=()=>pg.evaluate(()=>__d.layers[0].effects[0].name||null);
  await ren('effect in the list',pg.locator('.plrow [data-rn^="fx:"]'),'Soft',{shot:'effect'});ok('effect renamed',await fx()==='Soft',await fx());
  await pg.locator('.plrow',{hasText:'Soft'}).click({button:'right'});await sl(200);await pg.locator('.menu .ml',{hasText:'Rename'}).click();await sl(300);ok('effect menu Rename works with one picked',await pg.locator('.c-rename').count()===1);await pg.keyboard.type('Glow');await pg.keyboard.press('Enter');await sl(300);ok('via menu',await fx()==='Glow',await fx());
  await pg.keyboard.down('Control');for(let i=0;i<2;i++){await pg.mouse.click(b.x+b.width-60,b.y+8);await sl(90)}await pg.keyboard.up('Control');await sl(600);
  const rows=()=>pg.locator('.tl-name.sub').count(),n0=await rows();await ren('effect group in the timeline',pg.locator('.tl-name.grp [data-rn^="fx:"]'),'Haze');ok('effect renamed in timeline',await fx()==='Haze',await fx());ok('group stays as it was',await rows()===n0,[n0,await rows()]);
  await pg.keyboard.press('Control+z');await sl(300);ok('effect undo',await fx()==='Glow',await fx());
  await pg.mouse.move(1400,600);const fx1=pg.locator('.plrow [data-rn^="fx:"]');await fx1.click();await pg.keyboard.press('Control');await pg.locator('.plrow',{hasText:'Transform'}).click({modifiers:['Control']});await sl(300);
  if(await pg.locator('.fxname [data-rn]').count())await ren('effect heading (two picked)',pg.locator('.fxname [data-rn]'),'Head');else ok('effect heading',false,'not shown')},
comp:async({pg,sl,add,ok,ren})=>{await add(pg,'Overlay');const names=()=>pg.evaluate(()=>[document.querySelector('.vh-comp b').textContent,CreateMedia.list().find(m=>m.type==='comp').name].join('|'));
  await pg.evaluate(()=>{__d.selSet.clear();__d.run('x.sel=null;x.panelBuild()')});await sl(300);
  await ren('comp title in Properties',pg.locator('#props .srcname.ttl .lnt'),'Intro',{shot:'comptitle'});ok('comp + media follow',await names()==='Intro|Intro',await names());
  await ren('comp picker over the viewer',pg.locator('.vh-comp b'),'Main',{shot:'comppicker'});ok('all follow',await names()==='Main|Main',await names());
  ok('Properties follows',await pg.locator('#props .srcname.ttl .lnt').textContent()==='Main');
  await pg.locator('.vh-comp b').click();await sl(700);ok('one click still opens the list',await pg.locator('.menu').count()===1);await pg.keyboard.press('Escape');await pg.mouse.click(700,700);await sl(200);
  await pg.evaluate(()=>CreateMedia.rename(CreateMedia.list().find(m=>m.type==='comp').id,'FromMedia'));await sl(500);ok('renamed in media, viewer follows',await names()==='FromMedia|FromMedia',await names());
  await sl(1500);await pg.reload();await sl(2000);ok('name survives a reload',await names()==='FromMedia|FromMedia',await names())},
media:async({pg,sl,add,ok,ren})=>{await add(pg,'Overlay');await pg.evaluate(()=>CreateShowEditor('media'));await sl(900);const list=()=>pg.evaluate(()=>CreateMedia.list().map(m=>m.name).join());
  for(const view of ['grid','list']){await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type('Media: '+view);await sl(300);await pg.keyboard.press('Enter');await sl(500);
    const item=t=>pg.locator('#mediaHost #content [data-rn^="media:"]').filter({hasText:t}).first();
    await ren(view+': image',item('Overlay'),'Overlay '+view,{shot:'media-'+view});ok(view+' image renamed',(await list()).includes('Overlay '+view),await list());
    await ren(view+': video',item('Test video'),'Test video '+view);
    await ren(view+': comp',item('Comp 1'),'Comp 1 '+view);ok(view+' comp renamed and viewer follows',(await pg.locator('.vh-comp b').textContent()).endsWith(view),await list())}
  const it=pg.locator('#mediaHost #content [data-rn^="media:"]').filter({hasText:'Overlay'}).first();await it.click();await sl(600);const d=pg.locator('#mediaHost .dn [data-rn]').first();if(await d.count())await ren('details name',d,'Detail');else ok('details name',false,'panel closed');
  ok('details renamed',(await list()).includes('Detail'),await list());
  await pg.locator('#bNewBin').first().click();await sl(300);ok('new bin opens its name',await pg.locator('.c-rename').count()===1);await pg.keyboard.type('Stock');await pg.keyboard.press('Enter');await sl(400);
  await ren('bin',pg.locator('[data-rn^="bin:"]').filter({hasText:'Stock'}),'Plates');ok('bin renamed',await pg.locator('[data-rn^="bin:"]').filter({hasText:'Plates'}).count()===1);
  await pg.locator('#mediaHost .si').first().click();await sl(400);
  // the rest of a comp still opens it on a double-click
  await pg.evaluate(()=>{window.__opened=0;const f=CreateMedia.onOpenComp;CreateMedia.onOpenComp=i=>{window.__opened++;f(i)}});await pg.locator('#mediaHost [data-id]').filter({hasText:'Comp 1'}).locator('.mini').first().dblclick();await sl(400);ok('comp thumbnail still opens it',await pg.evaluate(()=>window.__opened)===1)},
nodes:async({pg,sl,add,ok,ren})=>{await add(pg,'Overlay');const b=await pg.locator('.tl-bar').boundingBox();await pg.mouse.click(b.x+b.width-60,b.y+8);await sl(400);
  const cmd=async(q,x=600,y=300)=>{await pg.mouse.move(x,y);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(400);await pg.locator('.search .si').first().click();await sl(600)};
  await cmd('effect nodes');await pg.evaluate(()=>CreateShowEditor('nodes'));await sl(900);const G=pg.locator('#props [data-rn^="graph:"]'),H=pg.locator('.ng-head [data-rn^="graph:"]');
  await ren('graph in Properties',G,'Look');ok('graph renamed in both',await G.textContent()==='Look'&&await H.textContent()==='Look');
  await ren('graph in the panel head',H,'Grade');ok('graph renamed again',await G.textContent()==='Grade',await G.textContent());
  await pg.locator('.ng-head .ngsel svg').first().click();await sl(600);ok('the arrow still opens the list',await pg.locator('.ngdrop').count()===1);await pg.keyboard.press('Escape');
  const v=await pg.locator('.ng-view').boundingBox();await cmd('gaussian',v.x+v.width*.5,v.y+50);await pg.locator('.ng-p .plabel').first().click({button:'right'});await sl(200);await pg.locator('.menu .ml',{hasText:'Expose'}).click();await sl(500);
  const inN=()=>pg.locator('#props [data-rn^="input:"]').textContent();
  await ren('input in Properties',pg.locator('#props [data-rn^="input:"]'),'Softness');ok('input renamed',await inN()==='Softness');
  await ren('input in the side list',pg.locator('.ng-ins [data-rn^="input:"]'),'Amount A');ok('input renamed 2',await inN()==='Amount A');
  await ren('input on its node',pg.locator('.ng-node [data-rn^="input:"]'),'Amount B',{shot:'nodes'});ok('input renamed 3',await inN()==='Amount B');
  await cmd('add frame',v.x+v.width*.3,v.y+60);await pg.mouse.move(v.x+20,v.y+v.height-20);await pg.keyboard.press('f');await sl(400);await ren('frame',pg.locator('.ng-fhd [data-rn]'),'Blur part');ok('frame renamed',await pg.locator('.ng-fhd [data-rn]').textContent()==='Blur part')},
text:async({pg,sl,ok,ren})=>{await pg.mouse.move(600,300);const cmd=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(400);await pg.keyboard.press('Enter');await sl(900)};
  await cmd('new text');await pg.keyboard.type('Hello');await pg.keyboard.press('Escape');await sl(500);const b=await pg.locator('.tl-bar').first().boundingBox();await pg.mouse.click(b.x+b.width-40,b.y+8);await sl(500);
  await ren('text layer title',pg.locator('#props .srcname.ttl .lnt'),'Headline');ok('text layer renamed',await pg.evaluate(()=>__d.layers[0].name)==='Headline',await pg.evaluate(()=>__d.layers.map(l=>l.name)));
  await ren('text clip name',pg.locator('.tl-bar [data-rn^="layer:"]').first(),'Title');ok('text clip renamed',await pg.evaluate(()=>__d.layers[0].name)==='Title');
  await cmd('text animator');const a=pg.locator('.plrow [data-rn^="fx:"]').last();await ren('text animator',a,'Fly in');ok('animator renamed',await pg.evaluate(()=>__d.layers[0].effects.some(e=>e.name==='Fly in')),await pg.evaluate(()=>__d.layers[0].effects.map(e=>e.effect+':'+e.name)))},
shell:async({pg,sl,ok,ren})=>{await ren('layout tab',pg.locator('.ltab [data-rn]').nth(1),'Wide');ok('layout renamed',await pg.locator('.ltab [data-rn]').nth(1).textContent()==='Wide');
  await pg.locator('.ltab [data-rn]').first().click();await sl(600);await pg.evaluate(()=>CreatePicker.open({anchor:document.querySelector('.vh-comp'),hex:'#808080',onChange(){},onClose(){window.__closed=1}}));await sl(500);
  await ren('swatch folder',pg.locator('.lib-folder [data-rn]'),'Brand',{shot:'folder'});ok('folder renamed, picker still open',await pg.locator('.lib-folder [data-rn]').textContent()==='Brand'&&!await pg.evaluate(()=>window.__closed));
  await pg.locator('.lib [data-swatch]').first().click({button:'right'});await sl(200);await pg.locator('.c-menu-picker .c-menuitem',{hasText:'Rename'}).click();await sl(250);ok('swatch Rename inline',await pg.locator('.c-rename').count()===1);await pg.keyboard.type('Ink');await pg.keyboard.press('Enter');await sl(200);
  await pg.locator('.lib [data-swatch]').first().click({button:'right'});await sl(200);ok('swatch renamed',(await pg.locator('.c-menu-picker .c-menu-head').first().textContent()).startsWith('Ink'))},
};
const want=process.argv.slice(2);Promise.all(Object.keys(T).filter(k=>!want.length||want.includes(k)).map(k=>run(k,T[k])));
