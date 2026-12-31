// The page "1.2: присутність": signs that Hovirka is there. Touches only its own page.
const fs=require('fs'),path=require('path'),{execFileSync}=require('child_process');
const u=require('./ui.js'),P=require('./play.js'),{T,N,s,row,col}=u,F=u.STAGE;
const out=path.join(__dirname,'../canvas/project'),D=T['win-dark'],L=T['mac-light'];
// ---- Sounds: [from Hz, to Hz, starts at s, lasts s, overtone]. The same code makes the WAV files. ----
const SOUNDS={soft:{on:[[523,523,0,.16,.15],[784,784,.07,.24,.1]],off:[[784,784,0,.14,.1],[523,523,.07,.26,.12]],bad:[[330,330,0,.16,.2],[262,262,.12,.3,.2]]},
 wood:{on:[[410,390,0,.07,.5],[620,590,.075,.09,.45]],off:[[620,590,0,.07,.45],[410,390,.075,.1,.5]],bad:[[300,285,0,.08,.6],[300,285,.12,.1,.6]]},
 drop:{on:[[420,980,0,.13,.05]],off:[[980,430,0,.15,.05]],bad:[[420,240,0,.2,.1],[420,240,.17,.22,.1]]}};
const synth=`(notes, sr) => { const len = Math.ceil(sr * (Math.max(...notes.map((n) => n[2] + n[3])) + 0.05)), o = new Float32Array(len);
    for (const [a, b, at, dur, over] of notes) { let ph = 0; const s0 = Math.floor(at * sr), n = Math.floor(dur * sr);
      for (let i = 0; i < n; i++) { const x = i / n; ph += 2 * Math.PI * (a + (b - a) * x) / sr; const env = Math.min(1, i / (sr * 0.006)) * Math.exp(-5 * x) * Math.min(1, (n - i) / (sr * 0.01)); o[s0 + i] += 0.22 * env * (Math.sin(ph) + over * Math.sin(2.76 * ph)); } }
    return o; }`;
const soundJs=`sound(set, kind) {
    try { const A = window.AudioContext || window.webkitAudioContext; this.ac = this.ac || new A(); this.ac.resume();
      const d = (${synth})(${JSON.stringify(SOUNDS)}[set][kind], this.ac.sampleRate), b = this.ac.createBuffer(1, d.length, this.ac.sampleRate); b.getChannelData(0).set(d);
      const q = this.ac.createBufferSource(); q.buffer = b; q.connect(this.ac.destination); q.start(); } catch (e) { this.setState({ mute: true }); }
  }`;
const wv='#5ac8fa',ai='#ff8f45',aiDark='#d4560c';
const shape=`(kind, x, t) => { const a = 2 * Math.PI * x;
      if (kind === 'loop') { const q = 1 + Math.sin(a) ** 2, b = 1 + 0.08 * Math.sin(t / 160); return [15 * b * Math.cos(a) / q, 17 * b * Math.sin(a) * Math.cos(a) / q]; }
      if (kind === 'pen') { const P = [[-9, 10], [-7, 4.5], [4.5, -7], [8.5, -3], [-3, 8.5], [-9, 10]], i = Math.min(4, Math.floor(x * 5)), k = x * 5 - i; return [P[i][0] + (P[i + 1][0] - P[i][0]) * k + 5 * Math.sin(t / 170), P[i][1] + (P[i + 1][1] - P[i][1]) * k + 1.2 * Math.sin(t / 60)]; }
      const r = 13 * (1 + 0.14 * Math.sin(t / 190)), w = 0.35 * Math.sin(t / 420), px = r * Math.cos(a) ** 3, py = r * Math.sin(a) ** 3; return [px * Math.cos(w) - py * Math.sin(w), px * Math.sin(w) + py * Math.cos(w)]; }`;
