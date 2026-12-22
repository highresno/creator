const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
const bar=async n=>pg.$$eval('.tl-bar',(x,n)=>{const b=x.find(b=>b.textContent==n);const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]},n);
let p=await bar('Portrait');await pg.mouse.click(p[0],p[1]);await sl(400);
const add=async(q,x,y)=>{await pg.mouse.move(x,y);await sl(50);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(300);await pg.keyboard.press('Enter');await sl(600)};
await add('effect nodes',600,300);
console.log('list',await pg.evaluate(()=>[...document.querySelectorAll('.plrow')].map(r=>r.textContent).join('|')),'pick',await pg.evaluate(()=>document.querySelector('.ngsel')&&document.querySelector('.ngsel').textContent));
// double press header in Properties -> Nodes panel
const hd=await pg.$('.pldet .fxhead');const r=await hd.boundingBox();await pg.mouse.click(r.x+60,r.y+r.height/2);await sl(60);await pg.mouse.click(r.x+60,r.y+r.height/2);await sl(800);
console.log('nodes panel shown',await pg.evaluate(()=>{const h=document.getElementById('nodesHost');return h.isConnected&&h.offsetWidth>0}),'nodes',await pg.evaluate(()=>[...document.querySelectorAll('.ng-node .ng-nm')].map(x=>x.textContent).join(',')));
// select Input node, then add blur over nodes panel
const nb=await pg.evaluate(()=>{const r=document.getElementById('nodesHost').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
const inHd=await pg.$('.ng-node.io .ng-hd');const ib=await inHd.boundingBox();await pg.mouse.click(ib.x+20,ib.y+ib.height/2);await sl(200);
await add('gaussian',nb[0]+nb[2]/2,nb[1]+nb[3]/2);
console.log('nodes after add',await pg.evaluate(()=>[...document.querySelectorAll('.ng-node .ng-nm')].map(x=>x.textContent).join(',')+' links='+document.querySelectorAll('.ng-links path').length));
// expose radius
const rad=await pg.$('.ng-node .prow[data-pid="radius"]');const rb=await rad.boundingBox();await pg.mouse.click(rb.x+20,rb.y+rb.height/2,{button:'right'});await sl(200);
await pg.evaluate(()=>{const m=[...document.querySelectorAll('.menu button,.menu .mi')].find(x=>x.textContent.includes('Expose'));m&&m.click()});await sl(500);
console.log('inputs side',await pg.evaluate(()=>[...document.querySelectorAll('.ng-inrow')].map(x=>x.textContent).join('|')),'props rows',await pg.evaluate(()=>[...document.querySelectorAll('.pldet .prow .plabel')].map(x=>x.textContent).join('|')));
await pg.mouse.move(nb[0]+100,nb[1]+100);await pg.keyboard.press('KeyF');await sl(300);
await pg.screenshot({path:'/tmp/t/en.png'});
// a second layer uses the same graph
p=await bar('Square');await pg.mouse.click(p[0],p[1]);await sl(400);await add('effect nodes',600,300);
await pg.click('.ngsel');await sl(300);console.log('drop',await pg.evaluate(()=>[...document.querySelectorAll('.ngdrop .mi')].map(x=>x.textContent).join('|')));
await pg.evaluate(()=>{const m=[...document.querySelectorAll('.ngdrop .mi')].find(x=>x.textContent.startsWith('Nodes 1'));m.click()});await sl(400);
console.log('users chip',await pg.evaluate(()=>document.querySelector('.ng-count')&&document.querySelector('.ng-count').textContent),'props rows',await pg.evaluate(()=>[...document.querySelectorAll('.pldet .prow .plabel')].map(x=>x.textContent).join('|')));
await pg.screenshot({path:'/tmp/t/en2.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
