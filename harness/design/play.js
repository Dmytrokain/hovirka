// The stage that plays a feature by itself and lets the user try it: one template and one script for the tour and the news.
const u=require('./ui.js'),{s,row,col,N,STAGE}=u;
const spoken=`font-family:${STAGE};font-weight:500;`;
const html=(key,h=300)=>`<div role="group" aria-label="{{ about }}" ${s(`${col}align-items:center;justify-content:space-between;box-sizing:border-box;width:100%;height:${h}px;background:${N.night};padding:22px 24px 20px;flex:none`)}>
<div aria-hidden="true" ${s(`box-sizing:border-box;width:360px;min-height:68px;border-radius:9px;background:${N.stext};color:#1a1a1a;padding:12px 14px;font:400 15px/22px ${STAGE};white-space:pre-line`)}>{{ typed }}<span class="caret" ${s('display:inline-block;width:2px;height:18px;background:#0067c0;vertical-align:-3px;margin-left:1px')}></span></div>
<div aria-hidden="true" ${s(`${col}align-items:center;gap:6px;${spoken}color:${N.stext}`)}><div ${s('min-height:26px;font-size:19px;line-height:26px;text-align:center')}><sc-for list="{{ words }}" as="w" hint-placeholder-count="4"><span class="word" style="{{ w.look }}">{{ w.text }}</span></sc-for></div><div ${s(`${row}gap:12px;font-size:13px;color:${N.spale}`)}><span>{{ lang }}</span><svg width="200" height="24" viewBox="0 0 200 24" fill="none" ${s('display:block;flex:none')}><defs><linearGradient id="pw" x1="0" x2="1" y1="0" y2="0"><stop offset="0" stop-color="${N.wave}" stop-opacity="0"></stop><stop offset=".2" stop-color="${N.wave}"></stop><stop offset=".8" stop-color="${N.wave}"></stop><stop offset="1" stop-color="${N.wave}" stop-opacity="0"></stop></linearGradient></defs><path d="{{ wave }}" stroke="url(#pw)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"></path></svg><span style="{{ keyLook }}">${key}</span></div></div>
<div ${s(`${row}justify-content:center;gap:8px;height:44px`)}><sc-if value="{{ byKey }}" hint-placeholder-val="{{ true }}"><button type="button" class="press" onPointerDown="{{ press }}" onPointerUp="{{ release }}" onPointerLeave="{{ release }}" onKeyDown="{{ keyPress }}" onKeyUp="{{ keyRelease }}" style="{{ bigKey }}">${key}</button><span ${s(`font:500 13px/18px ${STAGE};color:${N.spale};width:190px;padding-left:8px`)}>{{ hint }}</span></sc-if><sc-if value="{{ byChip }}" hint-placeholder-val="{{ false }}"><sc-for list="{{ chips }}" as="c" hint-placeholder-count="3"><button type="button" class="press" aria-pressed="{{ c.on }}" onClick="{{ c.play }}" style="{{ c.look }}">{{ c.label }}</button></sc-for></sc-if></div>
</div>`;
// A demo: what is said (c: a command, u: not typed), what is typed, and what was there before.
const js=(startState)=>`class Component extends DCLogic {
  constructor(p) {
    super(p);
    this.state = Object.assign({ i: 0, free: null, cmd: null, um: null, who: 0, name: '', say: '', type: '', id: null, at: 0, t: 0, down: null, up: null, lit: false, auto: true, seen: 0, tap: 0 }, ${JSON.stringify(startState)});
    this.still = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  }
  componentDidMount() {
    this.real = (e) => { if (e.code !== '${'$'}{REAL}' || e.repeat || !this.groups()[this.state.i].key) return; e.type === 'keydown' ? this.press() : this.release(); };
    window.addEventListener('keydown', this.real); window.addEventListener('keyup', this.real);
    this.play(this.groups()[this.state.i].ids[0], true);
  }
  componentWillUnmount() { clearInterval(this.timer); window.removeEventListener('keydown', this.real); window.removeEventListener('keyup', this.real); }
  groups() { return GROUPS; }
  called() { return this.state.name.trim() || 'Hovirka'; }
  demo(id) {
    const S = this.state, ai = 'Rewriting ' + ['with Claude', 'with GPT', 'on your server'][S.who] + '…', cmd = S.cmd !== false, um = S.um !== false;
    const ask = (said, req, out, lang) => ({ say: [...said.split(' '), ...(lang && this.called() === 'Hovirka' ? 'Говірка' : this.called()).concat(',').split(' ').map((w) => [w, 'c']), ...req.split(' ').map((w) => [w, 'c'])], out, work: ai, lang });
    const D = {
      hold: { say: 'See you at the office around noon.'.split(' '), key: 1 },
      free: { say: 'No need to hold anything while I talk.'.split(' '), key: 2 },
      line: { say: ['Hi', 'Olena,', ...(cmd ? [['new', 'c'], ['line', 'c']] : ['new', 'line,']), 'the', 'report', 'is', 'ready.'], out: cmd ? 'Hi Olena,\\nThe report is ready.' : 'Hi Olena, new line, the report is ready.' },
      um: { say: [um ? ['Um,', 'u'] : 'Um,', 'the', 'report', 'is', um ? ['uh,', 'u'] : 'uh,', 'ready.'], out: um ? 'The report is ready.' : 'Um, the report is uh, ready.' },
      undo: { say: cmd ? [['Undo', 'c'], ['that', 'c']] : ['Undo', 'that.'], before: 'See you at the office at six.', out: cmd ? '' : 'See you at the office at six. Undo that.', back: cmd },
      github: { say: ['Код', 'лежить', 'на', 'гітхаб.'], out: 'Код лежить на GitHub.', lang: 'UK' },
      sign: { say: ['See', 'you', 'soon,', 'my', 'signature'], out: 'See you soon,\\nBest regards, Olena' },
      mine: { say: (S.say.trim() || 'my address').split(/\\s+/), out: S.type.trim() || '12 Garden Street, Kyiv' },
      kind: ask('The report will be late.', 'make it friendlier', 'Just a heads-up: the report will take a little longer!'),
      short: ask('I just wanted to let you know we moved to Friday.', 'make it shorter', 'We moved to Friday.'),
      english: ask('Зустріч перенесли на п’ятницю.', 'зроби англійською', 'The meeting has moved to Friday.', 'UK'),
    };
    return D[id];
  }
  play(id, auto) {
    const d = this.demo(id), n = d.say.length, down = d.key === 2 ? 900 : 500;
    this.setState({ id, auto: !!auto, at: performance.now(), t: this.still ? 1e6 : 0, down, up: down + n * 240 + 450, lit: false, tap: 0, seen: auto ? this.state.seen : 9 });
    this.run();
  }
  run() { clearInterval(this.timer); if (!this.still) this.timer = setInterval(() => this.tick(), 40); }
  tick() {
    const S = this.state, t = performance.now() - S.at, g = this.groups()[S.i];
    if (S.tap === 1 && t - S.tapped > 700) return this.setState({ t, tap: 0 });
    if (S.up !== null && t > this.end() + 2600) {
      const k = g.ids.indexOf(S.id), rounds = g.key ? 3 : g.ids.length;
      if (S.auto && S.seen + 1 < rounds) { this.setState({ seen: S.seen + 1 }); return this.play(g.ids[(k + 1) % g.ids.length], true); }
      clearInterval(this.timer);
    }
    this.setState({ t });
  }
  end() { const d = this.demo(this.state.id); return this.state.up + (d.work ? 1500 : 150) + 450; }
  // The user's own press, on the key drawn here or on the real one.
  press() {
    const S = this.state, g = this.groups()[S.i], t = performance.now();
    if (!g.key || S.lit) return;
    const own = { auto: false, seen: 9, lit: true };
    if (S.id === 'hold') this.setState({ ...own, at: t, t: 0, down: 0, up: null });
    else if (S.tap === 2) this.setState({ ...own, up: t - S.at, tap: 0 });
    else if (S.tap === 1) this.setState({ ...own, down: t - S.at, up: null, tap: 2 });
    else this.setState({ ...own, at: t, t: 0, tapped: 0, down: null, up: null, tap: 1 });
    this.run();
  }
  release() {
    const S = this.state;
    if (!S.lit) return;
    this.setState(S.id === 'hold' && S.up === null ? { lit: false, up: performance.now() - S.at } : { lit: false });
  }
  stage() {
    const S = this.state, g = this.groups()[S.i], id = S.id || g.ids[0], d = this.demo(id), t = S.t, talking = S.down !== null && t >= S.down && (S.up === null || t < S.up);
    const said = S.down === null ? 0 : Math.max(0, Math.min(d.say.length, Math.floor((Math.min(t, S.up === null ? t : S.up) - S.down) / 240)));
    const after = S.up === null ? -1 : t - S.up, wait = d.work ? 1500 : 150, working = d.work && after >= 0 && after < wait;
    const full = d.out !== undefined ? d.out : d.say.slice(0, said).join(' '), part = Math.max(0, Math.min(1, (after - wait) / 450)), had = d.before || '';
    const typed = after < wait ? had : d.back ? had.slice(0, Math.round(had.length * (1 - part))) : full.slice(0, Math.max(had.length, Math.round(full.length * part)));
    const words = working ? [{ text: d.work, look: { display: 'inline-block' } }] : after >= 0 ? [] : d.say.slice(0, said).map((w, k) => { const c = Array.isArray(w) ? w[1] : '', last = k === said - 1 && said < d.say.length;
      return { text: Array.isArray(w) ? w[0] : w, look: { display: 'inline-block', margin: '0 .14em', color: c === 'c' ? '${N.wave}' : c === 'u' || last ? '${N.spale}' : '${N.stext}', opacity: c === 'c' && last ? 0.75 : 1, textDecoration: c === 'u' ? 'line-through' : 'none' } }; });
    const tapped = S.auto && d.key === 2 && ((t > 250 && t < 380) || (t > 560 && t < 690) || (after >= 0 && after < 180));
    const lit = S.lit || (S.auto && d.key === 1 && talking) || tapped, loud = talking && said < d.say.length ? 1 : working ? 0.45 : talking ? 0.2 : 0.06;
    let wave = ''; for (let k = 0; k <= 60; k++) { const x = k / 60, e = Math.pow(Math.sin(Math.PI * x), 1.6); wave += (k ? 'L' : 'M') + (x * 200).toFixed(1) + ' ' + (12 - e * loud * 10 * (0.75 * Math.sin(x * 21 - t / 90) + 0.25 * Math.sin(x * 9 + t / 140))).toFixed(1); }
    const box = { boxSizing: 'border-box', flex: 'none', whiteSpace: 'nowrap', fontFamily: '${STAGE}', fontWeight: 600, touchAction: 'none', userSelect: 'none' };
    return { typed, words, wave, lang: d.lang || 'EN', byKey: !!g.key, byChip: !g.key, about: g.about,
      keyLook: { color: talking ? '${N.wave}' : '${N.spale}' },
      bigKey: { ...box, height: 44, minWidth: 120, padding: '0 16px', borderRadius: 9, fontSize: 15, color: lit ? '${N.night}' : '${N.stext}', background: lit ? '${N.wave}' : '${N.schip}', border: '1px solid ' + (lit ? '${N.wave}' : '${N.sline}'), borderBottomWidth: lit ? 1 : 3, transform: lit ? 'translateY(2px)' : 'none' },
      hint: id === 'hold' ? (S.lit ? 'Let go to type it' : 'Press and hold it to try') : S.tap === 2 ? 'Hands off! Press once to finish' : S.tap === 1 ? 'Once more, quickly' : 'Tap it twice to try',
      press: () => this.press(), release: () => this.release(),
      keyPress: (e) => { if ((e.key === ' ' || e.key === 'Enter') && !e.repeat) { e.preventDefault(); this.press(); } }, keyRelease: (e) => { if (e.key === ' ' || e.key === 'Enter') this.release(); },
      chips: g.ids.map((k, n) => ({ label: g.labels ? g.labels[n] : k, on: k === id, play: () => this.play(k), look: { ...box, height: 32, padding: '0 13px', borderRadius: 16, fontSize: 13, color: k === id ? '${N.night}' : '${N.stext}', background: k === id ? '${N.wave}' : '${N.schip}', border: '1px solid ' + (k === id ? '${N.wave}' : '${N.sline}') } })) };
  }
RENDER
}`;
const build=(t,groups,render,start={})=>js(start).replace('${REAL}',t.os==='mac'?'AltRight':'ControlRight').replace('GROUPS',()=>JSON.stringify(groups)).replace('RENDER',()=>render);
const TOUR=[
 {ids:['hold'],key:1,about:'Hold the key while speaking, and the words are typed when you let go'},
 {ids:['free'],key:1,about:'Two taps start dictation, one press finishes it'},
 {ids:['line','um','undo'],labels:['New line','Um','Undo that'],about:'What spoken commands do'},
 {ids:['github','sign','mine'],labels:['A name','A snippet','Yours'],about:'Your words and snippets'},
 {ids:['kind','short','english'],labels:['Friendlier','Shorter','In English'],about:'Ending with a request has the text rewritten'}];
const NEWS=[{ids:['kind','free','line','undo','sign'],labels:['Rewrite','Hands-free','New line','Undo','Snippet'],about:'What is new, played'}];
const CSS=`
@keyframes word{from{opacity:0;transform:translateY(6px)}}
@keyframes step{from{opacity:0;transform:translateX(14px)}}
@keyframes blink{50%{opacity:0}}
.word{animation:word .22s ease-out both}
.step{animation:step .28s ease-out both}
.caret{animation:blink 1.1s steps(1) infinite}
.press{cursor:pointer;transition:background .12s,transform .12s,color .12s}
.press:hover{filter:brightness(1.15)}
button:focus-visible,input:focus-visible{outline:2px solid #5ac8fa;outline-offset:2px}
@media (prefers-reduced-motion:reduce){.word,.step,.caret{animation:none}.press{transition:none}}`;
// The same template and script, drawn once at a moment: for the boards that stand still, and for measuring.
const still=(tpl,code,state)=>{ const C=new Function('DCLogic','window','performance',code+';return Component')(class{constructor(p){this.props=p}setState(o){Object.assign(this.state,o)}},{},{now:()=>0});
  const c=new C({}); Object.assign(c.state,state); if(!state.id&&c.groups){const g=c.groups()[c.state.i];c.state.id=g.ids[0]} 
  const css=(o)=>Object.entries(o).map(([k,v])=>k.replace(/[A-Z]/g,x=>'-'+x.toLowerCase())+':'+(typeof v==='number'&&!/opacity|weight|flex/i.test(k)?v+'px':v)).join(';').replace(/"/g,"'");
  const get=(sc,p)=>p==='true'?true:p==='false'?false:p.split('.').reduce((o,k)=>o==null?o:o[k],sc);
  const esc=(x)=>String(x??'').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/"/g,'&quot;');
  const walk=(h,sc)=>{ // Loops need their own scope, so fill while walking.
    let out='',m; while((m=/<sc-(if|for)([^>]*)>/.exec(h))){ out+=put(h.slice(0,m.index),sc); const re=new RegExp(`<(/?)sc-${m[1]}\\b[^>]*>`,'g'); re.lastIndex=m.index+m[0].length; let d=1,e; while(d){e=re.exec(h);d+=e[1]?-1:1}
      const body=h.slice(m.index+m[0].length,e.index), v=get(sc,/(?:value|list)="\{\{ (\S+) \}\}"/.exec(m[2])[1]); if(m[1]==='if'){if(v)out+=walk(body,sc)}else{const as=/as="(\w+)"/.exec(m[2])[1];out+=v.map(x=>walk(body,{...sc,[as]:x})).join('')} h=h.slice(re.lastIndex)} return out+put(h,sc); };
  const put=(h,sc)=>h.replace(/ on[A-Z]\w+="\{\{[^"]*"/g,'').replace(/\{\{ (\S+) \}\}/g,(_,p)=>{const v=get(sc,p);return v&&typeof v==='object'?css(v):esc(v)});
  return walk(tpl,c.renderVals()); };
module.exports={html,build,TOUR,NEWS,CSS,still};
