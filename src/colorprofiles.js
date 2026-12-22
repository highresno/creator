// ---------- colour profiles: the ONE list for media, viewer and Render (Magnus 2026-12-22) ----------
// Loads early (own script), so the canvas, the media browser and the Render panel read the same names. Ids never change, labels may.
//   ColorProfiles.list        every profile: {id, label, group, curve, m}. group: display | hdr | log
//   ColorProfiles.input       ids a media item can have, in menu order (S-Log3 first of the logs: his camera is a Sony)
//   ColorProfiles.output      ids an output file can have; 'auto' = autoFor(format)
//   ColorProfiles.views       what the viewer can show (stored on the comp as viewTransform)
//   ColorProfiles.detect(blob, kind) -> Promise<{id, tag} | null>: read from the file. tag = the browser already converts it to sRGB
//   ColorProfiles.defs()      svg filters for small pictures (thumbnails); css(cp, kind) the matching style value
// Everything ends in ONE working space: linear light, Rec.709 primaries, not limited. 1 = white, brighter light is above 1.
window.ColorProfiles=(()=>{
  const sRGB=x=>x<=.04045?x/12.92:Math.pow((x+.055)/1.055,2.4);
  const enc=x=>x<=0?0:x<=.0031308?x*12.92:1.055*Math.pow(x,1/2.4)-.055;
  const p10=x=>Math.pow(10,x);
  const LC4=(()=>{const a=(2**18-16)/117.45,b=(1023-95)/1023,c=95/1023;return {a,b,c,s:7*Math.LN2*2**(7-14*c/b)/(a*b),t:(2**(14*(-c/b)+6)-64)/a}})();
  // code value 0..1 -> linear light, from the makers' own papers (tests/wcolorprofiles.js checks them against colour-science)
  const CURVES={
    srgb:sRGB,linear:x=>x,
    slog3:x=>x>=171.2102946929/1023?p10((x*1023-420)/261.5)*.19-.01:(x*1023-95)*.01125/(171.2102946929-95),
    logc3:x=>x>5.367655*.010591+.092809?(p10((x-.385537)/.24719)-.052272)/5.555556:(x-.092809)/5.367655,
    logc4:x=>{const {a,b,c,s,t}=LC4;return x<0?x*s+t:(2**(14*(x-c)/b+6)-64)/a},
    log3g10:x=>x<0?x/15.1927-.01:(p10(x/.224282)-1)/155.975327-.01,
    bmd5:x=>x<.005*8.283605932402494+.09246575342465753?(x-.09246575342465753)/8.283605932402494:Math.exp((x-.5300133392291939)/.08692876065491224)-.005494072432257808,
    clog3:x=>.9*(x<.097465473?-(p10((.12783901-x)/.36726845)-1)/14.98325:x<=.15277891?(x-.12512219)/1.9754798:(p10((x-.12240537)/.36726845)-1)/14.98325),
    vlog:x=>x<.181?(x-.125)/5.6:p10((x-.598206)/.241514)-.00873,
    dlog:x=>x<=.14?(x-.0929)/6.025:(p10(3.89616*x-2.27752)-.0108)/.9892,
    pq:x=>{const v=Math.pow(x,32/2523);return Math.pow(Math.max(v-.8359375,0)/(18.8515625-18.6875*v),16384/2610)*10000/203}, // white = 203 nits (BT.2408)
    hlg:x=>(x<=.5?x*x/3:(Math.exp((x-.55991073)/.17883277)+.28466892)/12)/.26496256}; // white = 75 % signal (BT.2408)
  // camera primaries -> Rec.709, row by row
  const P3=[1.22494,-.22494,0,-.042057,1.042057,0,-.019638,-.078636,1.098274],R2020=[1.660491,-.587641,-.07285,-.12455,1.1329,-.008349,-.018151,-.100579,1.11873];
  const list=[
    {id:'rec709',label:'Rec.709',group:'display',curve:'srgb'},
    {id:'srgb',label:'sRGB',group:'display',curve:'srgb'},
    {id:'display_p3',label:'Display P3',group:'display',curve:'srgb',m:P3},
    {id:'rec2020',label:'Rec.2020',group:'display',curve:'srgb',m:R2020},
    {id:'linear',label:'Linear Rec.709',group:'display',curve:'linear'},
    {id:'rec2100_pq',label:'HDR PQ',group:'hdr',curve:'pq',m:R2020},
    {id:'rec2100_hlg',label:'HDR HLG',group:'hdr',curve:'hlg',m:R2020},
    {id:'slog3_sgamut3cine',label:'S-Log3 / S-Gamut3.Cine',group:'log',curve:'slog3',m:[1.626947,-.540139,-.086809,-.178516,1.417941,-.239425,-.044436,-.19592,1.240356]},
    {id:'slog3_sgamut3',label:'S-Log3 / S-Gamut3',group:'log',curve:'slog3',m:[1.877915,-.794169,-.083746,-.176807,1.351,-.174193,-.026201,-.148422,1.174623]},
    {id:'arri_logc3',label:'ARRI LogC3',group:'log',curve:'logc3',m:[1.617524,-.537286,-.080238,-.070573,1.334613,-.26404,-.021102,-.226954,1.248056]},
    {id:'arri_logc4',label:'ARRI LogC4',group:'log',curve:'logc4',m:[1.893123,-.780882,-.112242,-.2057,1.340257,-.134557,-.012706,-.152185,1.164891]},
    {id:'red_log3g10',label:'RED Log3G10',group:'log',curve:'log3g10',m:[1.981975,-.900433,-.081546,-.178143,1.500469,-.322324,-.101796,-.535263,1.63706]},
    {id:'bmd_film_gen5',label:'Blackmagic Film Gen 5',group:'log',curve:'bmd5',m:[1.568424,-.522705,-.045719,-.08636,1.344948,-.258561,-.052042,-.249142,1.300917]},
    {id:'canon_clog3',label:'Canon Log 3',group:'log',curve:'clog3',m:[1.923861,-.798761,-.125101,-.204311,1.495899,-.291588,-.023685,-.420127,1.443812]},
    {id:'panasonic_vlog',label:'Panasonic V-Log',group:'log',curve:'vlog',m:[1.806574,-.695698,-.110879,-.170089,1.305955,-.135865,-.025206,-.154468,1.179674]},
    {id:'dji_dlog',label:'DJI D-Log',group:'log',curve:'dlog',m:[1.674842,-.579967,-.094927,-.098125,1.334046,-.235877,-.041009,-.243022,1.283755]}];
  const byId=Object.fromEntries(list.map(p=>[p.id,p])),label=id=>id==='auto'?'Auto':byId[id]?.label||'';
  const output=['auto','rec709','srgb','display_p3','rec2020','linear','rec2100_pq','rec2100_hlg'];
  const autoFor=format=>/exr/i.test(format)?'linear':/png|jpe?g|webp|tiff?/i.test(format)?'srgb':'rec709';
  const views=[{id:'standard',label:'Standard'},{id:'agx',label:'AgX'},{id:'hdr_pq',label:'HDR PQ'},{id:'hdr_hlg',label:'HDR HLG'}];

  // ---------- what a media item has: cp = {pick, file, tag, soft}. pick = chosen by hand, file = read from the file ----------
  const idOf=(cp,kind)=>cp?.pick||cp?.file||(kind==='image'?'srgb':'rec709');
  // the profile to calculate with. A video the browser has converted by its own tag is ordinary sRGB by the time we get it
  const mathOf=(cp,kind)=>{const id=idOf(cp,kind);return kind==='video'&&cp?.tag&&id===cp.file?'rec709':id};
  const bright=id=>byId[id]?.group==='log'||byId[id]?.group==='hdr'; // has light above white, so Soft highlights means something
  const softOn=(cp,kind)=>bright(mathOf(cp,kind))&&cp?.soft!==false;
  // light above white in ordinary video: straight up to KNEE, then it bends towards 1 and never reaches it (same as cpLin in color.js)
  const KNEE=.7,soft=x=>{if(x<=KNEE)return x;const t=(x-KNEE)/(1-KNEE);return KNEE+(1-KNEE)*t/(t+1)};

  // ---------- small pictures: an svg filter close to the real thing (curve exact, the primaries roughly) ----------
  const fid=(id,s)=>'cp-'+id+(s?'-s':'');
  const css=(cp,kind)=>{const id=mathOf(cp,kind);return ['rec709','srgb'].includes(id)||!byId[id]?'':`url(#${fid(id,softOn(cp,kind))})`};
  function defs(){const f=(p,s)=>{const n=64,t=[];for(let i=0;i<=n;i++){const v=Math.max(0,CURVES[p.curve](i/n));t.push(Math.min(1,enc(s?soft(v):v)).toFixed(4))}
      const m=p.m||[1,0,0,0,1,0,0,0,1],fn=c=>`<feFunc${c} type="table" tableValues="${t.join(' ')}"/>`;
      return `<filter id="${fid(p.id,s)}" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB"><feComponentTransfer>${fn('R')+fn('G')+fn('B')}</feComponentTransfer><feColorMatrix values="${[0,1,2].map(r=>m.slice(r*3,r*3+3).join(' ')+' 0 0').join(' ')} 0 0 0 1 0"/></filter>`};
    return '<svg width="0" height="0" style="position:absolute" aria-hidden="true">'+list.filter(p=>!['rec709','srgb'].includes(p.id)).map(p=>f(p,false)+(bright(p.id)?f(p,true):'')).join('')+'</svg>'}

  // ---------- reading it from the file ----------
  const txt=(a,i,n)=>String.fromCharCode(...a.subarray(i,i+n)),u32=(a,i)=>((a[i]<<24)|(a[i+1]<<16)|(a[i+2]<<8)|a[i+3])>>>0,u16=(a,i)=>a[i]<<8|a[i+1];
  const cicp=(p,t)=>t===16?'rec2100_pq':t===18?'rec2100_hlg':t===8?'linear':p===9?'rec2020':p===12||p===11?'display_p3':t===13?'srgb':p===1?'rec709':null;
  const icc=a=>{const s=new TextDecoder('latin1').decode(a).replace(/\0/g,'');return /Display P3|P3 D65/i.test(s)?'display_p3':/2020/.test(s)?'rec2020':/linear/i.test(s)?'linear':/sRGB/i.test(s)?'srgb':null};
  const inflate=async a=>new Uint8Array(await new Response(new Blob([a]).stream().pipeThrough(new DecompressionStream('deflate'))).arrayBuffer());
  async function image(blob){const a=new Uint8Array(await blob.slice(0,2e6).arrayBuffer());
    if(u32(a,0)===0x89504e47){for(let i=8;i+12<=a.length;){const n=u32(a,i),k=txt(a,i+4,4),d=i+8;
        if(k==='cICP')return cicp(a[d],a[d+1]);if(k==='sRGB')return 'srgb';if(k==='IDAT')return null;
        if(k==='iCCP'){let z=d;while(a[z])z++;return icc(await inflate(a.subarray(z+2,d+n)))}i=d+n+4}return null}
    if(u16(a,0)===0xffd8){for(let i=2;i+4<a.length&&a[i]===0xff&&a[i+1]!==0xda;i+=2+u16(a,i+2))if(a[i+1]===0xe2&&txt(a,i+4,11)==='ICC_PROFILE')return icc(a.subarray(i+18,i+2+u16(a,i+2)))}
    return null}
  // MOV / MP4: Sony writes the log format as text beside the picture; every other maker's colour is the 'colr' tag. The picture data itself is never read
  const SONY={'s-log3-cine':'slog3_sgamut3cine','s-log3':'slog3_sgamut3','rec2100-hlg':'rec2100_hlg','rec2100-pq':'rec2100_pq'};
  async function video(blob){let tag=null,sony=null;
    for(let at=0,k=0;at+8<=blob.size&&k<64;k++){const h=new Uint8Array(await blob.slice(at,at+16).arrayBuffer());let n=u32(h,0);const type=txt(h,4,4);
      if(n===1&&h.length>=16)n=u32(h,8)*2**32+u32(h,12);if(n===0)n=blob.size-at;if(n<8)break;
      if(type!=='mdat'&&type!=='free'&&n<64e6){const a=new Uint8Array(await blob.slice(at,at+n).arrayBuffer());
        if(!sony){const s=new TextDecoder('latin1').decode(a),g=s.match(/CaptureGammaEquation"\s+value="([^"]+)"/i),p=s.match(/CaptureColorPrimaries"\s+value="([^"]+)"/i);
          if(g){const v=g[1].toLowerCase();sony=v.startsWith('s-log3')&&p&&/cine/i.test(p[1])?'slog3_sgamut3cine':SONY[v]||null}}
        if(!tag)for(let i=4;i+12<=a.length;i++)if(a[i]===0x63&&a[i+1]===0x6f&&a[i+2]===0x6c&&a[i+3]===0x72){const t=txt(a,i+4,4);if(t==='nclx'||t==='nclc'){tag=cicp(u16(a,i+8),u16(a,i+10));break}}}
      at+=n}
    return sony&&byId[sony].group==='log'?{id:sony,tag:false}:tag||sony?{id:tag||sony,tag:!!tag}:null}
  async function detect(blob,kind){try{if(kind==='video')return await video(blob);if(kind==='image'){const id=await image(blob);return id?{id,tag:false}:null}}catch(e){}return null}
  return {list,byId,label,input:list.map(p=>p.id),output,autoFor,views,CURVES,enc,KNEE,soft,idOf,mathOf,bright,softOn,css,defs,detect};
})();
