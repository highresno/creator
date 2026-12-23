// drag to reorder (src/reorder.js) with a real mouse: Properties effects, timeline effect rows, tracks, Nodes inputs
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const SHOT=process.env.SHOT; // SHOT=dir also saves pictures
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
const media=require('./_media.js');await media(pg,'Test video');await media(pg,'Overlay');
let bad=0;const ok=(n,v,x)=>{if(!v)bad++;console.log((v?'ok   ':'FAIL ')+n+(x===undefined?'':' '+JSON.stringify(x)))};
const shot=async n=>{if(SHOT)await pg.screenshot({path:SHOT+'/'+n+'.png'})};
const at=async(sel,fx=.4)=>pg.$eval(sel,(e,fx)=>{const r=e.getBoundingClientRect();return [r.left+r.width*fx,r.top+r.height/2,r.height]},fx);
const drag=async(from,dy,o={})=>{await pg.mouse.move(from[0],from[1]);await pg.mouse.down();await sl(60);await pg.mouse.move(from[0]+(o.dx||0),from[1]+dy,{steps:o.steps||12});await sl(260);if(o.mid)await o.mid();if(o.hold)return;await pg.mouse.up();await sl(420)};
const clean=()=>pg.evaluate(()=>document.querySelectorAll('.sr-slot,.sr-item,.sr-lift,.sr-glide,.sr-host,.sr-chip').length===0&&!document.body.classList.contains('sorting'));
// ---- Properties
await pg.evaluate(()=>{__ng.sel([__d.layers.at(-1)]);__ng.addFx(['gaussian_blur','curves','gradient_map','map_range'])});await sl(300);
let fx=()=>pg.evaluate(()=>[...__d.selSet][0].effects.map(e=>e.effect));
const uid=async i=>pg.evaluate(i=>[...__d.selSet][0].effects[i].uid,i);const row=async i=>`.plrow[data-key="${await uid(i)}"]`;
const start=await fx();ok('four effects',start.length===4,start);
ok('divider between Transform and effects',await pg.evaluate(()=>{const d=document.querySelector('.pldiv');return d&&d.previousSibling.dataset.key==='transform'&&d.nextSibling.classList.contains('plrow')}));
let H=(await at(await row(0)))[2];
await drag(await at(await row(0)),H*2,{mid:async()=>{await shot('properties');
  ok('ghost + lifted row while dragging',await pg.evaluate(()=>document.querySelectorAll('.pllist .sr-slot.on').length===1&&document.querySelectorAll('.pllist .sr-lift').length===1));ok('not changed before release',(await fx()).join()===start.join())}});
const [A,B,C,D]=start;ok('first moved down two',(await fx()).join()===[B,C,A,D].join(),await fx());ok('cleaned up',await clean());
await pg.evaluate(()=>__d.undo());await sl(150);ok('one undo',(await fx()).join()===start.join());
await drag(await at(await row(3)),-600);ok('last to top, stops at the divider',(await fx()).join()===[D,A,B,C].join(),await fx());await pg.evaluate(()=>__d.undo());await sl(150);
await drag(await at(await row(1)),H*.4);ok('less than half a row = stays',(await fx()).join()===start.join());
await drag(await at(await row(0)),H*.6);ok('a little more than half = moves one',(await fx()).join()===[B,A,C,D].join());await pg.evaluate(()=>__d.undo());await sl(150);
await drag(await at(await row(0)),H*2,{hold:true});await pg.mouse.down({button:'right'});await sl(60);await pg.mouse.up({button:'right'});await pg.mouse.up();await sl(400);
ok('right-click cancels, no menu',(await fx()).join()===start.join()&&await clean()&&await pg.evaluate(()=>![...document.querySelectorAll('.menu,.c-menu')].some(m=>m.offsetParent||m.getClientRects().length)));await sl(700);
await drag(await at(await row(0)),H*2,{hold:true});await pg.keyboard.press('x');await pg.keyboard.press('Escape');await sl(300);await pg.mouse.up();await sl(100);ok('X ignored, Esc cancels',(await fx()).join()===start.join()&&await clean());
await drag(await at('.plrow[data-key="transform"]'),H*3);ok('Transform is fixed',(await fx()).join()===start.join()&&await clean());
await pg.click(await row(0));await sl(400);await pg.keyboard.down('Control');await pg.click(await row(2));await pg.keyboard.up('Control');await sl(200);
await drag(await at(await row(2)),H*3,{mid:()=>shot('properties-two')});ok('two picked travel together',(await fx()).join()===[B,D,A,C].join(),await fx());
ok('both still picked',await pg.evaluate(()=>document.querySelectorAll('.plrow.sel').length)===2);
await pg.click(await row(2));await sl(300);ok('a click picks one alone',await pg.evaluate(()=>document.querySelectorAll('.plrow.sel').length)===1);await pg.evaluate(()=>__d.undo());await sl(200);
// ---- timeline effect rows
await pg.evaluate(()=>__ng.ev("(()=>{const L=[...selSet][0];for(const e of L.effects)tlRowSet(L).add('grp:fx:'+e.uid);tlRender(true)})()"));await sl(300);
const grp=async i=>`.tl-name.grp[data-g="grp:fx:${await uid(i)}"]`;
await pg.click(await grp(0));await sl(450);ok('a click opens the group',await pg.$eval(await grp(0),e=>e.classList.contains('exp')));
H=(await at(await grp(1)))[2];await drag(await at(await grp(3)),-H*1.7,{mid:()=>shot('timeline-effects')});ok('timeline: last effect up two (rows only)',(await fx()).join()===[A,D,B,C].join()||(await fx()).join()===[A,B,D,C].join(),await fx());
ok('drag does not open the group',!await pg.$eval(await grp((await fx()).indexOf(D)),e=>e.classList.contains('exp')));await pg.evaluate(()=>__d.undo());await sl(200);
// the open first group is above the view: the last effect is held at the top edge until the rows have scrolled there
{const p=await at(await grp(3)),top=await pg.$eval('.tl-names',e=>e.getBoundingClientRect().top),y=()=>pg.evaluate(()=>__d.tlv.y0),y0=await y();
 await pg.mouse.move(p[0],p[1]);await pg.mouse.down();await pg.mouse.move(p[0],top+4,{steps:10});await sl(1500);await shot('timeline-scroll');await pg.mouse.up();await sl(400);
 ok('timeline scrolls at the edge, view stays there',await y()<y0,[y0,await y()]);ok('last effect first, over an open group',(await fx()).join()===[D,A,B,C].join(),await fx());await pg.evaluate(()=>__d.undo());await sl(200);
 await drag(await at(await grp(0)),H*1.2);ok('an open group moves with its rows',(await fx()).join()===[B,A,C,D].join(),await fx());await pg.evaluate(()=>__d.undo());await sl(200)}
