// ===== Settings window (Magnus 2026-12-19): File > Settings…, tabs on the left; first tab Appearance =====
// Appearance: one brightness slider, 11 steps (0 = darkest, 10 = lightest, 5 = default).
// Only the surface greys (--p-grey-0..9) move, never the text greys. Steps are even in OKLab lightness:
// below 5 the lightness is scaled down (keeps the gaps between greys), above 5 a fixed amount is added.
const APPEAR_KEY='create.proto.appearance';
const appearBase=(()=>{const cs=getComputedStyle(document.documentElement),o=[];
  for(let i=0;i<=9;i++)o.push(hex(cs.getPropertyValue('--p-grey-'+i).trim()));return o})();
function appearTok(n){return parseFloat(getComputedStyle(document.documentElement).getPropertyValue(n))}
function srgbToLin(c){return c<=.04045?c/12.92:Math.pow((c+.055)/1.055,2.4)}
function linToSrgb(c){c=Math.max(0,Math.min(1,c));return c<=.0031308?c*12.92:1.055*Math.pow(c,1/2.4)-.055}
function toOklab([r,g,b]){r=srgbToLin(r);g=srgbToLin(g);b=srgbToLin(b);
  const l=Math.cbrt(.4122214708*r+.5363325363*g+.0514459929*b),m=Math.cbrt(.2119034982*r+.6806995451*g+.1073969566*b),s=Math.cbrt(.0883024619*r+.2817188376*g+.6299787005*b);
  return[.2104542553*l+.793617785*m-.0040720468*s,1.9779984951*l-2.428592205*m+.4505937099*s,.0259040371*l+.7827717662*m-.808675766*s]}
function fromOklab([L,a,b]){const l=(L+.3963377774*a+.2158037573*b)**3,m=(L-.1055613458*a-.0638541728*b)**3,s=(L-.0894841775*a-1.291485548*b)**3;
  return[linToSrgb(4.0767416621*l-3.3077115913*m+.2309699292*s),linToSrgb(-1.2684380046*l+2.6097574011*m-.3413193965*s),linToSrgb(-.0041960863*l-.7034186147*m+1.707614701*s)]}
function rgbHex(c){return '#'+c.map(v=>Math.round(v*255).toString(16).padStart(2,'0')).join('')}
let appearStep=(()=>{const d=appearTok('--appearance-default');try{const v=localStorage.getItem(APPEAR_KEY);if(v!==null&&!isNaN(+v))return Math.max(0,Math.min(10,Math.round(+v)))}catch(e){}return d})();
function applyAppearance(step){
  appearStep=step;const def=appearTok('--appearance-default'),dk=appearTok('--appearance-darken'),lt=appearTok('--appearance-lighten'),root=document.documentElement;
  appearBase.forEach((c,i)=>{const n='--p-grey-'+i;
    if(step===def){root.style.removeProperty(n);return}
    const lab=toOklab(c);lab[0]=step<def?lab[0]*(1-dk*(def-step)):lab[0]+lt*(step-def);
    root.style.setProperty(n,rgbHex(fromOklab(lab)))});
  try{localStorage.setItem(APPEAR_KEY,String(step))}catch(e){}
  readTheme();
}
applyAppearance(appearStep);

