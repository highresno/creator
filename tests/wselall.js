// RULE (Magnus 2026-12-23, src/follow.js): with several layers selected, what is done to one of them happens to all of them, as one
// undo step; a layer that is not selected, or whose track is locked, stays as it is. Layers A, B, C are selected (B is the active
// one), D is not. Every command that works on a layer is run, and the drags and fields are used for real.
// Usage: node wselall.js [part/of] [name] (build with build.py --test, dist/ on port 8766). 0/3, 1/3 and 2/3 can run side by side.
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
const [part,of]=(process.argv[2]||'0/1').split('/').map(Number),only=process.argv[3]&&new RegExp(process.argv[3]);
const ABCD="['A','B','C','D']",EACH=`for(const n of ${ABCD})`,TIME="const o=by(n);L.name=n;L.nameOwn=true;for(const k of ['in','out','track','px','py'])L[k]=o[k];layers.splice(layers.indexOf(o),1)";
const KIND={ // what the four layers are
  text:`${EACH}{const L=txNew(null);L.effects[0].values.text='Hei '+n;txMeasureLayer(L);${TIME}}try{txEnd()}catch(e){}`,
  paint:`${EACH}{lyNew('Paint');const L=sel;${TIME};L.in=30;L.effects=[newInstance('paint')];pdPlace(L,{id:null},[])}`,
  camera:`${EACH}{lyNew('Camera');const L=sel;${TIME}}`,
  audio:`${EACH}{by(n).audio=true;by(n).vol=0}`,
  threeD:"c3Toggle(layers,true)",
  next:"for(const n of ['A','B','C']){const o=by(n),N=layerClone(o);N.name=n+'2';N.in=o.out+(n==='C'?10:0);N.out=N.in+40;layers.push(N)}", // a clip right after A and B, 10 frames after C
};
const SCENE=(o={})=>`(()=>{closeMenu();autoKeyOn&&akB.click();tlSolo=null;compNew();comp.w=960;comp.h=540;${EACH}{lyNew('Solid');sel.name=n;sel.nameOwn=true}
 const by=n=>layers.find(L=>L.name===n);${ABCD}.forEach((n,i)=>{const L=by(n);L.track=i;L.in=20+i*6;L.out=120+i*8;L.px=250+i*150;L.py=150+i*70;L.sx=L.sy=.2+i*.05;L.rot=i*5+3;L.op=.9-i*.1;L.keys=null;
 ${o.fx===false?'':"const e=newInstance('gaussian_blur');e.values.radius=5+i*4;L.effects.push(e)"}});
 ${KIND[o.kind]||''};tlSort();setT(62);${o.keys?`${EACH}for(const g of ['anchor','position','scale','rotation','opacity']){setKey(by(n),g,40);setKey(by(n),g,60)}`:''}
 ${o.extra||''};selList([by('A'),by('C'),by('B')]);${o.lock?'tlTrk[2]={locked:true};':''}tlFit();panelBuild();tlRender(true);AppHistory.done.length=0;AppHistory.undone.length=0;dirty=true})()`;
