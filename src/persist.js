// Project and shared node graphs form one atomic storage entry. Read v1 projects
// with the legacy graph library, leaving that library untouched for recovery.
const PROJ_KEY='create.proto.project.v2';
const LAYER_FIELDS=[
  'uid','name','nameOwn','name0','kind','comp','mid','srcRef','cp','w','h','audio','audioOnly','solid',
  'tw','ax','ay','px','py','sx','sy','slink','plink','alink','rot','op','vol','blend','parent','drv',
  'track','in','out','sourceStart','muted','soundOff','color','colorAuto','effects','keys','exp','markers',
  'd3','pz','az','sz','rx','ry','focal','lookAt','dof','focus','focusOn','dofAmt',
  'pick','view','fxExp'
];
function projLayer(layer){
  const data={};
  for(const key of LAYER_FIELDS)if(Object.hasOwn(layer,key))data[key]=layer[key];
  return data;
}
function projState(){
  const current=compSnap();
  const comps=COMPS.map((c,i)=>{
    const data=i===compCur?current:c.data;
    return {id:c.id,mid:c.mid,fields:data.fields,T:data.T,trk:data.trk,layers:data.layers.map(projLayer)};
  });
  return {v:2,cur:compCur,tabs:compTabs().map(c=>c.id),layerN,comps,graphs:NG};
}
let projLast='',projReady=false,projFailed=false;
let savedSnapshot=null;
function projSave(){
  if(!projReady)return;
  try{
    const data=JSON.stringify(projState());
    if(data===projLast)return;
    if((localStorage.getItem(PROJ_KEY)??null)!==savedSnapshot){
      projReady=false;
      toast('Project changed in another tab. Autosave paused.');
      return;
    }
    localStorage.setItem(PROJ_KEY,data);
    savedSnapshot=data;
    projLast=data;
    if(projFailed)toast('Project saved');
    projFailed=false;
  }catch(error){
    if(!projFailed)toast('Project save failed. Check browser storage.');
    projFailed=true;
  }
}
setInterval(projSave,1000);
addEventListener('pagehide',projSave);

function projSource(L){
  const ref=L.srcRef;
  if(ref?.ly){lySource(L);if(L.kind==='Paint')pdFetch();return} // its strokes are in IndexedDB (paintstroke.js)
  if(ref?.comp)return; // drawn from its comp (nestcomp.js)
  if(!ref || ref.missing){L.missing=true;return}
  // data: a small copy of a picture, from before the files themselves were kept
  Promise.resolve(ref.fid?MediaFiles.open(ref.fid):ref.url||ref.data).then(url=>{if(ref.fid)ref.url=url||'';return url?mediaSource({kind:ref.kind||'image',url}):null}).then(source=>{
    if(!source){L.missing=true;toast('Missing media: '+L.name);return}
    upload(L,source.src);
    if(source.video){L.video=source.video;tlVidLate(L,source.video);vidSync()}
    dirty=true;
    tlRender(true);
  });
}

