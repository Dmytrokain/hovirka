// 1.3: the crash report. Run from a folder with ui.js, beside ../canvas/project.
const fs=require('fs'),path=require('path'),{execFileSync}=require('child_process');
const u=require('./ui.js'),{T,s,row,col}=u,out=path.join(__dirname,'../canvas/project');
const D=T['win-dark'],L=T['mac-light'],note=u.note;
const btn=(t,x,k)=>u.button(t,x,k);
const MONO="ui-monospace,'Cascadia Mono',Consolas,Menlo,monospace";
const report=(t,mac)=>`<div ${s(`box-sizing:border-box;width:100%;padding:12px 14px;border:1px solid ${t.line};border-radius:${t.rc}px;background:${t.card};font:400 12.5px/19px ${MONO};color:${t.text};white-space:pre-wrap`)}>Hovirka 1.3.0 · ${mac?'macOS 15.2, Apple Silicon':'Windows 11 (26300)'}
Де: src/talk/store.rs:212, потік «talk»
Що: index out of bounds: the len is 3 but the index is 3
${mac?'hovirka::talk::store::Talk::line\nhovirka::controller::talk::carry_out':'hovirka+0x1a2f40\nhovirka+0x19c0b8'}
…</div>`;
const page=(t,talk,open)=>u.frame(t,'Hovirka',560,`<div ${s(`${col}gap:16px;box-sizing:border-box;padding:22px 24px 24px`)}>
 <div ${s(`${row}gap:14px;align-items:flex-start`)}>${u.mark(t,44)}<div ${s(`${col}gap:4px;flex:1`)}><span ${s('font-size:18px;line-height:24px;font-weight:600')}>Hovirka зупинилася через помилку</span><span ${s(`color:${t.quiet}`)}>${talk?'Розмову, яку ви записували, збережено до цієї миті.':'Це не ваша провина. Налаштування й тексти на місці.'}</span></div></div>
 ${u.card(t,`<div ${s(`${col}gap:3px`)}><span ${s('font-weight:600')}>Допоможіть це виправити</span>${note(t,'На GitHub відкриється готове повідомлення. Ви побачите його повністю й надішлете самі. Потрібен обліковий запис GitHub, а повідомлення буде видно всім.')}</div>`,'12px 14px')}
 ${open?`<div ${s(`${col}gap:8px`)}><span ${s('font-weight:600')}>Що буде у звіті</span>${report(t,t.os==='mac')}${note(t,'Того, що ви казали, ваших слів, імен і ключів у звіті немає.')}</div>`:`<div>${btn(t,'Показати звіт','link')}</div>`}
 <div ${s(`${row}gap:8px`)}>${btn(t,'Повідомити на GitHub…')}${open?btn(t,'Копіювати звіт'):''}<span style="flex:1"></span>${btn(t,'Запустити знову','accent')}</div></div>`);