let settingsEl=null;
const SETTINGS_TABS=[{id:'appearance',label:'Appearance',body:appearanceBody},{id:'files',label:'Files',body:filesBody}];
let settingsTab='appearance';
function appearanceBody(){
  const row=document.createElement('div');row.className='set-row';
  const lab=document.createElement('label');lab.textContent='Brightness';lab.htmlFor='setBright';
  const wrap=document.createElement('div');wrap.className='set-slider';
  const r=document.createElement('input');r.type='range';r.id='setBright';r.min='0';r.max='10';r.step='1';r.value=String(appearStep);
  const ticks=document.createElement('div');ticks.className='set-ticks';for(let i=0;i<=10;i++){const t=document.createElement('i');if(i===appearTok('--appearance-default'))t.className='def';ticks.append(t)}
  const out=document.createElement('output');out.textContent=String(appearStep);
  r.addEventListener('input',()=>{out.textContent=r.value;applyAppearance(+r.value)});
  wrap.append(r,ticks);row.append(lab,wrap,out);
  const box=document.createElement('div');box.className='set-group';box.append(row,rowHeightRow());return box;
}
// TIMELINE ROW HEIGHT (Magnus 2026-12-22): 0 = today's height (default), 5 steps up, +20 % each (5 = double). Only clip/track rows grow,
// value rows stay compact; the clip thumbnail grows with the row, icons and name keep their size. Zoom still grows rows on top (ry).
const ROWH_KEY='create.proto.tlrowh',ROWH_MAX=5,ROWH_STEP=.2;
let rowhStep=(()=>{try{const v=localStorage.getItem(ROWH_KEY);if(v!==null&&!isNaN(+v))return Math.max(0,Math.min(ROWH_MAX,Math.round(+v)))}catch(e){}return 0})();
let rowhBase=0;
function applyRowHeight(step){rowhStep=step;const h=document.getElementById('timelineHost');if(!h)return;
  if(!rowhBase){h.style.removeProperty('--tl-row');rowhBase=parseFloat(getComputedStyle(h).getPropertyValue('--tl-row'))||24}
  const k=1+ROWH_STEP*step;if(step)h.style.setProperty('--tl-row',rowhBase*k+'px');else h.style.removeProperty('--tl-row');h.style.setProperty('--tl-rowk',k);
  try{localStorage.setItem(ROWH_KEY,String(step))}catch(e){}
  if(typeof tlRender==='function')tlRender(true)}
setTimeout(()=>applyRowHeight(rowhStep),0); // after the timeline exists
let rowhHover=null; // hover + Backspace resets, also while the slider has focus (the app's key handler skips inputs)
addEventListener('keydown',e=>{if(e.code==='Backspace'&&rowhHover&&settingsEl){e.preventDefault();e.stopPropagation();rowhHover()}},true);
function rowHeightRow(){
  const row=document.createElement('div');row.className='set-row';
  const lab=document.createElement('label');lab.textContent='Timeline row height';lab.htmlFor='setRowH';
  const wrap=document.createElement('div');wrap.className='set-slider';
  const r=document.createElement('input');r.type='range';r.id='setRowH';r.min='0';r.max=String(ROWH_MAX);r.step='1';r.value=String(rowhStep);
  const ticks=document.createElement('div');ticks.className='set-ticks';for(let i=0;i<=ROWH_MAX;i++){const t=document.createElement('i');if(i===0)t.className='def';ticks.append(t)}
  const out=document.createElement('output');out.textContent=String(rowhStep);
  const set=v=>{r.value=String(v);out.textContent=String(v);applyRowHeight(v)};
  r.addEventListener('input',()=>set(+r.value));
  const reset=()=>set(0);row.addEventListener('pointerenter',()=>{hoverReset=reset;rowhHover=reset});row.addEventListener('pointerleave',()=>{if(hoverReset===reset)hoverReset=null;rowhHover=null});
  wrap.append(r,ticks);row.append(lab,wrap,out);return row;
}
function settingsRender(){
  const nav=settingsEl.querySelector('.set-nav'),body=settingsEl.querySelector('.set-body');nav.textContent='';body.textContent='';
  for(const t of SETTINGS_TABS){const b=document.createElement('button');b.className='set-tab'+(t.id===settingsTab?' cur':'');b.textContent=t.label;
    b.addEventListener('click',()=>{settingsTab=t.id;settingsRender()});nav.append(b)}
  body.append(SETTINGS_TABS.find(t=>t.id===settingsTab).body());
}
function openSettings(){
  if(settingsEl)return;
  settingsEl=document.createElement('div');settingsEl.className='settings c-float';settingsEl.setAttribute('role','dialog');settingsEl.setAttribute('aria-label','Settings');
  settingsEl.innerHTML='<div class="set-head"><span>Settings</span><button class="c-iconbtn set-x" aria-label="Close">'+ICON.x+'</button></div><div class="set-main"><nav class="set-nav"></nav><div class="set-body"></div></div>';
  document.body.append(settingsEl);settingsRender();settingsPlace();settingsDrag(settingsEl.querySelector('.set-head'));
  settingsEl.querySelector('.set-x').addEventListener('click',closeSettings);
  setTimeout(()=>addEventListener('pointerdown',settingsOutside,true));
  addEventListener('keydown',settingsEsc,true);
}
// MOVE (Magnus 2026-12-23): drag the title bar; it opens where it was last dropped (first time: the middle). Some of the
// title bar always stays on screen. Esc or right-click while dragging puts it back.
const SET_POS='create.proto.settingspos';
let settingsPos=(()=>{try{const p=JSON.parse(localStorage.getItem(SET_POS));if(p&&isFinite(p[0])&&isFinite(p[1]))return p}catch(e){}return null})(),settingsMove=null;
function settingsPlace(){if(!settingsEl)return;const w=settingsEl.offsetWidth,h=settingsEl.offsetHeight,g=appearTok('--settings-grip'),hd=settingsEl.querySelector('.set-head').offsetHeight;
  const [x,y]=settingsPos||[(innerWidth-w)/2,(innerHeight-h)/2];
  settingsEl.style.left=Math.round(Math.max(g-w,Math.min(innerWidth-g,x)))+'px';settingsEl.style.top=Math.round(Math.max(0,Math.min(innerHeight-hd,y)))+'px'}