// ---- The scene ----
const iff=(k,h,d)=>`<sc-if value="{{ ${k} }}" hint-placeholder-val="{{ ${!!d} }}">${h}</sc-if>`;
const logo=`<span ${s('display:flex;align-items:center;justify-content:center;flex:none;width:44px;height:44px;border-radius:10px;background:linear-gradient(160deg,#22366e,#0a1430);border:1px solid rgba(255,255,255,.12);box-sizing:border-box')}><svg aria-hidden="true" width="34" height="34" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round"><path transform="{{ left }}" d="M7.5 5H5v14h2.5" stroke="#fff" stroke-width="1.8"></path><path transform="{{ right }}" d="M16.5 5H19v14h-2.5" stroke="#fff" stroke-width="1.8"></path><path d="{{ inner }}" stroke="${wv}" stroke-width="1.6"></path></svg></span>`;
const btn=(k)=>`<button type="button" onClick="{{ ${k}.go }}" aria-pressed="{{ ${k}.on }}" style="{{ ${k}.look }}">{{ ${k}.name }}</button>`;
const scene=`<div ${s(`${col}width:960px;background:#15181f;font-family:${F}`)}>
<div role="img" aria-label="Стіл Windows, на якому показано, як Говірка дає про себе знати" ${s('position:relative;overflow:hidden;height:540px;background:linear-gradient(135deg,#31445e,#5b6f86)')}>
 <div ${s(`position:absolute;left:170px;top:52px;width:620px;height:250px;border-radius:9px;overflow:hidden;background:#fff;box-shadow:0 14px 40px rgba(0,0,0,.35);color:#1a1a1a`)}><div ${s(`${row}height:34px;padding:0 14px;background:#f0f0f0;font-size:12px;color:#5d5d5d`)}>Повідомлення</div><div ${s('padding:22px 26px;font-size:18px;line-height:28px;min-height:60px')}>{{ typed }}<span class="caret" ${s('display:inline-block;width:2px;height:20px;background:#0067c0;vertical-align:-4px;margin-left:1px')}></span></div></div>
 <div style="{{ glow }}"></div>
 <div style="{{ label }}"><div ${s(`min-height:30px;font-size:21px;line-height:30px;font-weight:500;color:${N.stext}`)}><sc-for list="{{ words }}" as="w" hint-placeholder-count="4"><span class="word" style="{{ w.look }}">{{ w.text }}</span></sc-for></div><div ${s(`${row}justify-content:center;gap:12px;font-size:13px;color:${N.spale}`)}><span style="{{ tags }}">УКР</span><svg width="220" height="30" viewBox="0 0 220 30" fill="none" ${s('display:block;flex:none')}><path d="{{ wave }}" stroke="{{ waveColor }}" stroke-width="{{ thick }}" stroke-linecap="round" stroke-linejoin="round"></path></svg><span style="{{ tags }}">Правий Alt</span></div></div>
 <div role="status" style="{{ card }}">${logo}<span ${s(`${col}gap:2px;min-width:0`)}><span ${s('font-size:15px;line-height:20px;font-weight:600')}>{{ title }}</span><span ${s(`font-size:13px;line-height:18px;color:${N.spale}`)}>{{ note }}</span></span></div>
 <div ${s(`position:absolute;left:0;right:0;bottom:0;height:48px;box-sizing:border-box;${row}justify-content:flex-end;gap:14px;padding:0 16px;background:#1c1c1c;border-top:1px solid #333;color:#fff;font:400 12px/16px ${D.font}`)}><svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round" style="{{ trayLook }}"><path d="M7.5 5H5v14h2.5M16.5 5H19v14h-2.5" stroke="#fff" stroke-width="1.8"></path><path d="{{ tray }}" stroke="{{ trayColor }}" stroke-width="1.7"></path></svg><span>УКР</span><span ${s('text-align:right')}>9:41<br>04.01.2027</span></div>
</div>
<div ${s(`${col}gap:12px;padding:16px 20px 18px;color:${N.stext}`)}>
 <div role="group" aria-label="Що показати" ${s(`${row}gap:8px;flex-wrap:wrap`)}>${['b0','b1','b5','b6','b2','b3','b4'].map(btn).join('')}</div>
 <div role="group" aria-label="Значок ШІ" ${s(`${row}gap:8px;flex-wrap:wrap`)}><span ${s(`font-size:13px;color:${N.spale};padding-right:4px`)}>Значок ШІ:</span>${['a0','a1','a2'].map(btn).join('')}</div>
 <div role="group" aria-label="Звуки" ${s(`${row}gap:8px;flex-wrap:wrap`)}><span ${s(`font-size:13px;color:${N.spale};padding-right:4px`)}>Звуки:</span>${['s0','s1','s2','s3'].map(btn).join('')}<span ${s(`font-size:13px;color:${N.spale};padding-left:8px`)}>{{ hint }}</span></div>
