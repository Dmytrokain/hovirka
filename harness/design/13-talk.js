// The page "1.3: Розмова". Touches only its own page.
const fs=require('fs'),path=require('path'),{execFileSync}=require('child_process');
const u=require('./ui.js'),{T,N,s,row,col}=u,out=path.join(__dirname,'../canvas/project');
const D=T['win-dark'],L=T['mac-light'],m=t=>t.os==='mac',RED='#ff5c5c';
const I={mic:'<rect x="6" y="1.8" width="4" height="7.4" rx="2"/><path d="M3.6 7.6a4.4 4.4 0 0 0 8.800 0M8 12v2.200"/>',
 pc:'<path d="M2.500 6v4h2.500l3.500 3V3L5 6z"/><path d="M11 6a3 3 0 0 1 0 4M12.800 4a6 6 0 0 1 0 8"/>',
 copy:'<rect x="5.500" y="5.500" width="8" height="8" rx="1.300"/><path d="M10.500 5.500v-3h-8v8h3"/>',
 talk:'<path d="M2 3h8v5.500H6L3.800 10.500V8.500H2zM12 6h2v5.500h-1.500v2L10.300 11.500H7.500"/>'};
const ico=(n,c='currentColor',p=16)=>`<svg aria-hidden="true" width="${p}" height="${p}" viewBox="0 0 16 16" fill="none" stroke="${c}" stroke-width="1.300" stroke-linecap="round" stroke-linejoin="round" style="flex:none;display:block">${I[n]}</svg>`;
const btn=u.button,H=u.heading,list=u.list,r=u.r44,note=(t,x,e='')=>u.note(t,x,e);
const on=(b,go)=>go?b.replace('<button type="button"',`<button type="button" onClick="{{ ${go} }}"`):b;
const dot=(c=RED,p=10)=>`<span aria-hidden="true" ${s(`width:${p}px;height:${p}px;border-radius:50%;background:${c};flex:none`)}></span>`;
const recBtn=(t,x)=>btn(t,x,'accent');
const LINES=[['00:04',0,'Привіт! Чи встигаємо з макетами до п’ятниці?'],['00:09',1,'Привіт. Головний екран готовий, лишилися налаштування.'],['00:16',1,'Мені ще потрібні тексти від Марка.'],['00:21',0,'Добре, напишу йому сьогодні.'],['00:27',1,'Тоді надішлю все в четвер увечері.'],['00:33',0,'Чудово. Покажемо клієнту в п’ятницю об одинадцятій.']];
const who=t=>[t.me||(m(t)?t.link:N.wave),t.others||(t.dark?'#ffb066':'#b25000')];
const lineHtml=(t,a,w,x,name)=>`<div ${s(`display:grid;grid-template-columns:48px 62px 1fr;gap:8px;padding:5px 0;line-height:21px`)}><span ${s(`font-size:12.500px;color:${t.quiet};font-variant-numeric:tabular-nums`)}>${a}</span><span ${s(`font-weight:600;color:${who(t)[w]}`)}>${w?name:'Я'}</span><span>${x}</span></div>`;
const bars=(t,live,side,n)=>`<span role="img" aria-label="Гучність" ${s(`${row}gap:3px`)}>${Array.from({length:14},(_,i)=>`<span style="${live?`{{ ${side}${i} }}`:`width:5px;height:14px;border-radius:2px;background:${i<n?t.good:t.line}`}"></span>`).join('')}</span>`;
const field=(t,x)=>`<div ${s(`font-size:18px;line-height:24px;font-weight:600;flex:1`)}>${x}</div>`;
const SAVED=[['Макети до п’ятниці','сьогодні, 11:02 · 24 хв'],['Планування січня','вчора, 15:30 · 48 хв'],['Розмова з Марком','28 грудня, 16:40 · 12 хв']];
// `now`: a conversation is being recorded while another one is read.
const side=(t,sel,live,now)=>`<div ${s(`${col}gap:4px;box-sizing:border-box;width:236px;flex:none;padding:14px 12px;border-right:1px solid ${t.line};background:${m(t)?t.card:t.page}`)}>${on(recBtn(t,now?'До запису':'Нова розмова'),live&&'fresh')}<div ${s(`padding:14px 8px 4px;font-size:11px;line-height:14px;font-weight:600;color:${t.quiet}`)}>ЗБЕРЕЖЕНІ</div>${now?`<div ${s(`${col}gap:1px;padding:7px 10px`)}><span>Розмова</span><span ${s(`${row}gap:7px;font-size:12.500px;line-height:17px;color:${t.text}`)}>${dot(RED,8)}01:12 · записую</span></div>`:''}${SAVED.map(([a,b],i)=>`<div ${s(`${col}gap:1px;padding:7px 10px;border-radius:${t.rb}px;background:${i===sel?(m(t)?t.control:t.control):'transparent'}`)}><span ${s(`font-weight:${i===sel?600:400}`)}>${a}</span>${note(t,b)}</div>`).join('')}<span style="flex:1"></span>${note(t,'Тексти лежать лише на цьому комп’ютері. Звук не зберігається.','padding:0 8px')}</div>`;
const main=h=>`<div ${s(`${col}gap:12px;box-sizing:border-box;flex:1;min-width:0;padding:18px 24px 22px`)}>${h}</div>`;
// The four moments
const start=(t,live)=>main(`<div ${s(`${row}`)}>${field(t,'Нова розмова')}</div>${note(t,'Hovirka слухатиме вас і звук комп’ютера, і писатиме, хто що сказав. Працює з будь-якою програмою для дзвінків, без інтернету.','font-size:14px;line-height:20px')}${list(t,[
 u.explained(t,'Мова розмови','Серед ваших мов: українська, англійська. Можна змішувати.',u.select(t,'Визначати автоматично',210)),
 r(t,`${ico('mic',t.quiet)}<span>Я: мікрофон гарнітури</span>`,bars(t,0,'',9)+u.state(t,'Чути')),
 r(t,`${ico('pc',t.quiet)}<span>Інші: звук комп’ютера</span>`,bars(t,0,'',0)+`<span ${s(`font-size:12.500px;color:${t.quiet}`)}>Поки тихо</span>`)])}
 ${u.card(t,`<div ${s(`${row}gap:16px;justify-content:space-between`)}><div ${s(`${col}gap:3px`)}><span ${s('font-weight:600')}>Попередьте інших, що записуєте</span>${note(t,'У багатьох країнах це вимога закону. І так чемніше.')}</div>${btn(t,'Копіювати повідомлення')}</div>`,'12px 14px')}
 <div ${s(`${row}gap:14px;padding-top:4px`)}>${on(recBtn(t,'Почати запис'),live&&'rec')}${note(t,'Диктувати клавішею під час розмови можна, як завжди.')}</div>`);