function restoredCounters(comps){
  let compMax=0,layerMax=0,effectMax=0;
  const compIds=new Set();
  function suffix(id,prefix,seen){
    if(typeof id!=='string'||!id||seen.has(id))throw Error('Missing or duplicate '+prefix+' ID');
    seen.add(id);
    const number=Number(id.slice(prefix.length));
    return Number.isSafeInteger(number)&&number>0?number:0;
  }
  for(const c of comps){
    compMax=Math.max(compMax,suffix(c.id,'c',compIds));
    if(!c.fields||!Array.isArray(c.layers))throw Error('Invalid composition');
    for(const M of c.fields.masks||[])for(const e of M.effects||[])effectMax=Math.max(effectMax,+String(e.uid).slice(2)||0); // the shapes of masks
    const layerIds=new Set();
    for(const layer of c.layers){
      layerMax=Math.max(layerMax,suffix(layer.uid,'layer',layerIds));
      const effectIds=new Set();
      for(const effect of layer.effects||[]){
        effectMax=Math.max(effectMax,suffix(effect.uid,'fx',effectIds));
      }
    }
  }
  return {compMax,layerMax,effectMax};
}
function projRestore(go){
  try{
    savedSnapshot=localStorage.getItem(PROJ_KEY)??null;
    const saved=JSON.parse(savedSnapshot||'null');
    if(saved && (![1,2].includes(saved.v)||!Array.isArray(saved.comps)))throw Error('Unsupported project');
    const graphs=saved?.v===2?saved.graphs:JSON.parse(localStorage.getItem('create.proto.nodes.v1')||'[]');
    if(!Array.isArray(graphs))throw Error('Invalid graph library');
    const comps=saved?.comps||[];
    const counters=restoredCounters(comps);
    graphs.forEach(ngMigrate);
    NG=graphs;
    ngN=NG.reduce((max,g)=>Math.max(max,Number(g.id.slice(1))||0),0);
    compN=counters.compMax;
    layerN=Math.max(layerN,counters.layerMax+1,saved?.layerN||0);
    fxN=Math.max(fxN,counters.effectMax+1);
    if(!comps.length){
      projReady=true;
      projLast=saved?.v===1?'':JSON.stringify(projState());
      return false;
    }
    const restoreLayer=data=>{
      const layer={...projLayer(data),effects:data.effects||[],tex:makeTex()};
      fxClipOld(layer);
      upload(layer,lyCanvas(1,1,null));
      projSource(layer);
      return layer;
    };
    const restored=comps.map(c=>({id:c.id,mid:c.mid,data:{
      fields:c.fields,layers:c.layers.map(restoreLayer),T:c.T||0,trk:c.trk||{}
    }}));
    COMPS.splice(0,COMPS.length,...restored);
    compOpen=Array.isArray(saved.tabs)?saved.tabs:[]; // an older project has no tabs: the comp you were in gets one
    compCur=COMPS[saved.cur]?saved.cur:compOpen.length||!saved.tabs?0:-1;
    compLoad(compCur<0?compBlank():COMPS[compCur].data);
    if(layers.some(L=>L.missing))toast('Missing media. Replace the source to reconnect.');
    function link(){
      if(!window.CreateMedia?.addComp){setTimeout(link,50);return}
      COMPS.forEach((c,i)=>{
        const f=i===compCur?comp:c.data.fields;
        c.mid=CreateMedia.addComp({name:f.name,name0:f.name0,w:f.w,h:f.h,fps:f.fps,secs:((f.re??249)+1)/f.fps,quiet:true});
      });
      for(const c of COMPS)for(const L of ncLayers(c))if(ncOf(L))L.mid=ncOf(L).mid; // the browser gave its items new ids
      cpGiveBack();
    }
    link();
    if(mskPaintIds().length)pdFetch(); // strokes in masks
    projLast=saved?.v===1?'':JSON.stringify(projState());
    projReady=true;
  }catch(error){
    console.error(error);
    toast('Could not restore project. Autosave paused to protect saved data.');
    return false;
  }
  go();
  return true;
}
// a layer whose picture is a file: fid = the copy in the browser, when it is your own (mediastore.js)
function projKeep(L,kind,url,fid){L.srcRef=fid?{url,kind,fid}:{url,kind}}
MediaFiles.toast=m=>toast(m);MediaFiles.onload=()=>{ngMedVer++;dirty=true};
// copies nothing saved refers to any more; not before the project is read, and never when it could not be
setTimeout(()=>{if(!projReady)return;projSave();let all='';for(let i=0;i<localStorage.length;i++)all+=localStorage.getItem(localStorage.key(i));MediaFiles.tidy(all)},20000);
function newProject(){
  const wasReady=projReady;
  projReady=false;
  try{
    localStorage.setItem(PROJ_KEY,JSON.stringify({v:2,cur:-1,comps:[],graphs:[]}));
    window.CreateMedia?.forget?.();
  }catch(error){
    projReady=wasReady;
    toast('Could not reset project. Check browser storage.');
    return;
  }
  location.reload();
}
COMMANDS.push({id:'file.new_project',name:'New project',aliases:['new','project','reset','clear','start over'],run:newProject});
