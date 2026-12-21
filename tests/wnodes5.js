// New Effect Nodes puts the new graph on every selected layer (one undo step); panel/command display names
const {chromium}=require('playwright');(async()=>{const b=await chromium.launch();const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));const sl=ms=>new Promise(r=>setTimeout(r,ms));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await require('./_media.js')(pg,'Test video');await require('./_media.js')(pg,'Overlay');
const r=await pg.evaluate(()=>{const ls=__d.layers.slice(0,2);__ng.sel(ls);const n0=ls.map(L=>L.effects.length);const c=__ng.cmd('nodes.new_graph');c.run();
const n1=ls.map(L=>L.effects.length);const gs=ls.map(L=>L.effects.at(-1).effect+':'+L.effects.at(-1).values.graph);__ng.undo();const n2=ls.map(L=>L.effects.length);return {n0,n1,gs,n2,name:c.name,panel:__ng.panels().find(x=>x[0]==='nodes')[1]}});
// names: lowest free number; delete via command (unused graph) and X over a hovered dropdown row
const d=await pg.evaluate(()=>{const all=__ng.all();const names=()=>all.map(g=>g.name).join(',');const a=names();__ng.sel([]);__ng.cmd('nodes.new_graph').run();__ng.cmd('nodes.new_graph').run();const b=names();
 __ng.cmd('nodes.delete_graph').run();const c=names();__ng.cmd('nodes.new_graph').run();return {a,b,c,d:names()}});console.log(JSON.stringify(d));
const nameOk=d.b.endsWith('Effect Nodes 2,Effect Nodes 3')&&d.c.endsWith('Effect Nodes 2')&&d.d.endsWith('Effect Nodes 2,Effect Nodes 3');
await pg.evaluate(()=>__ng.show());await sl(600);await pg.evaluate(()=>{document.querySelector('.ng-head .ngsel').click()});await sl(300);const row=await pg.$$('.ngdrop .mi');const last=row[row.length-1];const lb=await last.boundingBox();await pg.mouse.move(lb.x+20,lb.y+lb.height/2);await pg.keyboard.press('x');await sl(200);
const after=await pg.evaluate(()=>[__ng.all().map(g=>g.name).join(','),document.querySelector('.ngdrop .ngq').value,document.querySelectorAll('.ngdrop .mi').length]);console.log('after X',JSON.stringify(after));
const xOk=!after[0].includes('Effect Nodes 3')&&after[1]==='';
console.log(JSON.stringify(r),errs,nameOk,xOk);const ok=r.n1[0]===r.n0[0]+1&&r.n1[1]===r.n0[1]+1&&r.gs[0]===r.gs[1]&&r.gs[0].startsWith('effect_nodes:')&&r.n2.join()===r.n0.join()&&r.name==='New Effect Nodes'&&r.panel==='Effect Nodes'&&!errs.length&&nameOk&&xOk;console.log(ok?'PASS':'FAIL');await b.close()})();
