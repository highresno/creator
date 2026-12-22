// ---------- Shift+A over the timeline = search the layers' values (Magnus 2026-12-22, replaces the search field in the header) ----------
// The same popup as Shift+A in Nodes. It lists every value and effect of the selected layers, in Properties order. With nothing
// selected it covers every layer, and lists the layers too. The same value on several layers is one line; it names the layers when only
// some have it. A pick OPENS the row on every layer that has it, on top of the rows already open; a line that is open everywhere is
// purple and a pick closes it. An effect or Transform opens its whole group. Shift+Enter / Shift+click picks and keeps the list open.
var TL_VALUE_ICON={blend:'nodes.add_blend',opacity:'text.animate_op',volume:'layer.sound',anchor:'layer.center_anchor',position:'layer.reset_position',scale:'layer.reset_scale',rotation:'layer.reset_rotation'};
var tlValueName=g=>g==='blend'?lbl('param.blend'):KLABEL[g]||g;
// one entry per different group / value: {name, group, icon, at:[{L,g}]}; g is a row id of tlRowSet ('grp:<id>' for a group)
function tlValueEntries(ls){
  const groups=new Map(),values=new Map(),TF=['blend','opacity',...KORDER];
  const add=(map,key,make,L,g)=>{let x=map.get(key);if(!x)map.set(key,x=make());x.at.push({L,g});return x};
  for(const L of ls){const nth=new Map();
    for(const G of tlGroups(L)){let key=G.id,name=G.label;const fam=G.e?[G.e.effect,G.e.values.graph||''].join('|'):'layer';
      if(G.e){key=[G.e.effect,G.e.values.graph||'',name].join('|');const n=(nth.get(key)||0)+1;nth.set(key,n);if(n>1){key+='|'+n;name+=' '+n}} // two equal effects on one layer = two lines
      else key=name;
      const gr=add(groups,key,()=>({name,k:fam+'|*'+(G.e?'':name),plain:G.label,group:true,rank:G.e?2:(G.id==='au'||L.audioOnly)?-1:0,icon:G.e?'effect.'+G.e.effect:'layer.reset_position',at:[],vals:[]}),L,'grp:'+G.id);
      for(const g of G.vals){const vk=G.e?key+'|'+(fxKG(g)?.pid||g):g,had=values.has(vk);
        const v=add(values,vk,()=>({name:tlValueName(g),k:fam+'|'+(G.e&&fxKG(g)?.pid||g),of:name,plainOf:G.label,tf:G.e?-1:TF.indexOf(g),icon:G.e?'effect.'+G.e.effect:TL_VALUE_ICON[g],at:[]}),L,g);
        if(!had)gr.vals.push(v)}}}
  return [...groups.values()].sort((a,b)=>a.rank-b.rank).flatMap(x=>[x,...x.vals.sort((a,b)=>a.tf-b.tf)])}
function tlValueOpen({L,g}){const s=tlRowSet(L);
  if(g.startsWith('grp:'))return s.has(g)&&s.has('exp:'+g.slice(4));
  if(s.has(g))return true;const G=tlGroupOf(L,g);return !!G&&s.has('grp:'+G.id)&&s.has('exp:'+G.id)}
function tlValuePick(x){
  if(x.at.every(tlValueOpen)){for(const {L,g} of x.at)tlRowClose(L,g);return}
  for(const {L,g} of x.at){if(tlValueOpen({L,g}))continue;const s=tlRowSet(L);s.add(g);if(x.group)s.add('exp:'+g.slice(4))}
  const add=x.at.map(o=>o.L).filter(L=>!selSet.has(L)); // the layers whose rows open are selected too
  if(add.length){const keep=sel;selList(add,true);if(keep)sel=keep;panelBuild()}
  tlRender(true)}
function tlValueSearch(o={}){
  const all=!selSet.size,ls=ssScope();if(!ls.length)return;
  const items=tlValueEntries(ls).map(x=>{
    const on=[...new Set(x.at.map(o=>o.L))],some=on.length<ls.length?(on.length>3?on.length+' of '+ls.length+' layers':on.map(L=>L.name).join(', ')):'';
    return {kind:'command',name:x.name,caption:[x.group?'All values':x.of,some].filter(Boolean).join(' · '),icon:cmdIcon(x.icon)||'',
      aliases:x.group?[]:[(x.of+' '+x.name).toLowerCase()],get open(){return x.at.every(tlValueOpen)},stay:true,run:()=>tlValuePick(x)}});
  for(const s of ssList)items.push({kind:'command',name:s.name,caption:ssText(s)===s.name?'Saved search':'Saved search · '+ssText(s),icon:SS_MARK,aliases:[ssText(s).toLowerCase()],get open(){return ssOn(s)},disabled:ssHits(s).length?'':SS_NONE,run:()=>ssRun(s)});
  if(all)for(const L of ls)items.push({kind:'command',name:L.name,caption:'Layer',icon:cmdIcon('media.'+tlTypeOf(L))||'',aliases:[],stay:true,
    run:keep=>{selList([L],keep);panelBuild();tlFrameSel()}});
  openSearch(q=>{
    return items.map(it=>({it,s:scoreText(q,it.name,it.aliases).s})).filter(x=>x.s).sort((a,b)=>!!a.it.disabled-!!b.it.disabled||b.s-a.s).map(x=>x.it)},lastPtr[0]-36,lastPtr[1]-28);
  srch.box.querySelector('input').placeholder='Search';srch.box.querySelector('.sfoot').remove();ssField(o)}
