const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Test video');await sl(800);
const st=()=>pg.evaluate(()=>{const a=document.activeElement;return {active:a.tagName+"."+a.className+"|"+(a.parentElement?a.parentElement.className:"")+"|"+(a.closest("[id]")||{}).id+"|"+a.value,editing:document.querySelectorAll('.editing,.nf input').length,input:!!document.querySelector('#props input')}});
for(const [where,name] of [[[1400,400],'Gaussian Blur'],[[600,300],'Curves'],[[800,750],'Map Range'],[[1400,400],'New Effect Nodes']]){await pg.mouse.move(...where);await pg.keyboard.press('Control+Space');await sl(250);await pg.keyboard.type(name);await sl(300);await pg.keyboard.press('Enter');await sl(600);console.log(name,JSON.stringify(await st()));
 await pg.keyboard.type('5');await sl(200);console.log(' after typing 5',JSON.stringify(await st()))}
console.log(errs.length?errs:'no errors');await b.close()})();
