// the viewer's tool registry (src/tools.js): press, drag, cancel, right-click, hover, keys, Esc, switching, T and comp change
(async()=>{const {pg,sl,X,Y,ok,done}=await require('./_text')();const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
  await ev("compNew();lyNew('Solid');window.__l=[];const say=(...a)=>window.__l.push(a.join(' '));ViewTools.onChange(id=>say('now',id));ViewTools.add({id:'probe',label:'Probe',key:'J',group:'g',on:()=>say('on'),off:()=>say('off'),changed:()=>say('changed'),hover:()=>say('hover'),dbl:()=>say('dbl'),menu:()=>say('menu'),leave:()=>say('leave'),quiet:true,keydown:e=>e.code==='KeyX'&&(say('x'),true),down:(e,p)=>{say('down',Math.round(p.x),e.altKey);return {move:()=>say('move'),up:()=>say('up'),cancel:()=>say('cancel')}},right:e=>e.altKey&&{move:()=>say('rmove'),up:()=>say('rup'),cancel:()=>say('rcancel')},overlay:()=>say('overlay')});void 0");
  const log=async()=>{const l=await ev('window.__l.splice(0)');return l.filter((x,i)=>x!=='overlay'&&x!==l[i-1])};
  const n0=await ev('layers.length');await ev("ViewTools.set('probe')");ok('switch tells',(await log()).join()==='on,now probe');
  await pg.mouse.move(X(.5),Y(.5));await sl(100);ok('hover',(await log()).includes('hover'));
  await pg.mouse.down();await pg.mouse.move(X(.6),Y(.5),{steps:3});await pg.mouse.up();await sl(50);let l=await log();ok('drag',/^down -?\d+ false,move,up/.test(l.join()),l);
  await pg.mouse.down();await pg.mouse.move(X(.5),Y(.5),{steps:3});await pg.keyboard.press('Escape');await pg.mouse.up();l=await log();ok('Esc cancels the drag and keeps the tool',l.includes('cancel')&&!l.includes('up')&&await ev('ViewTools.cur')==='probe',l);
  await pg.mouse.down();await pg.mouse.move(X(.55),Y(.5),{steps:3});await pg.mouse.down({button:'right'});await pg.mouse.up({button:'right'});await pg.mouse.up();l=await log();ok('right-click cancels and opens nothing',l.includes('cancel')&&!l.includes('menu')&&!l.includes('up'),l);
  await sl(900);await pg.mouse.click(X(.5),Y(.5),{button:'right'});l=await log();ok('right-click = the tool\'s menu',l.includes('menu')&&await ev('!menuEl'),l);
  await pg.keyboard.down('Alt');await pg.mouse.down({button:'right'});await pg.mouse.move(X(.55),Y(.5),{steps:3});await pg.mouse.up({button:'right'});await pg.keyboard.up('Alt');l=await log();ok('right-drag',l.includes('rmove')&&l.includes('rup')&&!l.includes('menu'),l);
  const ax=await ev('sel.ax');await pg.keyboard.down('Alt');await pg.mouse.click(X(.45),Y(.4));await pg.keyboard.up('Alt');l=await log();ok('Alt+press goes to the tool, the anchor stays',l.some(x=>/^down .* true/.test(x))&&await ev('sel.ax')===ax,l);
  await pg.keyboard.press('x');l=await log();ok('its own key first',l.includes('x')&&await ev('layers.length')===n0,l);
  await pg.mouse.dblclick(X(.5),Y(.5));l=await log();ok('double-click',l.includes('dbl'),l);
  await ev("lyNew('Solid')");await sl(200);l=await log();ok('another layer is told',l.includes('changed'),l);
  await pg.keyboard.press('t');await sl(50);l=await log();ok('T takes over',l.join()==='off,now text'||l.join().includes('off')&&l.includes('now text'),l);ok('text tool on',await ev('txToolOn&&ViewTools.cur')==='text');
  await pg.keyboard.press('t');await sl(50);ok('T again = Selection',await ev('ViewTools.cur')==='select');
  await ev("ViewTools.set('probe')");await pg.keyboard.press('v');await sl(50);ok('V = Selection',await ev('ViewTools.cur')==='select');
  await ev("ViewTools.set('probe')");await pg.keyboard.press('Escape');await sl(50);ok('Esc = Selection',await ev('ViewTools.cur')==='select');
  await pg.mouse.click(X(.5),Y(.5));ok('Selection picks layers as before',await ev('!!sel'));ok('list',(await ev('ViewTools.list().map(t=>t.id).join()'))==='select,text,pen,direct,rect,ellipse,polygon,star,brush,eraser,probe');
  // G, R, S: the numbers stand beside the pointer, never under the tool box; a drawing tool still has its box
  const box=()=>pg.evaluate(()=>document.getElementById('toolbox').classList.contains('on'));
  for(const k of ['g','r','s']){await pg.mouse.move(X(.5),Y(.5));await sl(60);await pg.keyboard.press(k);await sl(60);await pg.mouse.move(X(.55),Y(.55),{steps:3});await sl(60);ok(k.toUpperCase()+': no box over the numbers',await ev('!!mv')&&!await box());await pg.keyboard.press('Escape');await sl(60)}
  await ev("ViewTools.set('pen')");await pg.mouse.move(X(.5),Y(.5));await sl(60);ok('a tool has its box',await box());await ev("ViewTools.set('select')");
  const an=await ev("(()=>{const c=shown(performance.now()),[ox,oy]=originOf(c),r=cv.getBoundingClientRect(),d=cv.width/r.width;return [r.left+(ox+sel.px*c.zoom)/d,r.top+(oy+sel.py*c.zoom)/d]})()");
  await pg.keyboard.down('Alt');await pg.mouse.move(...an);await sl(60);ok('Alt on the anchor lights it up, no box',await ev("gizHot&&gizHot.op")==='anchor'&&!await box());await pg.keyboard.up('Alt');
  await done()})();
