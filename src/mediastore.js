// ---------- your own files, kept in the browser (Magnus 2026-12-23: they must survive a reload) ----------
// A page may only read a file you gave it until it reloads, so every imported, dropped or relinked file is copied to the
// browser's IndexedDB. What uses it holds its id, `fid`: a media item (real.fid), a layer (srcRef.fid), an Image node (im_src.fid).
//   MediaFiles.keep(file)   -> fid at once; the copy is made in the background
//   MediaFiles.open(fid)    -> promise of its blob: URL, or null when the copy is gone. The same URL for everybody
//   MediaFiles.url(m)       -> the URL of {fid, url} now, '' while it is being read (onload tells when)
//   MediaFiles.tidy(text)   deletes copies whose fid is not in text, when they are over a day old
// It is only the prototype's way to read a file: the real app opens it from its folder.
window.MediaFiles=(()=>{
  const urls=new Map(),opening=new Map();let base=null,busy=0;
  const db=()=>base||(base=new Promise((ok,no)=>{const r=indexedDB.open('create.media',1);r.onupgradeneeded=()=>r.result.createObjectStore('f');r.onsuccess=()=>ok(r.result);r.onerror=()=>no(r.error)}));
  const run=(mode,fn)=>db().then(d=>new Promise((ok,no)=>{const t=d.transaction('f',mode),out=fn(t.objectStore('f'));t.oncomplete=()=>ok(out);t.onerror=t.onabort=()=>no(t.error)}));
  const me={toast(){},onload(){},keep,open,url,tidy,get busy(){return busy}};
  // leaving in the middle of a copy would lose it: the browser asks first
  addEventListener('beforeunload',e=>{if(busy)e.preventDefault()});
  function keep(file){const fid=crypto.randomUUID();urls.set(fid,URL.createObjectURL(file));busy++;navigator.storage?.persist?.().catch(()=>{});
    run('readwrite',o=>{o.put({file,name:file.name,t:Date.now()},fid)}).catch(e=>me.toast(`${e?.name==='QuotaExceededError'?'Storage is full':'Could not copy the file'}. ${file.name} will be missing after a reload`)).finally(()=>busy--);
    return fid}
  function open(fid){if(urls.has(fid))return Promise.resolve(urls.get(fid));if(opening.has(fid))return opening.get(fid);
    const p=run('readonly',o=>o.get(fid)).then(r=>r.result?URL.createObjectURL(r.result.file):null,()=>null).then(u=>{opening.delete(fid);urls.set(fid,u);me.onload();return u});opening.set(fid,p);return p}
  function url(m){if(!m)return '';if(!m.fid)return m.url||'';if(urls.has(m.fid))return urls.get(m.fid)||'';open(m.fid);return ''}
  function tidy(text){return run('readwrite',o=>{const r=o.openCursor();r.onsuccess=()=>{const c=r.result;if(!c)return;if(!text.includes(c.key)&&Date.now()-c.value.t>864e5)c.delete();c.continue()}}).catch(()=>{})}
  return me})();
