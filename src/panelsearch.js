// ---------- Ctrl+Space+Space = the search field of the panel under the pointer (Magnus 2026-12-21, approved key) ----------
// One Ctrl+Space opens the global search as before. A second Space within 350 ms while Ctrl is still held closes it again and
// puts the cursor in the panel's own search field (timeline value search, media browser search, ...). A panel without
// one keeps the global search open.
function panelSearchField(){const at=document.elementFromPoint(lastPtr[0],lastPtr[1]),area=at&&at.closest('.area');if(!area)return null;
  const tq=area.querySelector('.tl-q input');if(tq)return tq;
  const mh=area.querySelector('#mediaHead');const mq=mh&&mh.shadowRoot&&mh.shadowRoot.querySelector('#search input');if(mq)return mq;
  return area.querySelector('input.panel-search')}
let panelSpaceAt=0,panelSpaceField=null; // the field is found on the FIRST press: the open global search covers the panels
addEventListener('keydown',e=>{if(!(e.ctrlKey||e.metaKey)||e.code!=='Space'||e.altKey||e.shiftKey)return;if(e.repeat){e.preventDefault();e.stopImmediatePropagation();return}
  const now=performance.now();
  if(now-panelSpaceAt<350){panelSpaceAt=0;e.preventDefault();e.stopImmediatePropagation();const f=panelSpaceField;
    if(f){if(typeof closeSearch==='function')closeSearch();f.focus();f.select&&f.select()}return}
  panelSpaceAt=now;panelSpaceField=panelSearchField()},true);
