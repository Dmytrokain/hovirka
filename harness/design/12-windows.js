// The page "1.2: interface". Touches only its own page.
const fs=require('fs'),path=require('path'),{execFileSync}=require('child_process');
const u=require('./ui.js'),{T,N,s,row,col}=u;
const out=path.join(__dirname,'../canvas/project');
const D=T['win-dark'],L=T['mac-light'],m=t=>t.os==='mac';
const K=t=>m(t)?['Правий ⌥','Правий ⌘']:['Правий Alt','Правий Ctrl'];
const I={ // 16 px line icons
 lang:'<circle cx="8" cy="8" r="6"/><path d="M2 8h12M8 2c2.4 2 2.4 10 0 12M8 2C5.6 4 5.6 12 8 14"/>',
 mic:'<rect x="6" y="1.8" width="4" height="7.4" rx="2"/><path d="M3.6 7.6a4.4 4.4 0 0 0 8.8 0M8 12v2.2"/>',
 word:'<path d="M2.5 12.5L6 3.5l3.5 9M3.7 9.6h4.6M12.4 7v5.5M10.6 9.2h3.6"/>',
 slang:'<path d="M2.5 3h11v7.5H8L5 13.3v-2.8H2.5z"/>',
 snip:'<path d="M2.5 4h11M2.5 8h7M2.5 12h9"/>',
 app:'<rect x="2" y="2.8" width="12" height="10.4" rx="1.6"/><path d="M2 6h12"/>',
 ai:'<path d="M8 2l1.5 4.5L14 8l-4.500 1.5L8 14l-1.500-4.500L2 8l4.500-1.500z"/>',
 look:'<circle cx="8" cy="8" r="6"/><path d="M8 2a6 6 0 0 1 0 12z" fill="currentColor"/>',
 help:'<circle cx="8" cy="8" r="6"/><path d="M6.200 6.300a1.800 1.800 0 1 1 2.500 1.700c-.5.250-.7.6-.7 1.100M8 11.300v.1"/>',
 find:'<circle cx="7" cy="7" r="4.300"/><path d="M10.200 10.200L14 14"/>',
 undo:'<path d="M5.500 3L2.500 6l3 3M2.500 6h7a3.500 3.500 0 0 1 0 7H7"/>',
 copy:'<rect x="5.500" y="5.500" width="8" height="8" rx="1.300"/><path d="M10.500 5.500v-3h-8v8h3"/>'};
