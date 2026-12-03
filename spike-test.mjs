const ws=new WebSocket('ws://127.0.0.1:8787/echo');
await new Promise(r=>ws.onopen=r);
const rt=[];
for(let i=0;i<200;i++){const t=performance.now();await new Promise(r=>{ws.onmessage=r;ws.send('x'+i)});rt.push(performance.now()-t)}
rt.sort((a,b)=>a-b);console.log('echo loopback RTT p50',rt[100].toFixed(2),'p95',rt[190].toFixed(2),'ms');
const p=new WebSocket('ws://127.0.0.1:8787/pty');await new Promise(r=>p.onopen=r);
let out='';p.onmessage=e=>{out+=e.data;if(e.data.includes('[6n'))p.send(JSON.stringify({i:'[1;1R'}))};
await new Promise(r=>setTimeout(r,2500));
p.send(JSON.stringify({i:'Write-Output (6*7); $PSVersionTable.PSVersion.Major\r'}));
await new Promise(r=>setTimeout(r,1500));
console.log('PTY has 42:',out.includes('42'),'| len',out.length);
console.log(JSON.stringify(out.slice(-300)));
process.exit(0)