addEventListener('resize',settingsPlace);
function settingsDrag(head){
  const end=keep=>{const m=settingsMove;if(!m)return;settingsMove=null;if(head.hasPointerCapture(m.id))head.releasePointerCapture(m.id);
    if(!keep)settingsPos=m.old;else if(m.moved){settingsPos=[settingsEl.offsetLeft,settingsEl.offsetTop];try{localStorage.setItem(SET_POS,JSON.stringify(settingsPos))}catch(e){}}
    settingsPlace()};
  head.addEventListener('pointerdown',e=>{if(settingsMove){if(e.button===2)end(false);return}if(e.button||e.target.closest('button'))return;
    head.setPointerCapture(e.pointerId);settingsMove={id:e.pointerId,dx:e.clientX-settingsEl.offsetLeft,dy:e.clientY-settingsEl.offsetTop,old:settingsPos,end}});
  // a second button while one is down comes as a pointermove, not a pointerdown
  head.addEventListener('pointermove',e=>{const m=settingsMove;if(!m)return;if(e.buttons&2){end(false);return}m.moved=true;settingsPos=[e.clientX-m.dx,e.clientY-m.dy];settingsPlace()});
  head.addEventListener('pointerup',()=>end(true));head.addEventListener('pointercancel',()=>end(false));
  head.addEventListener('contextmenu',e=>e.preventDefault());
}
function settingsOutside(e){if(settingsEl&&!settingsEl.contains(e.target)&&!e.target.closest('.c-menu,.menu'))closeSettings()}
function settingsEsc(e){if(e.key==='Escape'&&settingsEl){e.preventDefault();e.stopPropagation();if(settingsMove)settingsMove.end(false);else closeSettings()}}
function closeSettings(){if(!settingsEl)return;settingsMove=null;settingsEl.remove();settingsEl=null;removeEventListener('pointerdown',settingsOutside,true);removeEventListener('keydown',settingsEsc,true)}

// ===== Files (Magnus 2026-12-20) =====
// Auto layer colours: a new layer takes the main colour of its thumbnail (any hue, label lightness); a layer with
// no picture (or a grey one) takes its type's colour. Media row colours: the media browser tints its rows by type
// (its own saved S.rowTint; this switch calls CreateMedia.setRowTint).
const SET_AUTOCOL='create.proto.autocolor',SET_MEDIAROWS='create.proto.mediarows';
const setGet=(k,d)=>{if(k===SET_MEDIAROWS){try{return (JSON.parse(localStorage.getItem('create.proto.media'))||{}).rowTint!==false}catch(e){return d}}try{const v=localStorage.getItem(k);return v===null?d:v==='1'}catch(e){return d}};
const setPut=(k,v)=>{if(k!==SET_MEDIAROWS)try{localStorage.setItem(k,v?'1':'0')}catch(e){}dispatchEvent(new CustomEvent('create-settings',{detail:{key:k,value:v}}));if(k===SET_MEDIAROWS&&window.CreateMedia&&CreateMedia.setRowTint)CreateMedia.setRowTint(!!v)};
const TYPE_COLOUR={audio:'green',comp:'violet',video:'orange',sequence:'orange',image:'yellow',shape:'violet'};
let labelLab=null;
function labelLabs(){if(labelLab)return labelLab;const probe=document.createElement('i');document.body.append(probe);labelLab={};
  for(const c of TL_LABELS){probe.style.color=`var(--label-${c})`;const m=getComputedStyle(probe).color.match(/[\d.]+/g);if(m)labelLab[c]=toOklab(m.slice(0,3).map(v=>v/255))}
  probe.remove();return labelLab}
