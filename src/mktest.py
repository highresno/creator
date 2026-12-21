import os
O=os.environ.get('CREATE_OUT','/tmp/ws/index.html')
s=open(O).read();k=s.index('function layerMenu(')
s=s[:k]+"window.__d={get layers(){return layers},get tlv(){return tl},get cam(){return cam},get playing(){return !!playing},get selSet(){return selSet},get T(){return T},get rows(){return L=>tlRowsFor(L).map(r=>r.g)},get pinTrack(){return tr=>{(tlTrk[tr]=tlTrk[tr]||{}).pin=true;tlRender(true)}},f2x(f){return tracks.getBoundingClientRect().left+fx2px(f)},commit(L,p){commitSet(L,p,'t')},ak(v){autoKeyOn=v},setKey,setT(v){T=v;evalAll()},fx(src){(new Function('sel','EFFECTS',src))(sel,EFFECTS);panelBuild();panelRefresh()},selKeys(a){tlKsel=new Set(a.map(([L,g,f])=>kid(L,g,f)));tlRender(true)},run(src){return (new Function('x',src))({comp,COMPS,get compCur(){return compCur},tlReplaceSource,tlMediaItems,selSet,get sel(){return sel},set sel(v){sel=v},panelBuild})}};\n"+s[k:]
open(os.path.join(os.path.dirname(O),'test.html'),'w').write(s)
