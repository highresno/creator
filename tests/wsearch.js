// Every search field uses src/match.js: a hit never disappears because the word is typed to its end. Also X / Delete on bins.
// Usage: node wsearch.js (dist/test.html on port 8766)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const add=require('./_media.js');
let bad=0;const ok=(n,v,x)=>{if(!v)bad++;console.log((v?'ok   ':'FAIL ')+n+(v?'':'  '+JSON.stringify(x)))};
// the same word: from its first letters to the end, in capitals, with a space after it
const forms=w=>{const a=[];for(let i=Math.min(2,w.length);i<=w.length;i++)a.push(w.slice(0,i));return [...a,w.toUpperCase(),w+' ','  '+w]};
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1000}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
const every=async(name,words,put,get)=>{for(const [w,want] of words){const miss=[];for(const f of forms(w)){await put(f);await sl(60);const l=await get();if(!l.some(x=>x===want))miss.push([f,l.slice(0,6)])}ok(name+': '+w+' -> '+want,!miss.length,miss)}};
await add(pg,'Overlay');await add(pg,'Test video');
await pg.evaluate(()=>{const [a,c]=__d.layers;a.name='Composite 2';c.name='Title Text';a.nameOwn=c.nameOwn=true;CreateMedia.addComp({name:'Intro'});CreateMedia.rename(CreateMedia.list().find(m=>m.orig==='overlay.png').id,'Comp plate',true)});
const at=await pg.evaluate(()=>{const r=document.querySelector('.tl-tracks').getBoundingClientRect();return [r.left+r.width*.6,r.top+20]});

// Ctrl+Space and Shift+A share the popup
const pop=()=>pg.evaluate(()=>[...document.querySelectorAll('.search .si b')].map(x=>x.textContent)),fill=v=>pg.locator('.search .sin input').fill(v);
await pg.mouse.move(...at);await pg.keyboard.press('Control+Space');await sl(200);
await every('Ctrl+Space',[['gaussian blur','Gaussian Blur'],['curves','Curves'],['comp plate','Comp plate'],['comp','Comp plate'],['comp','Intro'],['video','Test video'],['settings','Settings…'],['media: delete bin','Media: Delete bin'],['blur gaussian','Gaussian Blur']].filter(x=>x),fill,pop);
await fill('blur 20');ok('Ctrl+Space: a number still sets the effect',(await pop()).includes('Gaussian Blur'));
await pg.evaluate(()=>CreateMedia.addComp({name:'123'}));await fill('123');ok('Ctrl+Space: a name that is a number',(await pop()).includes('123'),await pop());
await pg.keyboard.press('Escape');
await pg.evaluate(()=>__ng.sel([]));await pg.mouse.move(at[0]+2,at[1]);await pg.keyboard.press('Shift+A');await sl(200);
await every('Shift+A timeline',[['rotation','Rotation'],['transform position','Position'],['composite 2','Composite 2'],['title text','Title Text']],fill,pop);
await pg.keyboard.press('Escape');

