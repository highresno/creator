// ---------- saved searches in the timeline header, right after the tool button (Magnus 2026-12-23) ----------
// A saved search = the values that are open + the text in the search field: {id, name, items:[{k,name,group}], q}. What the field shows
// is what is saved, as with smart bins. It belongs to no layer and no project: it runs on the selected layers (none selected = all).
// Press = show only this; Shift+press = add it to what is open; press one that is on = close it. Running one is a view, not an undo
// step; saving, editing, renaming, sorting and deleting are steps (ssChange).
var SS_KEY='create.proto.saved_searches',SS_NONE='Not on these layers';
var SS_MARK='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4.5 18.212V8.23515C4.5 5.53157 4.5 4.17979 5.32376 3.33989C6.14752 2.5 7.47335 2.5 10.125 2.5H13.875C16.5267 2.5 17.8525 2.5 18.6762 3.33989C19.5 4.17979 19.5 5.53158 19.5 8.23515V18.212C19.5 20.1274 19.5 21.0852 18.8987 21.4076C18.2975 21.7301 17.5234 21.1875 15.9753 20.1024L14.1245 18.805C13.0964 18.0843 12.5824 17.724 12 17.724C11.4176 17.724 10.9036 18.0843 9.87552 18.805L8.02469 20.1024C6.47657 21.1875 5.70252 21.7301 5.10126 21.4076C4.5 21.0852 4.5 20.1274 4.5 18.212Z"/><path d="M10 7H14"/></svg>';
var ssList=[],ssBefore=null,ssSig='',ssHid=[];
try{ssList=JSON.parse(localStorage.getItem(SS_KEY))||[]}catch{}
// the one way the list changes: next = the new list; one undo step
var ssPut=json=>{ssList=JSON.parse(json);try{localStorage.setItem(SS_KEY,json)}catch{}ssSync(true)};
function ssChange(label,next){const from=JSON.stringify(ssList),to=JSON.stringify(next);if(from===to)return;ssPut(to);AppHistory.push({label,run:k=>ssPut(k==='from'?from:to)})}
var ssAdd=r=>(r.items.length||r.q)&&!ssSame(r)&&ssChange('save search',[...ssList,{id:'s'+Date.now().toString(36),name:ssText(r),...r}]);
var ssEditTo=(id,o,label)=>ssChange(label,ssList.map(s=>s.id===id?{...s,...o}:s));
var ssScope=()=>selSet.size?[...selSet].filter(L=>L!==comp&&layers.includes(L)):layers.filter(tlSoloOn);
var ssText=s=>[...s.items.map(i=>i.name),...(s.q?['“'+s.q+'”']:[])].join(', ');
var ssRule=s=>JSON.stringify([s.items.map(i=>i.k).sort(),SearchMatch.norm(s.q)]);
var ssSame=r=>{const k=ssRule(r);return ssList.some(s=>ssRule(s)===k)};
// the values and groups of the layers that a search covers; text covers every hit, a whole effect instead of each of its values
function ssHits(s,list=tlValueEntries(ssScope())){const ks=new Set(s.items.map(i=>i.k)),q=SearchMatch.norm(s.q),hit=(...a)=>q&&SearchMatch.hit(q,...a).s,whole=new Set();
  return list.filter(x=>{if(x.group){const on=ks.has(x.k)||hit(x.name);if(on)whole.add(x.name);return on}return ks.has(x.k)||!whole.has(x.of)&&hit(x.name)})}
var ssOn=(s,list)=>{const h=ssHits(s,list);return h.length>0&&h.every(x=>x.at.every(tlValueOpen))};
function ssRun(s,add){const hits=ssHits(s);if(!hits.length)return;
  if(ssOn(s)){for(const x of hits)for(const {L,g} of x.at)tlRowClose(L,g);return}
  if(!add)for(const L of ssScope())tlRowSet(L).clear();
  for(const x of hits)for(const {L,g} of x.at){const r=tlRowSet(L);r.add(g);if(x.group)r.add('exp:'+g.slice(4))}
  tlRender(true)}