const ico=(n,c='currentColor',p=16)=>`<svg aria-hidden="true" width="${p}" height="${p}" viewBox="0 0 16 16" fill="none" stroke="${c}" color="${c}" stroke-width="1.300" stroke-linecap="round" stroke-linejoin="round" style="flex:none;display:block">${I[n]}</svg>`;
const H=u.heading,list=u.list,r=u.r44,sw=u.sw,ex=u.explained,note=(t,x)=>u.note(t,x,'padding:0 4px'),btn=u.button;
const iconBtn=(t,n,l)=>`<button type="button" aria-label="${l}" title="${l}" ${s(`${row}justify-content:center;width:30px;height:30px;border:0;background:none;border-radius:5px;padding:0;color:${t.quiet};flex:none`)}>${ico(n)}</button>`;
const level=(t,n,of=16,w=5)=>`<span role="img" aria-label="Гучність голосу" ${s(`${row}gap:3px`)}>${Array.from({length:of},(_,i)=>`<span ${s(`width:${w}px;height:14px;border-radius:2px;background:${i<n?t.good:t.line}`)}></span>`).join('')}</span>`;
const keyBtn=(t,k)=>`<button type="button" ${s(`box-sizing:border-box;min-width:130px;height:${m(t)?28:32}px;border:1px solid ${t.line};border-radius:${t.rb}px;background:${t.control};color:${t.text};font:600 13px ${t.font}`)}>${k}</button>`;
const seg=(t,names,on)=>`<div role="group" ${s(`${row}box-sizing:border-box;gap:2px;padding:2px;border:1px solid ${t.line};border-radius:${t.rb+1}px;background:${t.control};flex:none`)}>${names.map((n,i)=>`<button type="button" aria-pressed="${i===on}" ${s(`height:${m(t)?22:26}px;padding:0 11px;border:0;border-radius:${t.rb-1}px;white-space:nowrap;font:${i===on?600:400} 13px ${t.font};background:${i===on?t.accent:'none'};color:${i===on?'#ffffff':t.text}`)}>${n}</button>`).join('')}</div>`;
const inp=(t,id,l,w,ph)=>u.input(t,id+t.os,l,w,ph);
const chip=(t,x)=>`<span ${s(`${row}gap:8px;height:28px;padding:0 6px 0 12px;border:1px solid ${t.line};border-radius:14px;background:${t.control};font-size:13px`)}>${x}<button type="button" aria-label="Прибрати ${x}" ${s(`border:0;background:none;padding:0 4px;color:${t.quiet};font:400 14px ${t.font}`)}>×</button></span>`;
const PAGES=[
 ['lang','Мови',t=>H(t,'Мови та їхні клавіші')+list(t,[['Українська',0],['Англійська',1]].map(([n,i])=>r(t,`<span>${n}</span>`,keyBtn(t,K(t)[i])+u.cross(t,n))).concat(r(t,btn(t,'+&nbsp; Додати мову','link'),`<span ${s(`font-size:12.500px;color:${t.quiet}`)}>94 мови · по 30–40 МБ</span>`)))+note(t,'Утримуйте клавішу, говоріть, відпустіть. Щоб змінити клавішу, клацніть її.')+H(t,'Скасування')+list(t,[r(t,'<span>Прибрати щойно продиктоване</span>',keyBtn(t,'Вибрати…'))])],
 ['mic','Диктування',t=>H(t,'Мікрофон')+list(t,[r(t,'<span>Чути через</span>',u.select(t,'Як у системі',240)),r(t,'<span>Перевірка: скажіть щось</span>',level(t,10)+`<span ${s(`font-size:12.500px;color:${t.good}`)}>Добре чути</span>`+btn(t,'Зупинити'))])+H(t,'Як диктувати')+list(t,[ex(t,'Без рук','Двічі торкніться клавіші й говоріть, не тримаючи її. Щоб закінчити, натисніть ще раз.',sw(t,0,'Без рук')),ex(t,'Голосові команди','«Новий рядок», «новий абзац», «скасуй».',sw(t,1,'Голосові команди')),ex(t,'Прибирати «е-е»','«Е-е, так» стає «Так».',sw(t,1,'Прибирати е-е'))])+H(t,'Запуск')+list(t,[r(t,'<span>Запускати під час входу в систему</span>',sw(t,1,'Запуск'))])],
 ['word','Слова',t=>H(t,'Ваші слова')+u.card(t,`<div ${s(`${row}gap:8px`)}>${inp(t,'w','Слово',250,'Слово або ім’я')}${inp(t,'w2','Як звучить',170,'Як звучить')}<span style="flex:1"></span>${btn(t,'Додати','accent')}</div><div ${s(`${row}flex-wrap:wrap;gap:8px;padding-top:12px`)}>${['GitHub ← гітхаб','Олена','Claude ← клод','Rust','Хрещатик'].map(x=>chip(t,x)).join('')}</div>`,'12px 14px')+note(t,'Hovirka прислухатиметься до цих слів і писатиме їх саме так. «Як звучить» можна не заповнювати.')],
 ['slang','Сленг',t=>`<div ${s(`${row}justify-content:space-between`)}>${H(t,'Сленг')}${seg(t,['Українська','Англійська'],0)}</div>`+list(t,[['IT','деплой, пул-реквест, мерджити, рев’ю…',1],['Ігри','лут, нерф, крафтити, фармити…',0],['Молодь та інтернет','крінж, вайб, рофлити, чілити…',0],['Військовий','БпЛА, РЕБ, FPV, мавік…',0]].map(([a,b,on])=>`<div ${s(`${row}gap:12px;min-height:56px;justify-content:space-between`)}><div ${s(col)}><span ${s('font-weight:600')}>${a}</span>${u.note(t,b)}</div><div ${s(`${row}gap:16px`)}>${btn(t,'Переглянути','link')}${sw(t,on,a)}</div></div>`))+note(t,'У кожному списку можна вимкнути зайві слова й додати свої.')],
 ['snip','Шаблони',t=>H(t,'Шаблони')+list(t,[['мій підпис','З повагою,<br>Олена'],['моя адреса','вул. Садова, 12, Київ']].map(([a,b])=>r(t,`<span ${s('font-weight:600;width:130px')}>${a}</span><span ${s(`padding:6px 0;color:${t.quiet}`)}>${b}</span>`,u.cross(t,a))).concat(r(t,inp(t,'s','Коли кажу',130,'Коли кажу')+inp(t,'s2','Друкувати',250,'друкувати це'),btn(t,'Додати'))))+note(t,'Скажіть фразу — і надрукується довгий текст.')],
 ['app','Програми',t=>H(t,'Правила для програм')+list(t,[['Telegram',[1,1,0]],['Slack',[0,0,1]]].map(([a,on])=>r(t,`<span ${s('font-weight:600')}>${a}</span>`,['Без крапки','З малої','В один рядок'].map((x,i)=>`<button type="button" aria-pressed="${!!on[i]}" ${s(`height:28px;padding:0 11px;border-radius:14px;border:1px solid ${on[i]?t.accent:t.line};background:${on[i]?t.accent:'none'};color:${on[i]?'#fff':t.text};font:400 13px ${t.font}`)}>${x}</button>`).join('')+u.cross(t,a))).concat(r(t,btn(t,'+&nbsp; Вибрати програму…','link'))))+note(t,'Вибирайте зі списку відкритих програм: назву файлу знати не треба.')],
 ['ai','ШІ',t=>H(t,'Переписування')+list(t,[ex(t,'Переписувати з ШІ','Наприкінці скажіть «Hovirka, зроби дружнішим», «коротше» чи «англійською».',sw(t,1,'ШІ')),r(t,u.plusOn(t,'Claude'),seg(t,['Claude','GPT','Інший сервер'],0)),r(t,'<span>Ключ API</span>',u.state(t,'Збережено')+btn(t,'Прибрати')),r(t,'<span>Як її звати</span>',inp(t,'n','Ім’я',150,'Hovirka'))])+note(t,'Надсилається лише текст такого диктування, з вашим ключем і вашим коштом.')+H(t,'Ваші стилі')+list(t,[r(t,btn(t,'+&nbsp; Додати стиль','link'))])],
 ['look','Вигляд',t=>`<div role="img" aria-label="Як виглядає напис" ${s(`${row}justify-content:center;height:112px;border-radius:${t.rc}px;background:${N.night}`)}>${u.label('','Побачимося в офісі','близько полудня','УКР',K(t)[0],'pv'+t.os)}</div>`+H(t,'Тема')+`<div ${s(`${row}gap:10px`)}>${[['Ніч','#0a1630','#5ac8fa','#fff'],['Жарина','#2a130c','#ffb066','#fff'],['Ліс','#0b2417','#6fe09a','#fff'],['Папір','#faf9f5','#0067c0','#1a1a1a'],['Контраст','#000','#ffd60a','#fff']].map(([n,b,a,c],i)=>`<button type="button" aria-pressed="${!i}" ${s(`${col}flex:1;align-items:center;justify-content:center;gap:6px;height:62px;border-radius:8px;border:2px solid ${i?t.line:t.link};background:${b};color:${c};font:600 13px ${t.font}`)}>${n}<span ${s(`width:28px;height:3px;border-radius:2px;background:${a}`)}></span></button>`).join('')}</div>`+H(t,'Вікна')+list(t,[r(t,'<span>Мова інтерфейсу</span>',seg(t,['Як у системі','English','Українська'],2)),r(t,'<span>Світлі чи темні</span>',seg(t,['Як у системі','Світлі','Темні'],0))])],
 ['help','Довідка',t=>H(t,'Довідка')+list(t,[r(t,'<span>Усе, що вміє Hovirka</span>',btn(t,'Пройти тур')),r(t,'<span>Що нового в 1.2</span>',btn(t,'Показати')),r(t,'<span>Напишіть нам: @jstginger</span>',btn(t,'Відкрити Telegram'))])+note(t,'Зміни зберігаються відразу. Ваш голос не залишає цей комп’ютер.<br>Hovirka 1.2.0')]];