const SNAP="(()=>{const o={};for(const L of layers){const p=projLayer(L);for(const k of ['view','pick','fxExp','name0','markers0','tw'])delete p[k];for(const k in p)if(p[k]==null||p[k]===false||k==='markers'&&!p[k].length||k==='sourceStart'&&!p[k])delete p[k];if(!p.d3)for(const k of ['pz','az','sz','rx','ry'])delete p[k];p.trk=JSON.stringify(tlTrk[L.track]||{});p.solo=!!(tlSolo&&tlSolo.has(L));p.rows=tlRowSet(L).size;o[L.name in o?L.name+L.uid:L.name]=JSON.stringify(p,Object.keys(p).sort());o[L.name+' fx']=JSON.stringify([L.effects,L.keys])}return o})()";
const changed=(a,b)=>[...new Set([...Object.keys(a),...Object.keys(b)])].filter(k=>a[k]!==b[k]).map(k=>k.replace(/ fx$/,'')).filter((k,i,l)=>l.indexOf(k)===i);
(async()=>{let b,pg,n=0,fails=0;const errs=[],tests=[];
  const open=async()=>{if(b)await b.close().catch(()=>{});b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});pg=await b.newPage({viewport:{width:1400,height:900}});pg.setDefaultTimeout(4000);pg.on('pageerror',e=>errs.push(e.message));
    await pg.route('**/*',r=>r.request().url().startsWith('http://localhost')?r.continue():r.abort());await pg.goto('http://localhost:8766/test.html');await pg.waitForFunction(()=>window.__ng&&window.CreateMedia,null,{timeout:20000});await sl(400)};
  const E=x=>pg.evaluate(x=>__ng.ev(x),x),T=(name,want,o,act)=>tests.push([name,want,o,act]);
  const down=async(x,y,dx,dy,mod)=>{if(mod)await pg.keyboard.down(mod);await pg.mouse.move(x,y);await pg.mouse.down();for(let i=1;i<=4;i++)await pg.mouse.move(x+dx*i/4,y+dy*i/4);await sl(60)},up=async mod=>{await pg.mouse.up();if(mod)await pg.keyboard.up(mod)};
  const drag=async(x,y,dx,dy,mod)=>{await down(x,y,dx,dy,mod);await up(mod)},mid=async l=>{const r=await l.boundingBox();return [r.x+r.width/2,r.y+r.height/2,r]};
  const bar=async n=>pg.locator(`.tl-bar[data-uid="${await E(`layers.find(L=>L.name==='${n}').uid`)}"]`).first().boundingBox();
  const over=async()=>{const r=await bar('B');await pg.mouse.move(r.x+r.width/2,r.y+8)},key=async k=>{await over();await pg.keyboard.press(k)};
  const at=(n,u,v)=>E(`(()=>{const L=layers.find(x=>x.name==='${n}'),r=cv.getBoundingClientRect(),q=shown(performance.now()),[ox,oy]=originOf(q),[wx,wy]=localToWorld(L,L.w*${u},L.h*${v});return [r.left+(ox+wx*q.zoom)/dpr,r.top+(oy+wy*q.zoom)/dpr]})()`);
  const get=k=>E(`['A','B','C','D'].map(n=>{const L=layers.find(L=>L.name===n);return ${k}})`),same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
  const by3=(a,b,t=.11)=>{const d=[0,1,2].map(i=>b[i]-a[i]);return Math.abs(d[0])>t&&d.every(x=>Math.abs(x-d[0])<t)&&a[3]===b[3]}; // A, B and C moved equally far, D not
  // ---------- every command that works on a layer ----------
  await open();const cmds=await E("Object.keys(CMD_NEEDS).filter(id=>!id.endsWith('_')).map(id=>{const n=CMD_NEEDS[id];return [id,typeof n==='string'?n:n.timeline||n['*']||'',Object.entries(CMD_ACTIVE).find(([k])=>k===id||k.endsWith('_')&&id.startsWith(k))?.[1]||'all']}).concat(COMMANDS.filter(c=>c.id.startsWith('text.animate_')).map(c=>[c.id,'text','all']))");
  const LAYER=new Set((await E('ND_ONE')).concat(['layer','trackUsed','inside','clips','step','sound','rows','keyed','parented'])),ASKS=/^(layer\.(label_colour|parent|open_comp|group_\w+|copy|rename|trim_)|track\.(colour|rename)|km\.duplicate_move|text\.load_font|effect_name\.rename|mask\.(link|follow)|edit\.deselect|layer\.replace_source)$/; // opens a menu, a field or a file: done by hand below
  const seen=new Set();for(const [id,need,rule] of cmds){if(seen.has(id)||!need.split(' ').some(x=>LAYER.has(x.split(':')[0]))||ASKS.test(id)||id.startsWith('shape.'))continue;seen.add(id);
    const o={keys:/^key\.clear|show_keyed/.test(id)};if(/^text\./.test(id))Object.assign(o,{kind:'text',fx:false});if(/^paint\./.test(id))Object.assign(o,{kind:'paint',fx:false});if(id==='layer.sound')o.kind='audio';
    if(id==='layer.center_anchor')o.extra=`${EACH}by(n).ax+=9`;if(id==='layer.clear_parent')o.extra="for(const n of ['A','B','C'])lyParentTo([by(n)],by('D').uid)";if(id==='layer.track_down')o.extra=`${EACH}by(n).track+=1`;
    T(id,rule==='all'?'all':'one',o,async()=>{await over();const why=await E(`kmCtx='timeline',kmWhy('${id}','timeline')`);if(why)return why==='Not in this font'?'':'it is grey here: '+why;await E(`void COMMANDS.find(c=>c.id==='${id}').run()`);await sl(60);if(/^text\.edit/.test(id)){await pg.keyboard.type('x');await pg.keyboard.press('Escape')}return why})}
  const tap=async(re,box='.menu .ml')=>{await sl(120);await pg.locator(box,{hasText:re}).first().click()},run=id=>E(`void COMMANDS.find(c=>c.id==='${id}').run()`);
  T('rename the layer','all',{},async()=>{await over();await run('layer.rename');await sl(80);await pg.keyboard.press('Control+a');await pg.keyboard.type('X');await pg.keyboard.press('Enter');return await E("layers.map(L=>L.name).sort().join()")==='D,X,X,X'?'':'names'});
  T('rename the effect','all',{},async()=>{await over();await run('effect_name.rename');await sl(80);await pg.keyboard.press('Control+a');await pg.keyboard.type('Soft');await pg.keyboard.press('Enter')});
  T('label colour','all',{},async()=>{await over();await run('layer.label_colour');await tap('Green')});
  T('track colour','all',{},async()=>{await over();await run('track.colour');await tap('Green')});
  T('parent','all',{},async()=>{await over();await run('layer.parent');await tap('D','.ngdrop .mi')});
  T('link a mask','all',{extra:"mskAdd(mskMake({}))"},async()=>{await over();await run('mask.link');await sl(150);await pg.locator('.ngdrop .mi').first().click()});
  // ---------- keys over the timeline ----------
  for(const k of ['w','e','Shift+W','Shift+E','m','x','Control+k','Alt+ArrowRight','Alt+Shift+ArrowLeft','Alt+ArrowUp','Shift+M'])T('timeline: '+k,'all',{},()=>key(k));
  // ---------- drags in the timeline: the layers stand still, dark = what goes away or is added, a dashed line = the old end, it changes on release ----------
  const clips=()=>get("L.in+'-'+L.out"),boxes=c=>pg.evaluate(c=>[...document.querySelectorAll(c)].filter(g=>g.style.display!=='none'&&g.getBoundingClientRect().width>0).map(g=>{const r=g.getBoundingClientRect();return [Math.round(r.left),Math.round(r.right)]}),c);
  const bars=async()=>{const o=[];for(const n of ['A','B','C'])o.push(await bar(n));return o.map(r=>[Math.round(r.x),Math.round(r.x+r.width)])};
  // a..b in frames as pixels; what is drawn during the drag against what it was and what it became. The tools' own clips: old and new, a dark part between
  const px=l=>E(`(()=>{const x=tracks.getBoundingClientRect().left;return ${JSON.stringify(l)}.map(r=>r.map(f=>Math.round(x+fx2px(f))))})()`),fr=l=>l.map(s=>s.split('-').map(Number)),up3=l=>[...l].sort((a,b)=>a[0]-b[0]||a[1]-b[1]);
  const near=(a,b)=>a.length===b.length&&up3(a).every((x,i)=>Math.abs(x[0]-up3(b)[i][0])<3&&Math.abs(x[1]-up3(b)[i][1])<3);
  const clip=(tool,side,dx,check,o={},how)=>T(`${tool}: ${side} ${dx}${how?', '+how:''}`,how==='cancel'?'none':'all',o,async()=>{await E(`setTlTool('${tool}')`);const r=await bar('B'),was=await clips(),op=await get('L.sourceStart||0'),keys=()=>E("JSON.stringify(layers.map(L=>[L.name,L.keys,L.markers||[],L.sourceStart||0]))"),k0=await keys(),x=side==='end'?r.x+r.width-3:side==='start'?r.x+3:r.x+r.width*.4,y=r.y+r.height/2;
    await down(x,y,dx,0);const live=await clips(),k1=await keys(),b1=await bars(),dark=await boxes('.tl-lost'),line=await boxes('.tl-was',0),frames=(await boxes('.tl-ghost')).length,rul=await pg.locator('.tl-cr').count();
    if(how==='cancel'){await pg.mouse.click(x+dx,y,{button:'right'});await up();await sl(80);await E("setTlTool('select')");return same(await clips(),was)&&same(await keys(),k0)&&!(await boxes('.tl-lost')).length&&!(await boxes('.tl-was')).length&&near(await bars(),(await px(fr(was))).slice(0,3))?'':'not taken back'}
    await up();await sl(150);await E("setTlTool('select')");const now=await clips(),bad=[],W=fr(was).slice(0,3),N=fr(now).slice(0,3);
    if(!same(live,was)||k1!==k0)bad.push('the layers changed before the release');if(frames)bad.push('a ghost frame');
    const moves=tool==='slide'||tool==='slip',want={bars:moves?N:W.map(([a,b],i)=>[Math.max(a,N[i][0]),Math.min(b,N[i][1])]),line:tool==='slip'?[]:tool==='slide'?W.flat().map(f=>[f,f]):W.map((w,i)=>{const f=w[0]!==N[i][0]?w[0]:w[1];return [f,f]})};
    if(!moves&&!(tool==='ripple'&&dx<0))want.dark=W.map(([a,b],i)=>a!==N[i][0]?[Math.min(a,N[i][0]),Math.max(a,N[i][0])]:[Math.min(b,N[i][1]),Math.max(b,N[i][1])]);
    for(const [k,got] of [['bars',b1],['line',line],['dark',dark]])if(want[k]&&!near(got,await px(want[k])))bad.push(k+' '+JSON.stringify([got,await px(want[k])]));
    if(tool==='slip'&&dark.length)bad.push('dark in a slip');if(!!rul!==!['select','slide'].includes(tool)&&tool!=='slide')bad.push(rul+' rulers');
    if((await boxes('.tl-lost')).length||(await boxes('.tl-was')).length)bad.push('something is left');const c=await check({was,now,op,src:await get('L.sourceStart||0')});if(c)bad.push(c);return bad.join('; ')});
  const len=l=>l.map(s=>{const [a,b]=s.split('-').map(Number);return b-a}),sub=(a,b)=>a.map((x,i)=>b[i]-x);
  clip('select','end',-80,({was,now})=>{const d=sub(len(was),len(now));return d[0]<0&&d[0]===d[1]&&d[1]===d[2]&&!d[3]?'':'lengths '+d});
  clip('select','start',-60,({was,now})=>{const d=sub(len(was),len(now));return d[0]>0&&d[0]===d[1]&&d[1]===d[2]&&!d[3]?'':'lengths '+d});
  const longer=({was,now})=>{const d=sub(len(was),len(now));return d[0]>0&&d[0]===d[1]&&d[1]===d[2]&&!d[3]?'':'lengths '+d};
  clip('select','end',60,longer);
  clip('select','start',40,({was,now})=>{const d=sub(len(was),len(now));return d[0]<0&&d[0]===d[1]&&d[1]===d[2]&&!d[3]?'':'lengths '+d},{keys:1});
  clip('select','end',-80,()=>'',{},'cancel');
  clip('ripple','end',60,longer,{kind:'next',keys:1});
  clip('roll','end',60,({was,now})=>{const d=sub(len(was),len(now));return d[0]>0&&d[0]===d[1]&&d[2]===10&&!d[3]?'':'lengths '+d},{kind:'next'}); // C has 10 frames of room
  clip('ripple','end',-80,({was,now})=>{const d=sub(len(was),len(now));return d[0]<0&&d[0]===d[1]&&d[1]===d[2]&&!d[3]?'':'lengths '+d},{kind:'next'});
  clip('roll','end',-60,({was,now})=>{const d=sub(len(was),len(now));return d[0]<0&&d[0]===d[1]&&d[1]===d[2]&&!d[3]?'':'lengths '+d},{kind:'next'});
  clip('slide','middle',-40,({was,now})=>same(len(was),len(now))&&was[0]!==now[0]&&was[3]===now[3]?'':now.join(),{kind:'next'});
  clip('slip','middle',-40,({was,now,op,src})=>same(was,now)&&by3(op,src,.02)?'':'source '+src,{extra:`${EACH}by(n).audioOnly=by(n).audio=true`});
  T('a clip that meets its neighbour stops, the others go on','some',{kind:'next'},async()=>{const r=await bar('B'),was=await clips();await drag(r.x+r.width-3,r.y+8,90,0);await sl(100);const d=sub(len(was),len(await clips()));return d[0]===0&&d[1]===0&&d[2]===10?'':'lengths '+d});
  T('razor','all',{},async()=>{await E("setTlTool('razor')");const r=await bar('B');await pg.mouse.click(r.x+r.width/2,r.y+8);await sl(80);await E("setTlTool('select')");return await E('layers.length')===7?'':await E('layers.length')+' clips'});
  T('a clip that is not selected','D',{},async()=>{const r=await bar('D');await drag(r.x+r.width-3,r.y+8,-60,0)});
  T('a locked track','AB',{lock:true},async()=>{const r=await bar('B');await drag(r.x+r.width-3,r.y+8,-60,0)});
  for(const [i,k] of ['eye','lock'].entries())T('track head: '+k,'all',{},()=>pg.locator('.tl-name[data-track="1"] .tl-pb').nth(i).click());
  // ---------- several tracks, selected by their headers, and several markers ----------
  const head2=async t=>{const r=await pg.locator(`.tl-name[data-track="${t}"]`).first().boundingBox();return [r.x+r.width*.55,r.y+r.height/2,r]},heads=async(...ts)=>{for(const [i,t] of ts.entries()){const [x,y]=await head2(t);await pg.mouse.move(x,y);if(i)await pg.keyboard.down('Control');await pg.mouse.down();await pg.mouse.up();if(i)await pg.keyboard.up('Control');await sl(60)}};
  const field=k=>E(`[0,1,2,3].map(t=>String(trkOf(t)['${k}']??''))`),abc=(v,x)=>v[0]===x&&v[1]===x&&v[2]===x&&v[3]===''?'':v.join();
  T('three tracks: colour from the right-click menu','all',{},async()=>{await heads(0,1,2);const [x,y]=await head2(1);await pg.mouse.click(x,y,{button:'right'});await tap('Yellow');return abc(await field('color'),'yellow')});
  for(const [i,k] of ['hidden','locked'].entries())T('three tracks: '+k,'all',{},async()=>{await heads(0,1,2);await pg.locator('.tl-name[data-track="1"] .tl-pb').nth(i).click();return abc(await field(k),'true')});
  const typed=async s=>{await sl(120);await pg.keyboard.press('Control+a');await pg.keyboard.type(s);await pg.keyboard.press('Enter');await sl(60)};
  T('three tracks: rename from the menu','all',{},async()=>{await heads(0,1,2);const [x,y]=await head2(1);await pg.mouse.click(x,y,{button:'right'});await tap('Rename');await typed('Sky');return abc(await field('name'),'Sky')});
  T('three tracks: double-click the name','all',{},async()=>{await heads(0,1,2);const r=await pg.locator('.tl-name[data-track="1"] .tl-tn').boundingBox();await pg.mouse.dblclick(r.x+4,r.y+r.height/2,{delay:20});await typed('Sky #');const v=(await field('name')).join();return v==='Sky 1,Sky 2,Sky 3,'?'':v});
  T('three tracks: number the names','all',{extra:"for(const t of [0,1,2])tlTrk[t]={name:'Sky'}"},async()=>{await heads(0,1,2);const [x,y]=await head2(1);await pg.mouse.click(x,y,{button:'right'});await tap('Number names');const v=(await field('name')).join();return v==='Sky 1,Sky 2,Sky 3,'?'':v});
  T('three tracks: Backspace on the name','all',{extra:"for(const t of [0,1,2])tlTrk[t]={name:'Sky'}"},async()=>{await heads(0,1,2);await pg.locator('.tl-name[data-track="1"] .tl-tn').hover();await pg.keyboard.press('Backspace');const v=(await field('name')).join('');return v===''?'':v});
  T('two tracks: drag them up past two','move',{},async()=>{await heads(0,1);const [x,y,r]=await head2(1);await down(x,y,0,-r.height*2.1);await sl(250);await up();await sl(500);const v=await E("['A','B','C','D'].map(n=>layers.find(L=>L.name===n).track).join()");return v==='2,3,0,1'?'':v});
  T('a press on one of three tracks selects that one','none',{},async()=>{await heads(0,1,2);const [x,y]=await head2(1);await pg.mouse.click(x,y);await sl(60);const v=await E("[...selSet].map(L=>L.name).join()");return v==='B'?'':v});
  for(const k of ['m','x'])T('three tracks: '+k,'all',{},async()=>{await heads(0,1,2);await pg.keyboard.press(k)});
  const LK={extra:"for(const t of [0,1,2])tlTrk[t]={locked:true}"},lit=()=>E("tlTrkOn().join()"),shown3=()=>pg.evaluate(()=>[...document.querySelectorAll('.tl-name.on[data-track]')].map(n=>n.dataset.track).sort().join());
  T('locked tracks: select three and unlock them','all',LK,async()=>{await heads(0,1,2);if(await shown3()!=='0,1,2')return 'shown '+await shown3();if(await E('selSet.size'))return 'a locked clip is selected';await pg.locator('.tl-name[data-track="1"] .tl-pb').nth(1).click();const v=(await field('locked')).join('');return v||await E('selSet.size')!==3?'locked '+v+' clips '+await E('selSet.size'):''});
  T('lock three tracks, then unlock them','none',{},async()=>{await heads(0,1,2);const b=pg.locator('.tl-name[data-track="1"] .tl-pb').nth(1);await b.click();if(await lit()!=='0,1,2')return 'let go: '+await lit();await sl(80);await b.click();const v=(await field('locked')).join('');for(let i=0;i<2;i++){await E("void COMMANDS.find(c=>c.id==='edit.undo').run()");await sl(60)}return v||(await E('selSet.size')===3?'':'clips not selected')});
  T('locked tracks: colour, and their clips stay','all',LK,async()=>{await heads(0,1,2);await pg.keyboard.press('x');await pg.keyboard.press('m');if(await E('layers.length')!==4||await E('layers.some(L=>L.muted)'))return 'a locked clip changed';const [x,y]=await head2(1);await pg.mouse.click(x,y,{button:'right'});await tap('Yellow');return abc(await field('color'),'yellow')});
  T('one locked and one open track: rename','AB',{extra:"tlTrk[0]={locked:true}"},async()=>{await heads(0,1);const r=await pg.locator('.tl-name[data-track="1"] .tl-tn').boundingBox();await pg.mouse.dblclick(r.x+4,r.y+r.height/2,{delay:20});await typed('Sky');const v=(await field('name')).join();return v==='Sky,Sky,,'?'':v});
  const names5=k=>E(`[3,4,5].map(t=>trkOf(t)['${k}']||'').join()`);
  T('empty tracks: colour','D',{},async()=>{await pg.mouse.move(700,700);await E('tl.y0-=70;tlRender(true)');await heads(3,4,5);if(await lit()!=='3,4,5')return 'picked '+await lit();const [x,y]=await head2(4);await pg.mouse.click(x,y,{button:'right'});await tap('Yellow');const v=await names5('color');return v==='yellow,yellow,yellow'?'':v});
  T('empty tracks: eye leaves them alone','D',{},async()=>{await E('tl.y0-=70;tlRender(true)');await heads(3,4,5);await pg.locator('.tl-name[data-track="3"] .tl-pb').first().click();const v=await names5('hidden');return v==='true,,'?'':v});
  T('locked tracks: Esc lets go','none',LK,async()=>{await heads(0,1,2);await pg.keyboard.press('Escape');return await lit()});
  T('locked tracks: selecting a clip lets go','none',LK,async()=>{await heads(0,1);const r=await bar('D');await pg.mouse.click(r.x+r.width/2,r.y+r.height/2);await sl(60);const v=await lit();return v==='3'?'':v});
  const MK={extra:"comp.markers=[{id:'p',f:10,d:20,name:'',color:null},{id:'q',f:50,d:10,name:'',color:null},{id:'r',f:80,d:15,name:'',color:null}]"},mks=()=>E("mkList(comp).map(m=>m.f+'+'+m.d).join()");
  const mtest=(n,act,want)=>T('two markers: '+n,'none',MK,async()=>{await E("void(mkSel=new Set(['p','q'].map(i=>mkKey(comp,comp.markers.find(m=>m.id===i)))),mkDraw(true))");const m=pg.locator('.mk-lane .mk.sel').first(),r=await m.boundingBox();await act(m,r);await sl(80);const v=await want();await E("void COMMANDS.find(c=>c.id==='edit.undo').run()");await sl(80);return v||(await mks()==='10+20,50+10,80+15'&&!await E('mkList(comp).some(m=>m.color)')?'':'undo left '+await mks())});
  mtest('longer',async(m)=>{const [x,y]=await mid(m.locator('.mk-e'));await drag(x,y,30,0)},async()=>{const d=(await mks()).split(',').map(s=>+s.split('+')[1]);return d[0]-20===d[1]-10&&d[0]>20&&d[2]===15?'':d.join()});
  mtest('move',async(m,r)=>{await drag(r.x+3,r.y+r.height/2,30,0)},async()=>{const f=(await mks()).split(',').map(s=>+s.split('+')[0]);return f[0]-10===f[1]-50&&f[0]>10&&f[2]===80?'':f.join()});
  mtest('colour',async(m,r)=>{await pg.mouse.click(r.x+3,r.y+r.height/2,{button:'right'});await tap('Colour');await tap('Yellow')},async()=>{const c=await E("mkList(comp).map(m=>m.color||'').join()");return c==='yellow,yellow,'?'':c});
  // ---------- value fields: drag = by as much, typed = the same value, Backspace = each its own default ----------
  const row=re=>pg.locator('#props .prow').filter({has:pg.locator('.plabel',{hasText:re})}).first();
  const VAL={Opacity:['L.op',{}],Position:['L.px',{}],Scale:['L.sx',{}],Rotation:['L.rot',{}],Anchor:['L.ax',{}],Radius:['L.effects[0].values.radius',{open:''}],Size:["L.effects.find(e=>e.effect==='text').values.size",{open:'text',kind:'text',fx:false}]};
  for(const [name,[k,o]] of Object.entries(VAL)){const q={open:null,...o},f=()=>row(name).locator('.nf,.c-slider')[name==='Rotation'?'last':'first']();
    T('Properties: drag '+name,'all',q,async()=>{const a=await get(k),[x,y]=await mid(f());await drag(x,y,name==='Opacity'?-8:16,0);await sl(60);const b=await get(k);return by3(a,b,name==='Opacity'||name==='Scale'?.006:.11)?'':a+' > '+b});
    T('Properties: type '+name,'all',q,async()=>{await f()[name==='Opacity'||name==='Radius'?'dblclick':'click']();await sl(80);await pg.keyboard.press('Control+a');await pg.keyboard.type('33');await pg.keyboard.press('Enter');const b=await get(k);return b[0]===b[1]&&b[1]===b[2]&&b[0]!==b[3]?'':b.join()});
    T('Properties: Backspace on '+name,'all',name==='Anchor'?{...q,extra:`${EACH}by(n).ax+=9`}:name==='Size'?{...q,extra:`${EACH}by(n).effects[0].values.size=77`}:q,async()=>{await row(name).locator('.plabel').hover();await pg.keyboard.press('Backspace')})}
  const show={extra:`${EACH}{tlRowSet(by(n)).add('position');tlRowSet(by(n)).add('opacity')}`},tr=async(g,s)=>pg.locator(`.tl-name.sub[data-uid="${await E('sel.uid')}"][data-g="${g}"] ${s}`).first();
  T('timeline row: drag Opacity','all',show,async()=>{const a=await get('L.op'),[x,y]=await mid(await tr('opacity','.nf'));await drag(x,y,-10,0);const b=await get('L.op');return by3(a,b,.006)?'':a+' > '+b});
  T('timeline row: I on Position','all',show,async()=>{await (await tr('position','.nf')).hover();await pg.keyboard.press('i')});
  T('Blend mode','all',{open:null},async()=>{await row('Blend').locator('button.dd').last().click();await tap('Screen')});
  T('link button on Scale','all',{open:null},()=>row('Scale').locator('.slink').click());
  T('Clear keyframes on Position','all',{open:null,keys:1},async()=>{await row('Position').click({button:'right',position:{x:20,y:8}});await tap('Clear keyframes')});
  T('auto key','all',{open:null,keys:1},async()=>{await E("autoKeyOn||akB.click()");const [x,y]=await mid(row('Position').locator('.nf').first());await drag(x,y,16,0);await E("autoKeyOn&&akB.click()");const b=await get('L.keys.position.length');return b.join()==='3,3,3,2'?'':b.join()});
  T('an effect only some of them have','AB',{extra:"by('C').effects.length=0",open:''},async()=>{const [x,y]=await mid(row('Radius').locator('.nf,.c-slider').first());await drag(x,y,16,0)});
  T('paste a driver','all',{},async()=>{await E("drvPaste({u:sel.uid,k:'op'},{u:layers.find(L=>L.name==='D').uid,k:'op'})")});
  T('an expression','all',{},async()=>{await E("exSet(sel,'opacity','50')")});
  // ---------- effects ----------
  const head=()=>pg.locator('#props [data-rn^="fx:"]').first();
  for(const k of ['m','x'])T('effect: '+k,'all',{open:null},async()=>{await head().click();await sl(450);await pg.keyboard.press(k)});
  for(const k of ['Reset all','Duplicate','Remove'])T('effect menu: '+k,'all',{},async()=>{await E("void effectMenu(sel.effects[0],300,200)");await tap(k)});
  T('add an effect from search','all',{},async()=>{const r=await pg.locator('#timelineHost .tl-tracks').boundingBox();await pg.mouse.move(r.x+r.width-30,r.y+r.height-12);await pg.keyboard.press('Control+Space');await sl(250);await pg.keyboard.type('curves');await sl(300);await pg.keyboard.press('Enter')});
  // ---------- the viewer ----------
  const view=(n,u,v,dx,dy,k,want,mod)=>T('viewer: '+n,'all',{},async()=>{const a=await get(k),[x,y]=await at('B',u,v),o=mod==='turn'?9:0;await drag(x+o,y+o,dx,dy,mod==='Alt'?mod:null);const b=await get(k);return want(a,b)?'':a+' > '+b});
  const ratio=(a,b)=>{const r=[0,1,2].map(i=>b[i]/a[i]);return Math.abs(r[0]-1)>.02&&r.every(x=>Math.abs(x-r[0])<.02)&&a[3]===b[3]};
  view('scale handle',1,1,30,20,'L.sx',ratio);view('scale handle, Y',1,1,30,20,'L.sy',ratio);view('scale handle with Alt',1,1,30,20,'L.sy/L.sx',(a,b)=>a.every((v,i)=>Math.abs(v-b[i])<.02)?'same':'','Alt');view('rotate at the corner',1,1,-25,30,'L.rot',by3,'turn');view('Alt+drag the anchor',.5,.5,25,10,'L.ax',(a,b)=>by3(a,b),'Alt');
  for(const [k,v,t] of [['g','L.px',by3],['s','L.sx',ratio],['r','L.rot',by3]])T('viewer: '+k,'all',{},async()=>{const a=await get(v),[x,y]=await at('B',.9,.8);await pg.mouse.move(x,y);await pg.keyboard.press(k);await pg.mouse.move(x+20,y+10);await pg.mouse.move(x+40,y-25);await pg.mouse.click(x+40,y-25);const b=await get(v);return t(a,b)?'':a+' > '+b});
  T('viewer: r, then right-click','none',{},async()=>{const [x,y]=await at('B',.9,.8);await pg.mouse.move(x,y);await pg.keyboard.press('r');await pg.mouse.move(x+40,y-25);await pg.mouse.click(x+40,y-25,{button:'right'})});
  for(const k of ['g','r','s'])T('viewer: Alt+'+k,'all',{},async()=>{const [x,y]=await at('B',.3,.3);await pg.mouse.move(x,y);await pg.keyboard.press('Alt+'+k)});
  T('viewer: dragging a layer moves that one','none',{},async()=>{const [x,y]=await at('B',.3,.3);await drag(x,y,40,25)});
  T('viewer: a rectangle is a mask on the active layer','one',{},async()=>{await E("ViewTools.set('rect')");const [x,y]=await at('B',.3,.3);await drag(x,y,40,30);await E("ViewTools.set('select')")});
  T('3D switch off','all',{kind:'threeD',open:null},()=>run('layer.three_d'));
  T('3D: turn round X','all',{kind:'threeD',open:null},async()=>{const a=await get('L.rx||0');const [x,y]=await mid(row(/X Rotation|Rotation X/).locator('.nf').last());await drag(x,y,16,0);const b=await get('L.rx||0');return by3(a,b)?'':a+' > '+b});
  // ---------- run ----------
  const list=tests.filter(t=>!only||only.test(t[0])).filter((t,i)=>i%of===part);
  for(const [name,want,o,act] of list){let bad=[];try{if(n++&&n%8===0)await open();await pg.mouse.move(700,5);await pg.keyboard.press('Escape');await E(SCENE(o));await sl(150);await E(`(()=>{const f=${o.open===null?'null':o.open?`sel.effects.find(e=>e.effect==='${o.open}')`:'sel.effects[0]'};P.selected=sel.fxExp=f?f.uid:null;panelBuild()})()`);await sl(60);
      const a=await E(SNAP),r=await act();if(typeof r==='string'&&r)bad.push(r);await sl(200);await E('closeMenu()');const b=await E(SNAP),ch=changed(a,b),hit=['A','B','C'].filter(k=>ch.includes(k)).join(''),steps=await E('AppHistory.done.length'),made=Object.keys(b).length>Object.keys(a).length;
      if(ch.includes('D')&&want!=='D'&&!/^(D|move)$/.test(want))bad.push('D changed');
      const ok={all:hit==='ABC'||!hit&&made,one:hit==='B'||!hit,none:!ch.length,some:!!hit,move:hit==='ABC'&&ch.includes('D'),D:hit===''&&ch.includes('D'),AB:hit==='AB'}[want];if(!ok)bad.push(`changed "${ch}", expected ${want}`);
      if(steps>1)bad.push(steps+' undo steps');if(steps===1){await E("void COMMANDS.find(c=>c.id==='edit.undo').run()");await sl(120);const left=changed(a,await E(SNAP)).filter(k=>/^[A-D]$/.test(k));if(left.length&&!/rows|show_keyed|from search|driver/.test(name)){const z=await E(SNAP);bad.push('undo left '+left+' '+['',' fx'].map(x=>{const p=a[left[0]+x],q=z[left[0]+x];return p===q?'':p+' >> '+q}).join(' '))}}
    }catch(e){bad.push('crashed: '+e.message.slice(0,150).replace(/\n/g,' '));await open()}
    if(bad.length)fails++;console.log((bad.length?'FAIL ':'ok   ')+name+(bad.length?'  '+bad.join('; '):''))}
  if(errs.length){fails++;console.log('PAGE ERRORS',[...new Set(errs)].slice(0,5))}
  await b.close();console.log(`${list.length} tests, ${fails} failed`);process.exit(fails?1:0)})();