// the chips: what is open on all the layers in question
function ssOpen(){const list=tlValueEntries(ssScope()),whole=new Set(),seen=new Set();
  return list.filter(x=>{if(!x.at.every(tlValueOpen)||x.of&&whole.has(x.of))return false;if(x.group)whole.add(x.name);if(seen.has(x.k))return false;seen.add(x.k);return true})}
var ssItem=x=>({k:x.k,name:x.group||x.k.startsWith('layer|')?x.plain||x.name:x.plainOf+' '+x.name,group:!!x.group});

// the field of the Shift+A popup: chips for what is open, and the save button
function ssField({at,edit}={}){const box=srch.box,sin=box.querySelector('.sin'),inp=box.querySelector('input'),chips=el('span','ss-chips'),save=el('button','tl-pb ss-save');
  box.classList.add('ss-pop');inp.before(chips);save.innerHTML=SS_MARK;sin.append(save);
  const old=edit&&ssList.find(s=>s.id===edit),keep=old?old.items.filter(i=>!tlValueEntries(ssScope()).some(x=>x.k===i.k)):[]; // values these layers lack stay in the search
  if(old&&old.q){inp.value=old.q;inp.dispatchEvent(new Event('input'))}
  const now=()=>({items:[...ssOpen().map(ssItem),...keep],q:inp.value.trim()});
  const draw=()=>{chips.textContent='';
    const add=(name,off)=>{const c=el('span','c-chip');c.append(name);const x=el('button');x.innerHTML=ICON.x;x.setAttribute('aria-label','Remove '+name);
      x.addEventListener('pointerdown',e=>e.preventDefault());x.addEventListener('click',e=>{e.stopPropagation();off();list()});c.append(x);chips.append(c)};
    for(const x of ssOpen())add(ssItem(x).name,()=>{for(const {L,g} of x.at)tlRowClose(L,g)});
    keep.forEach((i,n)=>add(i.name,()=>keep.splice(n,1)));state()};
  const state=()=>{const r=now(),same=ssSame(r);save.hidden=!r.items.length&&!r.q;save.disabled=same;
    const t=same?'Already saved':old?'Update search':'Save search';save.dataset.tip=t;save.setAttribute('aria-label',t)};
  const redraw=srch.redraw,list=()=>{redraw();draw()};
  srch.redraw=()=>{if(inp.value){inp.value='';inp.dispatchEvent(new Event('input'))}list()}; // picked = a chip, so the text has done its job
  inp.addEventListener('input',state);
  inp.addEventListener('keydown',e=>{if(e.key==='Backspace'&&!inp.value&&chips.lastChild){e.preventDefault();chips.lastChild.querySelector('button').click()}});
  save.addEventListener('click',()=>{const r=now();closeSearch();if(old)ssEditTo(old.id,{...r,...(old.name===ssText(old)?{name:ssText(r)}:{})},'edit search');else ssAdd(r);
    if(!ssOn(r))ssRun(r,true)}); // a search saved as text opens what it finds
  draw();
  if(at){const r=at.getBoundingClientRect(),up=r.top+440>innerHeight; // the field grows out of the header, the list goes where there is room
    box.classList.toggle('up',up);box.style.left=Math.max(8,Math.min(innerWidth-box.offsetWidth-8,r.left))+'px';box.style.top=up?'auto':r.top+'px';box.style.bottom=up?innerHeight-r.bottom+'px':'auto'}
  inp.focus()}

// ---------- the header ----------
var ssBox=el('div','ss');tlLead.append(ssBox);
InlineName.kind('search',{orig:id=>{const s=ssList.find(s=>s.id===id);return s?ssText(s):null},get:id=>ssList.find(s=>s.id===id)?.name??null,set:(id,v)=>ssEditTo(id,{name:v},'rename search'),
  start:()=>{if(ssBefore){for(const [L,r] of ssBefore)tlRV.set(L,new Set(r));tlRender(true)}}}); // the first press switched rows: put them back
