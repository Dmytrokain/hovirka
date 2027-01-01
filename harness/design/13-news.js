// The page "1.3: що нового". Touches only its own page.
const fs=require('fs'),path=require('path'),{execFileSync}=require('child_process');
const u=require('./ui.js'),{T,N,s,row,col}=u,F=u.STAGE,out=path.join(__dirname,'../canvas/project');
const NAMES=['Хто що сказав','Різні мови','Підсумок від ШІ'],RED='#ff5c5c',WARM='#ffb066';
const SPARK='M8 1.500 9.700 6.300 14.500 8 9.700 9.700 8 14.500 6.300 9.700 1.500 8 6.300 6.300z';
const stage=`<div ${s(`position:relative;height:290px;overflow:hidden;background:${N.night};font-family:${F};color:${N.stext}`)}>
<div role="img" aria-label="Приклад: дзвінок стає текстом" ${s(`position:absolute;left:50px;top:22px;width:460px;height:196px;box-sizing:border-box;padding:14px 18px;border-radius:10px;background:${N.schip};border:1px solid ${N.sline}`)}>
<div style="{{ recHead }}"><span ${s(`width:10px;height:10px;border-radius:50%;background:${RED};flex:none`)}></span><span ${s('font-size:15px;font-weight:600;font-variant-numeric:tabular-nums')}>{{ clock }}</span><span ${s('flex:1')}></span>${[['Я',N.wave,'a'],['Інші',WARM,'b']].map(([n,c,k])=>`<span ${s(`${row}gap:7px;font-size:13px;font-weight:600;color:${c}`)}>${n}<span ${s(`${row}gap:2px;width:38px;height:16px`)}>${[0,1,2,3,4,5,6,7].map(i=>`<span style="{{ ${k}${i} }}"></span>`).join('')}</span></span>`).join('')}</div>
<div style="{{ sumHead }}"><span ${s('font-size:15px;font-weight:600')}>Макети до п’ятниці</span><span ${s('flex:1')}></span><span ${s(`${row}gap:5px;height:20px;padding:0 9px;border-radius:10px;background:${WARM}26;color:${WARM};font-size:12px;font-weight:600;white-space:nowrap`)}><svg aria-hidden="true" width="11" height="11" viewBox="0 0 16 16" fill="${WARM}" ${s('display:block;flex:none')}><path d="${SPARK}"></path></svg>Згенеровано ШІ</span></div>
<sc-for list="{{ rows }}" as="w" hint-placeholder-count="4"><div style="{{ w.look }}"><span style="{{ w.box }}"></span><span style="{{ w.whoLook }}">{{ w.who }}</span><span ${s('flex:1;min-width:0')}>{{ w.text }}</span><span style="{{ w.tagLook }}">{{ w.tag }}</span></div></sc-for></div>
<div role="group" aria-label="Що показати" ${s(`position:absolute;left:0;right:0;bottom:20px;${row}justify-content:center;gap:8px`)}>${[0,1,2].map(i=>`<button type="button" onClick="{{ c${i}.go }}" aria-pressed="{{ c${i}.on }}" style="{{ c${i}.look }}">${NAMES[i]}</button>`).join('')}</div></div>`;
const js=`class Component extends DCLogic {
  constructor(p) { super(p); this.state = { k: 0, t: 0, ...(p.at || {}) }; }
  componentDidMount() { if (window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches) this.setState({ t: 6000 }); else this.play(0); }
  componentWillUnmount() { clearInterval(this.timer); }
  play(k) {
    clearInterval(this.timer); const at = performance.now(); this.setState({ k, t: 0 });
    this.timer = setInterval(() => { const t = performance.now() - at; if (t > 8200) this.play((k + 1) % 3); else this.setState({ t }); }, 50);
  }
  renderVals() {
    const { k, t } = this.state, sum = k === 2;
    // who (0 me, 1 the others), text, tag, when it begins
    const SAID = [
      [[0, 'Чи встигаємо з макетами?', '', 200], [1, 'Головний екран уже готовий.', '', 1700], [1, 'Решту надішлю в четвер.', '', 3100], [0, 'Чудово, дякую!', '', 4500]],
      [[0, 'Привіт! Як справи з макетами?', 'УКР', 200], [1, 'Almost done, I need one more day.', 'ENG', 1700], [0, 'Добре, тоді до четверга.', 'УКР', 3300], [1, 'Thursday works for me.', 'ENG', 4600]],
      [[2, 'Домовилися', '', 300], [3, 'Показати макети в п’ятницю об 11:00', '', 800], [2, 'Що зробити', '', 1700], [0, 'Написати Маркові про тексти', '', 2200], [1, 'Надіслати макети в четвер', '', 3000]]][k];
    const COLOR = ['${N.wave}', '${WARM}'], ease = (x) => { x = Math.max(0, Math.min(1, x)); return 1 - Math.pow(1 - x, 3); };
    const fade = t > 7850 ? 1 - ease((t - 7850) / 350) : 1;
    const talking = sum ? -1 : SAID.reduce((a, [w, text, , at]) => t >= at && t < at + text.split(' ').length * 230 ? w : a, -1);
    const rows = SAID.filter((r) => t >= r[3]).map(([w, text, tag, at]) => { const part = sum ? text : text.split(' ').slice(0, 1 + Math.floor((t - at) / 230)).join(' '), whole = part === text, title = w === 2, person = w < 2;
      return { text: part, who: person ? (w ? (sum ? 'Олена' : 'Інші') : 'Я') : '', tag: whole ? tag : '',
        look: { display: 'flex', alignItems: 'center', gap: 10, height: sum ? 27 : 33, fontSize: title ? 12.5 : 15, lineHeight: '20px', fontWeight: title ? 600 : 400, color: title ? '${N.spale}' : '${N.stext}', whiteSpace: 'nowrap', opacity: ease((t - at) / 300) * fade },
        box: { display: sum && person ? 'block' : 'none', boxSizing: 'border-box', width: 14, height: 14, borderRadius: 4, border: '1.5px solid ${N.spale}', flex: 'none' },
        whoLook: { display: person ? 'block' : 'none', width: sum ? 48 : 42, flex: 'none', fontWeight: 600, color: COLOR[w] || '' },
        tagLook: { fontSize: 11.5, fontWeight: 600, color: '${N.spale}' } }; });
    const v = { rows, clock: '00:' + String(4 + Math.floor(t / 1000)).padStart(2, '0') };
    const head = { alignItems: 'center', gap: 10, height: 24, marginBottom: sum ? 5 : 8 };
    v.recHead = { ...head, display: sum ? 'none' : 'flex' }; v.sumHead = { ...head, display: sum ? 'flex' : 'none' };
    ['a', 'b'].forEach((side, w) => { for (let i = 0; i < 8; i++) { const on = talking === w && i < 4 + 3.5 * Math.sin(t / 120 + w); v[side + i] = { width: 3, height: 12, borderRadius: 1.5, flex: 'none', background: on ? COLOR[w] : '${N.sline}' }; } });
    [0, 1, 2].forEach((i) => { v['c' + i] = { on: k === i, go: () => this.play(i), look: { boxSizing: 'border-box', height: 32, padding: '0 14px', borderRadius: 16, cursor: 'pointer', whiteSpace: 'nowrap', font: "600 13px ${F}", color: k === i ? '${N.night}' : '${N.stext}', background: k === i ? '${N.wave}' : '${N.schip}', border: '1px solid ' + (k === i ? '${N.wave}' : '${N.sline}') } }; });
    return v;
  }
}`;
const win=t=>{const f=(a,b,c)=>u.feature(t,a,b,c),b=x=>u.button(t,x);
 return u.frame(t,'Hovirka',560,`${stage}<div ${s(`${col}gap:16px;padding:22px 24px 0;flex:1`)}><div ${s(`${col}gap:6px;align-items:center;text-align:center`)}><h1 ${s('margin:0;font-size:22px;line-height:28px;font-weight:700')}>Нове в Hovirka 1.3</h1><p ${s(`margin:0;max-width:420px;color:${t.quiet};text-wrap:balance`)}>Hovirka записує розмови: дзвінок у&nbsp;будь-якій програмі стає текстом.</p></div>${u.list(t,[
  f('Розмови','Ви та інші окремо. Без інтернету.',b('Відкрити…')),
  f('Мова визначається сама','Для кожної фрази, серед ваших мов.',''),
  f('Тексти лишаються у вас',`Лише на цьому ${t.os==='mac'?'Mac':'комп’ютері'}. Звук не зберігається.`,b('Налаштувати…')),
  f('Підсумок від ШІ','Домовленості й завдання. Тільки коли попросите.',b('Підключити ШІ…')),
  f('Безпечніше в терміналі','Відповідь ШІ вставляється одним рядком.','')])}</div>`,
  `<div ${s(`${row}justify-content:space-between;padding:18px 24px 20px`)}><div ${s(`${row}gap:18px`)}>${u.button(t,'Усі зміни','link')}${u.button(t,'Пройти тур','link')}</div>${u.button(t,'Зрозуміло','accent')}</div>`)};
