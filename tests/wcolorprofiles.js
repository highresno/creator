// Colour profiles: the curves against reference values (colour-science 0.4), linear blending, profiles on media, the view, undo and reload.
const {chromium}=require('playwright'),fs=require('fs'),path=require('path'),zlib=require('zlib');const add=require('./_media.js');const sl=ms=>new Promise(r=>setTimeout(r,ms));
let bad=0;const ok=(n,v,x)=>{if(!v)bad++;console.log((v?'ok   ':'FAIL ')+n+(v||x===undefined?'':' '+JSON.stringify(x)))};
const X=[0,.05,.12,.2,.35,.42,.5,.6,.8,1],REF={
  slog3:[-.01402,-.00647,.0041,.01851,.10012,.19687,.41526,1.0368,6.33266,38.42093],logc3:[-.01729,-.00798,.00507,.02256,.11986,.23873,.51338,1.31761,8.54068,55.07958],
  logc4:[-.01806,-.01055,.00966,.06153,.42021,.9205,2.20496,6.48158,55.2769,469.8],log3g10:[-.01,-.0057,.00557,.03356,.21666,.46176,1.07072,3.01851,23.63637,184.32235],
  bmd5:[-.01116,-.00513,.00332,.01696,.12059,.27659,.70254,2.23143,22.32243,222.86094],clog3:[-.07381,-.03779,-.00233,.03764,.19016,.32802,.58078,1.13952,4.14327,14.6683],
  vlog:[-.02232,-.01339,-.00089,.01372,.08509,.17413,.38335,1.00852,6.83886,46.08553],dlog:[-.01542,-.00712,.0045,.02118,.11235,.22007,.46253,1.15024,6.9734,41.99939],
  pq:[0,.0003,.00261,.01197,.09081,.19856,.45441,1.202,7.66098,49.26108]};
