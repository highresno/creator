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
const SETTINGS_TABS=[{id:'appearance',label:'Appearance',body:appearanceBody}];
let settingsTab='appearance';
function appearanceBody(){
  const row=document.createElement('div');row.className='set-row';
  const lab=document.createElement('label');lab.textContent='Brightness';lab.htmlFor='setBright';
  const wrap=document.createElement('div');wrap.className='set-slider';
  const r=document.createElement('input');r.type='range';r.id='setBright';r.min='0';r.max='10';r.step='1';r.value=String(appearStep);
  const ticks=document.createElement('div');ticks.className='set-ticks';for(let i=0;i<=10;i++){const t=document.createElement('i');if(i===appearTok('--appearance-default'))t.className='def';ticks.append(t)}
  const out=document.createElement('output');out.textContent=String(appearStep);
  r.addEventListener('input',()=>{out.textContent=r.value;applyAppearance(+r.value)});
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
  document.body.append(settingsEl);settingsRender();
  settingsEl.querySelector('.set-x').addEventListener('click',closeSettings);
  setTimeout(()=>addEventListener('pointerdown',settingsOutside,true));
  addEventListener('keydown',settingsEsc,true);
}
function settingsOutside(e){if(settingsEl&&!settingsEl.contains(e.target)&&!e.target.closest('.c-menu,.menu'))closeSettings()}
function settingsEsc(e){if(e.key==='Escape'&&settingsEl){e.preventDefault();e.stopPropagation();closeSettings()}}
function closeSettings(){if(!settingsEl)return;settingsEl.remove();settingsEl=null;removeEventListener('pointerdown',settingsOutside,true);removeEventListener('keydown',settingsEsc,true)}