const ALL=[['Без рук','Двічі торкніться клавіші й говоріть'],['Голосові команди','«Новий рядок», «скасуй»'],['Прибирати «е-е»','«Е-е» та «ем» не друкуються'],['Клавіша скасування','Один натиск прибирає останній текст'],['Ваші слова','Імена й терміни, написані по-вашому'],['Сленг','Готові слова для ІТ, ігор тощо'],['Шаблони','Коротка фраза друкує довгий текст'],['Правила для програм','Без крапки в чатах і таке інше'],['Переписати з ШІ','Дружніше, коротше чи англійською'],['Вигляд','Теми, розмір і кольори на екрані'],['94 мови','Кожна зі своєю клавішею'],['Вчиться у вас','Виправте слово біля значка в треї']];
const guide=t=>{const tile=([a,b],e='')=>`<div ${s(`${col}gap:1px;box-sizing:border-box;padding:9px 12px;border:1px solid ${t.line};border-radius:${t.rc}px;background:${t.card};${e}`)}><span ${s('font-weight:600')}>${a}</span>${u.note(t,b)}</div>`;
 return u.frame(t,'Hovirka',600,`<div ${s(`${col}gap:18px;padding:26px 24px 0;flex:1`)}><div ${s(`${col}gap:6px;align-items:center;text-align:center`)}><h1 ${s('margin:0;font-size:22px;line-height:28px;font-weight:700')}>Усе, що вона вміє</h1><p ${s(`margin:0;max-width:450px;color:${t.quiet}`)}>Більшість вимкнено, доки не знадобиться. Клацніть потрібне.</p></div><div ${s('display:grid;grid-template-columns:1fr 1fr;gap:8px')}>${tile(['Розмови','Дзвінок у будь-якій програмі стає текстом: хто що сказав, і підсумок від ШІ'],'grid-column:1 / -1')}${ALL.map(x=>tile(x)).join('')}</div>${u.note(t,'Цей список є також у налаштуваннях, на вкладці «Довідка».','text-align:center')}</div>`,
 `<div ${s(`${row}justify-content:flex-end;padding:18px 24px 20px`)}>${u.button(t,'Готово','accent')}</div>`)};