</div></div>`;
const pill=`const pill = (on) => ({ boxSizing: 'border-box', height: 34, padding: '0 14px', borderRadius: 17, cursor: 'pointer', whiteSpace: 'nowrap', font: "600 13px ${F.replace(/"/g,"'")}", color: on ? '${N.night}' : '${N.stext}', background: on ? '${wv}' : '${N.schip}', border: '1px solid ' + (on ? '${wv}' : '${N.sline}') });`;
const GREET=[['Говірка з вами','Утримуйте правий Alt і говоріть'],['Доброго ранку','Утримуйте правий Alt і говоріть'],['Знову разом','Утримуйте правий Alt і говоріть'],['З Новим роком!','Говірка з вами й цього року']];
const js=`class Component extends DCLogic {
  constructor(p) { super(p); this.state = { scene: 'start', t: 0, greet: 0, set: 'drop', shape: 'spark', mute: false }; }
  componentDidMount() { if (!(window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches)) this.play('start', 0); else this.setState({ t: 1500 }); }
  componentWillUnmount() { clearInterval(this.timer); if (this.ac) this.ac.close(); }
  ${soundJs}
  play(scene, greet) {
    clearInterval(this.timer);
    const at = performance.now(), talk = scene === 'say' || scene === 'first' || scene === 'ai' || scene === 'bad', end = scene === 'ai' ? 5000 : 2550, played = {};
    this.setState({ scene, t: 0, greet: greet === undefined ? this.state.greet : greet });
    this.timer = setInterval(() => {
      const t = performance.now() - at;
      if (talk && this.state.set) for (const [k, when] of [['on', 0], ['off', end]]) if (t >= when && !played[k]) { played[k] = 1; this.sound(this.state.set, k === 'off' && scene === 'bad' ? 'bad' : k); }
      if (t > 9000) clearInterval(this.timer);
      this.setState({ t });
    }, 33);
  }
  renderVals() {
    const S = this.state, t = S.t, isAi = S.scene === 'ai', isBad = S.scene === 'bad', talk = S.scene === 'say' || S.scene === 'first' || isAi || isBad;
    const ease = (x) => { x = Math.max(0, Math.min(1, x)); return 1 - Math.pow(1 - x, 3); }, UP = 2300, TYPED = isAi ? 5000 : 2550, form = ${shape};
    // The words on screen
    const say = isBad ? [] : (isAi ? 'Звіт запізниться. Говірка, зроби дружнішим.' : 'Побачимося в офісі близько полудня.').split(' '), result = isAi ? 'Невелике попередження: звіт буде трохи пізніше. Дякую за терпіння!' : say.join(' '), talking = talk && t < UP, thinking = talk && t >= UP && t < TYPED, done = talk && t >= TYPED;
    const n = talk ? Math.min(say.length, Math.floor(Math.max(0, t - 250) / 330)) : 0;
    const shown = !talk ? 0 : t < TYPED + (isBad ? 2400 : 950) ? ease(t / 260) : 1 - ease((t - TYPED - (isBad ? 2400 : 950)) / 350);
    const check = isBad ? 0 : ease((t - TYPED) / 380), work = isAi && t >= UP ? ease((t - UP) / 420) : 0, loud = isBad ? (done ? 0 : 0.03) : talking ? 0.25 + 0.75 * Math.min(1, t / 300) : thinking ? 0.3 : 0.12;
    const line = (w, h, x0, amp, k0, k1) => { let d = ''; for (let k = 0; k <= 60; k++) { const x = k / 60, e = Math.pow(Math.sin(Math.PI * x), 1.6);
      let px = x * w, py = h / 2 - e * amp * (0.75 * Math.sin(x * 21 - t / 90) + 0.25 * Math.sin(x * 9 + t / 140));
      if (k1) { const c = form(S.shape, x, t); px += (w / 2 + c[0] - px) * k1; py += (h / 2 + c[1] - py) * k1; }
      if (k0) { const c = x < 0.36 ? [-10 + x / 0.36 * 7, x / 0.36 * 7] : [-3 + (x - 0.36) / 0.64 * 14, 7 - (x - 0.36) / 0.64 * 15]; px += (w / 2 + c[0] - px) * k0; py += (h / 2 + c[1] - py) * k0; }
      d += (k ? 'L' : 'M') + (x0 + px).toFixed(1) + ' ' + py.toFixed(1); } return d; };
    const icon = (amp) => { let d = ''; for (let k = 0; k <= 24; k++) { const x = k / 24; d += (k ? 'L' : 'M') + (8 + x * 8).toFixed(2) + ' ' + (12 - amp * Math.sin(x * 12.6 - (amp > 1.4 ? t / 110 : 0))).toFixed(2); } return d; };
    const full = isBad ? '' : result, before = S.scene === 'learn' ? 'Залий зміни на GitHub.' : S.scene === 'mile' ? 'Дякую, до зустрічі!' : '';
    const typed = !talk ? before : done ? full.slice(0, Math.round(full.length * Math.min(1, (t - TYPED) / 300))) : '';
    // The card by the icon
    const CARD = { start: ${JSON.stringify(GREET)}[S.greet], first: ['Вийшло!', 'Працює в будь-якій програмі'], mile: ['Уже 1000 слів', 'Це приблизно 25 хвилин друку'], learn: ['Запам’ятала: GitHub', 'Тепер писатиму саме так'] };
    const c0 = S.scene === 'first' ? 3900 : 0, ct = S.scene === 'say' || isAi || isBad ? -1 : t - c0, inn = ct < 0 ? 0 : ct < 3600 ? ease(ct / 320) : 1 - ease((ct - 3600) / 400), open = ease((ct - 200) / 420), run = ease((ct - 520) / 700);
    const tick = S.scene === 'first' ? ease((ct - 600) / 450) : 0;
    let inner = ''; for (let k = 0; k <= 30; k++) { const x = k / 30 * run, y0 = 12 - 1.5 * Math.sin(x * 12.6 - Math.min(ct, 2600) / 160), c = x < 0.36 ? [8.4 + x / 0.36 * 2.6, 12.2 + x / 0.36 * 2.4] : [11 + (x - 0.36) / 0.64 * 4.8, 14.6 - (x - 0.36) / 0.64 * 5.4], x0 = 8 + x * 8; inner += (k ? 'L' : 'M') + (x0 + (c[0] - x0) * tick).toFixed(2) + ' ' + (y0 + (c[1] - y0) * tick).toFixed(2); }
    ${pill}
    const b = (name, scene, go) => ({ name, on: S.scene === scene, look: pill(S.scene === scene), go: go || (() => this.play(scene)) });
    const snd = (name, set) => ({ name, on: S.set === set, look: pill(S.set === set), go: () => { this.setState({ set }); if (set) { this.sound(set, 'on'); setTimeout(() => this.sound(set, 'off'), 700); } } });
    return { typed, wave: line(220, 30, 0, 12 * loud, done && !isBad ? check : 0, work), waveColor: isBad && done ? '#ff6b6b' : isAi && t >= UP && !done ? '${ai}' : '${wv}', thick: 1.8 + check * (done ? 1 : 0), inner, left: 'translate(' + (5 * (1 - open)).toFixed(2) + ' 0)', right: 'translate(' + (-5 * (1 - open)).toFixed(2) + ' 0)',
      words: isBad && done ? [{ text: 'Мови не чутно', look: { display: 'inline-block', color: '#ff8f8f' } }] : done ? [] : isAi && t >= UP ? [{ text: 'Переписую з Claude…', look: { display: 'inline-block' } }] : say.slice(0, n).map((text, k) => ({ text, look: { display: 'inline-block', margin: '0 .14em', color: isAi && k > 1 ? '${wv}' : k === n - 1 && talking ? '${N.spale}' : '${N.stext}' } })),
      tags: { width: 80, opacity: done ? (isAi ? 0 : 1 - check) : 1 - work, textAlign: 'center' },
      label: { position: 'absolute', left: 0, right: 0, bottom: 74, textAlign: 'center', opacity: shown, transform: 'translateY(' + (16 * (1 - Math.min(1, shown))).toFixed(1) + 'px)' },
      glow: { position: 'absolute', left: 130, right: 130, bottom: 48, height: 170, opacity: shown, background: 'radial-gradient(ellipse 50% 100% at 50% 100%, rgba(10,22,48,.96) 0%, rgba(10,22,48,.94) 50%, rgba(10,22,48,0) 100%)' },
      title: (CARD[S.scene] || CARD.start)[0], note: (CARD[S.scene] || CARD.start)[1],
      card: { position: 'absolute', right: 14, bottom: 62, display: 'flex', alignItems: 'center', gap: 14, boxSizing: 'border-box', width: 330, padding: '14px 18px 14px 14px', borderRadius: 12, background: '${N.night}', border: '1px solid ${N.sline}', boxShadow: '0 8px 24px rgba(0,0,0,.35)', color: '${N.stext}', opacity: inn, transform: 'translateY(' + (ct < 3600 ? 16 * (1 - inn) : 0).toFixed(1) + 'px)' },
      tray: thinking && isAi ? Array.from({ length: 61 }, (_, k) => { const c = form(S.shape, k / 60, t); return (k ? 'L' : 'M') + (12 + c[0] * 0.3).toFixed(2) + ' ' + (12 + c[1] * 0.36).toFixed(2); }).join('') : icon(talking ? 3.4 : 1.3), trayColor: talking ? '${wv}' : thinking && isAi ? '${ai}' : '#ffffff', trayLook: { display: 'block', flex: 'none', opacity: thinking && !isAi ? 0.65 + 0.35 * Math.cos(t / 70) : 1 },
      b0: b('Запуск: ' + ${JSON.stringify(GREET.map(g=>g[0]))}[S.scene === 'start' ? S.greet : 0], 'start', () => this.play('start', S.scene === 'start' ? (S.greet + 1) % 4 : 0)), b1: b('Диктування', 'say'), b5: b('Переписування з ШІ', 'ai'), ...Object.fromEntries([['a0', 'Іскра', 'spark'], ['a1', 'Перо', 'pen'], ['a2', 'Петля', 'loop']].map(([k, name, id]) => [k, { name, on: S.shape === id, look: pill(S.shape === id), go: () => { this.setState({ shape: id }); this.play('ai'); } }])), b6: b('Помилка', 'bad'), b2: b('Перше диктування', 'first'), b3: b('Віха', 'mile'), b4: b('Запам’ятала', 'learn'),
      s0: snd('Вимкнено', ''), s1: snd('Краплі', 'drop'), s2: snd('М’які', 'soft'), s3: snd('Дерево', 'wood'),
      hint: S.mute ? 'Тут звук не працює: послухайте файл.' : S.set ? 'Тепер натисніть «Диктування».' : 'Виберіть, щоб послухати.' };
  }
}`;
// ---- The icon, close up ----
const ICONS=[['Чекає','idle'],['Слухає','hear'],['Думає','think'],['ШІ: іскра','spark'],['ШІ: перо','pen'],['ШІ: петля','loop'],['На паузі','off']];
const big=(px,k,c)=>`<svg aria-hidden="true" width="${px}" height="${px}" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round" style="{{ ${k}.look }}"><path d="M7.5 5H5v14h2.5M16.5 5H19v14h-2.5" stroke="${c}" stroke-width="1.7"></path><path d="{{ ${k}.d }}" stroke="${k==='hear'?(c==='#fff'?wv:'#0067c0'):['spark','pen','loop'].includes(k)?(c==='#fff'?ai:aiDark):c}" stroke-width="1.6"></path>${k==='off'?`<path d="M4 20L20 4" stroke="${c}" stroke-width="1.7"></path>`:''}</svg>`;
const strip=(bg,c,t,where)=>`<div ${s(`${col}gap:14px;padding:22px 24px;background:${bg};color:${c};font-family:${F}`)}><span ${s('font-size:13px;opacity:.8')}>${where}</span><div ${s('display:grid;grid-template-columns:repeat(7,1fr)')}>${ICONS.map(([n,k])=>`<div ${s(`${col}align-items:center;gap:12px`)}>${big(72,k,c)}<div ${s('height:20px')}>${big(18,k,c)}</div><span ${s('font-size:14px;font-weight:600')}>${n}</span></div>`).join('')}</div></div>`;
const icons=`<div>${strip('#1c1c1c','#fff',D,'Windows, темна панель завдань')}${strip('#e9edf3','#1a1a1a',L,'macOS, рядок меню')}</div>`;
const iconJs=`class Component extends DCLogic {
  constructor(p) { super(p); this.state = { t: 0 }; }
  componentDidMount() { if (window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches) return; const at = performance.now(); this.timer = setInterval(() => this.setState({ t: performance.now() - at }), 50); }
  componentWillUnmount() { clearInterval(this.timer); }
  renderVals() {
    const t = this.state.t, d = (amp, v) => { let o = ''; for (let k = 0; k <= 24; k++) { const x = k / 24; o += (k ? 'L' : 'M') + (8 + x * 8).toFixed(2) + ' ' + (12 - amp * Math.sin(x * 12.6 - v * t / 110)).toFixed(2); } return o; }, look = (o) => ({ display: 'block', opacity: o });
    const form = ${shape}, sh = (kind) => ({ d: Array.from({ length: 61 }, (_, k) => { const c = form(kind, k / 60, t); return (k ? 'L' : 'M') + (12 + c[0] * 0.3).toFixed(2) + ' ' + (12 + c[1] * 0.36).toFixed(2); }).join(''), look: look(1) });
    return { spark: sh('spark'), pen: sh('pen'), loop: sh('loop'), idle: { d: d(1.3, 0), look: look(1) }, hear: { d: d(2.4 + 1.2 * Math.sin(t / 260), 1), look: look(1) }, think: { d: d(1.3, 0), look: look(0.65 + 0.35 * Math.cos(t / 260)) }, off: { d: d(1.3, 0), look: look(0.6) } };
  }
}`;
// ---- Switches ----
const seg=(t,names,on)=>`<div role="group" ${s(`${row}gap:2px;padding:2px;border:1px solid ${t.line};border-radius:${t.rb+1}px;background:${t.control};flex:none`)}>${names.map((n,i)=>`<button type="button" aria-pressed="${i===on}" ${s(`height:${t.os==='mac'?22:26}px;padding:0 11px;border:0;border-radius:${t.rb-1}px;white-space:nowrap;font:${i===on?600:400} 13px ${t.font};background:${i===on?t.accent:'none'};color:${i===on?'#ffffff':t.text}`)}>${n}</button>`).join('')}</div>`;
const set=t=>u.section(t,`${u.heading(t,'Присутність')}${u.list(t,[u.r44(t,'<span>Вітатися під час запуску</span>',u.sw(t,1,'Вітатися')),u.r44(t,'<span>Рухомий значок</span>',u.sw(t,1,'Рухомий значок')),u.r44(t,'<span>Звуки диктування</span>',seg(t,['Вимкнено','Краплі','М’які','Дерево'],1)),u.explained(t,'Віхи','Зрідка: скільки слів ви надиктували. Рахується лише кількість, і тільки на цьому комп’ютері.',u.sw(t,1,'Віхи'))])}${u.note(t,'Якщо в системі вимкнено анімації, Hovirka теж не рухається.','padding:0 4px')}`,600);
const S0={scene:'start',t:1500,greet:0,set:'drop',shape:'spark',mute:false},St=o=>P.still(scene,js,{id:'x',...S0,...o});
const B=[{r:0,file:'PresPlay',title:'Прототип: натискайте кнопки внизу',w:960,html:scene,js,is_interactive:true,plain:St({})},
 {r:1,file:'PresIcon',title:'Значок показує, що відбувається (рухається)',w:860,html:icons,js:iconJs,plain:P.still(icons,iconJs,{id:'x',t:400})},
 {r:1,file:'PresSwitches',title:'Усе можна вимкнути (Windows)',w:600,html:set(D),plain:set(D)},
 {r:1,file:'PresSwitchesMac',title:'Те саме на macOS',w:600,html:set(L),plain:set(L)}];