// the searchable dropdowns
const dd=()=>pg.evaluate(()=>[...document.querySelectorAll('.ngdrop .mi')].map(x=>x.firstChild.textContent)),dfill=v=>pg.locator('.ngdrop input').fill(v),shut=async()=>{await pg.keyboard.press('Escape');await sl(100)};
await pg.evaluate(()=>__ng.ev('lyParentDrop([layers[1]],300,300)'));await every('Parent',[['composite 2','Composite 2'],['none','None']],dfill,dd);await shut();
await pg.evaluate(()=>__ng.ev("txDrop(300,300,200,[{label:'Inter Tight',run(){}},{label:'Inter',run(){}},{label:'Load font file…',keep:true,run(){}}])"));
await every('Fonts',[['inter','Inter'],['inter tight','Inter Tight'],['tight','Inter Tight']],dfill,dd);await dfill('inter');ok('Fonts: the exact name comes first',(await dd())[0]==='Inter'&&(await dd()).includes('Load font file…'),await dd());await shut();
await pg.evaluate(()=>{__ng.sel([__d.layers[0]]);__h.cmds().find(c=>c.id==='nodes.new_graph').run();__ng.ev("NG[0].name='Glow Look'")});
await pg.evaluate(()=>__ng.ev("ngDrop({g:()=>NG[0],pin:true,pick(){}},300,300,200)"));await every('Graph picker',[['glow look','Glow Look']],dfill,dd);await shut();
await pg.evaluate(()=>__ng.ev("{const c=CONTROLS.layer({get:()=>null,change(){},label:'Layer'});document.body.append(c.el);c.el.click();c.el.remove()}"));await every('Layer field',[['title text','Title Text'],['none','None']],dfill,dd);await shut();
// tool list
await pg.evaluate(()=>__ng.ev("toolList(document.body,[{head:'T',groups:[TL_TOOLS]}],tlTool,()=>{},'')"));
const tl=await pg.evaluate(()=>[...document.querySelectorAll('.tlist-row span')].map(x=>x.textContent));
await every('Tools',tl.map(t=>[t.toLowerCase(),t]),v=>pg.locator('.tlist-q').fill(v),()=>pg.evaluate(()=>[...document.querySelectorAll('.tlist-row:not(.miss) span')].map(x=>x.textContent)));
await pg.keyboard.press('Escape');
// Nodes: Shift+A and swap use ngListSearch
await pg.evaluate(()=>__ng.ev("ngListSearch([{kind:'command',name:'Map Range',aliases:['remap'],icon:'',caption:'',run(){}},{kind:'command',name:'Math',aliases:[],icon:'',caption:'',run(){}}],'x',[400,300])"));
await every('Shift+A nodes',[['map range','Map Range'],['remap','Map Range'],['math','Math']],fill,pop);await pg.keyboard.press('Escape');
// expressions: the names under the code line
const code=await pg.evaluate(()=>__ng.ev("(()=>{const t=document.createElement('textarea');document.body.append(t);const f=v=>{t.value=v;t.selectionStart=t.selectionEnd=v.length;exSug.show(t);return [...document.querySelectorAll('.exsug .mi')].map(x=>x.textContent)};const r=[f('wigg'),f('wiggle'),f('tim'),f('time'),f('layer(\"Title Text'),f('layer(\"title'),f('zz')];exSug.close();t.remove();return r})()"));
ok('Expression names',code[0].includes('wiggle')&&code[1].includes('wiggle')&&code[2].includes('time')&&code[3].includes('time')&&code[4].includes('Title Text')&&code[5].includes('Title Text')&&!code[6].length,code);

// ---- media browser ----
await pg.evaluate(()=>CreateShowEditor('media'));await sl(600);
const q=pg.locator('#mediaHead #q'),rows=()=>pg.evaluate(()=>[...document.getElementById('mediaHost').shadowRoot.querySelectorAll('#content [data-id]')].map(x=>CreateMedia.list().find(m=>m.id===x.dataset.id).name)),
  sug=()=>pg.evaluate(()=>[...document.getElementById('mediaPop').shadowRoot.querySelectorAll('#sug .c-menuitem')].map(x=>[x.children[1].textContent,+x.querySelector('.ct').textContent]));
const mput=async v=>{await q.focus();await q.fill(v)};
await every('Media list',[['comp','Intro'],['comp','Comp plate'],['comp plate','Comp plate'],['plate comp','Comp plate'],['video','Test video'],['h.264','Test video'],['3840x2160','Test video']],mput,rows);
await every('Media dropdown',[['comp','Type: Comp'],['video','Type: Video'],['alpha','Alpha'],['unused','Unused'],['4k','Resolution: 4K'],['25fps','FPS: 25']],mput,async()=>(await sug()).map(x=>x[0]));
// typed text is text; picking the suggestion makes an exact chip (tests/wsmartrule.js)
await mput('comp');await sl(80);{const n=(await sug()).find(x=>x[0]==='Type: Comp');ok('Media dropdown count = comps',n&&n[1]===(await pg.evaluate(()=>CreateMedia.list().filter(m=>m.type==='comp').length)),n)}if(process.env.SHOT)await pg.screenshot({path:process.env.SHOT});
await pg.keyboard.press('ArrowDown');await pg.keyboard.press('Enter');await sl(80);ok('Media: picking closes the dropdown, shows just the comps',!(await sug()).length&&(await rows()).includes('Intro')&&!(await rows()).includes('Comp plate'),[await sug(),await rows()]);await pg.locator('#mediaHead #bClear').click();

