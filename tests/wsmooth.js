// Nodes stay smooth: the number on a node follows the drag, only changed nodes are drawn again, half resolution
// while dragging and full after, kept pictures give the same image as a fresh render, a playing video uploads per video frame
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const media=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let pass=0,fail=0;const ok=(n,c,x='')=>{c?pass++:fail++;console.log((c?'ok   ':'FAIL ')+n,x)};
await pg.addInitScript(()=>{const P=WebGL2RenderingContext.prototype,C=window.__c={passes:0,max:0,video:0,vframes:0};let scr=true,w=0;
  const bf=P.bindFramebuffer;P.bindFramebuffer=function(t,f){scr=!f||f===window.__scene;return bf.apply(this,arguments)};const vp=P.viewport;P.viewport=function(x,y,a){w=a;return vp.apply(this,arguments)};
  const da=P.drawArrays;P.drawArrays=function(){if(!scr){C.passes++;C.max=Math.max(C.max,w)}return da.apply(this,arguments)};
  const ti=P.texImage2D;P.texImage2D=function(...a){if(a[a.length-1] instanceof HTMLVideoElement)C.video++;return ti.apply(this,a)}});
await pg.goto((process.argv[2]||'http://localhost:8766')+'/test.html',{waitUntil:'networkidle'});await sl(1200);
await pg.evaluate(()=>{window.__scene=__ng.ev('SCENE&&SCENE.fb')}); // where the layers land: as large as the viewer, not an effect

await media(pg,'Test video');await media(pg,'Overlay');await pg.evaluate(()=>__d.setT(__d.layers[0].in+30));await sl(700);
// one graph (blur > curves > map range, blended with the input) on both layers, blur exposed on none
await pg.evaluate(()=>{const g=__ng.make(['gaussian_blur','curves','map_range']);__ng.use(g)});await sl(1200);
const reset=()=>pg.evaluate(()=>{Object.assign(__c,{passes:0,max:0,video:0,vframes:0})}),read=()=>pg.evaluate(()=>({...__c}));
const at=(id,pid)=>pg.evaluate(([t,p])=>{const n=__ng.t().g.nodes.find(n=>n.type===t),f=[...document.querySelectorAll('#nodesHost .ng-node[data-id="'+n.id+'"] .ng-p')].find(r=>r.dataset.pid===p).querySelector('.nf');window.__f=f;const r=f.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]},[id,pid]);
const shown=()=>pg.evaluate(()=>window.__f.querySelector('.val').textContent);
const drag=async(t,p)=>{const [x,y]=await at(t,p);await pg.mouse.move(x,y);const before=await shown();await pg.mouse.down();await pg.mouse.move(x+10,y);await sl(500);await reset();await pg.mouse.move(x+20,y);await sl(500);
  const mid=await shown(),d=await read();await reset();await pg.mouse.up();await sl(700);return {before,mid,after:await pg.evaluate(([t,p])=>__ng.t().g.nodes.find(n=>n.type===t).values[p],[t,p]),d,r:await read()}};
const full=await pg.evaluate(()=>Math.max(...__d.layers.map(L=>L.fxOut.w)));
const a=await drag('gaussian_blur','radius'),z=await drag('map_range','to_max');
ok('number follows the drag',a.mid!==a.before&&+a.mid===a.after,JSON.stringify([a.before,a.mid,a.after]));
ok('last node: fewer passes than the first',z.d.passes>0&&z.d.passes<a.d.passes,z.d.passes+' < '+a.d.passes);
ok('half resolution while dragging',a.d.max<=full/2,a.d.max+' of '+full);
ok('full resolution after release',a.r.max===full&&(await pg.evaluate(()=>Math.max(...__d.layers.map(L=>L.fxOut.w))))===full);
// kept pictures = a fresh render, on both layers that share the graph
const same=await pg.evaluate(()=>__ng.keptSame());ok('kept = fresh render on every layer',same.every(d=>d.max===0&&d.lit>0),JSON.stringify(same));
// another layer as an input, and that layer moved + an effect before the graph: nothing stale
await pg.evaluate(()=>{const g=__ng.t().g,v=__d.layers.find(L=>L.video),o=__d.layers.find(L=>!L.video);o.effects=[];g.nodes.find(n=>n.type==='blend').inp.b=__ng.layerInput(g,o.uid);__ng.draw();__d.fx('')});await sl(1000);
const px0=await pg.evaluate(()=>__ng.sum());await pg.evaluate(()=>{const o=__d.layers.find(L=>!L.video);__d.commit(o,{px:o.px+400,py:o.py+200})});await sl(1000);const px1=await pg.evaluate(()=>__ng.sum());
const same2=await pg.evaluate(()=>__ng.keptSame());ok('a moved layer input is drawn again, kept = fresh',px0!==px1&&same2.every(d=>d.max===0),JSON.stringify([px0,px1,same2]));
await pg.evaluate(()=>{for(const L of __d.layers)__ng.before(L,'gaussian_blur')});await sl(1000);const px2=await pg.evaluate(()=>__ng.sum()),same3=await pg.evaluate(()=>__ng.keptSame());
ok('an effect before the graph reaches it, kept = fresh',px2!==px1&&same3.every(d=>d.max===0),JSON.stringify([px2,same3]));
ok('no value rows left behind',await pg.evaluate(()=>{const n=__ng.live();for(let i=0;i<5;i++)__ng.draw();return __ng.live()===n}));
// playback: uploads follow the video's own frames
await reset();await pg.evaluate(()=>{const v=__d.layers.find(L=>L.video).video,f=()=>{__c.vframes++;v.requestVideoFrameCallback(f)};v.requestVideoFrameCallback(f);__ng.play(true)});await sl(2500);const p=await read();await pg.evaluate(()=>__ng.play(false));
ok('video uploads per video frame',p.video>1&&p.video<=p.vframes+2,p.video+' uploads, '+p.vframes+' video frames');
ok('no errors',!errs.length,errs.slice(0,3).join(' | '));console.log(fail?'FAIL':'PASS',pass+'/'+(pass+fail));await b.close();process.exit(fail?1:0)})();
