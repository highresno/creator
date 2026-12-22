// ---------- open comps as tabs, in a row of their own under File / Edit (Magnus 2026-12-22, like Imagine) ----------
// A tab is only a view: closing it never touches the comp, which stays in the media browser. compOpen (viewerhead.js) holds the
// tabs; the comp you are in always has one, however it was opened (compLoad adds it). Tabs are not undo steps.
// The last tab closed = no comp open (compCur -1), the same empty view as a new project.
var ctEl=document.getElementById('ctabs'),ctSig='',ctHidden=[];
function compTabs(){return compOpen.map(id=>COMPS.find(c=>c.id===id)).filter(Boolean)}
function compTabGo(i){const c=compTabs()[i];if(c)compShow(c.id);else toast('No comp tab '+(i+1))}
// close these tabs; when the open comp is among them, the tab to its right (else left) takes over
function compTabClose(ids){const tabs=compTabs(),cur=COMPS[compCur],at=tabs.indexOf(cur),stay=c=>!ids.includes(c.id);
  const next=!cur||stay(cur)?cur:tabs.slice(at).find(stay)||tabs.slice(0,at).reverse().find(stay);
  if(next!==cur){if(next)compShow(next.id);else{compStash();const none=compBlank();play(false);compCur=-1;compLoad(none)}}
  compOpen=compOpen.filter(id=>!ids.includes(id));vhCompSync()}
var compTabOthers=id=>compTabs().map(c=>c.id).filter(x=>x!==id);
function compTabMenu(x,y,id,within){openMenu(x,y,[{cmd:'comp.rename',action:()=>InlineName.open('comp',id,{within})},'sep',
  {cmd:'comp.close',label:'Close',action:()=>compTabClose([id])},{cmd:'comp.close_others',label:'Close others',action:()=>compTabClose(compTabOthers(id))},
  {cmd:'comp.close_all',label:'Close all'}].map(it=>it.cmd?kmMenuItem(it):it))}
// the row is drawn again only when something in it changed; never while a tab is dragged
function compTabsSync(){if(!ctEl||srOn)return;const cur=COMPS[compCur];
  const tabs=compTabs(),names=tabs.map(c=>compNameOf(COMPS.indexOf(c))),sig=JSON.stringify([tabs.map(c=>c.id),names,cur&&cur.id,ctEl.clientWidth,document.fonts.status]);
  if(sig===ctSig)return;ctSig=sig;ctEl.textContent='';
  const els=tabs.map((c,i)=>{const t=el('div','ctab'+(c===cur?' cur':''));t.dataset.id=c.id;t.setAttribute('role','tab');t.setAttribute('aria-selected',String(c===cur));
    t.innerHTML=cmdIcon('media.comp')+'<span></span>';const n=t.querySelector('span');n.textContent=names[i];InlineName.mark(n,'comp',c.id);
    const x=el('button','ctx',ICON.x);x.setAttribute('aria-label','Close tab');x.dataset.tip='Close tab';t.append(x);ctEl.append(t);return t});
  const plus=el('button','c-iconbtn ctbtn',ICON.plus);plus.dataset.act='new';plus.setAttribute('aria-label','New comp');plus.dataset.tip='New comp';ctEl.append(plus);
  // what does not fit goes behind the arrow at the right end; the open comp always stays in the row
  ctHidden=[];if(ctEl.scrollWidth<=ctEl.clientWidth)return;
  const more=el('button','c-iconbtn ctbtn ctmore',ICON.chev);more.dataset.act='more';more.setAttribute('aria-label','More tabs');more.dataset.tip='More tabs';ctEl.append(more);
  for(let i=els.length-1;i>=0&&ctEl.scrollWidth>ctEl.clientWidth;i--){if(tabs[i]===cur)continue;els[i].hidden=true;ctHidden.unshift(tabs[i])}}
if(ctEl){
  const tabOf=e=>e.target.closest('.ctab');
  ctEl.addEventListener('pointerdown',e=>{const t=tabOf(e);if(!t||e.button!==0||e.target.closest('.ctx'))return;const id=t.dataset.id;
    sortDrag(e,{axis:'x',key:id,items:()=>[...ctEl.querySelectorAll('.ctab:not([hidden])')].map(n=>({key:n.dataset.id,els:[n]})),
      drop:order=>{compOpen=sortApply(compOpen,x=>x,order);compTabsSync()},tap:()=>compShow(id)})});
  ctEl.addEventListener('mousedown',e=>{if(e.button===1)e.preventDefault()}); // no autoscroll
  ctEl.addEventListener('auxclick',e=>{const t=tabOf(e);if(t&&e.button===1){e.preventDefault();compTabClose([t.dataset.id])}});
  ctEl.addEventListener('click',e=>{const t=tabOf(e),b=e.target.closest('button');if(!b)return;
    if(t)compTabClose([t.dataset.id]);else if(b.dataset.act==='new')compNew();
    else{const r=b.getBoundingClientRect();openMenu(r.right,r.bottom+4,ctHidden.map(c=>({label:compNameOf(COMPS.indexOf(c)),action:()=>compShow(c.id)})))}});
  ctEl.addEventListener('contextmenu',e=>{e.preventDefault();const t=tabOf(e);if(t)compTabMenu(e.clientX,e.clientY,t.dataset.id,'.ctabs');
    else openMenu(e.clientX,e.clientY,[{cmd:'comp.new'},{cmd:'comp.switch'},'sep',{cmd:'comp.close_all'}].map(it=>it.cmd?kmMenuItem(it):it))});
}
COMMANDS.push({id:'comp.close',name:'Close comp tab',aliases:['comp','composition','close','tab'],run:()=>{if(COMPS[compCur])compTabClose([COMPS[compCur].id])}},
  {id:'comp.close_others',name:'Close other comp tabs',aliases:['comp','composition','close','tabs','others'],run:()=>{if(COMPS[compCur])compTabClose(compTabOthers(COMPS[compCur].id))}},
  {id:'comp.close_all',name:'Close all comp tabs',aliases:['comp','composition','close','tabs'],run:()=>compTabClose(compTabs().map(c=>c.id))});
