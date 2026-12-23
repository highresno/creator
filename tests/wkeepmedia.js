// Your own files survive a reload: in Media, in the timeline, dropped on the viewer, and in an Image node
const {chromium}=require('playwright'),fs=require('fs'),path=require('path');const sl=ms=>new Promise(r=>setTimeout(r,ms));
const M=path.join(__dirname,'../dist/media');
const wav=(()=>{const n=8000,b=Buffer.alloc(44+n);b.write('RIFF',0);b.writeUInt32LE(36+n,4);b.write('WAVEfmt ',8);b.writeUInt32LE(16,16);b.writeUInt16LE(1,20);b.writeUInt16LE(1,22);b.writeUInt32LE(8000,24);b.writeUInt32LE(8000,28);b.writeUInt16LE(1,32);b.writeUInt16LE(8,34);b.write('data',36);b.writeUInt32LE(n,40);for(let i=0;i<n;i++)b[44+i]=128+Math.round(60*Math.sin(i/5));return b})();
const FILES=[{name:'my shot.mp4',mimeType:'video/mp4',buffer:fs.readFileSync(M+'/test-video.mp4')},{name:'my logo.png',mimeType:'image/png',buffer:fs.readFileSync(M+'/overlay.png')},{name:'my sound.wav',mimeType:'audio/wav',buffer:wav}];
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1000}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));let bad=0;const ok=(m,c,x='')=>{console.log((c?'ok   ':'FAIL ')+m,x);if(!c)bad++};const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
const load=async()=>{await pg.reload({waitUntil:'networkidle'});await sl(2500)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.evaluate(()=>CreateMedia.forget());await pg.goto('about:blank');await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await sl(1200);
const names=()=>pg.evaluate(()=>CreateMedia.list().filter(m=>m.type!=='comp').map(m=>m.name).join());
const host=()=>pg.evaluateHandle(()=>[...document.querySelectorAll('*')].find(e=>e.shadowRoot&&e.shadowRoot.getElementById('file')).shadowRoot.getElementById('file'));
await ev("CreateShowEditor('media');0");await sl(400);await (await host()).asElement().setInputFiles(FILES);await sl(2500);
ok('imported',await names()==='Test video,Overlay,my shot.mp4,my logo.png,my sound.wav',await names());
const ids=await pg.evaluate(()=>CreateMedia.list().filter(m=>m.name.startsWith('my')).map(m=>m.id));
await pg.evaluate(id=>CreateMedia.rename(id,'Hero'),ids[0]);
// a comp with all three, an Image node, and one picture and one video dropped on the viewer
await ev(`compNew();0`);await ev(`tlPlaceMedia(${JSON.stringify(ids)}.map((id,k)=>({m:CreateMedia.item(id),t:k,in:0,out:50})))`);await sl(1200);
await ev(`lyNew('Solid');CreateShowEditor('nodes');ngNewOnLayers();ngEdit('add',g=>{const n=ngNewNode(g,'image',300,200);n.values.im_src=ngMediaVal(CreateMedia.item('${ids[1]}'));for(const p of nodeParams(n))n.values[p.id]??=p.default;const o=g.nodes.find(n=>n.type==='out');o.inp.in=n.id});0`);await sl(500);
const drop=f=>pg.evaluate(async([n,t,b64])=>{const u=Uint8Array.from(atob(b64),c=>c.charCodeAt(0));await __ng.ev('importFile')(new File([u],n,{type:t}));await new Promise(r=>setTimeout(r,900))},[f.name.replace('my','dropped'),f.mimeType,f.buffer.toString('base64')]);
await drop(FILES[1]);await drop(FILES[0]);await sl(600);
const state=()=>ev("JSON.stringify(layers.map(L=>[L.name,L.kind,!!L.missing,!!L.srcVer||!!L.video,L.w,L.h]))");
const s0=await state();ok('five layers and a solid',JSON.parse(s0).length===6,s0);
await sl(1500);await load();
ok('Media: all files are back, names kept',await names()==='Test video,Overlay,Hero,my logo.png,my sound.wav',await names());
ok('Media: same ids, all have a file',await pg.evaluate(ids=>ids.every(id=>CreateMedia.item(id)?.url.startsWith('blob:')),ids));
ok('Media: pictures drawn',await pg.evaluate(async()=>{__ng.ev("CreateShowEditor('media')");await new Promise(r=>setTimeout(r,800));const r=[...document.querySelectorAll('*')].find(e=>e.shadowRoot&&e.shadowRoot.getElementById('file')).shadowRoot;return [...r.querySelectorAll('#content [data-id] img,[data-id] img')].filter(i=>i.src.startsWith('blob:')&&i.naturalWidth>1).length>0}));
const s1=JSON.parse(await state());ok('no layer is missing',s1.every(x=>!x[2]&&x[3]),JSON.stringify(s1));
ok('videos play from the copy',await ev("layers.filter(L=>L.video).length===2&&layers.filter(L=>L.video).every(L=>L.video.src.startsWith('blob:')&&L.video.videoWidth>0)"));
ok('dropped picture has its full size file',await ev("(L=>L.srcRef.fid&&L.srcRef.url.startsWith('blob:')&&!L.srcRef.data)(layers.find(L=>L.name==='dropped logo.png'))"));
ok('Image node reads the copy',await ev("[...ngPlayers.values()].some(p=>p.tex&&p.url.startsWith('blob:'))"));
ok('the layer follows its media item (colour profile)',await ev("!!cpItem(layers.find(L=>L.name==='my logo.png'))"));
await load();ok('and after a second reload',await names()==='Test video,Overlay,Hero,my logo.png,my sound.wav'&&JSON.parse(await state()).every(x=>!x[2]));
// a new item never takes an old one's id
await ev('compNew();0');await sl(300);ok('ids stay unique',await pg.evaluate(()=>{const a=CreateMedia.list().map(m=>m.id);return new Set(a).size===a.length}));
// a copy that is gone: offline in Media, missing in the timeline, no error
await sl(1500);await pg.evaluate(async id=>{const fid=CreateMedia.item(id).fid;await new Promise(r=>{const q=indexedDB.open('create.media',1);q.onsuccess=()=>{const t=q.result.transaction('f','readwrite');t.objectStore('f').delete(fid);t.oncomplete=()=>{q.result.close();r()}}})},ids[1]);await load();
ok('a lost copy shows as offline, the rest is fine',await names()==='Test video,Overlay,Hero,my sound.wav',await names());
// files nothing uses are cleared after a day, the others never
const count=()=>pg.evaluate(()=>new Promise(r=>{const q=indexedDB.open('create.media',1);q.onsuccess=()=>{const g=q.result.transaction('f').objectStore('f').getAllKeys();g.onsuccess=()=>{q.result.close();r(g.result.length)}}}));
const n0=await count();await pg.evaluate(()=>new Promise(r=>{const q=indexedDB.open('create.media',1);q.onsuccess=()=>{const o=q.result.transaction('f','readwrite');o.objectStore('f').put({file:new Blob(['x']),name:'x',t:1},'unused');o.oncomplete=()=>{q.result.close();r()}}}));
await pg.evaluate(()=>{let all='';for(let i=0;i<localStorage.length;i++)all+=localStorage.getItem(localStorage.key(i));return MediaFiles.tidy(all)});ok('only the unused copy is cleared',await count()===n0,[n0,await count()].join());
// full storage says so
await pg.evaluate(()=>{const p=IDBObjectStore.prototype.put;IDBObjectStore.prototype.put=function(){throw new DOMException('full','QuotaExceededError')};MediaFiles.keep(new File(['x'],'big.mov'));setTimeout(()=>IDBObjectStore.prototype.put=p,300)});await sl(250);
ok('full storage: a message',(await pg.evaluate(()=>document.body.innerText)).includes('Storage is full. big.mov will be missing after a reload'));
await sl(400);await ev("COMMANDS.find(c=>c.id==='file.new_project').run();0").catch(()=>{});await sl(3000);ok('New project starts over',await names()==='Test video,Overlay',await names());
ok('no errors',!errs.length,errs.join('|'));console.log(bad?bad+' failed':'all ok');process.exitCode=bad?1:0;await b.close()})().catch(e=>{console.error(e);process.exit(1)});
