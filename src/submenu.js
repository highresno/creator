// ---------- submenus: the ONE way a menu row opens more choices beside it (Magnus 2026-12-22) ----------
// Point at a row: its submenu opens at once, and the next row's takes its place, so you can glance through them. On the way
// into an open submenu the pointer may cross other rows (a diagonal); they only take over when it stops or turns away.
// Used by the layouts script's menu (app icon) and the media browser's menus. It loads early, so every script can use it.
//   const s=SubMenu.attach(menu,{row(target) -> the row under the pointer or null, open(row) -> the submenu's element (already in the
//           page) or null when the row has none}); it places the submenu, marks the row .open and removes it again.
//   s.has(node) = inside the open submenu; s.close() when the menu closes
window.SubMenu=(()=>{
  const WAIT=220,LAP=1,EDGE=4; // ms the pointer may rest on another row on its way, px the two overlap (they share one edge line), px to the window's edge
  const side=(p,a,b)=>(p.x-b.x)*(a.y-b.y)-(a.x-b.x)*(p.y-b.y);
  const inside=(p,a,b,c)=>{const x=side(p,a,b),y=side(p,b,c),z=side(p,c,a);return !((x<0||y<0||z<0)&&(x>0||y>0||z>0))};
  function attach(menu,{row,open}){
    let cur=null,sub=null,timer=0,trail=[],at=null;
    const close=()=>{clearTimeout(timer);if(sub)sub.remove();if(cur)cur.classList.remove('open');sub=cur=null};
    function show(r){if(r===cur)return;close();cur=r;sub=r&&open(r);if(!sub)return;r.classList.add('open');
      sub.addEventListener('pointerenter',()=>clearTimeout(timer));
      const m=menu.getBoundingClientRect(),q=r.getBoundingClientRect(),w=sub.offsetWidth,h=sub.offsetHeight,cs=getComputedStyle(sub);
      const left=m.right-LAP+w<=innerWidth-EDGE?m.right-LAP:Math.max(EDGE,m.left+LAP-w); // no room to the right: open to the left
      sub.style.left=left+'px';sub.style.top=Math.max(EDGE,Math.min(q.top-parseFloat(cs.paddingTop)-parseFloat(cs.borderTopWidth),innerHeight-EDGE-h))+'px'}
    // is it on its way to the submenu: inside the triangle from where it was to the submenu's near side
    function heading(p){const from=trail[0];if(!sub||!from)return false;const s=sub.getBoundingClientRect(),right=s.left>=menu.getBoundingClientRect().left+1,x=right?s.left:s.right;
      return (right?p.x>from.x:p.x<from.x)&&inside(p,from,{x,y:s.top-EDGE},{x,y:s.bottom+EDGE})}
    menu.addEventListener('pointermove',e=>{const p={x:e.clientX,y:e.clientY},r=row(e.target);at=r;clearTimeout(timer);
      if(r&&r!==cur){if(heading(p))timer=setTimeout(()=>show(at),WAIT);else show(r)}
      trail.push(p);if(trail.length>4)trail.shift()});
    menu.addEventListener('click',e=>{const r=row(e.target);if(r)show(r)}); // a tap opens it too
    return {close,has:n=>!!sub&&sub.contains(n)}}
  return {attach};
})();
