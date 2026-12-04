p='web/index.html'
s=open(p,encoding='utf-8').read()
i=s.index("const S=d=>")
j=s.index("</script>",i)
BS=chr(92)
new=("const S=d=>pty.readyState===1&&pty.send(JSON.stringify({i:d}));\n"
"let sent=0;\n"
"$('cmd').addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();S($('cmd').value+'"+BS+"r');$('cmd').value='';sent++;$('rtt').textContent='cmds sent='+sent+' ws='+pty.readyState;stats()}});\n"
"[['tab','"+BS+"t'],['up','"+BS+"x1b[A'],['ctl','"+BS+"x03']].forEach(([id,d])=>{$(id).addEventListener('pointerdown',e=>e.preventDefault());$(id).onclick=()=>S(d)});\n"
"term.onData(d=>{$('rtt').textContent='xterm onData='+JSON.stringify(d)+' ws='+pty.readyState;stats()});\n"
"stats();\n")
s=s[:i]+new+s[j:]
open(p,'w',encoding='utf-8').write(s)