const acCv=document.createElement('canvas');acCv.width=acCv.height=24;
function thumbColour(L){const src=L.src;if(!src)return null;if(src.readyState!==undefined&&src.readyState<2)return undefined; // a video not ready yet: try later
  const c=acCv.getContext('2d',{willReadFrequently:true});c.clearRect(0,0,24,24);
  try{c.drawImage(src,0,0,24,24)}catch(e){return null}let d;try{d=c.getImageData(0,0,24,24).data}catch(e){return null}
  const bins=new Float32Array(36),sa=new Float32Array(36),sb=new Float32Array(36),cn=new Float32Array(36);let n=0,hit=0;
  for(let i=0;i<d.length;i+=4){if(d[i+3]<128)continue;n++;const [,a,b]=toOklab([d[i]/255,d[i+1]/255,d[i+2]/255]),C=Math.hypot(a,b);if(C<.04)continue;hit++;
    const k=Math.floor(((Math.atan2(b,a)+Math.PI)/(2*Math.PI))*36)%36;bins[k]+=C;sa[k]+=a;sb[k]+=b;cn[k]++}
  if(!n||hit<n*.05)return null; // grey picture
  // ANY colour (Magnus 2026-12-20): the main hue of the picture itself, not the nearest label. Its lightness, and a
  // chroma no stronger than the labels', come from the label colours, so clip names stay readable on it.
  let k=0;for(let i=1;i<36;i++)if(bins[i]>bins[k])k=i;const h=Math.atan2(sb[k],sa[k]),cnt=cn[k];
  const labs=Object.values(labelLabs()),Lm=labs.reduce((t,l)=>t+l[0],0)/labs.length,Cmax=Math.max(...labs.map(l=>Math.hypot(l[1],l[2])));
  const Cc=Math.min(Cmax,Math.max(.06,Math.hypot(sa[k],sb[k])/Math.max(1,cnt)));
  return rgbHex(fromOklab([Lm,Cc*Math.cos(h),Cc*Math.sin(h)]))}
function autoColour(L){const t=typeof tlTypeOf==='function'?tlTypeOf(L):'image';
  const c=(t==='audio'||t==='comp')?null:thumbColour(L);if(c===undefined)return false;
  L.color=c||TYPE_COLOUR[t]||'violet';L.colorAuto=true;return true}
setInterval(()=>{if(!setGet(SET_AUTOCOL,true))return;let ch=false;
  for(const L of layers)if(!L.colorAuto&&!L.color&&autoColour(L))ch=true;
  if(ch){dirty=true;if(typeof tlRender==='function')tlRender(true)}},400);
function setSwitch(label,key,def,onChange){const row=document.createElement('div');row.className='set-row';
  const lab=document.createElement('label');lab.textContent=label;const sw=document.createElement('button');sw.className='c-switch';sw.setAttribute('role','switch');
  const sync=()=>sw.setAttribute('aria-checked',String(setGet(key,def)));sync();sw.setAttribute('aria-label',label);
  sw.addEventListener('click',()=>{const v=!setGet(key,def);setPut(key,v);sync();onChange&&onChange(v)});row.append(lab,sw);return row}
function filesBody(){const box=document.createElement('div');box.className='set-list';
  box.append(setSwitch('Auto layer colours',SET_AUTOCOL,true),setSwitch('Media row colours',SET_MEDIAROWS,true));return box}