const navLook=(t,on)=>({display:'flex',alignItems:'center',gap:10,width:'100%',height:m(t)?30:34,padding:'0 10px',border:0,borderRadius:t.rb,textAlign:'left',cursor:'pointer',font:(on?600:400)+' 14px '+t.font,color:on&&m(t)?'#ffffff':t.text,background:on?(m(t)?t.accent:t.control):'transparent',boxShadow:on&&!m(t)?'inset 3px 0 0 '+t.link:'none'});
const css=o=>Object.entries(o).map(([k,v])=>k.replace(/[A-Z]/g,c=>'-'+c.toLowerCase())+':'+(typeof v==='number'&&v?v+'px':v)).join(';');
const GROUP={1:'',2:'МІЙ ТЕКСТ',6:'ЩЕ'};
const side=(t,on,live,q='')=>`<nav aria-label="Налаштування" ${s(`${col}gap:2px;box-sizing:border-box;width:210px;padding:12px 10px;flex:none;border-right:1px solid ${t.line};background:${m(t)?t.card:t.page}`)}><div ${s(`${row}gap:8px;box-sizing:border-box;height:32px;margin-bottom:8px;padding:0 10px;border:1px solid ${q?t.link:t.line};border-radius:${t.rb}px;background:${t.control};color:${q?t.text:t.quiet};font-size:13px`)}>${ico('find',t.quiet,14)}<span>${q||'Знайти'}</span></div>${PAGES.map(([ic,n],i)=>(GROUP[i]?`<div ${s(`padding:12px 10px 4px;font-size:11px;line-height:14px;font-weight:600;color:${t.quiet}`)}>${GROUP[i]}</div>`:'')+`<button type="button" ${live?`onClick="{{ go${i} }}" style="{{ nav${i} }}"`:`style="${css(navLook(t,i===on)).replace(/"/g,"'")}"`}>${ico(ic)}<span>${n}</span></button>`).join('')}</nav>`;
const body=(t,h)=>`<div ${s(`${col}gap:8px;box-sizing:border-box;flex:1;min-width:0;padding:14px 24px 24px`)}>${h}</div>`;
const win=(t,on,live)=>u.frame(t,'Налаштування Hovirka',860,`<div ${s('display:flex;flex:1')}>${side(t,on,live)}${live?PAGES.map((p,i)=>`<sc-if value="{{ p${i} }}" hint-placeholder-val="{{ ${i===on} }}">${body(t,p[2](t))}</sc-if>`).join(''):body(t,PAGES[on][2](t))}</div>`);
const js=t=>`class Component extends DCLogic {
  state = { at: 0 };
  renderVals() {
    const look = ${JSON.stringify([navLook(t,true),navLook(t,false)])}, v = {};
    for (let i = 0; i < ${PAGES.length}; i++) { v['p' + i] = this.state.at === i; v['nav' + i] = look[this.state.at === i ? 0 : 1]; v['go' + i] = () => this.setState({ at: i }); }
    return v;
  }
}`;
const hit=(t,ti,wh,ctl)=>`<div ${s(`${row}gap:12px;min-height:56px;justify-content:space-between`)}><div ${s(col)}><span>${ti}</span>${u.note(t,wh)}</div>${ctl}</div>`;
const mk=(t,x)=>`<b ${s(`color:${t.link};font-weight:600`)}>${x}</b>`;
const search=t=>u.frame(t,'Налаштування Hovirka',860,`<div ${s('display:flex;flex:1')}>${side(t,-1,0,'мова')}${body(t,H(t,'Знайдено: 3')+list(t,[hit(t,`${mk(t,'Мов')}и та їхні клавіші`,'Мови',btn(t,'Відкрити')),hit(t,`${mk(t,'Мова')} інтерфейсу`,'Вигляд → Вікна',seg(t,['Як у системі','English','Українська'],2)),hit(t,`${mk(t,'Мов')}и, якими ви більше не користуєтеся`,'Мови → Місце на диску',btn(t,'Видалити завантажене: 3'))])+note(t,'Прості перемикачі працюють просто тут, без переходу.'))}</div>`);
// The panel
const TX=['Перенесімо зустріч на четвер зранку, а нотатки я надішлю раніше.','Дякую, подивлюся ввечері й відпишу.','Залий, будь ласка, зміни на GitHub.'];
const panel=(t,open)=>{const w=m(t)?320:340,mi=(x,k='')=>`<button type="button" ${s(`${row}justify-content:space-between;height:${m(t)?26:32}px;padding:0 10px;border:0;background:none;color:${t.text};font:400 14px ${t.font};width:100%`)}><span>${x}</span><span ${s(`color:${t.quiet}`)}>${k}</span></button>`;
 const cap=x=>`<span ${s(`font-size:11px;font-weight:600;color:${t.quiet}`)}>${x}</span>`;
 return `<div ${s(`${col}gap:10px;box-sizing:border-box;width:${w}px;min-height:100%;padding:14px;background:${t.page};color:${t.text};font:400 14px/20px ${t.font}`)}><div ${s(`${row}gap:10px`)}>${u.mark(t,32)}<div ${s(`${col}flex:1`)}><span ${s('font-weight:600')}>Hovirka</span><span ${s(`font-size:12px;line-height:16px;color:${t.good}`)}>Готово · утримуйте клавішу</span></div>${sw(t,1,'Диктування')}</div>
 ${u.card(t,`<div ${s(`${row}justify-content:space-between;min-height:36px`)}><span>Українська</span>${u.keycap(t,K(t)[0])}</div><div ${s(`${row}justify-content:space-between;min-height:36px`)}><span>Англійська</span>${u.keycap(t,K(t)[1])}</div>${u.line(t)}<div ${s(`${row}gap:10px;min-height:40px`)}>${ico('mic',t.quiet)}<span ${s('flex:1;font-size:13px')}>Мікрофон гарнітури </span><span aria-hidden="true" ${s(`color:${t.quiet};font-size:12px`)}>▾</span></div>`,'4px 12px')}
 ${u.card(t,`<div ${s('padding:8px 0 4px')}>${cap('ОСТАННІ ТЕКСТИ')}</div>${TX.slice(0,open?3:1).map((x,i)=>(i?u.line(t):'')+`<div ${s(`${row}gap:6px;align-items:flex-start;padding:7px 0`)}><div ${s(`flex:1;${i?`color:${t.quiet};white-space:nowrap;overflow:hidden;text-overflow:ellipsis`:''}`)}>${x}</div>${iconBtn(t,'copy','Копіювати').replace('height:30px','height:20px')}</div>${i?'':`<div ${s('padding-bottom:9px')}>${btn(t,'Виправити слово','link')}</div>`}`).join('')}`,'2px 12px')}
 ${u.note(t,'Тексти зникають, коли ви виходите з Hovirka. На диск вони не записуються.','padding:0 4px')}${u.line(t)}<div ${s(col)}>${mi('Налаштування…',m(t)?'⌘,':'')}${mi('Перевірити оновлення…')}${mi('Вийти з Hovirka',m(t)?'⌘Q':'')}</div></div>`;};