const crc=b=>zlib.crc32?zlib.crc32(b)>>>0:0;
const chunk=(t,d)=>{const b=Buffer.concat([Buffer.from(t),d]),n=Buffer.alloc(4),c=Buffer.alloc(4);n.writeUInt32BE(d.length);c.writeUInt32BE(crc(b));return Buffer.concat([n,b,c])};
// a small flat picture; extra = chunks before the picture data
const png=(r,g,b,extra=[])=>{const w=64,h=36,row=Buffer.concat([Buffer.from([0]),Buffer.concat(Array(w).fill(Buffer.from([r,g,b])))]),hd=Buffer.alloc(13);hd.writeUInt32BE(w);hd.writeUInt32BE(h,4);hd[8]=8;hd[9]=2;
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',hd),...extra,chunk('IDAT',zlib.deflateSync(Buffer.concat(Array(h).fill(row)))),chunk('IEND',Buffer.alloc(0))])};
const box=(t,d)=>{const n=Buffer.alloc(4);n.writeUInt32BE(d.length+8);return Buffer.concat([n,Buffer.from(t),d])};
const nclx=(p,t)=>box('colr',Buffer.concat([Buffer.from('nclx'),Buffer.from([0,p,0,t,0,1,0])]));
const sony=(g,p)=>Buffer.from(`<Item name="CaptureGammaEquation" value="${g}"/><Item name="CaptureColorPrimaries" value="${p}"/>`);
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1500,height:900}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(/GL_INVALID|INVALID_|shader/i.test(m.text()))errs.push(m.text())});
await pg.goto('http://localhost:8766/test.html');await sl(1500);const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
const off=await pg.evaluate(([X,REF])=>Object.entries(REF).filter(([k,v])=>v.some((r,i)=>Math.abs(ColorProfiles.CURVES[k](X[i])-r)>1e-5*Math.max(1,Math.abs(r)*3))).map(x=>x[0]),[X,REF]);ok('curves match the reference',!off.length,off);
// ---------- read from the file ----------
const det=(buf,kind)=>pg.evaluate(async([a,k])=>ColorProfiles.detect(new Blob([new Uint8Array(a)]),k),[[...buf],kind]);
const mp4=(...x)=>Buffer.concat([box('ftyp',Buffer.from('isom0000')),...x,box('mdat',Buffer.alloc(64))]);
ok('video: Rec.709 tag',(await det(mp4(box('moov',nclx(1,1))),'video'))?.id==='rec709');
ok('video: PQ tag',(await det(mp4(box('moov',nclx(9,16))),'video'))?.id==='rec2100_pq');
ok('video: Sony S-Log3 / S-Gamut3.Cine',(await det(mp4(box('moov',nclx(1,1)),box('meta',sony('s-log3-cine','s-gamut3-cine'))),'video'))?.id==='slog3_sgamut3cine');
ok('video: Sony S-Log3 / S-Gamut3',(await det(mp4(box('meta',sony('s-log3','s-gamut3'))),'video'))?.id==='slog3_sgamut3');
ok('png: P3 by its cICP',(await det(png(9,9,9,[chunk('cICP',Buffer.from([12,13,0,1]))]),'image'))?.id==='display_p3');
ok('png: P3 by its ICC name',(await det(png(9,9,9,[chunk('iCCP',Buffer.concat([Buffer.from('x\0\0'),zlib.deflateSync(Buffer.from('desc Display P3'))]))]),'image'))?.id==='display_p3');
ok('no tag = unknown',await det(png(9,9,9),'image')===null);
// ---------- the picture ----------
const imp=async(name,buf)=>{const [f]=[await pg.evaluateHandle(()=>document.getElementById('mediaHost').shadowRoot.getElementById('file'))];await pg.evaluate(()=>{});await f.asElement().setInputFiles({name,mimeType:'image/png',buffer:buf});await sl(500)};
await imp('grey.png',png(105,105,105));await imp('red.png',png(255,0,0));
const px=()=>ev(`(()=>{dirty=true;anim=null;const was=clean;clean=true;paint(performance.now());clean=was;const a=new Uint8Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.readPixels(W>>1,H>>1,1,1,gl.RGBA,gl.UNSIGNED_BYTE,a);return [...a].slice(0,3)})()`);
const near=(a,b,t=2)=>a.every((v,i)=>Math.abs(v-b[i])<=t);
await add(pg,'grey');await ev(`(T=layers[0].in+1,evalAll(),1)`);let p=await px();ok('ordinary picture is unchanged',near(p,[105,105,105],1),p);
const id=await ev(`layers[0].mid`),set=o=>ev(`(CreateMedia.setColor(['${id}'],${JSON.stringify(o)}),1)`);
await set({pick:'slog3_sgamut3cine'});p=await px();ok('S-Log3 grey card = 18 % light = display 118',near(p,[118,118,118],2),p); // code 105/255 is about the grey card (420/1023)
ok('a profile used for the first time shows at once',await ev(`(()=>{const L=layers[0],was=L.cp,o=[];for(const p of ['red_log3g10','red_log3g10']){L.cp={pick:p};dirty=true;paint(performance.now());const a=new Float32Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);gl.readPixels(W>>1,H>>1,1,1,gl.RGBA,gl.FLOAT,a);o.push([...a].join())}gl.bindFramebuffer(gl.FRAMEBUFFER,null);L.cp=was;dirty=true;return o[0]===o[1]&&!o[0].startsWith('0,0,0')})()`));
ok('Properties and media agree',await ev(`JSON.stringify(layers[0].cp)===JSON.stringify(CreateMedia.item('${id}').cp)`));
await pg.mouse.move(700,300);await pg.keyboard.press('Control+z');await sl(300);p=await px();ok('Ctrl+Z',near(p,[105,105,105],1),p);await pg.keyboard.press('Control+Shift+z');await sl(300);p=await px();ok('Ctrl+Shift+Z',near(p,[118,118,118],2),p);
await pg.reload();await sl(2500);
ok('profile kept in the project',await ev(`layers[0]?.cp?.pick`)==='slog3_sgamut3cine');
// ---------- blending: solids, so nothing depends on files ----------
await pg.evaluate(()=>localStorage.clear());await ev(`newProject()`);await sl(2500);
await ev(`(compNew(),lyNew('Solid'),lyNew('Solid'),1)`);await sl(300);
const S=(i,c,o={})=>ev(`(()=>{const L=layers[${i}];L.solid='${c}';Object.assign(L,${JSON.stringify(o)});L.srcVer=(L.srcVer||0)+1;dirty=true;return 1})()`);
await S(0,'#000000',{op:1,blend:'normal'});await S(1,'#ffffff',{op:.5});p=await px();ok('white 50 % on black = linear 188',near(p,[188,188,188]),p);
const lin=v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4,enc=v=>Math.round(255*(v<=.0031308?v*12.92:1.055*Math.min(1,v)**(1/2.4)-.055)),a=lin(200/255),c=lin(100/255);
await S(0,'#646464');for(const [m,v] of Object.entries({multiply:a*c,screen:a+c-a*c,add:a+c,lighten:a})){await S(1,'#c8c8c8',{op:1,blend:m});p=await px();ok(m,near(p,Array(3).fill(enc(v))),[p,enc(v)])}
await S(0,'#646464',{op:0});await S(1,'#c8c8c8',{blend:'multiply'});p=await px();ok('multiply over nothing = itself',near(p,[200,200,200]),p);
await S(0,'#646464',{op:1});await S(1,'#c8c8c8',{blend:'normal'});
// an adjustment layer keeps the picture when its effect does nothing visible
await ev(`(lyNew('Adjustment'),layers[2].effects.push(newInstance('curves')),panelBuild(),dirty=true,1)`);p=await px();ok('adjustment layer, neutral curve',near(p,[200,200,200]),p);
await ev(`(layers[2].op=.5,layers[2].effects[0].values.curves.master=[[0,0],[1,0]],dirty=true,1)`);p=await px();ok('adjustment layer at 50 %, black',near(p,[enc(a/2),enc(a/2),enc(a/2)]),p);
await ev(`(layers.pop(),selOnly(layers[1]),dirty=true,1)`);
// ---------- light above white and the view ----------
await S(0,'#ffffff');await S(1,'#ffffff',{blend:'add'});p=await px();ok('two whites added show as white',near(p,[255,255,255],0),p);
const view=v=>ev(`(viewSet('${v}'),1)`),btn=()=>ev(`viewBtn.hidden?null:viewBtn.textContent`);ok('header is quiet in Standard',await btn()===null);
await view('hdr_pq');const two=await px();await sl(200);ok('header names the view',await btn()==='HDR PQ',await btn());await S(1,'#ffffff',{op:0});const one=await px();
ok('HDR view: 2 x white is brighter than white',near(one,Array(3).fill(enc(1/4.926)))&&near(two,Array(3).fill(enc(2/4.926))),[one,two]);
await view('agx');p=await px();ok('AgX: white is not full white',p[0]>190&&p[0]<235&&near(p,[p[0],p[0],p[0]],2),p);
await pg.mouse.move(700,300);await pg.keyboard.press('Control+z');await sl(300);ok('undo a view',await btn()==='HDR PQ',await btn());await view('standard');p=await px();ok('Standard: white is white',near(p,[255,255,255],0),p);
await sl(200);ok('header is quiet again',await btn()===null);
await ev(`(viewSet('agx'),compNew(),1)`);ok('a new comp starts in Standard',await ev(`viewOf()`)===0);
ok('no page or WebGL errors',!errs.length,errs.slice(0,5));console.log(bad?'FAIL '+bad:'PASS');await b.close();process.exit(bad?1:0)})().catch(e=>{console.error(e);process.exit(1)});