const head=(t,live,quiet)=>`<div ${s(`${row}gap:10px`)}>${dot()}<span ${s('font-size:18px;line-height:24px;font-weight:600;font-variant-numeric:tabular-nums')}>${live?'{{ clock }}':quiet?'01:12':'00:35'}</span><span ${s(`flex:1;color:${t.quiet}`)}>Записую</span>${btn(t,'Пауза')}${on(recBtn(t,'Закінчити'),live&&'end')}</div>`;
const meters=(t,live,quiet)=>u.card(t,`<div ${s(`display:grid;grid-template-columns:1fr 1fr;gap:20px`)}>${[['mic','Я','a',10],['pc','Інші','b',quiet?0:4]].map(([i,n,k,v],j)=>`<div ${s(`${row}gap:10px;min-height:34px`)}>${ico(i,t.quiet)}<span ${s(`flex:1;font-weight:600;color:${who(t)[j]}`)}>${n}</span>${bars(t,live,k,v)}</div>`).join('')}</div>`,'6px 14px');
const scroll=(t,h)=>`<div ${s(`${col}flex:1;min-height:252px`)}>${h}</div>`;
const rec=(t,live,quiet)=>main(`${head(t,live,quiet)}${meters(t,live,quiet)}${quiet?u.card(t,`<div ${s(`${row}gap:16px;justify-content:space-between`)}><div ${s(`${col}gap:3px`)}><span ${s(`font-weight:600;color:${N.warn}`)}>Інших не чути вже хвилину</span>${note(t,'Перевірте, чи дзвінок грає через колонки або навушники, вибрані в системі.')}</div>${btn(t,'Налаштування звуку')}</div>`,'12px 14px'):''}${scroll(t,live?`<sc-for list="{{ said }}" as="x" hint-placeholder-count="6"><div ${s(`display:grid;grid-template-columns:48px 62px 1fr;gap:8px;padding:5px 0;line-height:21px`)}><span ${s(`font-size:12.500px;color:${t.quiet};font-variant-numeric:tabular-nums`)}>{{ x.at }}</span><span style="{{ x.look }}">{{ x.who }}</span><span>{{ x.text }}</span></div></sc-for>`:(quiet?LINES.filter(l=>!l[1]).slice(0,2):LINES).map(l=>lineHtml(t,...l,'Інші')).join(''))}${note(t,'Текст з’являється за кілька секунд після слів. Вікно можна закрити: запис триватиме.')}`);
const PENCIL='<path d="M10.800 2.700l2.500 2.500-7.600 7.600-3.200.7.7-3.200zM9.300 4.200l2.500 2.500"/>';
const pen=t=>`<svg aria-label="Перейменувати" role="img" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="${t.quiet}" stroke-width="1.300" stroke-linejoin="round" style="flex:none;display:block">${PENCIL}</svg>`;
const tools=(t)=>`<div ${s(`${row}gap:8px`)}><div ${s(`${row}gap:10px;flex:1`)}><span ${s('font-size:18px;line-height:24px;font-weight:600')}>Макети до п’ятниці</span>${pen(t)}</div>${btn(t,'Копіювати')}${btn(t,'Зберегти як…')}${btn(t,'Видалити')}</div>`;
const SPARK='M8 1.500 9.700 6.300 14.500 8 9.700 9.700 8 14.500 6.300 9.700 1.500 8 6.300 6.300z';
const ai=(t,x,on)=>{const c=on?'#ffffff':t.dark?'#ffb066':'#a34700';return `<span ${s(`display:inline-flex;align-items:center;gap:4px;box-sizing:border-box;height:18px;padding:0 7px;border-radius:9px;background:${on?'#00000047':t.dark?'#ffb06626':'#b2500018'};color:${c};font-size:12px;line-height:18px;font-weight:600;white-space:nowrap`)}><svg aria-hidden="true" width="10" height="10" viewBox="0 0 16 16" fill="${c}" style="flex:none;display:block"><path d="${SPARK}"/></svg>${x}</span>`;};
const tabs=(t,sum,live)=>`<div role="group" ${s(`${row}align-self:flex-start;box-sizing:border-box;gap:2px;padding:2px;border:1px solid ${t.line};border-radius:${t.rb+1}px;background:${t.control}`)}>${['Розмова','Підсумок'].map((n,i)=>`<button type="button" ${live?`onClick="{{ ${i?'sum':'text'} }}"`:''} aria-pressed="${!!i===sum}" ${s(u.segLook(t,!!i===sum)+(i?';display:inline-flex;align-items:center;gap:7px':''))}>${n}${i?ai(t,'ШІ',sum):''}</button>`).join('')}</div>`;
// Tidying up by AI: the button, the choice between both texts, and the question before it's made again.
const seg=(t,names,at)=>`<div role="group" ${s(`${row}flex:none;box-sizing:border-box;gap:2px;padding:2px;border:1px solid ${t.line};border-radius:${t.rb+1}px;background:${t.control}`)}>${names.map((n,i)=>`<button type="button" aria-pressed="${i===at}" ${s(u.segLook(t,i===at))}>${n}</button>`).join('')}</div>`;
const tidy=(t,k)=>k?`<div ${s(`${row}gap:8px`)}>${seg(t,['Впорядкований','Оригінал'],0)}${btn(t,'Зробити ще раз')}</div>${k>1?u.card(t,`<div ${s(`${row}gap:8px`)}><span style="flex:1">Зробити ще раз? Ваші виправлення в цьому тексті зникнуть.</span>${btn(t,'Залишити')}${recBtn(t,'Так, зробити')}</div>`,'10px 14px'):''}${note(t,'Впорядковано ШІ: Claude, сьогодні, 11:27')}`:`<div ${s(`${row}gap:8px`)}>${btn(t,'Впорядкувати текст')}${ai(t,'ШІ')}</div><div>${note(t,'ШІ з’єднає розірвані речення й виправить розділові знаки. Записаний текст теж залишиться.')}${note(t,'Для цього текст розмови піде до Claude, з вашим ключем. Звук не надсилається.')}</div>`;
const done=(t,live,k=0)=>main(`${tools(t)}${tabs(t,false,live)}<div ${s(`${row}gap:8px`)}><span ${s(`color:${t.quiet}`)}>Хто говорив:</span><span ${s(`font-weight:600;color:${who(t)[0]}`)}>Я</span><span ${s(`color:${t.quiet}`)}>·</span><span ${s(`font-weight:600;color:${who(t)[1]}`)}>Олена</span>${btn(t,'Змінити ім’я','link')}</div>${tidy(t,k)}${scroll(t,LINES.map(l=>lineHtml(t,...l,'Олена')).join(''))}${note(t,'Слово почулося не так? Клацніть його, щоб виправити.')}`);
const ask=(t,live)=>main(`${tools(t)}${tabs(t,true,live)}<div ${s(`${col}flex:1;min-height:300px;align-items:center;justify-content:center;gap:12px;text-align:center`)}>${u.plusOn(t,'Claude')}<span ${s('font-size:16px;font-weight:600')}>Зробити підсумок?</span>${note(t,'Про що говорили, ключові пункти, про що домовилися і хто що має зробити.<br>Для цього текст розмови піде до Claude, з вашим ключем. Звук не надсилається.','max-width:430px')}${on(recBtn(t,'Зробити підсумок'),live&&'make')}</div>`);
const block=(t,h,x)=>`<div ${s(`${col}gap:6px`)}><span ${s('font-weight:600')}>${h}</span>${x}</div>`;
const jump=(t,a)=>`<span ${s(`color:${t.link};font-size:12.500px;white-space:nowrap`)}>${a}</span>`;
const point=(t,x,a)=>`<div ${s('display:grid;grid-template-columns:12px 1fr;gap:6px')}><span aria-hidden="true" ${s(`color:${t.quiet}`)}>•</span><span>${x}&ensp;${jump(t,a)}</span></div>`;
const sum=(t,live)=>main(`${tools(t)}${tabs(t,true,live)}<div ${s(`${row}gap:10px`)}>${ai(t,'Згенеровано ШІ')}${note(t,'Claude, сьогодні, 11:27. Може помилятися, тож важливе звіряйте з розмовою.')}</div>${scroll(t,`<div ${s(`${col}gap:18px`)}>${block(t,'Коротко','<span>Макети майже готові: лишилися налаштування й тексти від Марка. Клієнту показують у п’ятницю об 11:00.</span>')}${block(t,'Ключові пункти',point(t,'Головний екран готовий, лишилися налаштування, і ще треба подивитися, як усе виглядає на малому екрані','00:09')+point(t,'Бракує текстів від Марка','00:16'))}${block(t,'Домовилися',point(t,'Показати макети клієнту в п’ятницю об 11:00','00:33'))}${block(t,'Що зробити',[['Я','Написати Маркові про тексти, сьогодні','00:21',0],['Олена','Надіслати всі макети, у четвер увечері','00:27',1]].map(([w,x,a,k])=>`<div ${s(`${row}gap:10px;min-height:28px`)}><span aria-hidden="true" ${s(`box-sizing:border-box;width:16px;height:16px;border:1.500px solid ${t.quiet};border-radius:4px;flex:none`)}></span><span ${s(`font-weight:600;color:${who(t)[k]};width:48px`)}>${w}</span><span>${x}</span>${jump(t,a)}</div>`).join(''))}</div>`)}${note(t,'Час веде до цих слів у розмові. Позначка «Згенеровано ШІ» лишається й у скопійованому тексті.')}`);
const win=(t,inner,sel,live,now)=>u.frame(t,'Розмови',900,`<div ${s('display:flex;flex:1')}>${side(t,sel,live,now)}${inner}</div>`);
const VIEWS=[start,rec,done,ask,sum];
const live=t=>win(t,VIEWS.map((v,i)=>`<sc-if value="{{ p${i} }}" hint-placeholder-val="{{ ${i===0} }}">${v(t,1)}</sc-if>`).join(''),-1,1);
const js=t=>`class Component extends DCLogic {
  constructor(p) { super(p); this.state = { at: 0, t: 0, ready: false }; }
  componentWillUnmount() { clearInterval(this.timer); }
  go(at) { clearInterval(this.timer); this.setState({ at, t: 0 }); if (at === 1) { const from = performance.now(); this.timer = setInterval(() => this.setState({ t: (performance.now() - from) / 1000 }), 80); } }
  renderVals() {
    const { at, t, ready } = this.state, L = ${JSON.stringify(LINES)}, now = Math.min(3 + t * 3, 5999), sec = (x) => +x.slice(0, 2) * 60 + +x.slice(3), v = {};
    for (let i = 0; i < 5; i++) v['p' + i] = at === i;
    const said = L.filter((l) => sec(l[0]) + 3 <= now), cur = L.filter((l) => sec(l[0]) <= now).pop(), over = now > 38;
    [0, 1].forEach((w) => { const loud = cur && !over && cur[1] === w ? 7 + 4 * Math.sin(t * 9) + 2 * Math.sin(t * 23) : 0.6; for (let i = 0; i < 14; i++) v[(w ? 'b' : 'a') + i] = { width: 5, height: 14, borderRadius: 2, background: i < loud ? '${t.good}' : '${t.line}' }; });
    const s = Math.floor(now), two = (n) => String(n).padStart(2, '0');
    return { ...v, clock: two(Math.floor(s / 60)) + ':' + two(s % 60), said: said.map((l) => ({ at: l[0], who: l[1] ? 'Інші' : 'Я', text: l[2], look: { fontWeight: 600, color: ['${who(t)[0]}', '${who(t)[1]}'][l[1]] } })),
      fresh: () => { this.setState({ ready: false }); this.go(0); }, rec: () => this.go(1), end: () => this.go(2), text: () => this.go(2), sum: () => this.go(ready ? 4 : 3), make: () => { this.setState({ ready: true }); this.go(4); } };
  }
}`;
// The panel by the icon
const panel=(t,going)=>{const w=m(t)?320:340,K=m(t)?['Правий ⌥','Правий ⌘']:['Правий Alt','Правий Ctrl'],mi=(x,k='')=>`<div ${s(`${row}justify-content:space-between;height:${m(t)?26:32}px;padding:0 10px`)}><span>${x}</span><span ${s(`color:${t.quiet}`)}>${k}</span></div>`;
 const talk=going?u.card(t,`<div ${s(`${row}gap:10px;min-height:40px`)}>${dot()}<span ${s('font-weight:600;font-variant-numeric:tabular-nums')}>12:34</span><span ${s(`flex:1;color:${t.quiet}`)}>Записую розмову</span></div><div ${s(`display:grid;grid-template-columns:auto 1fr;gap:6px 12px;align-items:center;padding-bottom:10px`)}><span ${s(`font-weight:600;color:${who(t)[0]}`)}>Я</span>${bars(t,0,'',10)}<span ${s(`font-weight:600;color:${who(t)[1]}`)}>Інші</span>${bars(t,0,'',4)}</div><div ${s(`${row}gap:8px;padding-bottom:10px`)}>${recBtn(t,'Закінчити')}${btn(t,'Пауза')}<span style="flex:1"></span>${btn(t,'Відкрити','link')}</div>`,'4px 12px'):u.card(t,`<div ${s(`${row}gap:10px;min-height:44px`)}>${ico('talk',t.quiet)}<span ${s('flex:1')}>Записати розмову</span>${btn(t,'Почати…')}</div>`,'0 12px');
 return `<div ${s(`${col}gap:10px;box-sizing:border-box;width:${w}px;min-height:100%;padding:14px;background:${t.page};color:${t.text};font:400 14px/20px ${t.font}`)}><div ${s(`${row}gap:10px`)}>${u.mark(t,32)}<div ${s(`${col}flex:1`)}><span ${s('font-weight:600')}>Hovirka</span><span ${s(`font-size:12px;line-height:16px;color:${t.good}`)}>Готово · утримуйте клавішу</span></div>${u.sw(t,1,'Диктування')}</div>${going?talk:''}${u.card(t,`<div ${s(`${row}justify-content:space-between;min-height:36px`)}><span>Українська</span>${u.keycap(t,K[0])}</div><div ${s(`${row}justify-content:space-between;min-height:36px`)}><span>Англійська</span>${u.keycap(t,K[1])}</div>${u.line(t)}<div ${s(`${row}gap:10px;min-height:40px`)}>${ico('mic',t.quiet)}<span ${s('flex:1;font-size:13px')}>Мікрофон гарнітури</span></div>`,'4px 12px')}${going?'':talk}${u.line(t)}<div ${s(col)}>${mi('Розмови…')}${mi('Налаштування…',m(t)?'⌘,':'')}${mi('Перевірити оновлення…')}${mi('Вийти з Hovirka',m(t)?'⌘Q':'')}</div></div>`;};
