// submenus open on hover (src/submenu.js): the app icon's File / Edit, and the media browser's right-click menu
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const SHOT=process.env.SHOT; // SHOT=dir also saves pictures
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900},deviceScaleFactor:SHOT?2:1});let bad=0;
const ok=(n,v,x)=>{if(!v){bad++;process.exitCode=1}console.log((v?'ok   ':'FAIL ')+n+(x===undefined?'':' '+JSON.stringify(x)))};pg.on('pageerror',e=>ok('page error '+e.message,false));
await pg.route('**/*',r=>r.request().url().startsWith('http://localhost')||SHOT?r.continue():r.abort());
await pg.goto('http://localhost:8766/test.html');await pg.waitForFunction(()=>window.__ng&&window.CreateMedia&&CreateMedia.list);await sl(600);const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
const menus=()=>pg.locator('.c-menu').evaluateAll(a=>a.filter(m=>m.getClientRects().length).map(m=>[...m.querySelectorAll('.c-menuitem')].map(x=>(x.querySelector('span:not(.ph)')||x).textContent.trim()).join('|')));
const mid=async l=>{const r=await l.boundingBox();return [r.x+r.width/2,r.y+r.height/2,r]};const item=t=>pg.locator('.c-menu .c-menuitem',{hasText:t}).first();
const icon=await mid(pg.locator('.brand')),F='Import…|Settings…',E='Undo|Redo|Select none';
await pg.mouse.move(icon[0],icon[1]);await sl(400);ok('hovering the icon opens nothing',(await menus()).length===0);
await pg.mouse.down();await pg.mouse.up();await sl(100);ok('a click opens File and Edit, nothing beside them',JSON.stringify(await menus())==='["File|Edit"]',await menus());
const f=await mid(item('File')),e=await mid(item('Edit'));await pg.mouse.move(f[0],f[1]);await sl(50);let m=await menus();ok('File opens at once',m.length===2&&m[1]===F,m);if(SHOT)await pg.screenshot({path:SHOT+'/sub-file.png',clip:{x:0,y:0,width:560,height:230}});
await pg.mouse.move(e[0],e[1]);await sl(50);m=await menus();ok('Edit takes over at once',m.length===2&&m[1]===E,m);if(SHOT)await pg.screenshot({path:SHOT+'/sub-edit.png',clip:{x:0,y:0,width:560,height:230}});
// diagonal: from File's left part, over Edit, into File's lower row
await pg.mouse.move(f[0]-60,f[1]);await sl(50);const s=await mid(item('Settings'));for(let i=1;i<=14;i++){await pg.mouse.move(f[0]-60+(s[2].x+20-f[0]+60)*i/14,f[1]+(s[1]-f[1])*i/14);await sl(12)}
await sl(400);m=await menus();ok('a diagonal over Edit keeps File open',m[1]===F,m);
await pg.mouse.move(f[0]-60,f[1]);await sl(60);await pg.mouse.move(f[0]-50,f[1]+6);await pg.mouse.move(e[0]-20,e[1]-4);await sl(20);const soon=(await menus())[1];await sl(400);ok('resting on Edit on the way opens Edit',(await menus())[1]===E,[soon,(await menus())[1]]);
await pg.mouse.click(icon[0],icon[1]);await sl(100);ok('a second click on the icon closes both',(await menus()).length===0);
await pg.mouse.click(icon[0],icon[1]);await pg.mouse.move(f[0],f[1]);await sl(50);await item('Settings').click();await sl(150);ok('a row in the submenu runs and closes the menus',await ev('!!settingsEl')&&(await menus()).length===0);await ev('closeSettings()');
await pg.mouse.click(icon[0],icon[1]);await pg.mouse.move(e[0],e[1]);await sl(50);ok('nothing to undo = grey',await item('Undo').isDisabled());await pg.keyboard.press('Escape');await sl(60);ok('Esc closes both',(await menus()).length===0);
await pg.mouse.click(icon[0],icon[1]);await pg.mouse.move(f[0],f[1]);await sl(50);await pg.mouse.click(900,850);await sl(60);ok('a click outside closes both',(await menus()).length===0);
// the media browser uses the same one
await ev("CreateShowEditor('media')");await sl(500);const row=pg.locator('#mediaHost').getByText('Test video').first();await row.click({button:'right'});await sl(150);
const mv=await mid(item('Move to bin'));await pg.mouse.move(mv[0],mv[1]);await sl(60);m=await menus();ok('Move to bin opens beside it',m.length===2,m);const n=m.length>1&&m[1];
const boxes=await pg.locator('.c-menu').evaluateAll(a=>a.filter(m=>m.getClientRects().length).map(m=>{const r=m.getBoundingClientRect();return [r.left,r.top,r.right,r.bottom]}));ok('the two share one edge, no gap, both inside the window',(Math.abs(boxes[1][0]-boxes[0][2]+1)<.6||Math.abs(boxes[1][2]-boxes[0][0]-1)<.6)&&boxes[1][2]<=1600&&boxes[1][3]<=900,boxes);
const o=await mid(item('Add to favourites'));await pg.mouse.move(o[0],o[1],{steps:3});await sl(300);ok('another row closes it',(await menus())[1]!==n);
await pg.keyboard.press('Escape');console.log(bad?bad+' failed':'all ok');await b.close()})();
