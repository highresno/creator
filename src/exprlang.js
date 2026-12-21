// ---------- the expression language (Magnus 2026-12-21, thread "Choose expression language for animation") ----------
// JavaScript with the After Effects names. This file only knows the LANGUAGE: text -> a program -> a value. It never sees
// the page (no window, no fetch, no Date), stops endless loops itself, and does array maths the AE way (value + [10, 0]).
// The real app will run a JavaScript engine here (QuickJS); expr.js is what stays the same.
var XL_MAX=200000; // steps one evaluation may take
class XlErr extends Error{}
// a live value that can also be asked things: position, position[0], position.valueAtTime(1)
class XlRef{constructor(get,members){this.get=get;this.members=members}}
// a named bag of values and functions (Math, thisComp, a layer). Members are looked up in the table only.
class XlBag{constructor(name,table){this.name=name;this.table=table}}
var xlVal=v=>v instanceof XlRef?v.get():v;
var xlOwn=(o,k)=>Object.prototype.hasOwnProperty.call(o,k);

function xlTokens(s){const out=[];let i=0,nl=false;const n=s.length;
  const P=['===','!==','**=','=>','==','!=','<=','>=','&&','||','??','++','--','+=','-=','*=','/=','%=','**'];
  while(i<n){const c=s[i];
    if(c==='\n'){nl=true;i++;continue}if(/\s/.test(c)){i++;continue}
    if(c==='/'&&s[i+1]==='/'){while(i<n&&s[i]!=='\n')i++;continue}
    if(c==='/'&&s[i+1]==='*'){const e=s.indexOf('*/',i+2);if(e<0)throw new XlErr('Comment is not closed');if(s.slice(i,e).includes('\n'))nl=true;i=e+2;continue}
    let t;const m=/^(?:0x[\da-f]+|(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)/i.exec(s.slice(i,i+40));
    if(m){t={k:'num',v:Number(m[0]),s:m[0]};i+=m[0].length}
    else if(/[\p{L}_$]/u.test(c)){let j=i+1;while(j<n&&/[\p{L}\p{N}_$]/u.test(s[j]))j++;t={k:'id',v:s.slice(i,j),s:s.slice(i,j)};i=j}
    else if(c==='"'||c==="'"){let j=i+1,v='';while(j<n&&s[j]!==c){if(s[j]==='\n')break;if(s[j]==='\\'){j++;v+={n:'\n',t:'\t'}[s[j]]||s[j]||''}else v+=s[j];j++}
      if(s[j]!==c)throw new XlErr('Text is not closed');t={k:'str',v,s:s.slice(i,j+1)};i=j+1}
    else{const p=P.find(p=>s.startsWith(p,i))||c;if(p.length===1&&!'+-*/%=<>!?:;,.()[]{}'.includes(p))throw new XlErr('Unexpected '+p);t={k:'op',v:p,s:p};i+=p.length}
    t.nl=nl;nl=false;out.push(t)}
  out.push({k:'end',v:'',s:'end',nl:true});return out}

const XL_KW=new Set(['var','let','const','if','else','for','while','do','return','function','break','continue','true','false','null','undefined','typeof','of','in','new','class','this','try','catch','throw','switch']);
// parse to closures: every node is a function (env) => value; statements return undefined or a signal
const XL_BRK={},XL_CNT={},XL_RET={};
function xlCompile(src){const T=xlTokens(src);let p=0;
  const pk=()=>T[p],is=v=>T[p].k!=='str'&&T[p].v===v&&T[p].k!=='end',eat=v=>is(v)?(p++,true):false;
  const bad=()=>{throw new XlErr(T[p].k==='end'?'The expression is not finished':'Unexpected '+T[p].s)};
  const need=v=>{if(!eat(v))bad()};
  const name=()=>{const t=T[p];if(t.k!=='id'||XL_KW.has(t.v))bad();p++;return t.v};
  const semi=()=>{if(eat(';')||is('}')||pk().k==='end'||pk().nl)return;bad()};
  const step=E=>{if(++E.run.n>XL_MAX)throw new XlErr('Stopped: the loop never ends')};
  const find=(E,k)=>{for(let e=E;e;e=e.up)if(e.vars.has(k))return e;return null};
  const sub=E=>({vars:new Map(),up:E,run:E.run});
  const num=v=>typeof v==='number'?v:typeof v==='boolean'?+v:typeof v==='string'&&v.trim()!==''&&isFinite(v)?+v:NaN;
  const bin=(o,a,b)=>{a=xlVal(a);b=xlVal(b);
    if(o==='+'&&(typeof a==='string'||typeof b==='string'))return String(a)+String(b);
    if(Array.isArray(a)||Array.isArray(b)){ // AE array maths; a plain number acts on every part
      if(Array.isArray(a)&&Array.isArray(b)){const n=Math.max(a.length,b.length);return Array.from({length:n},(_,i)=>bin(o,a[i]??0,b[i]??(o==='/'||o==='*'?1:0)))}
      return Array.isArray(a)?a.map(x=>bin(o,x,b)):b.map(x=>bin(o,a,x))}
    a=num(a);b=num(b);switch(o){case '+':return a+b;case '-':return a-b;case '*':return a*b;case '/':return a/b;case '%':return a%b;case '**':return a**b}};
  const cmp=(o,a,b)=>{a=xlVal(a);b=xlVal(b);switch(o){case '<':return a<b;case '>':return a>b;case '<=':return a<=b;case '>=':return a>=b;
    case '==':return a==b;case '!=':return a!=b;case '===':return a===b;case '!==':return a!==b}};
  // members: only what a table, an array or a text offers
  const ARR=new Set(['length','map','filter','reduce','slice','concat','indexOf','join','push','pop','shift','unshift','forEach','sort','reverse','some','every','includes','find','fill']),
    STR=new Set(['length','slice','substring','split','indexOf','toUpperCase','toLowerCase','charAt','trim','replace','includes','startsWith','endsWith','padStart','padEnd']);
  const get=(o,k)=>{
    if(o instanceof XlRef){if(typeof k==='string'&&o.members&&xlOwn(o.members,k)){const m=o.members[k];return typeof m==='function'&&m.xlLive?m():m}o=o.get();if(typeof o==='number'&&+k===0)return o}
    if(o instanceof XlBag){if(xlOwn(o.table,k)){const m=o.table[k];return typeof m==='function'&&m.xlLive?m():m}throw new XlErr(o.name+' has no '+k)}
    if(Array.isArray(o)){if(typeof k==='number'||/^\d+$/.test(k)){const v=o[k];if(v===undefined)throw new XlErr('There is no ['+k+'], only '+o.length+' values');return v}if(ARR.has(k)){const m=o[k];return typeof m==='function'?m.bind(o):m}}
    else if(typeof o==='string'){if(typeof k==='number')return o[k];if(STR.has(k)){const m=o[k];return typeof m==='function'?m.bind(o):m}}
    else if(typeof o==='number'){if(k==='toFixed')return n=>o.toFixed(xlVal(n)||0);if(k==='toString')return ()=>String(o)}
    else if(o&&typeof o==='object'&&Object.getPrototypeOf(o)===null)return o[k];
    if(o===undefined||o===null)throw new XlErr('Nothing to read '+k+' from');throw new XlErr('There is no '+k+' here')};
  const call=(E,f,args,nm)=>{step(E);if(typeof f!=='function')throw new XlErr((nm||'This')+' is not a function');return f(...args)};
  const fn=(params,body,isExpr)=>E=>(...a)=>{const S=sub(E);step(E);if((E.run.d=(E.run.d||0)+1)>200){E.run.d=0;throw new XlErr('Stopped: a function calls itself forever')}
    try{params.forEach((k,i)=>S.vars.set(k,a[i]));if(isExpr)return body(S);const r=body(S);return r===XL_RET?S.run.ret:undefined}finally{E.run.d--}};
  // ---- expressions
  const arrowAt=()=>{if(T[p].k==='id'&&!XL_KW.has(T[p].v)&&T[p+1].v==='=>'&&T[p+1].k==='op')return true;if(!is('('))return false;
    let d=0,j=p;for(;j<T.length;j++){if(T[j].k!=='op')continue;if(T[j].v==='(')d++;if(T[j].v===')'&&--d===0)break}return j<T.length-1&&T[j+1].k==='op'&&T[j+1].v==='=>'};
  const plist=()=>{const a=[];need('(');while(!is(')')){a.push(name());if(!eat(','))break}need(')');return a};
  const arrow=()=>{const ps=is('(')?plist():[name()];need('=>');if(is('{'))return fn(ps,block(),false);return fn(ps,assign(),true)};
  const args=()=>{const a=[];while(!is(')')){a.push(assign());if(!eat(','))break}need(')');return a};
  function prim(){const t=T[p];
    if(t.k==='num'||t.k==='str'){p++;return ()=>t.v}
    if(eat('(')){const e=seq();need(')');return e}
    if(eat('[')){const a=[];while(!is(']')){a.push(assign());if(!eat(','))break}need(']');return E=>a.map(f=>xlVal(f(E)))}
    if(eat('{')){const a=[];while(!is('}')){const k=T[p++];if(k.k==='op'||k.k==='end'){p--;bad()}if(eat(':'))a.push([String(k.v),assign()]);else a.push([k.v,E=>look(E,k.v)]);if(!eat(','))break}need('}');
      return E=>{const o=Object.create(null);for(const [k,f] of a)o[k]=f(E);return o}}
    if(t.k!=='id')bad();
    if(t.v==='true'||t.v==='false'){p++;return ()=>t.v==='true'}if(t.v==='null'){p++;return ()=>null}if(t.v==='undefined'){p++;return ()=>undefined}
    if(t.v==='function'){p++;if(T[p].k==='id')p++;const ps=plist();return fn(ps,block(),false)}
    const k=name(),f=E=>look(E,k);f.set=(E,v)=>{const e=find(E,k);(e||root(E)).vars.set(k,v)};f.nm=k;return f}
  const root=E=>{while(E.up)E=E.up;return E};
  const look=(E,k)=>{const e=find(E,k);if(e)return e.vars.get(k);const g=E.run.globals;if(xlOwn(g,k)){const m=g[k];return typeof m==='function'&&m.xlLive?m():m}throw new XlErr(k+' is not defined')};
  function post(){let e=prim();for(;;){
    if(eat('.')){const t=T[p++];if(t.k!=='id'){p--;bad()}const o=e;e=E=>get(o(E),t.v);e.nm=t.v}
    else if(is('[')&&!(pk().nl)){p++;const o=e,i=seq();need(']');e=E=>get(o(E),xlVal(i(E)));e.set=(E,v)=>{const a=o(E),k=xlVal(i(E));if(!Array.isArray(a)||typeof k!=='number'||k<0||k>1e5)throw new XlErr('This can not be changed');a[k]=xlVal(v)}}
    else if(is('(')&&!(pk().nl)){p++;const o=e,a=args();e=E=>call(E,o(E),a.map(f=>f(E)),o.nm)}
    else break}
    if((is('++')||is('--'))&&!pk().nl){const d=T[p++].v==='++'?1:-1;if(!e.set)bad();const o=e;return E=>{const v=num(xlVal(o(E)));o.set(E,v+d);return v}}return e}
  function unary(){if(eat('-')){const e=unary();return E=>bin('*',e(E),-1)}if(eat('+')){const e=unary();return E=>bin('*',e(E),1)}if(eat('!')){const e=unary();return E=>!xlVal(e(E))}
    if(is('typeof')){p++;const e=unary();return E=>{const v=xlVal(e(E));return typeof v}}
    if(is('++')||is('--')){const d=T[p++].v==='++'?1:-1,e=unary();if(!e.set)bad();return E=>{const v=num(xlVal(e(E)))+d;e.set(E,v);return v}}
    const e=post();if(eat('**')){const b=unary();return E=>bin('**',e(E),b(E))}return e}
  const LV=[['||','??'],['&&'],['==','!=','===','!=='],['<','>','<=','>='],['+','-'],['*','/','%']];
  function level(i){if(i===LV.length)return unary();let a=level(i+1);while(pk().k==='op'&&LV[i].includes(pk().v)){const o=T[p++].v,x=a,b=level(i+1);
      a=o==='||'?E=>{const v=x(E);return xlVal(v)?v:b(E)}:o==='&&'?E=>{const v=x(E);return xlVal(v)?b(E):v}:o==='??'?E=>{const v=x(E);return v===null||v===undefined?b(E):v}:i<4?E=>cmp(o,x(E),b(E)):E=>bin(o,x(E),b(E))}return a}
  function assign(){if(arrowAt())return arrow();const c=level(0);
    if(eat('?')){const a=assign();need(':');const b=assign();return E=>xlVal(c(E))?a(E):b(E)}
    if(pk().k==='op'&&['=','+=','-=','*=','/=','%=','**='].includes(pk().v)){if(!c.set)bad();const o=T[p++].v,r=assign();if(o==='=')return E=>{const v=r(E);c.set(E,v);return v};const b=o.slice(0,-1);return E=>{const v=bin(b,c(E),r(E));c.set(E,v);return v}}
    return c}
  function seq(){let e=assign();while(eat(',')){const a=e,b=assign();e=E=>{a(E);return b(E)}}return e}
  // ---- statements
  const list=end=>{const a=[];while(!end())a.push(stmt());return E=>{for(const s of a){step(E);const r=s(E);if(r)return r}}};
  function block(){need('{');const b=list(()=>is('}')||pk().k==='end');need('}');return b}
  const scoped=f=>E=>f(sub(E));
  function decl(){const ds=[];do{if(is('['))bad();const k=name();ds.push([k,eat('=')?assign():null])}while(eat(','));return E=>{for(const [k,f] of ds)E.vars.set(k,f?f(E):undefined)}}
  function stmt(){const t=pk();
    if(eat(';'))return ()=>{};if(is('{'))return scoped(block());
    if(t.k==='id')switch(t.v){
      case 'var':case 'let':case 'const':{p++;const d=decl();semi();return d}
      case 'if':{p++;need('(');const c=seq();need(')');const a=stmt(),b=is('else')?(p++,stmt()):null;return E=>xlVal(c(E))?a(E):b?b(E):undefined}
      case 'while':{p++;need('(');const c=seq();need(')');const b=stmt();return E=>{while(xlVal(c(E))){step(E);const r=b(E);if(r===XL_BRK)break;if(r===XL_RET)return r}}}
      case 'do':{p++;const b=stmt();if(!is('while'))bad();p++;need('(');const c=seq();need(')');semi();return E=>{do{step(E);const r=b(E);if(r===XL_BRK)break;if(r===XL_RET)return r}while(xlVal(c(E)))}}
      case 'for':{p++;need('(');let a=null;
        if(is('var')||is('let')||is('const')){p++;if(T[p].k==='id'&&T[p+1].v==='of'){const k=name();p++;const o=seq();need(')');const b=stmt();
            return E=>{const xs=xlVal(o(E));if(!Array.isArray(xs))throw new XlErr('for … of needs a list');for(const x of xs){const S=sub(E);S.vars.set(k,x);step(E);const r=b(S);if(r===XL_BRK)break;if(r===XL_RET)return r}}}a=decl()}
        else if(!is(';')){const e=seq();a=E=>{e(E)}}
        need(';');const c=is(';')?null:seq();need(';');const u=is(')')?null:seq();need(')');const b=stmt();
        return E0=>{const E=sub(E0);if(a)a(E);while(!c||xlVal(c(E))){step(E);const r=b(E);if(r===XL_BRK)break;if(r===XL_RET)return r;if(u)u(E)}}}
      case 'function':{p++;const k=name(),ps=plist(),b=block(),f=fn(ps,b,false);hoists.push(E=>E.vars.set(k,f(E)));return E=>{E.vars.set(k,f(E))}} // usable above its own line at the top level; inside a block or function from its line on
      case 'return':{p++;const e=is(';')||is('}')||pk().nl?null:seq();semi();return E=>{E.run.ret=e?e(E):undefined;return XL_RET}}
      case 'break':p++;semi();return ()=>XL_BRK;case 'continue':p++;semi();return ()=>XL_CNT}
    const e=seq();semi();return E=>{E.run.last=e(E)}} // like AE: the last statement's value is the answer
  const hoists=[],prog=list(()=>pk().k==='end');
  // globals: a table; a getter marked with xlLive is read each time it is used
  return globals=>{const E={vars:new Map(),up:null,run:{n:0,last:undefined,ret:undefined,globals}};for(const h of hoists)h(E);const r=prog(E);return xlVal(r===XL_RET?E.run.ret:E.run.last)}}
var xlLive=f=>{f.xlLive=true;return f};