const fonts='family=Inter:wght@400;500;600;700',CSS='@keyframes word{from{opacity:0;transform:translateY(6px)}}@keyframes blink{50%{opacity:0}}.word{animation:word .22s ease-out both}.caret{animation:blink 1.1s steps(1) infinite}button{cursor:pointer}button:focus-visible{outline:2px solid #5ac8fa;outline-offset:2px}@media (prefers-reduced-motion:reduce){.word,.caret{animation:none}}';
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
const chrome=a=>execFileSync('C:/Program Files/Google/Chrome/Application/chrome.exe',['--headless=new','--disable-gpu','--hide-scrollbars','--user-data-dir='+path.join(__dirname,'../chrome-profile'),'--virtual-time-budget=4000',...a],{timeout:45000,encoding:'utf8',maxBuffer:1e8,stdio:['ignore','pipe','ignore']});
const mf=path.join(__dirname,'pres-measure.html');
fs.writeFileSync(mf,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0}</style>${B.map(b=>`<div class=m style="width:${b.w}px">${b.plain}</div>`).join('')}<pre id=o></pre><script>onload=()=>document.fonts.ready.then(()=>{o.textContent='@@'+[...document.querySelectorAll('.m')].map(e=>[Math.ceil(e.getBoundingClientRect().height),e.scrollWidth].join(':')).join(',')+'@@'})</script>`);
/@@([\d:,]+)@@/.exec(chrome(['--dump-dom','file:///'+mf.replace(/\\/g,'/')]))[1].split(',').forEach((x,i)=>{const [h,w]=x.split(':').map(Number);B[i].h=h;if(w>B[i].w)console.log('WIDE',B[i].file,w)});
console.log(B.map(b=>b.file+' '+b.h).join(', '));
const cf=path.join(out,'canvas.json'),idx=JSON.parse(fs.readFileSync(cf,'utf8'));
for(const k of Object.keys(idx.boards))if(idx.boards[k].page==='pres')delete idx.boards[k];
idx.order=idx.order.filter(k=>idx.boards[k]);idx.pages=[{id:'pres',name:'1.2: присутність'},...idx.pages.filter(p=>p.id!=='pres')];idx.launch={view:'canvas',page:'pres'};
let y=0;['Говірка поруч: спробуйте','Значок і перемикачі'].forEach((h,n)=>{const q=B.filter(b=>b.r===n);y+=240;let X=0;for(const b of q){const k=b.file+'.dc.html';idx.boards[k]={x:X,y,w:b.w,h:b.h,title:b.title,page:'pres',...(b.is_interactive?{is_interactive:true}:{})};X+=b.w+80;idx.order.push(k);fs.writeFileSync(path.join(out,k),doc(b))}
 idx.notes['pres'+n]={x:0,y:y-230,text:h,kind:'title1',maxW:Math.max(X-80,1000),page:'pres'};y+=Math.max(...q.map(b=>b.h))+120});
fs.writeFileSync(cf,JSON.stringify(idx,null,1));
// Pictures: the moments, and the small boards
const pic=(name,items,cols)=>{const w=Math.max(...items.map(b=>b.w)),h=Math.max(...items.map(b=>b.h)),f=path.join(__dirname,name+'.html');fs.writeFileSync(f,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0;background:#8a8f98;display:grid;grid-template-columns:repeat(${cols},${w}px);gap:16px;padding:16px}${CSS}*{animation:none!important}</style>${items.map(b=>`<div style="width:${b.w}px;height:${b.h}px;overflow:hidden;display:grid">${b.plain}</div>`).join('')}`);
 chrome([`--window-size=${cols*(w+16)+16},${Math.ceil(items.length/cols)*(h+16)+16}`,'--screenshot='+path.join(__dirname,name+'.png'),'file:///'+f.replace(/\\/g,'/')])};
