// slider or number field: the rule, the honest mark, own Min / Max on an input and its limit, old saved ranges
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1400}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));let bad=0;const ok=(m,c,x='')=>{console.log((c?'PASS ':'FAIL ')+m,x);if(!c)bad++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
const E=s=>pg.evaluate(s=>__ng.ev(s),s);
await addMedia(pg,'Test video');await sl(400);
const kinds=JSON.parse(await E(`(()=>{const o={};for(const id in EFFECTS)for(const p of paramsOf(id))if(p.type==='number')o[id+'.'+p.id]=isSlider(p);for(const g in XF_VALS)for(const d of XF_VALS[g])o[d[0]]=isSlider(xfParam(layers[0],d));
  for(const p of [...NODE_TYPES.noise.params(),...NODE_TYPES.combine_color.params({values:{}})])if(p.type==='number')o[p.id]=isSlider(p);return JSON.stringify(o)})()`));
for(const k of ['opacity','volume','gaussian_blur.amount','map_range.steps','text_animator.a_skew','text_animator.speed','noise_detail','noise_rough','cc_r'])ok(k+' = slider',kinds[k]===true,kinds[k]);
for(const k of ['position_x','anchor_x','scale_x','rotation_deg','gaussian_blur.radius','map_range.from_min','map_range.to_max','text.size','text_animator.delay','noise_scale','noise_seed'])ok(k+' = number',kinds[k]===false,kinds[k]);
// a graph with Radius out as an input
const p=await pg.$eval('.tl-bar',b=>{const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(...p);await sl(300);
const add=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(250);await pg.keyboard.press('Enter');await sl(400)};
await add('effect nodes');await add('show effect nodes');await sl(400);
await E(`(()=>{ngEdit('t',g=>{const i=g.nodes.find(n=>n.type==='in'),o=g.nodes.find(n=>n.type==='out'),n=ngNewNode(g,'gaussian_blur',300,0);n.inp={in:i.id};o.inp.in=n.id;ngExpose(g,n,nodeParams(n).find(p=>p.id==='radius'));
  const t=ngNewNode(g,'transform',300,300),m=ngNewNode(g,'map_range',560,0)});ngDraw(true);panelBuild();return 1})()`);await sl(500);
const x='NG[NG.length-1].inputs[0]',lim=await E(`JSON.stringify(ngInputLimit(NG[NG.length-1],${x}))`);ok('limit = Radius',lim==='[0,2000]',lim);
ok('Radius input = number',await E(`isSlider(ngInpParam(${x}))`)===false);
const F=l=>pg.locator('.ng-setting',{hasText:l}).locator('input');
await F('Max').fill('5000');await F('Max').press('Enter');await sl(300);ok('Max 5000 stops at 2000',await F('Max').inputValue()==='2000',await F('Max').inputValue());
await F('Max').fill('50');await F('Max').press('Enter');await sl(400);ok('own Max = slider',await E(`isSlider(ngInpParam(${x}))`)===true);
await E(`(()=>{sel.effects.at(-1).values[${x}.pid]=25;panelBuild();return 1})()`);await sl(300);
const mark=await pg.evaluate(()=>{const r=[...document.querySelectorAll('#propsHost .prow,#props .prow')].find(r=>r.querySelector('.plabel')?.textContent.trim()==='Radius'),n=r?.querySelector('.nf');if(!n)return null;const a=n.getBoundingClientRect(),m=n.querySelector('.fill').getBoundingClientRect();return [n.querySelector('.val').textContent,(m.left-a.left-n.clientLeft-4)/(n.clientWidth-10)]});
ok('25 of 50 stands in the middle',mark&&mark[0]==='25'&&Math.abs(mark[1]-.5)<.01,mark);
// saved before the rule
const old=JSON.parse(await E(`(()=>{const a={min:0,lo:0,softMax:900,hardMax:900,curve:'log',k:8},b={min:0,softMax:250,hardMax:2000,curve:'log',k:8},c={min:-10,lo:0,softMax:1,hardMax:10,curve:'linear'};[a,b,c].forEach(ngMigrateRange);return JSON.stringify([a,b,c].map(p=>[isSlider(p),p.hardMax,'curve' in p]))})()`));
ok('old saved ranges',JSON.stringify(old)==='[[true,900,false],[false,2000,false],[false,10000,false]]',JSON.stringify(old));
await pg.screenshot({path:'/tmp/t/app.png'});
ok('no errors',!errs.length,errs.join('|'));console.log(bad?bad+' failed':'all ok');await b.close()})();