// What comes to GitHub
const G={bg:'#0d1117',card:'#151b23',line:'#3d444d',text:'#f0f6fc',quiet:'#9198a1'};
const git=`<div ${s(`${col}gap:12px;box-sizing:border-box;width:560px;min-height:100%;padding:24px;background:${G.bg};color:${G.text};font:400 14px/20px ${u.STAGE}`)}><span ${s('font-size:18px;line-height:24px;font-weight:600')}>Збій 1.3.0: talk/store.rs:212 <span ${s(`color:${G.quiet};font-weight:400`)}>#8</span></span><div ${s(`${row}gap:8px`)}><span ${s('padding:0 10px;border-radius:12px;background:#238636;color:#ffffff;font-size:12.5px;line-height:24px;font-weight:600')}>Open</span><span ${s(`color:${G.quiet};font-size:12.5px`)}>від користувача</span></div><div ${s(`border:1px solid ${G.line};border-radius:8px;overflow:hidden`)}><div ${s(`${col}gap:10px;padding:14px`)}><span><b>Що ви робили перед цим?</b></span><span ${s(`color:${G.quiet}`)}>Закінчував запис розмови…</span><div ${s(`padding:10px 12px;border-radius:6px;background:${G.card};font:400 12.5px/19px ${MONO};white-space:pre-wrap`)}>Hovirka 1.3.0 · Windows 11 (26300)
src/talk/store.rs:212, thread "talk"
index out of bounds: the len is 3 but the index is 3
hovirka+0x1a2f40
hovirka+0x19c0b8</div></div></div><span ${s(`color:${G.quiet};font-size:12.5px;line-height:17px`)}>Однакові збої мають однаковий заголовок, тож повтори видно одразу. GitHub сам надсилає вам лист про кожне нове повідомлення.</span></div>`;
const B=[{file:'CrashWin',title:'Після збою (Windows, Linux)',html:page(D)},{file:'CrashReport',title:'Звіт відкрито: видно все, що піде',html:page(D,0,1)},{file:'CrashMac',title:'macOS, збій під час запису розмови',html:page(L,1,1)},{file:'CrashGit',title:'Що приходить вам на GitHub',html:git}];
const link='<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&amp;display=swap">';
const doc=b=>`<!doctype html>
<html lang="uk">
<head>
<meta charset="utf-8">
<title>${b.title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
${link}
<style>
body{margin:0}
a{color:#0067c0}a:hover{color:#004e92}button{cursor:pointer}button:focus-visible{outline:2px solid #4da3ff;outline-offset:1px}
</style>
</helmet>
<div style="width:560px;height:${b.h}px;overflow:hidden;display:grid">
${b.html}
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"$preview":{"width":560,"height":${b.h}}}'>
class Component extends DCLogic {
  renderVals() { return {}; }
}
</script>
</body>
</html>
`;
const chrome=a=>execFileSync('C:/Program Files/Google/Chrome/Application/chrome.exe',['--headless=new','--disable-gpu','--hide-scrollbars','--user-data-dir='+path.join(__dirname,'../chrome-profile'),'--virtual-time-budget=5000',...a],{timeout:45000,encoding:'utf8',maxBuffer:1e8,stdio:['ignore','pipe','ignore']});
const url=f=>'file:///'+f.replace(/\\/g,'/'),mf=path.join(__dirname,'crash-m.html');
fs.writeFileSync(mf,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0}</style>${B.map(b=>`<div class=m style="width:560px">${b.html}</div>`).join('')}<pre id=o></pre><script>onload=()=>document.fonts.ready.then(()=>{o.textContent='@@'+[...document.querySelectorAll('.m')].map(e=>Math.ceil(e.getBoundingClientRect().height)+':'+e.scrollWidth).join(',')+'@@'})</script>`);
/@@([\d:,]+)@@/.exec(chrome(['--dump-dom',url(mf)]))[1].split(',').forEach((x,i)=>{const[h,w]=x.split(':').map(Number);B[i].h=h;if(w>560)console.log('WIDE',B[i].file,w)});
const cf=path.join(out,'canvas.json'),idx=JSON.parse(fs.readFileSync(cf,'utf8'));
for(const k of Object.keys(idx.boards))if(idx.boards[k].page==='crash')delete idx.boards[k];
idx.order=idx.order.filter(k=>idx.boards[k]);idx.pages=[{id:'crash',name:'1.3: звіт про збій'},...idx.pages.filter(p=>p.id!=='crash')];idx.launch={view:'canvas',page:'crash'};
let X=0;for(const b of B){const k=b.file+'.dc.html';idx.boards[k]={x:X,y:240,w:560,h:b.h,title:b.title,page:'crash'};idx.order.push(k);fs.writeFileSync(path.join(out,k),doc(b));X+=640}
idx.notes.crash0={x:0,y:10,text:'Звіт про збій: надсилає сама людина, без сторонніх сервісів',kind:'title1',maxW:X-80,page:'crash'};
fs.writeFileSync(cf,JSON.stringify(idx,null,1));
const H=Math.max(...B.map(b=>b.h))+40,f=path.join(__dirname,'crash.html');
fs.writeFileSync(f,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0;background:#8a8f98}</style>${B.map((b,i)=>`<div style="position:absolute;left:${20+i*580}px;top:20px;width:560px;height:${b.h}px;overflow:hidden;display:grid">${b.html}</div>`).join('')}`);
chrome([`--window-size=${20+B.length*580},${H}`,'--screenshot='+path.join(__dirname,'crash.png'),url(f)]);
console.log(B.map(b=>b.file+' '+b.h).join(', '));
