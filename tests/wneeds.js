// A command that can do nothing now is grey (src/cmdneeds.js). In several projects, over each panel, EVERY command is run:
// a white one must change something, a grey one must change nothing. New commands are covered by themselves.
// Usage: node wneeds.js [scene ...] [1/3 = only the first third] [/mask. = only commands whose id starts so, after a fix] (none = all, ten minutes; build with build.py --test, dist/ on port 8766)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
const SOLID="compNew();lyNew('Solid');",KEYS="setT(20);for(const g of ['position','scale'])keyGroup(sel,g,true);setT(40);";
const GRAPH="CreateShowEditor('nodes');ngNewOnLayers();ngDraw(true);";
const SCENES={ // panel under the pointer, how to get there, only = just the commands that belong to that panel
  nocomp:['timeline',''],
  empty:['timeline','compNew();setT(15)'],
  closed:['timeline','compNew();compNew();compTabClose(compTabs().map(c=>c.id))'],
  tabs:['timeline','compNew();compNew()',0],
  emptyviewer:['viewer','compNew()',1],
  emptyprops:['properties','compNew()',1],
  unselected:['timeline',SOLID+"lyNew('Empty');selList([]);sel=null;panelBuild();setT(15)"],
  selected:['timeline',SOLID+'setT(15)'],
  outside:['timeline',SOLID+'layers[0].out=30;setT(40)',1],
  viewer:['viewer',SOLID+"setT(15);rgAdd('x')",1],
  rich:['timeline',SOLID+"lyNew('Solid');"+KEYS+"sel.px+=30;sel.rot=20;sel.sx=.5;setAnchorKeep(sel,3,3);lyParentTo([sel],layers[0].uid);sel.muted=false;mkAdd();sel.effects.push(newInstance('gaussian_blur'));P.selected=sel.effects[0].uid;tlKsel=new Set([kid(sel,'position',20)]);tlSoloToggle();panelBuild();setT(41)"],
  camera:['viewer',SOLID+'c3NewCamera();setT(15)',1],
  freeview:['viewer',SOLID+'c3NewCamera();sel.px+=300;c3FreeSet(true);selList([layers[0]]);setT(15)',1],
  props:['properties',SOLID+"sel.effects.push(newInstance('gaussian_blur'));const u=sel.effects[0].uid;exPut(sel,exGroupOf('fx.'+u+'.radius'),{src:'50',on:true});P.selected=u;panelBuild()",1],
  nested:['timeline',SOLID+"ncPrecompose();setT(15)"],
  layergroup:['timeline',SOLID+"lyNew('Solid');tgNew();lyNew('Solid');setT(15)"],
  text:['viewer',"compNew();txNew(null);txEnd();setT(15)",1],
  paint:['timeline',SOLID+"ViewTools.set('brush');const o={x:300,y:300,sx:0,sy:0},h=pdDown({clientX:0,clientY:0},o);h.up({},o);setT(15)"],
  shape:['viewer',"compNew();lyNew('Vector');vcAddShape(sel,'rect',()=>({sh_x:900,sh_y:700,sh_w:400,sh_h:300}),'new rectangle');setT(15)",1],
  path:['viewer',"compNew();lyNew('Vector');vcAddShape(sel,'path',()=>({sh_x:900,sh_y:700,sh_path:vpRect(400,300)}),'new path');setT(15)",1],
  mask:['viewer',SOLID+"mskDraw(sel,'rect',{sh_x:900,sh_y:700});setT(15)",1],
  locked:['timeline',SOLID+"tlTrkToggle([sel.track],'locked')"],
  nograph:['nodes',"compNew();CreateShowEditor('nodes')",1],
  graph:['nodes',SOLID+GRAPH,1],
  media:['media',"CreateShowEditor('media')",1],
  bin:['media',"CreateShowEditor('media');return new Promise(ok=>setTimeout(()=>{const r=document.getElementById('mediaHost').shadowRoot;r.getElementById('bNewBin').click();r.querySelector('[data-bin]').click();ok()},300))",0],
  mediasearch:['media',"CreateShowEditor('media');return new Promise(ok=>setTimeout(()=>{const q=[...document.querySelectorAll('*')].find(e=>e.shadowRoot&&e.shadowRoot.getElementById('q')).shadowRoot.getElementById('q');q.value='a';q.dispatchEvent(new Event('input'));ok()},300))",0],
  io:['nodes',SOLID+GRAPH+"ngSel=new Set(ngTarget().g.nodes.map(n=>n.id));ngDraw(true)",1],
  node:['nodes',SOLID+GRAPH+"ngEdit('add',g=>{const n=ngNewNode(g,'gaussian_blur',320,0);n.inp.in=g.nodes[0].id;ngSel=new Set([ngNewNode(g,'math',320,200).id]);ngCopy();ngSel=new Set([n.id])})",1],
  nodes:['nodes',SOLID+GRAPH+"ngEdit('add',g=>{const a=ngNewNode(g,'gaussian_blur',320,0),b=ngNewNode(g,'math',320,200),c=ngNewNode(g,'gaussian_blur',620,0);a.inp.in=g.nodes[0].id;ngSel=new Set([a.id,c.id])})",1],
  group:['nodes',SOLID+GRAPH+"ngEdit('add',g=>{const a=ngNewNode(g,'gaussian_blur',320,0);a.inp.in=g.nodes[0].id;ngSel=new Set([a.id])});ngMakeGroup();ngLeave()",1],
};
const HOST={media:'#mediaHost',timeline:'#timelineHost',viewer:'#viewerHost',properties:'#propsHost',nodes:'#nodesHost'};
// grey although the bare function would still flip a setting nobody can see now, or open a list with nothing in it to pick
const SETTING=/^(view\.(rulers|pixel_grid|dots|frame|actual)|guide\.|rguide\.|layer\.solo_viewer|text\.tool|media\.|time\.|timeline\.frame|edit\.deselect|paint\.onion|(comp\.switch|layer\.parent|km\.marker)$)/;
// white on purpose: whether it moves anything depends on what is there
const MAYBE=/^(nodes\.(arrange|link_picked|select_linked|select_all|open_panel)|marker\.select_all|view\.frame|view\.actual|timeline\.frame|tool\.)/;
const SIG=`(()=>{const q=document.body.cloneNode(true);for(const x of q.querySelectorAll('#toast,#vtoast,#tip,script,style,canvas,video'))x.remove();
  const mb=document.getElementById('mediaHost');
  return JSON.stringify([__h.state(),q.innerHTML.replace(/ (style|data-mk)="[^"]*"/g,''),mb&&mb.shadowRoot.querySelector('#mb').className,mb&&mb.shadowRoot.querySelector('#side')?.innerHTML,JSON.stringify({...localStorage}),T,!!playing,JSON.stringify(cam),JSON.stringify(tl),
    [...selSet].map(L=>L.uid),sel&&sel.uid,[...ngSel],[...mkSel],[...tlKsel],[...kmFxSolo],[...kmNgSolo],tlSolo&&[...tlSolo].map(L=>L.uid),JSON.stringify(ngClip),JSON.stringify(drvClip),tlClip&&tlClip.length,ToolPie.on,comp.rs,comp.re,ngPin,JSON.stringify(S),!!tlG,!!mv,txToolOn,window.__calls,JSON.stringify(anim)])})()`;
