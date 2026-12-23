// Nodes: one Inputs node, sections (fold, on/off switch, order), hide in Properties, tooltip, new inputs from the list.
// Needs dist/ on 8766 (see README).
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(name,got,want)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',name,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
await require('./_media.js')(pg,'Test video');
const p=await pg.$eval('.tl-bar',b=>{const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(...p);await sl(300);
const add=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(250);await pg.keyboard.press('Enter');await sl(400)};
await add('effect nodes');await add('show effect nodes');await sl(400);
const menu=async(sel,label,nth=0)=>{await pg.locator(sel).nth(nth).click({button:'right'});await sl(150);await pg.locator('.menu .ml',{hasText:label}).first().click();await sl(300)};
// old project: Input and Inputs were two nodes
ok('an old graph gets one Inputs node',await E(()=>{const g={id:'old',nodes:[{id:'n1',type:'in',x:0,y:0,values:{}},{id:'n2',type:'inputs',x:0,y:90,values:{}},{id:'n3',type:'gaussian_blur',x:300,y:0,values:{radius:1},inp:{in:'n1'},vin:{radius:'n2:i1'}},{id:'n4',type:'out',x:600,y:0,values:{},inp:{in:'n3'}}],inputs:[{id:'i1',pid:'a',name:'R',type:'number',p:{},def:7}],nN:4,iN:1};ngMigrate(g);
  return [g.nodes.map(n=>n.type),g.nodes[1].inp.in,g.nodes[1].vin.radius,ngVal(null,g.nodes[1],'radius',g)]}),[['in','gaussian_blur','out'],'n1','n1:i1',7]);
await E(()=>{ngEdit('build',g=>{const o=g.nodes.find(n=>n.type==='out'),i=g.nodes.find(n=>n.type==='in');const a=ngNewNode(g,'gaussian_blur',300,0);a.inp.in=i.id;o.inp.in=a.id;o.x=700;o.y=0;i.x=-100;i.y=0;
  for(const id of ['radius','amount','blur_alpha'])ngExpose(g,a,nodeParams(a).find(p=>p.id===id))});ngFrame()});await sl(300);
ok('values sit on the same Inputs node as the picture',await E(()=>{const g=ngTarget().g;return [g.nodes.filter(ngIsIo).length,ngEl(g.nodes.find(n=>n.type==='in')).querySelectorAll('.ng-sock').length]}),[1,5]);
// a section from the list, more inputs dragged into it by order
await menu('.ng-ins .ng-inrow','New section',1);
ok('New section takes the input along',await E(()=>ngTarget().g.inputs.map(i=>i.name+(i.sec||''))),['Radius','Blur alpha','Mixs1']);
await E(()=>ngEdit('o',g=>ngSecOrder(g,['i1','s:s1','i2','i3'])));
ok('order decides the section',await E(()=>ngTarget().g.inputs.map(i=>i.name+(i.sec||''))),['Radius','Mixs1','Blur alphas1']);
await menu('.ng-secrow','On / off switch');
ok('on / off switch',await E(()=>{const g=ngTarget().g;return [g.sections[0].toggle,g.inputs.length]}),['i4',4]);
const props=()=>pg.$$eval('#propsHost .fx-body .prow .plabel,#propsHost .ng-sec [data-rn],#propsHost .prow .plabel',x=>[...new Set(x)].map(n=>n.textContent.trim()).filter(t=>t&&t!=='Mask'));
const list=await props();ok('Properties shows the section',list.slice(-4),['Radius','Section 1','Mix','Blur alpha']);
await pg.locator('#propsHost .ng-sec .c-switch').click();await sl(300);
ok('switch off = only this layer, rows dimmed',await E(()=>{const e=sel.effects.find(x=>x.effect==='effect_nodes'),g=ngOf(e);return [ngInVal(e,ngInput(g,'i4')),document.querySelectorAll('#propsHost .prow.ng-off').length]}),[false,2]);
await pg.screenshot({path:'/tmp/wnodesections.png'});
await pg.locator('#propsHost .ng-secarrow').click();await sl(300);ok('fold in Properties',(await props()).slice(-2),['Radius','Section 1']);
// hide and tooltip
await menu('.ng-ins .ng-inrow','Hide in Properties',0);ok('hidden in Properties',(await props()).includes('Radius'),false);
await menu('.ng-ins .ng-inrow','Hide in Properties',0);
await pg.locator('.ng-ins .ng-inrow').first().click();await pg.locator('.ng-details input[type=text]').fill('How soft');await pg.keyboard.press('Enter');await sl(300);
ok('tooltip',await E(()=>[...document.querySelectorAll('#propsHost .plabel')].find(l=>l.textContent.trim()==='Radius').dataset.tip),'How soft');
// the same sections on a group node
const names=await E(()=>{const g=ngTarget().g;const child=ngEmptyGroup();ngEdit('g',g2=>{const c=ngNewInput(child,{name:'Size',type:'number',p:{...ngMNum('value',.5)},def:.5}),t=ngNewInput(child,{name:'Glow',type:'bool',p:{id:'on',type:'bool',default:true},def:true});
  child.sections=[{id:'s1',name:'Glow',toggle:t.id}];c.sec=t.sec='s1';ngSel=new Set([ngGroupNode(g2,child,300,500).id])});ngFrame();return ngTarget().g.nodes.find(n=>n.group).id});await sl(300);
const node=pg.locator('.ng-node[data-id="'+names+'"]');ok('section on the group node',[await node.locator('.ng-sec').count(),await node.locator('.prow').count()],[1,1]);
await node.locator('.ng-secarrow').click();await sl(300);ok('fold on the group node',await node.locator('.prow').count(),0);
await node.locator('.ng-secarrow').click();await sl(200);await node.locator('.ng-sec .c-switch').click();await sl(300);ok('switch on the group node',await node.locator('.prow.ng-off').count(),1);
await pg.screenshot({path:'/tmp/wnodesections2.png'});
// Ctrl+Z goes back through it
const at=await E(()=>{const r=ngView.getBoundingClientRect();return [r.left+40,r.bottom-20]});await pg.mouse.move(...at);await pg.keyboard.press('Control+z');await sl(300);ok('undo',await node.locator('.prow.ng-off').count(),0);
// the empty part of the list
await pg.locator('.ng-side .ng-sh').first().click({button:'right'});await sl(150);await pg.locator('.menu .ml',{hasText:'New color'}).click();await sl(300);ok('new color input',await E(()=>ngTarget().g.inputs.some(i=>i.type==='color'&&i.name==='Color')),true);
await menu('.ng-secrow','Delete section');ok('delete section keeps the inputs',await E(()=>[ngTarget().g.sections.length,ngTarget().g.inputs.filter(i=>i.sec).length,ngTarget().g.inputs.length]),[0,0,5]);
ok('page errors',errs,[]);
console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})();