// The setup's new step
const setupMic=(t,ok)=>u.frame(t,m(t)?'Hovirka':'Налаштування Hovirka',600,`<div ${s(`${col}gap:18px;flex:1;padding:18px 40px 24px`)}><div ${s(`${col}align-items:center;gap:8px;text-align:center`)}>${u.mark(t,60)}<h1 ${s('margin:0;font-size:22px;line-height:28px;font-weight:700')}>${ok?'Вас добре чути':'Вас не чути'}</h1>${u.note(t,ok?'Можна йти далі.':'Скажіть щось або виберіть інший мікрофон.','font-size:14px')}<div ${s('padding-top:4px')}>${u.pills(t,[...(m(t)?['Дозволи']:[]),'Мови','Мікрофон','Спробувати'],m(t)?2:1)}</div></div><div ${s(`${row}justify-content:center;height:86px;border-radius:${t.rc}px;background:${N.night}`)}>${ok?u.wave(420,56,N.wave,'sm'+t.os):`<span ${s(`width:380px;height:2px;border-radius:1px;background:${N.warn}`)}></span>`}</div>${list(t,[r(t,'<span>Мікрофон</span>',u.select(t,ok?'Мікрофон гарнітури':'Мікрофон камери',260))])}${ok?'':u.note(t,'Перевірте, чи не вимкнено мікрофон на самій гарнітурі або в налаштуваннях приватності.','padding:0 4px')}<div ${s(`${row}justify-content:space-between;margin-top:auto`)}>${btn(t,'Назад')}<div ${s(`${row}gap:14px`)}>${ok?'':btn(t,'Пропустити','link')}${btn(t,'Далі','accent')}</div></div></div>`);
const B=[];const add=(r,file,title,w,html,x={})=>B.push({r,file,title,w,html,plain:html,...x});
add(0,'UxSettings','Клацайте розділи збоку (Windows)',860,win(D,0,1),{is_interactive:true,js:js(D),plain:win(D,0)});
add(0,'UxSearch','Пошук знаходить і дає змінити одразу',860,search(D));
add(0,'UxSettingsMac','Те саме на macOS',860,win(L,1));
add(1,'UxPanel','Значок у треї: мікрофон і кілька останніх текстів (Windows)',340,panel(D,1));
add(1,'UxPanelMac','Те саме в рядку меню (macOS)',320,panel(L,1));
add(2,'UxMicOk','Новий крок: чи вас чути',600,setupMic(D,1));
add(2,'UxMicBad','Не чути: одразу видно, що робити',600,setupMic(D,0));
add(2,'UxMicMac','Те саме на macOS',600,setupMic(L,1));
const fonts='family=Inter:wght@400;500;600;700',CSS='button{cursor:pointer}button:focus-visible{outline:2px solid #4da3ff;outline-offset:1px}';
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
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?${fonts}&amp;display=swap">
<style>
body{margin:0}
a{color:#0067c0}a:hover{color:#004e92}${CSS}
</style>
</helmet>
<div style="width:${b.w}px;height:${b.h}px;overflow:hidden;display:grid">
${b.html}
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"$preview":{"width":${b.w},"height":${b.h}}}'>
${b.js||`class Component extends DCLogic {
  renderVals() { return {}; }
}`}
</script>
</body>
</html>
`;
const link=`<link rel="stylesheet" href="https://fonts.googleapis.com/css2?${fonts}&display=swap">`;
const chrome=a=>execFileSync('C:/Program Files/Google/Chrome/Application/chrome.exe',['--headless=new','--disable-gpu','--hide-scrollbars','--user-data-dir='+path.join(__dirname,'../chrome-profile'),'--virtual-time-budget=5000',...a],{timeout:45000,encoding:'utf8',maxBuffer:1e8,stdio:['ignore','pipe','ignore']});
const M=B.map((b,i)=>[i,b.plain,b.w]);PAGES.forEach((_,i)=>M.push([0,win(D,i),860]));
const mf=path.join(__dirname,'ux-measure.html');
fs.writeFileSync(mf,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0}</style>${M.map(([,h,w])=>`<div class=m style="width:${w}px">${h}</div>`).join('')}<pre id=o></pre><script>onload=()=>document.fonts.ready.then(()=>{o.textContent='@@'+[...document.querySelectorAll('.m')].map(e=>[Math.ceil(e.getBoundingClientRect().height),e.scrollWidth].join(':')).join(',')+'@@'})</script>`);
const dims=/@@([\d:,]+)@@/.exec(chrome(['--dump-dom','file:///'+mf.replace(/\\/g,'/')]))[1].split(',').map(x=>x.split(':').map(Number));
M.forEach(([i],k)=>{B[i].h=Math.max(B[i].h||0,dims[k][0]);if(dims[k][1]>B[i].w)console.log('WIDE',B[i].file,k,dims[k][1])});
for(const n of [0,2]){const q=B.filter(b=>b.r===n),h=Math.max(...q.map(b=>b.h));q.forEach(b=>b.h=h)}
console.log(B.map(b=>b.file+' '+b.h).join(', '));
const cf=path.join(out,'canvas.json'),idx=JSON.parse(fs.readFileSync(cf,'utf8'));
for(const k of Object.keys(idx.boards))if(idx.boards[k].page==='ux')delete idx.boards[k];
idx.order=idx.order.filter(k=>idx.boards[k]);idx.pages=[{id:'ux',name:'1.2: інтерфейс'},...idx.pages.filter(p=>p.id!=='ux')];idx.launch={view:'canvas',page:'ux'};
const HH=['Налаштування: розділи збоку й пошук','Панель біля значка','Перше знайомство: перевірка мікрофона'];let y=0;
HH.forEach((h,n)=>{const q=B.filter(b=>b.r===n);y+=240;let X=0;for(const b of q){b.x=X;b.y=y;X+=b.w+80;const k=b.file+'.dc.html';idx.boards[k]={x:b.x,y:b.y,w:b.w,h:b.h,title:b.title,page:'ux',...(b.is_interactive?{is_interactive:true}:{})};idx.order.push(k);fs.writeFileSync(path.join(out,k),doc(b))}
 idx.notes['ux'+n]={x:0,y:y-230,text:h,kind:'title1',maxW:Math.max(X-80,1000),page:'ux'};y+=Math.max(...q.map(b=>b.h))+120});
fs.writeFileSync(cf,JSON.stringify(idx,null,1));
const shot=(name,items)=>{let X=20;const h=Math.max(...items.map(b=>b.h))+40,f=path.join(__dirname,name+'.html');fs.writeFileSync(f,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0;background:#8a8f98;position:relative}${CSS}</style>${items.map(b=>{const x=X;X+=b.w+20;return `<div style="position:absolute;left:${x}px;top:20px;width:${b.w}px;height:${b.h}px;overflow:hidden;display:grid">${b.plain}</div>`}).join('')}`);
 chrome([`--window-size=${X},${h}`,'--screenshot='+path.join(__dirname,name+'.png'),'file:///'+f.replace(/\\/g,'/')])};
shot('ux0',B.filter(b=>b.r===0));shot('ux1',B.filter(b=>b.r===1));shot('ux2',B.filter(b=>b.r===2));
const pg=i=>({w:860,h:B[0].h,plain:win(D,i)});shot('uxp1',[pg(1),pg(2),pg(3)]);shot('uxp2',[pg(4),pg(5),pg(6)]);shot('uxp3',[pg(7),pg(8)]);