const mo=o=>({w:960,h:B[0].h,plain:St(o)});
pic('pres0',[mo({t:420}),mo({t:1700}),mo({scene:'say',t:1500}),mo({scene:'say',t:2720}),mo({scene:'say',t:3300}),mo({scene:'ai',t:2000}),mo({scene:'ai',t:3600}),mo({scene:'ai',t:3600,shape:'pen'}),mo({scene:'ai',t:3650,shape:'loop'}),mo({scene:'ai',t:5700}),mo({scene:'bad',t:3400}),mo({scene:'first',t:5600})],3);
pic('pres1',B.slice(1),3);
// Sounds as one WAV: each set twice, on ... off
const sr=48000,mk=eval(synth),parts=[];for(const k of ['soft','wood','drop'])for(const [q,gap] of [['on',.9],['off',.9],['bad',1.5]]){parts.push(mk(SOUNDS[k][q],sr),new Float32Array(Math.floor(gap*sr)))}
const all=Buffer.concat(parts.map(p=>{const b=Buffer.alloc(p.length*2);p.forEach((v,i)=>b.writeInt16LE(Math.max(-1,Math.min(1,v*1.6))*32767|0,i*2));return b}));const hd=Buffer.alloc(44);hd.write('RIFF');hd.writeUInt32LE(36+all.length,4);hd.write('WAVEfmt ',8);hd.writeUInt32LE(16,16);hd.writeUInt16LE(1,20);hd.writeUInt16LE(1,22);hd.writeUInt32LE(sr,24);hd.writeUInt32LE(sr*2,28);hd.writeUInt16LE(2,32);hd.writeUInt16LE(16,34);hd.write('data',36);hd.writeUInt32LE(all.length,40);
fs.writeFileSync(path.join(__dirname,'hovirka-sounds.wav'),Buffer.concat([hd,all]));console.log('peak',Math.max(...parts.map(p=>p.reduce((a,b)=>Math.max(a,Math.abs(b)),0))).toFixed(2));
