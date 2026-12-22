// ---------- Q = the TOOL PIE of the panel under the pointer (Magnus 2026-12-23, after Imagine's old tool wheel) ----------
// Hold the key, flick towards a tool, let go. A quick tap leaves it open: then a click picks. Esc, the key again, a right-click
// or a click outside closes it. The order never changes, so the hand learns the direction.
//   ToolPie.open({slots, cur, pick(id), x, y, code})   slots: clockwise from the top, each a list of {id, label, icon, key};
//                                                      a slot with several tools opens them as an outer arc
//                                                      code: the key that is held (none = opened by a button or a command)
// While it is open it gets every key first (kmDown, keymap.js).
var ToolPie=(()=>{
  const HUB=52,R1=58,R2=116,R3=122,R4=166,SUB=17,GAP=1.2,TAP=250,NEAR=20;
  const lastIn={}; // the tool last used in a group is the one its slot shows
  let me=null;
  const pol=(r,a)=>{a*=Math.PI/180;return [r*Math.cos(a),r*Math.sin(a)]},turn=(a,b)=>((a-b+540)%360+360)%360-180;
  const wedge=(r1,r2,a1,a2)=>{const p=(r,a)=>pol(r,a).map(v=>v.toFixed(2)).join(' '),l=a2-a1>180?1:0;return `M${p(r2,a1)}A${r2} ${r2} 0 ${l} 1 ${p(r2,a2)}L${p(r1,a2)}A${r1} ${r1} 0 ${l} 0 ${p(r1,a1)}Z`};
  const inner=svg=>svg.replace(/^<svg[^>]*>|<\/svg>$/g,'');
  function open({slots,cur,pick,x:ox,y:oy,code}){if(me){me.close();return}closeMenu();tipHide();
    const n=slots.length,w=360/n,t0=performance.now(),m=(slots.some(s=>s.length>1)?R4:R2)+8;
    const cx=clamp(ox,m,Math.max(m,innerWidth-m)),cy=clamp(oy,m,Math.max(m,innerHeight-m)),pushed=Math.hypot(cx-ox,cy-oy)>1;
    let held=!!code,hot=null,sub=-1,ptr=[ox,oy];
    const name=s=>s.map(t=>t.id).join(),main=s=>s.find(t=>t.id===cur)||s.find(t=>t.id===lastIn[name(s)])||s[0],now=slots.flat().find(t=>t.id===cur);
    const mid=i=>-90+i*w,from=i=>{const k=slots[i].length;return mid(i)-(k*SUB+(k-1)*GAP)/2};
    const box=el('div','pie');box.setAttribute('role','menu');box.setAttribute('aria-label','Tools');
    const icon=(t,r,a,s,c)=>{const [x,y]=pol(r,a);return `<g class="ic ${c}" transform="translate(${x-s/2} ${y-s/2}) scale(${s/24})">${inner(t.icon)}</g>`};
    const paint=()=>{let h=`<circle class="disc" r="${R2+6}"/>`;
      slots.forEach((s,i)=>{const c=(s.some(t=>t.id===cur)?'on ':'')+(hot&&hot.i===i?'hot':''),a=mid(i),t=main(s);
        h+=`<path class="s ${c}" data-id="${t.id}" d="${wedge(R1,R2,a-w/2+GAP/2,a+w/2-GAP/2)}"/>`+icon(t,(R1+R2)/2,a,24,c);
        if(s.length>1){const [x,y]=pol(R2-7,a);h+=`<circle class="more" cx="${x}" cy="${y}" r="2"/>`}});
      if(sub>=0)slots[sub].forEach((t,j)=>{const a=from(sub)+j*(SUB+GAP),c=(t.id===cur?'on ':'')+(hot&&hot.j===j?'hot':'');
        h+=`<path class="s sub ${c}" data-id="${t.id}" d="${wedge(R3,R4,a,a+SUB)}"/>`+icon(t,(R3+R4)/2,a+SUB/2,21,c)});
      const t=hot?hot.t:now||slots[0][0],p=t.label.split(' '),ln=p.length>2?[p.slice(0,2).join(' '),p.slice(2).join(' ')]:[t.label],y0=5-(ln.length+(t.key?1:0)-1)*8.5;
      h+=`<circle class="hub" r="${HUB}"/>`+ln.map((s,i)=>`<text y="${y0+i*17}">${s}</text>`).join('')+(t.key?`<text class="k" y="${y0+ln.length*17+1}">${t.key}</text>`:'');
      svg.innerHTML=h};
    const find=()=>{const fast=pushed&&held&&performance.now()-t0<300; // near a window edge the pie is pushed in: a fast flick counts from where the key went down
      const dx=ptr[0]-(fast?ox:cx),dy=ptr[1]-(fast?oy:cy),r=Math.hypot(dx,dy),a=Math.atan2(dy,dx)*180/Math.PI;if(r<(fast?NEAR:R1-10))return null;
      if(sub>=0&&r>R2+2&&r<R4+30){const o=((a-from(sub))%360+360)%360,j=Math.floor(o/(SUB+GAP));if(j<slots[sub].length)return {i:sub,j,t:slots[sub][j]}}
      if(!held&&r>R2+24)return null;
      let i=0;slots.forEach((_,k)=>{if(Math.abs(turn(a,mid(k)))<Math.abs(turn(a,mid(i))))i=k});return {i,j:-1,t:main(slots[i])}};
    const done=h=>{me.close();if(h){if(slots[h.i].length>1)lastIn[name(slots[h.i])]=h.t.id;pick(h.t.id)}};
    const move=e=>{ptr=[e.clientX,e.clientY];const h=find(),was=hot,ws=sub;if(h&&h.j<0)sub=slots[h.i].length>1?h.i:-1;hot=h;
      if(sub!==ws||(h&&h.t)!==(was&&was.t)||(h&&h.j)!==(was&&was.j))paint()};
    const down=e=>{e.preventDefault();e.stopPropagation();ptr=[e.clientX,e.clientY];done(e.button===0?find():null)};
    const up=e=>{if(e.code!==code||!held)return;e.preventDefault();e.stopPropagation();
      if(performance.now()-t0<TAP&&Math.hypot(ptr[0]-ox,ptr[1]-oy)<8){held=false;hot=null;return}done(find())};
    const eat=e=>{e.preventDefault();e.stopPropagation()},shut=()=>me&&me.close();
    const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');svg.setAttribute('width',1);svg.setAttribute('height',1);svg.style.left=cx+'px';svg.style.top=cy+'px';box.append(svg);
    box.addEventListener('pointerdown',down);box.addEventListener('contextmenu',eat);box.addEventListener('wheel',eat,{passive:false});
    addEventListener('pointermove',move,true);addEventListener('keyup',up,true);addEventListener('blur',shut);
    me={key(e){e.preventDefault();e.stopImmediatePropagation();if(e.code==='Escape'||e.code===(code||'KeyQ')&&!e.repeat&&!held)me.close()},
      close(){me=null;if(opCancel===shut)opCancel=null;removeEventListener('pointermove',move,true);removeEventListener('keyup',up,true);removeEventListener('blur',shut);box.remove();updToolBox()}};
    opCancel=shut; // a right-click closes it and opens no menu (timeline.js)
    document.body.append(box);paint();updToolBox()}
  return {open,key(e){me&&me.key(e)},close(){me&&me.close()},get on(){return !!me}}})();
// a tool button in a panel's header: shows the active tool and opens the pie on itself
function toolBtn(openAt){const b=el('button','tl-pb tl-toolbtn');for(const ev of ['pointerdown','dblclick','contextmenu'])b.addEventListener(ev,e=>e.stopPropagation());
  b.addEventListener('click',e=>{e.stopPropagation();const r=b.getBoundingClientRect();openAt({x:r.left+r.width/2,y:r.top+r.height/2})});
  b.show=t=>{b.innerHTML=t.icon;b.dataset.tip='Tool: '+t.label+' (Q)';b.setAttribute('aria-label','Tool: '+t.label)};return b}