// The template with values filled in, for pictures
const still=(html,code,at)=>{const C=Function('DCLogic','window',code+';return Component')(class{constructor(p){this.props=p}setState(){}},{});const v=new C({at}).renderVals();
 const css=o=>Object.entries(o).map(([k,x])=>k.replace(/[A-Z]/g,m=>'-'+m.toLowerCase())+':'+(typeof x==='number'&&!['opacity','fontWeight'].includes(k)?x+'px':x)).join(';').replace(/"/g,"'");
 const get=(o,p)=>p.split('.').reduce((a,b)=>a[b],o),put=x=>typeof x==='object'?css(x):x;
 return html.replace(/<sc-for list="{{ rows }}"[^>]*>([\s\S]*?)<\/sc-for>/,(_,b)=>v.rows.map(w=>b.replace(/{{ w\.(\w+) }}/g,(_,p)=>put(w[p]))).join('')).replace(/ onClick="[^"]*"/g,'').replace(/{{ ([\w.]+) }}/g,(_,p)=>put(get(v,p)))};
const CSS='button{cursor:pointer}button:focus-visible{outline:2px solid #4da3ff;outline-offset:1px}',fonts='family=Inter:wght@400;500;600;700';
const B=[['News13Win','Що нового в 1.3 (Windows): натискайте кнопки вгорі','win-dark'],['News13Mac','Те саме на macOS','mac-light']].map(([file,title,th])=>({file,title,w:560,html:win(T[th]),js,live:1}));
B.push({file:'Guide13',title:'Тур, останній крок: «Розмови» першими у списку',w:600,html:guide(T['win-dark']),js:'class Component extends DCLogic {\n  renderVals() { return {}; }\n}'});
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
${b.js}
</script>
</body>
</html>
`;
const link=`<link rel="stylesheet" href="https://fonts.googleapis.com/css2?${fonts}&display=swap">`;
const chrome=a=>execFileSync('C:/Program Files/Google/Chrome/Application/chrome.exe',['--headless=new','--disable-gpu','--hide-scrollbars','--user-data-dir='+path.join(__dirname,'../chrome-profile'),'--virtual-time-budget=5000',...a],{timeout:45000,encoding:'utf8',maxBuffer:1e8,stdio:['ignore','pipe','ignore']});
const url=f=>'file:///'+f.replace(/\\/g,'/'),mf=path.join(__dirname,'news13-m.html');
fs.writeFileSync(mf,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0}</style>${B.map(b=>`<div class=m style="width:${b.w}px">${still(b.html,b.js,{k:0,t:6000})}</div>`).join('')}<pre id=o></pre><script>onload=()=>document.fonts.ready.then(()=>{o.textContent='@@'+[...document.querySelectorAll('.m')].map(e=>Math.ceil(e.getBoundingClientRect().height)+':'+e.scrollWidth).join(',')+'@@'})</script>`);
/@@([\d:,]+)@@/.exec(chrome(['--dump-dom',url(mf)]))[1].split(',').forEach((x,i)=>{const [h,w]=x.split(':').map(Number);B[i].h=h;if(w>B[i].w)console.log('WIDE',w)});
const H=Math.max(...B.map(b=>b.h));B.forEach(b=>b.h=H);console.log('height',H);
const cf=path.join(out,'canvas.json'),idx=JSON.parse(fs.readFileSync(cf,'utf8'));
for(const k of Object.keys(idx.boards))if(idx.boards[k].page==='news13')delete idx.boards[k];
idx.order=idx.order.filter(k=>idx.boards[k]);idx.pages=[{id:'news13',name:'1.3: що нового'},...idx.pages.filter(p=>p.id!=='news13')];idx.launch={view:'canvas',page:'news13'};
B.forEach((b,i)=>{const k=b.file+'.dc.html';idx.boards[k]={x:i*640,y:240,w:b.w,h:H,title:b.title,page:'news13',...(b.live?{is_interactive:true}:{})};idx.order.push(k);fs.writeFileSync(path.join(out,k),doc(b))});
idx.notes.news13={x:0,y:10,text:'Що нового в 1.3',kind:'title1',maxW:1880,page:'news13'};fs.writeFileSync(cf,JSON.stringify(idx,null,1));
const sf=path.join(__dirname,'news13.html');const S=[[0,{k:0,t:6000}],[0,{k:1,t:6000}],[1,{k:2,t:6000}],[2,{}]];
fs.writeFileSync(sf,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0;background:#8a8f98;display:flex;gap:20px;padding:20px}${CSS}</style>${S.map(([i,at],n)=>`<div style="width:${B[i].w}px;height:${H}px;overflow:hidden;display:grid;flex:none">${still(B[i].html,B[i].js,at)}</div>`).join('')}`);
chrome([`--window-size=${3*580+640},${H+40}`,'--screenshot='+path.join(__dirname,'news13.png'),url(sf)]);