const PAGES=4; // pages at work at the same time; each command that changed something gets a fresh page
(async()=>{
  const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']}),args=process.argv.slice(2),part=args.find(a=>/^\d+\/\d+$/.test(a)),only=args.filter(a=>a[0]==='/').map(a=>a.slice(1)),want=args.filter(a=>a!==part&&a[0]!=='/');let bad=0,ran=0;
  const fail=m=>{bad++;process.exitCode=1;console.log('FAIL '+m)};
  async function opened(name){const [panel,setup]=SCENES[name],cx=await b.newContext({viewport:{width:1400,height:900}}),pg=await cx.newPage();
    pg.on('pageerror',e=>fail(name+' page error '+e.message));pg.on('dialog',d=>d.dismiss());
    await pg.route('**/*',r=>r.request().url().startsWith('http://localhost')?r.continue():r.abort()); // no web fonts: nothing to wait for
    await pg.goto('http://localhost:8766/test.html');await pg.waitForFunction(()=>window.__ng&&window.CreateMedia&&CreateMedia.list);
    const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
    await pg.evaluate(()=>{window.__calls=0;const c=()=>{window.__calls++};window.confirm=()=>{c();return false};HTMLInputElement.prototype.click=c});
    await ev('(()=>{'+setup+'})()');if(panel==='nodes')await ev('void(ngTarget()&&ngDraw(true))');await sl(350);const r=await pg.locator(HOST[panel]).boundingBox();
    const f=name==='props'&&await ev("(()=>{const r=[...document.querySelectorAll('#propsHost .prow')].find(r=>r._ctx&&r._ctx.addr&&r._ctx.addr.k.endsWith('.radius')).querySelector('.num,input').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]})()");
    await pg.mouse.move(5,5);await pg.mouse.move(...(f||[r.x+r.width*.6,r.y+r.height*.7]));await sl(80);await ev('kmSearchOpen()');await ev('kmSearchClose()');
    for(let last='',same=0,i=0;same<3&&i<60;i++){await sl(60);const now=await ev(SIG);same=now===last?same+1:0;last=now} // the page is at rest before anything is measured
    return {ev,close:()=>cx.close()}}
  const queues=[];
  for(const name of Object.keys(SCENES)){if(want.length&&!want.includes(name))continue;const {ev,close}=await opened(name);
    const gaps=await ev("COMMANDS.filter(c=>kmNeedOf(c.id)==null||kmCmdLook(c).icon===ICON.terminal).map(c=>c.id)");if(gaps.length)fail(name+' commands without a condition or an icon: '+gaps);
    const twice=await ev("COMMANDS.map(c=>c.id).filter((id,i,a)=>a.indexOf(id)!==i)");if(twice.length)fail(name+' same id twice: '+twice);
    const list=await ev(`COMMANDS.filter(c=>!c.hidden&&kmFits({kind:'command',id:c.id})&&(${!SCENES[name][2]}||c.panels)).map(c=>[c.id,!!kmWhy(c.id,kmCtx)])`).then(l=>only.length?l.filter(([id])=>only.some(p=>id.startsWith(p))):l);
    console.log(`${name}: ${list.filter(x=>!x[1]).length} white, ${list.filter(x=>x[1]).length} grey`);await close();
    const grey=list.filter(x=>x[1]),white=list.filter(x=>!x[1]);queues.push([name,grey]);for(let i=0;i<white.length;i+=8)queues.push([name,white.slice(i,i+8)])}
  if(part){const [i,n]=part.split('/').map(Number);queues.splice(0,queues.length,...queues.filter((q,k)=>k%n===i-1))}
  async function work(){for(let q;q=queues.shift();){const [name,list]=q;let p=null;
    for(const [id] of list){p=p||await opened(name);const {ev}=p;
      const why=await ev(`kmWhy('${id}',kmCtx)`),on=await ev(`(c=>!!(c.checked&&c.checked()))(COMMANDS.find(c=>c.id==='${id}'))`);ran++;
      const a=await ev(SIG);let threw='';await ev(`void COMMANDS.find(c=>c.id==='${id}').run()`).catch(e=>{threw=e.message.split('\n')[0]});await sl(90);const did=a!==await ev(SIG).catch(()=>'gone');
      if(threw)fail(`${name}: ${id} threw ${threw}`);
      if(!why&&!did&&!on&&!MAYBE.test(id))fail(`${name}: ${id} is white but does nothing`);
      if(why&&did&&!SETTING.test(id))fail(`${name}: ${id} is grey (${why}) but does something`);
      if(did){await p.close();p=null}}
    if(p)await p.close()}}
  await Promise.all(Array.from({length:PAGES},work));
  console.log(bad?bad+' failed':'PASS '+ran+' runs');await b.close()})();