// ---- bins: X / Delete ----
const bins=()=>pg.evaluate(()=>[...document.getElementById('mediaHost').shadowRoot.querySelectorAll('#side [data-bin] .nm')].map(x=>x.textContent)),media=()=>pg.evaluate(()=>CreateMedia.list().map(m=>m.name+(m.bin?'@'+m.bin:'')).sort());
const side=n=>pg.locator('#mediaHost #side [data-bin]',{hasText:n}).first();
const mk=async(name,inside)=>{if(inside){await side(inside).click({button:'right'});await sl(150);await pg.locator('#mediaPop .c-menuitem',{hasText:'New bin inside'}).click()}else await pg.locator('#mediaHost #bNewBin').click();await sl(200);await pg.keyboard.press('Control+A');await pg.keyboard.type(name);await pg.keyboard.press('Enter');await sl(200)};
await mput('');await mk('Alpha');await mk('Xeno');await mk('Inner','Alpha');
await pg.locator('#mediaHost #content [data-id]',{hasText:'Test video'}).first().dragTo(side('Inner'));await sl(300);const full=await media(),all=await bins();
ok('media lies in the inner bin',full.includes('Test video@Alpha Inner'),full);
// typing x never deletes
await side('Xeno').click();await mput('');await q.press('x');ok('x in the search field is text',(await q.inputValue())==='x'&&(await bins()).length===all.length,await bins());await mput('comp');
await side('Xeno').click();await sl(150);await pg.keyboard.press('F2');await sl(150);if(await pg.locator('.c-rename').count()){await pg.keyboard.press('x');await pg.keyboard.press('Escape')}ok('x in the name field is text',(await bins()).length===all.length,await bins());
// his case: "comp" in the field, an empty bin picked
await side('Xeno').click();await sl(150);await pg.keyboard.press('x');await sl(200);ok('X deletes the picked bin (search text still there)',!(await bins()).includes('Xeno')&&(await media()).length===full.length,await bins());
await pg.keyboard.press('x');await pg.keyboard.press('Delete');await sl(150);ok('X again deletes nothing more',(await bins()).length===all.length-1&&(await media()).length===full.length,[await bins(),await media()]);
await pg.keyboard.press('Control+z');await sl(250);ok('Ctrl+Z brings it back',(await bins()).includes('Xeno'),await bins());await mput('');
await side('Alpha').click();await sl(150);await pg.keyboard.press('Delete');await sl(200);ok('Delete: a bin with a bin and media inside, the media stays',JSON.stringify(await bins())==='["Xeno"]'&&(await media()).includes('Test video')&&(await media()).length===full.length,[await bins(),await media()]);
await pg.keyboard.press('Control+z');await sl(250);ok('Ctrl+Z: bins and what lay in them',JSON.stringify(await media())===JSON.stringify(full)&&(await bins()).length===all.length,[await media(),await bins()]);
await side('Alpha').click();await side('Xeno').click({modifiers:['Control']});await sl(150);await pg.keyboard.press('x');await sl(200);ok('several bins at once, one step',!(await bins()).length,await bins());await pg.keyboard.press('Control+z');await sl(250);ok('one Ctrl+Z brings all back',(await bins()).length===all.length,await bins());
await side('Xeno').click({button:'right'});await sl(150);await pg.locator('#mediaPop .c-menuitem',{hasText:'Delete bin'}).click();await sl(200);ok('right-click menu',!(await bins()).includes('Xeno'),await bins());await pg.keyboard.press('Control+z');await sl(250);
// media picked last: the media goes, the bin stays
await side('Alpha').click();await sl(150);await pg.locator('#mediaHost #content [data-id]').first().click();await pg.keyboard.press('x');await sl(250);ok('media picked last: X removes the media, not the bin',(await bins()).length===all.length&&(await media()).length===full.length-1,[await bins(),await media()]);
await pg.keyboard.press('Control+z');await sl(300);
// the command
await side('Xeno').click();await sl(150);await pg.keyboard.press('Control+Space');await sl(200);await fill('delete bin');await sl(100);await pg.locator('.search .si',{hasText:'Media: Delete bin'}).click();await sl(250);ok('command',!(await bins()).includes('Xeno'),await bins());
// smart bin
await mput('comp');await pg.locator('#mediaHead #bSave').click();await sl(250);const smart=()=>pg.locator('#mediaHost #side [data-smart]').count();ok('smart bin made',await smart()===1);await pg.locator('#mediaHost #side [data-smart]').click();await pg.keyboard.press('x');await sl(200);ok('X deletes a smart bin',await smart()===0);
ok('no errors',!errs.length,errs);await b.close();console.log(bad?bad+' FAILED':'all ok');process.exit(bad?1:0)})().catch(e=>{console.error(e);process.exit(1)});
