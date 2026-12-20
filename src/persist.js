// The project survives a reload (Magnus 2026-12-20: "my project should look the way I placed things").
// Saved in this browser: every comp with its layers, keys, tracks and playhead. Each layer keeps a recipe for its
// picture (L.srcRef): a demo shape, a file path, or for a file from the desktop a copy of the image (video can't be kept).
const PROJ_KEY='create.proto.project.v1',PROJ_SKIP=new Set(['tex','src','video','preview','fxOut','fxBuf','fxKey','srcVer']);
function projLayer(L){const o={};for(const k in L){if(PROJ_SKIP.has(k))continue;const v=L[k];if(typeof v==='function')continue;
  if(v&&typeof v==='object'&&!Array.isArray(v)&&v.constructor!==Object)continue;o[k]=v}return o}
function projState(){const cur=compSnap();
  return {v:1,cur:compCur,layerN,comps:COMPS.map((c,i)=>{const d=i===compCur?cur:c.data;return {id:c.id,mid:c.mid,fields:d.fields,T:d.T,trk:d.trk,layers:d.layers.filter(L=>L.srcRef).map(projLayer)}})}}
let projLast='';
function projSave(){if(!layers.length&&COMPS.length===1)return;let s;try{s=JSON.stringify(projState())}catch(e){return}
  if(s===projLast)return;try{localStorage.setItem(PROJ_KEY,s);projLast=s}catch(e){}}
setInterval(projSave,1000);addEventListener('pagehide',projSave);
function projSource(L){const r=L.srcRef,set=s=>{if(!s)return;upload(L,s.src);if(s.video){L.video=s.video;s.video.play().catch(()=>{})}dirty=true;if(typeof tlRender==='function')tlRender(true)};
  if(r.shape==='square')set({src:squareLayer()});else if(r.shape==='star')set({src:starLayer()});
  else mediaSource({kind:r.kind||'image',url:r.url||r.data}).then(set)}
function projRestore(go){let st;try{st=JSON.parse(localStorage.getItem(PROJ_KEY)||'null')}catch(e){}
  if(!st||!Array.isArray(st.comps)||!st.comps.length)return false;
  const mk=o=>{const L={...o};L.tex=makeTex();const ph=document.createElement('canvas');ph.width=ph.height=1;upload(L,ph);projSource(L);return L};
  COMPS.length=0;for(const c of st.comps)COMPS.push({id:c.id,mid:c.mid,data:{fields:c.fields,layers:c.layers.map(mk),undo:[],redo:[],T:c.T||0,trk:c.trk||{}}});
  compN=COMPS.length;compCur=Math.min(st.cur||0,COMPS.length-1);layerN=Math.max(layerN,st.layerN||0);
  compLoad(COMPS[compCur].data);projLast=JSON.stringify(st);go();return true}
// a picture dropped from the desktop is kept as a copy (max 2048 px) so it comes back after a reload
function projKeepImage(L,b){try{const k=Math.min(1,2048/Math.max(b.width,b.height)),c=document.createElement('canvas');c.width=Math.round(b.width*k);c.height=Math.round(b.height*k);
  c.getContext('2d').drawImage(b,0,0,c.width,c.height);L.srcRef={data:c.toDataURL('image/webp',.9)}}catch(e){}}
COMMANDS.push({id:'file.new_project',name:'New project',aliases:['new','project','reset','clear','start over'],run:()=>{try{localStorage.removeItem(PROJ_KEY)}catch(e){}projLast='';location.reload()}});