// The icon
const tray=(t)=>`<div ${s(`${col}gap:14px;box-sizing:border-box;width:340px;min-height:100%;padding:22px;background:${N.night};color:${N.stext};font:400 14px/20px ${u.STAGE}`)}>${[['Звичайний значок',0],['Поки йде запис',1]].map(([n,k])=>`<div ${s(`${row}gap:16px`)}><span ${s('position:relative;display:block')}>${u.glyph(40,'#ffffff','#ffffff')}${k?`<span ${s(`position:absolute;right:-2px;top:-1px;width:13px;height:13px;border-radius:50%;background:${RED};border:2px solid ${N.night}`)}></span>`:''}</span><span>${n}</span></div>`).join('')}<span ${s(`color:${N.spale};font-size:13px;line-height:18px`)}>Червона крапка видна весь час, поки йде запис: запису, про який забули, не буде.</span></div>`;
const sett=t=>`<div ${s(`${col}gap:8px;box-sizing:border-box;width:600px;min-height:100%;padding:18px 24px 24px;background:${t.page};color:${t.text};font:400 14px/20px ${t.font}`)}>${H(t,'Розмови')}${list(t,[u.explained(t,'Мова розмови','Hovirka визначає її для кожної фрази серед ваших мов.',u.select(t,'Автоматично',190)),u.explained(t,'Нагадувати попередити інших','Перед кожним записом, з готовим повідомленням для чату.',u.sw(t,1,'Нагадувати')),u.explained(t,'Прибирати відлуння','Якщо ви без навушників, мікрофон чує й інших. Hovirka не записує їхні слова двічі.',u.sw(t,1,'Відлуння')),r(t,'<span>Зберігати тексти</span>',u.select(t,'Доки не видалю',190))])}${note(t,'Є ще «30 днів» і «До виходу з Hovirka». Звук не зберігається ніколи.','padding:0 4px')}</div>`;
const B=[];const add=(n,file,title,w,html,x={})=>B.push({r:n,file,title,w,html,plain:html,...x});
add(0,'TalkLive','Спробуйте: «Почати запис» → «Закінчити» → «Підсумок»',900,live(D),{is_interactive:true,js:js(D),plain:win(D,start(D),-1)});
add(0,'TalkMac','Під час розмови (macOS)',900,win(L,rec(L),-1));
// Waiting for the user's word.
const EM={...D,accent:'#b0480c',link:'#d98a5f',me:'#d98a5f'},EL={...T['win-light'],accent:'#b0480c',link:'#b0480c',me:'#b0480c'};
const pair=(t,o)=>`<div ${s(`${col}gap:2px;box-sizing:border-box;padding:14px 18px;background:${t.page};color:${t.text}`)}>${LINES.slice(0,4).map(l=>lineHtml({...t,...o},...l,'Інші')).join('')}</div>`;
const ember=`<div ${s(`display:grid;grid-template-columns:1fr 1fr;gap:16px;align-content:start;box-sizing:border-box;width:900px;min-height:100%;padding:22px;background:${D.page};color:${D.text};font:400 14px/20px ${D.font}`)}>${[['Зараз: «Я» та «Інші» майже однакові',{}],['Пропозиція: «Інші» блакитні',{d:'#8cc8ff',l:'#1f5fa8'}]].map(([h,o])=>`<div ${s(`${col}gap:10px`)}>${H(D,h)}${pair(EM,o.d?{others:o.d}:{})}${pair(EL,o.l?{others:o.l}:{})}</div>`).join('')}</div>`;
add(3,'TalkOther','1. Читаєте іншу розмову, а запис триває: це видно у списку',900,win(D,done(D,0,1),0,0,1));
add(3,'TalkSum','2. Підсумок: крапка перед кожним пунктом',900,win(D,sum(D),0));
add(3,'TalkEmber','3. Тема «Жарина»: колір «Інших»',900,ember);
add(1,'TalkQuiet','Якщо інших не чути, видно одразу, а не після дзвінка',900,win(D,rec(D,0,1),-1));
add(1,'TalkText','Після розмови: текст, імена, виправлення, впорядкування',900,win(D,done(D),0));
add(1,'TalkTidy','Впорядкований текст: перед повтором запитання, щоб не втратити виправлень',900,win(D,done(D,0,2),0));
add(2,'TalkPanel','Панель: почати',340,panel(D,0));
add(2,'TalkPanelRec','Панель: іде запис',340,panel(D,1));
add(2,'TalkPanelMac','Те саме на macOS',320,panel(L,1));
add(2,'TalkIcon','Значок',340,tray(D));
add(2,'TalkSettings','Налаштування → Розмови',600,sett(D));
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
const url=f=>'file:///'+f.replace(/\\/g,'/');
const M=B.map((b,i)=>[i,b.plain,b.w]);VIEWS.forEach(v=>M.push([0,win(D,v(D),-1),900]));
const mf=path.join(__dirname,'talk-m.html');
fs.writeFileSync(mf,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0}</style>${M.map(([,h,w])=>`<div class=m style="width:${w}px">${h}</div>`).join('')}<pre id=o></pre><script>onload=()=>document.fonts.ready.then(()=>{o.textContent='@@'+[...document.querySelectorAll('.m')].map(e=>[Math.ceil(e.getBoundingClientRect().height),e.scrollWidth].join(':')).join(',')+'@@'})</script>`);
const dims=/@@([\d:,]+)@@/.exec(chrome(['--dump-dom',url(mf)]))[1].split(',').map(x=>x.split(':').map(Number));
M.forEach(([i],k)=>{B[i].h=Math.max(B[i].h||0,dims[k][0]);if(dims[k][1]>B[i].w)console.log('WIDE',B[i].file,k,dims[k][1])});
const big=Math.max(...B.filter(b=>b.r!==2).map(b=>b.h));B.forEach(b=>{if(b.r!==2)b.h=big});
const ph=Math.max(...B.filter(b=>b.r===2).map(b=>b.h));B.forEach(b=>{if(b.r===2)b.h=ph});
console.log(B.map(b=>b.file+' '+b.w+'x'+b.h).join(', '));
const cf=path.join(out,'canvas.json'),idx=JSON.parse(fs.readFileSync(cf,'utf8'));
for(const k of Object.keys(idx.boards))if(idx.boards[k].page==='talk')delete idx.boards[k];
idx.order=idx.order.filter(k=>idx.boards[k]);idx.pages=[{id:'talk',name:'1.3: Розмова'},...idx.pages.filter(p=>p.id!=='talk')];idx.launch={view:'canvas',page:'talk'};
const HH=[[3,'Три зміни вигляду, затверджені й додані в програму'],[0,'Розмова: запис, текст, підсумок'],[1,'Що видно в різні моменти'],[2,'Значок, панель і налаштування']];let y=0;
for(const k of Object.keys(idx.notes))if(idx.notes[k].page==='talk')delete idx.notes[k];
HH.forEach(([n,h])=>{const q=B.filter(b=>b.r===n);y+=240;let X=0;for(const b of q){const k=b.file+'.dc.html';idx.boards[k]={x:X,y,w:b.w,h:b.h,title:b.title,page:'talk',...(b.is_interactive?{is_interactive:true}:{})};idx.order.push(k);fs.writeFileSync(path.join(out,k),doc(b));X+=b.w+80}
 idx.notes['talk'+n]={x:0,y:y-230,text:h,kind:'title1',maxW:Math.max(X-80,1000),page:'talk'};y+=Math.max(...q.map(b=>b.h))+120});
fs.writeFileSync(cf,JSON.stringify(idx,null,1));
const shot=(name,items)=>{let X=20;const h=Math.max(...items.map(b=>b.h))+40,f=path.join(__dirname,name+'.html');fs.writeFileSync(f,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0;background:#8a8f98;position:relative}${CSS}</style>${items.map(b=>{const x=X;X+=b.w+20;return `<div style="position:absolute;left:${x}px;top:20px;width:${b.w}px;height:${b.h}px;overflow:hidden;display:grid">${b.plain}</div>`}).join('')}`);
 chrome([`--window-size=${X},${h}`,'--screenshot='+path.join(__dirname,name+'.png'),url(f)])};
const st=v=>({w:900,h:big,plain:win(D,v(D),-1)});
shot('talk0',[B[0],B[1]]);const by=f=>B.find(b=>b.file===f);shot('talk1',[by('TalkQuiet'),by('TalkText')]);shot('talk2',[by('TalkTidy'),st(ask)]);shot('talk4',[by('TalkOther'),by('TalkSum')]);shot('talk5',[by('TalkEmber')]);shot('talk3',B.filter(b=>b.r===2));
