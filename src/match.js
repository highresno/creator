// ---------- the ONE text matcher behind every search field and searchable dropdown (rule for every agent) ----------
// A hit never disappears because the word was typed to its end: typing one more letter of a name keeps the name.
// Upper / lower case, extra spaces and the order of the words do not matter. Never compare search text anywhere else.
var SearchMatch=(()=>{
  const norm=s=>String(s??'').normalize('NFC').toLowerCase().replace(/\s+/g,' ').trim();
  const one=(t,n,as)=>{
    if(n===t)return {s:110};
    if(n.startsWith(t))return {s:100};
    if(n.split(/[\s:·]+/).some(w=>w.startsWith(t)))return {s:90};
    if(n.includes(t))return {s:70};
    let best={s:0};
    for(const a of as){const s=a===t?65:a.startsWith(t)?60:a.includes(t)?50:0;if(s>best.s)best={s,alias:a}}
    return best};
  // how well a text fits a name (or its other names): 0 = no hit, higher = better
  function hit(text,name,aliases=[]){
    const t=norm(text);if(!t)return {s:1};
    const n=norm(name),as=aliases.map(norm),whole=one(t,n,as);if(whole.s)return whole;
    const parts=t.split(' ').map(w=>one(w,n,as));if(parts.length<2||parts.some(p=>!p.s))return {s:0};
    const low=parts.reduce((a,b)=>b.s<a.s?b:a);return {s:Math.max(40,low.s-25),alias:low.alias}}
  // the same, and letters in the right order count as a weak hit (Ctrl+Space, Shift+A)
  function score(text,name,aliases){
    const h=hit(text,name,aliases);if(h.s)return h;
    const t=norm(text);let i=0;for(const ch of norm(name))if(ch===t[i])i++;
    return i===t.length?{s:30}:{s:0}}
  // the entries of a list that fit, best first; no text = the list as it is
  const list=(text,items,nameOf=x=>x.label,aliasesOf=()=>[])=>norm(text)
    ?items.map(x=>({x,s:hit(text,nameOf(x),aliasesOf(x)).s})).filter(o=>o.s).sort((a,b)=>b.s-a.s).map(o=>o.x):[...items];
  return {norm,hit,score,list}})();
