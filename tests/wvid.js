const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader','--autoplay-policy=no-user-gesture-required']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Test video');await sl(1500);
const st=()=>pg.evaluate(()=>{const L=__d.layers[0];return {T:__d.T,in:L.in,paused:L.video.paused,ct:+L.video.currentTime.toFixed(2),rs:L.video.readyState,err:L.video.error&&L.video.error.code,playing:__d.playing}});
console.log('idle',await st());await sl(1000);console.log('idle 1s later',await st());
await pg.evaluate(()=>__d.setT(__d.layers[0].in+50));await sl(600);console.log('seek +50f',await st());
await pg.mouse.move(700,750);await pg.keyboard.press('Space');await sl(1500);console.log('playing',await st());
await pg.keyboard.press('Space');await sl(1500);console.log('stopped',await st());
console.log(errs.length?errs:'no errors');await b.close()})();