// ---- tracks: T1 over T2 and the empty T3
await pg.evaluate(()=>__ng.ev('for(const L of layers)tlRowSet(L).clear();0'));await pg.evaluate(()=>{__d.layers.forEach((L,i)=>L.track=i);__ng.sel([])});await sl(100);await pg.evaluate(()=>__ng.ev('tlFit();0'));await sl(600);
const tr=()=>pg.evaluate(()=>__d.layers.map(L=>L.name+L.track).sort().join());const t0=await tr();
H=(await at('.tl-name[data-track="0"]'))[2];await drag(await at('.tl-name[data-track="0"]',.3),-H*2,{mid:()=>shot('tracks')});
ok('T1 up two: the others slide down (not a swap)',t0==='Overlay1,Test video0'&&await tr()==='Overlay0,Test video2',await tr());
await pg.evaluate(()=>__d.undo());await sl(200);ok('undo tracks',await tr()===t0);
// ---- Nodes inputs
await pg.setViewportSize({width:1600,height:1400});await sl(300); // room for a few rows
await pg.evaluate(()=>{__ng.sel([__d.layers[0]]);__ng.cmd('nodes.new_graph').run();__ng.show()});await sl(600);
await pg.evaluate(()=>{const g=__ng.t().g;for(let i=1;i<=30;i++)g.inputs.push({id:'z'+i,pid:'z_'+i,name:'Value '+i,type:'number',p:{id:'radius',type:'number',default:10,min:0,softMax:100,unit:'px'},def:i});__ng.draw()});await sl(300);
const inp=()=>pg.evaluate(()=>__ng.t().g.inputs.map(x=>x.id).join());const i0=await inp();const ir=i=>`.ng-inrow[data-id="z${i}"]`;H=(await at(ir(1)))[2];
await drag(await at(ir(1),.3),H*2,{mid:()=>shot('inputs')});ok('input down two',(await inp()).startsWith('z2,z3,z1,z4'),(await inp()).slice(0,20));
await drag(await at(ir(2),.25),H*1.1);ok('input next to its value field',(await inp()).startsWith('z3,z2'));
{const p=await at(ir(1),.3),s=await pg.$eval('.ng-ins',e=>{const r=e.getBoundingClientRect();return [r.top,r.bottom]});await pg.mouse.move(p[0],p[1]);await pg.mouse.down();await pg.mouse.move(p[0],s[1]-3,{steps:10});await sl(1800);const st=await pg.$eval('.ng-ins',e=>e.scrollTop);await shot('inputs-scroll');await pg.mouse.up();await sl(400);
 ok('scrolls at the edge',st>100,Math.round(st));ok('landed far down',(await inp()).split(',').indexOf('z1')>15,(await inp()).split(',').indexOf('z1'))}
await pg.$eval('.ng-ins',e=>e.scrollTop=0);{const n0=await pg.evaluate(()=>__ng.t().g.nodes.length),before=await inp(),p=await at(ir(3),.3),v=await at('.ng-view',.5);await pg.mouse.move(p[0],p[1]);await pg.mouse.down();await pg.mouse.move(v[0],v[1],{steps:12});await sl(200);await shot('inputs-canvas');await pg.mouse.up();await sl(400);
 ok('dropped on the canvas = input node, order kept',await pg.evaluate(()=>__ng.t().g.nodes.length)===n0+1&&(await inp())===before)}
ok('cleaned up',await clean());ok('no page errors',!errs.length,errs);console.log(bad?'FAIL '+bad:'PASS');await b.close();process.exit(bad?1:0)})().catch(e=>{console.error(e);process.exit(1)});