// the field then holds this search and nothing else that happened to be open
var ssEdit=s=>{for(const L of ssScope())tlRowSet(L).clear();ssRun(s);tlRender(true);tlValueSearch({at:ssBox,edit:s.id})};
function ssMenu(e,s){e.preventDefault();e.stopPropagation();openMenu(e.clientX,e.clientY,[{label:'Edit search',action:()=>ssEdit(s),disabled:!ssScope().length},{label:'Rename',action:()=>InlineName.open('search',s.id,ssHid.some(i=>ssList[i].id===s.id)?{el:ssBox}:{within:'.ss'})},'sep',
  {label:'Delete',action:()=>ssChange('delete search',ssList.filter(x=>x.id!==s.id))}])}
// called on every frame (vhCompSync), so it first asks cheaply whether anything it shows can have changed
function ssSync(force){if(srOn)return;const head=tlLead.parentElement;
  const sig=[...selSet].map(L=>L.uid).join()+'|'+(tlSolo?[...tlSolo].map(L=>L.uid).join():'')+'|'+head.clientWidth+'|'+document.fonts.status+'|'+tlRowsSig();if(sig===ssSig&&!force)return;ssSig=sig;ssBox.textContent='';
  const ls=ssScope(),list=ls.length?tlValueEntries(ls):[],st=ssList.map(s=>ssHits(s,list).length?ssOn(s,list)?2:1:0);
  const b=el('button','tl-pb ss-find');b.innerHTML=ICON.search;b.dataset.tip='Search values (Shift+A)';b.setAttribute('aria-label','Search values');b.disabled=!ls.length;
  b.addEventListener('click',()=>tlValueSearch({at:b}));ssBox.append(b);
  const els=ssList.map((s,i)=>{const c=el('button','ss-b');c.dataset.id=s.id;c.setAttribute('aria-pressed',String(st[i]===2));c.setAttribute('aria-disabled',String(!st[i]));const n=el('span');n.textContent=s.name;InlineName.mark(n,'search',s.id);c.append(n);
    c.dataset.tip=!st[i]?SS_NONE:ssText(s);
    const go=e=>{if(!st[i])return;ssBefore=layers.map(L=>[L,new Set(tlRowSet(L))]);ssRun(s,e.shiftKey);tipHide()};
    let ev0=null;c.addEventListener('pointerdown',e=>{ev0=e;sortDrag(e,{key:s.id,axis:'x',items:()=>[...ssBox.querySelectorAll('.ss-b:not([hidden])')].map(x=>({key:x.dataset.id,els:[x]})),tap:()=>go(ev0),drop:o=>ssChange('sort searches',sortApply(ssList,x=>x.id,o))})});
    c.addEventListener('click',e=>{if(!e.detail)go(e)});c.addEventListener('contextmenu',e=>ssMenu(e,s));ssBox.append(c);return c});
  ssHid=[];if(ssBox.scrollWidth<=ssBox.clientWidth)return;
  const more=el('button','tl-pb ss-more');more.innerHTML=ICON.chev;more.dataset.tip='More searches';more.setAttribute('aria-label','More searches');ssBox.append(more);
  for(let i=els.length-1;i>=0&&ssBox.scrollWidth>ssBox.clientWidth;i--){els[i].hidden=true;ssHid.unshift(i)}
  more.classList.toggle('on',ssHid.some(i=>st[i]===2));
  more.addEventListener('click',()=>{const r=more.getBoundingClientRect();openMenu(r.left,r.bottom+4,ssHid.map(i=>({label:ssList[i].name,checked:st[i]===2,disabled:!st[i],action:()=>ssRun(ssList[i])})));
    [...menuEl.querySelectorAll('.mi')].forEach((m,n)=>{const s=ssList[ssHid[n]];m.addEventListener('contextmenu',e=>ssMenu(e,s))})})} // the hidden ones have the same menu
var SS_SAVE_WHY=()=>{const r={items:ssOpen().map(ssItem),q:''};return !ssScope().length?ndNoLayer():!r.items.length?'No open values':ssSame(r)?'Already saved':true};
COMMANDS.push({id:'timeline.save_search',name:'Save open values as a search',panels:['timeline'],aliases:['saved search','save search','timeline'],run:()=>ssAdd({items:ssOpen().map(ssItem),q:''})});
