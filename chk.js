
const $=id=>document.getElementById(id), vv=window.visualViewport;
const log=s=>{$('log').textContent+=s+'\n';$('log').scrollTop=1e9};
let maxJump=0, evs=0;
function stats(){
  const k=vv?Math.round(innerHeight-vv.height-vv.offsetTop):0;
  $('app').style.setProperty('--vvh',(vv?vv.height:innerHeight)+'px');
  $('app').style.top=(vv?vv.offsetTop:0)+'px';
  $('stats').textContent=`vv h=${vv&&Math.round(vv.height)} top=${vv&&Math.round(vv.offsetTop)} scale=${vv&&vv.scale}  inner=${innerWidth}x${innerHeight}\nkbd≈${k}px  scrollY=${scrollY} maxJump=${maxJump}  vvEvents=${evs}\n${$('rtt').textContent||''}`;
}
vv&&['resize','scroll'].forEach(e=>vv.addEventListener(e,()=>{evs++;maxJump=Math.max(maxJump,Math.abs(scrollY),Math.abs(vv.offsetTop));stats()}));
addEventListener('scroll',()=>{maxJump=Math.max(maxJump,Math.abs(scrollY));stats()});
document.body.insertAdjacentHTML('beforeend','<span id="rtt" style="display:none"></span>');

// Pad buttons: preventDefault on pointerdown/mousedown so focus never moves.
document.querySelectorAll('#pad button,#keyrow button').forEach(b=>b.addEventListener('pointerdown',e=>e.preventDefault()));
$('kb').onclick=()=>{$('hidden').focus()};      // user-gesture focus => keyboard opens
$('dn').onclick=()=>{$('hidden').blur()};

// Local-first typing + background sync RTT
const wsProto=location.protocol==='https:'?'wss':'ws';
const echo=new WebSocket(`${wsProto}://${location.host}/echo`);
const pend=new Map(), rtts=[]; let seq=0;
echo.onmessage=e=>{const t=pend.get(e.data);if(t){pend.delete(e.data);rtts.push(performance.now()-t);rep()}};
function rep(){const a=[...rtts].sort((x,y)=>x-y);if(!a.length)return;
  const p=q=>a[Math.min(a.length-1,Math.floor(a.length*q))].toFixed(0);
  $('rtt').textContent=`RTT n=${a.length} p50=${p(.5)}ms p95=${p(.95)}ms max=${a[a.length-1].toFixed(0)}ms`;stats()}
function send(){const id='k'+(seq++);pend.set(id,performance.now());echo.send(id)}
let text='';
$('hidden').addEventListener('input',e=>{ // local render instantly, sync later
  text+=e.data??'';$('txt').textContent=text;$('hidden').value='';send();
});
$('hidden').addEventListener('keydown',e=>{if(e.key==='Backspace'){text=text.slice(0,-1);$('txt').textContent=text;send()}
  if(e.key==='Enter'){text+='\n';$('txt').textContent=text;send()}});
$('ping').onclick=async()=>{for(let i=0;i<20;i++){send();await new Promise(r=>setTimeout(r,60))}};
$('hidden').addEventListener('focus',()=>log('focus: scrollY='+scrollY+' vvTop='+(vv&&vv.offsetTop)));
$('hidden').addEventListener('blur',()=>log('blur'));

// Terminal over ConPTY
const term=new Terminal({fontSize:12,theme:{background:'#3A2A30'},cursorBlink:true});
term.open($('term'));
const pty=new WebSocket(`${wsProto}://${location.host}/pty`);
pty.onopen=()=>pty.send(JSON.stringify({r:[term.cols,term.rows]}));
pty.onmessage=e=>term.write(e.data);
term.onData(d=>pty.readyState===1&&pty.send(JSON.stringify({i:d})));
const S=d=>pty.readyState===1&&pty.send(JSON.stringify({i:d}));
let sent=0;const _S=S;
$('cmd').addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();S($('cmd').value+'');$('cmd').value='';sent++;$('rtt').textContent='cmds sent='+sent+' ws='+pty.readyState;stats()}});
[['tab','	'],['up','[A'],['ctl','']].forEach(([id,d])=>{$(id).addEventListener('pointerdown',e=>e.preventDefault());$(id).onclick=()=>S(d)});
term.onData(d=>{$('rtt').textContent='xterm onData='+JSON.stringify(d)+' ws='+pty.readyState;stats()});
stats();
