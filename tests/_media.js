// put a media item on the timeline through search (start state has no layers since the media cleanup)
module.exports=async(pg,name)=>{const sl=ms=>new Promise(r=>setTimeout(r,ms));
  const r=await pg.evaluate(()=>{const t=document.querySelector('#timelineHost .tl-tracks')||document.getElementById('timelineHost');const b=t.getBoundingClientRect();return [b.left,b.top,b.width,b.height]});
  const x=r[0]+r[2]*.3,y=r[1]+r[3]*.6;await pg.mouse.move(x,y);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(name);await sl(300);await pg.keyboard.press('Enter');await sl(300);
  await pg.mouse.move(x+5,y);await sl(100);await pg.mouse.click(x+5,y);await sl(800);
  return pg.evaluate(()=>__d.layers.map(l=>l.name))};
