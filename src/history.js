// ---------- ONE undo history for the whole app (Magnus 2026-12-22) ----------
// Ctrl+Z takes back the LAST THING DONE, whichever panel, comp or node graph it was done in; Ctrl+Shift+Z puts it back in the
// same order. No panel, comp or graph has a history of its own. This file loads first, so every script can use it.
//   AppHistory.push({label, run(k)})   one step, called AFTER the change. run('from') takes it back, run('to') does it again.
//                                      run opens the comp / graph the step was made in first, so what changes can be seen.
//   AppHistory.group(label, fn)        everything fn records becomes ONE step (label null = the last part's label)
//   AppHistory.join(step, fn)          the same for work that finishes later: fn's steps go into `step` if it is still the last one
//   AppHistory.dropTo(step)            take back `step` and what came after it without a trace (a new thing that was cancelled)
//   AppHistory.before(fn)              fn runs before an undo or redo: close or store an edit that is still open
//   AppHistory.after(fn)               fn runs when an undo or redo is done
//   AppHistory.rev                     changes with every step, undo and redo (for caches)
// Most code never calls this directly: layers use pushUndo / pushMulti / pushStruct / stepPush, graphs use ngEdit / ngRecord,
// the media browser uses doit. Not steps: selection, search text, view, zoom, playhead, open rows, solo, panel layout.
window.AppHistory=(()=>{
  const MAX=500,done=[],undone=[],pre=[],post=[];let bucket=null,running=false;
  const H={done,undone,rev:0,toast:null,
    last:()=>done[done.length-1]||null,
    push(u){if(running)return;if(bucket){bucket.push(u);return}done.push(u);if(done.length>MAX)done.shift();undone.length=0;H.rev++},
    group(label,fn){if(bucket)return fn(); // inside a group: the outer one takes it
      const parts=collect(fn);if(parts.length)H.push(parts.length===1&&!label?parts[0]:pack(label,parts));return parts.result},
    join(step,fn){if(bucket||!step||H.last()!==step)return H.group(null,fn);
      const parts=collect(fn);if(parts.length){done[done.length-1]=pack(step.label,[step,...parts]);undone.length=0;H.rev++}return parts.result},
    dropTo(step){if(!done.includes(step))return false;running=true;try{for(let u;u!==step;){u=done.pop();u.run('from')}}finally{running=false}H.rev++;for(const f of post)f();return true},
    undo:()=>go(done,undone,'from'),redo:()=>go(undone,done,'to'),
    before(fn){pre.push(fn)},after(fn){post.push(fn)}};
  function collect(fn){const parts=bucket=[];try{parts.result=fn()}finally{bucket=null}return parts}
  function pack(label,parts){return {label:label||parts[parts.length-1].label,parts,run(k){for(const p of k==='from'?[...parts].reverse():parts)p.run(k)}}}
  function go(from,to,k){for(const f of pre)f();const u=from.pop();if(!u){if(H.toast)H.toast(k==='from'?'Nothing to undo':'Nothing to redo');return false}
    running=true;try{u.run(k)}finally{running=false}
    to.push(u);H.rev++;for(const f of post)f();if(H.toast&&u.label)H.toast((k==='from'?'Undid ':'Redid ')+u.label);return true}
  return H})();
