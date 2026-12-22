// shared by wrename.js: start the app, and ren() = a real double-click on a name, checks the field, types, Enter
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
module.exports=async(tag,fn)=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});pg.setDefaultTimeout(3000);pg.setDefaultNavigationTimeout(30000);const errs=[];pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>m.type()==='error'&&!/ERR_|Failed to load/.test(m.text())&&errs.push(m.text()));
await pg.route('**/*',r=>r.request().url().startsWith('http://localhost')?r.continue():r.abort());await pg.goto('http://localhost:8766/test.html');await sl(1500);
const add=require('./_media.js');
const ok=(n,c,x)=>console.log((c?'PASS ':'FAIL ')+tag+' '+n+(c?'':'  '+JSON.stringify(x)));
// real double-click on a name; checks: field opens, left aligned, text starts where it stood; types a new name, Enter
const ren=async(n,loc,name,{key='Enter',shot}={})=>{loc=typeof loc==='string'?pg.locator(loc).first():loc;let bb;try{bb=await loc.boundingBox()}catch(e){ok(n+' (not found)',false);return}
 const tx=await loc.evaluate(e=>{const r=document.createRange();r.selectNodeContents(e);return r.getBoundingClientRect().left});
 const x=bb.x+Math.min(bb.width/2,12),y=bb.y+bb.height/2;await pg.mouse.move(x,y);await sl(60);await pg.mouse.click(x,y);await sl(90);await pg.mouse.click(x,y);await sl(250);
 const f=await pg.evaluate(()=>{const i=document.querySelector('.c-rename');if(!i)return null;const r=i.getBoundingClientRect(),c=getComputedStyle(i);return {v:i.value,foc:document.activeElement===i,al:c.textAlign,tx:r.left+parseFloat(c.paddingLeft)+parseFloat(c.borderLeftWidth),menus:document.querySelectorAll('.menu:not(.c-menu-picker),.c-menu-picker.open').length,n:document.querySelectorAll('.c-rename').length}});
 if(shot)await pg.screenshot({path:(process.env.SHOTS||'/tmp')+'/'+shot+'.png'});
 ok(n+' opens in place',f&&f.foc&&f.al==='left'&&Math.abs(f.tx-tx)<2&&!f.menus&&f.n===1,{f,tx});if(!f)return;
 await pg.keyboard.type(name);if(key==='out'){await pg.mouse.click(700,300)}else await pg.keyboard.press(key);await sl(400)};
// the pointer rests on a name, Backspace: the name must read `want`
const back=async(n,loc,want)=>{let bb;try{bb=await loc.boundingBox()}catch(e){ok(n+' (not found)',false);return}await pg.mouse.move(bb.x+Math.min(bb.width/2,12),bb.y+bb.height/2);await sl(80);await pg.keyboard.press('Backspace');await sl(400);
 const t=await loc.count()?await loc.textContent():'';ok('Backspace: '+n,t===want,[t,want])};
try{await fn({pg,sl,add,ok,ren,back,ev:f=>pg.evaluate(f)})}catch(e){ok('crash',false,e.message.slice(0,300))}ok('no page errors',!errs.length,errs.slice(0,3));await b.close()}
