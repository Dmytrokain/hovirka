// The page "New: tour": the tour with slang and a list of everything, and what could be easier. Touches only its own page.
const fs=require('fs'),path=require('path'),{execFileSync}=require('child_process');
const u=require('./ui.js'),P=require('./play.js'),{T,N,s,row,col}=u;
const out=path.join(__dirname,'../canvas/project');
const REPO='C:/Users/Dimik/tinyasr-dictate';
const src=fs.readFileSync(REPO+'/src/slang.rs','utf8');
const SETS=[...src.matchAll(/set!\("([\w-]+)", "(\w+)", "([^"]+)", "([^"]+)"\)/g)].map(m=>({id:m[1],lang:m[2],name:m[3],eg:m[4],few:fs.readFileSync(`${REPO}/res/slang/${m[1]}.tsv`,'utf8').split('\n').filter(l=>l&&l[0]!=='#').slice(0,6).map(l=>l.split('\t')[0]).join(', ')+'…'}));
if(SETS.length!==8)throw 'sets';
const hidden='position:absolute;width:1px;height:1px;overflow:hidden';
const iff=(k,h,d=false)=>`<sc-if value="{{ ${k} }}" hint-placeholder-val="{{ ${d} }}">${h}</sc-if>`;
const act=(t,label,h,kind)=>u.button(t,label,kind).replace('type="button"',`type="button" onClick="{{ ${h} }}"`);
const flip=(k,label)=>`<button type="button" role="switch" aria-checked="{{ ${k}.on }}" aria-label="${label}" onClick="{{ ${k}.flip }}" style="{{ ${k}.track }}"><span style="{{ ${k}.knob }}"></span></button>`;
const rep=(x,a,b)=>{if(!x.includes(a))throw 'MISS '+a.slice(0,60);return x.replace(a,()=>b)};
const m=(t)=>t.os==='mac', KEY=(t)=>t.os==='mac'?'⌥ right':'Right Ctrl', key=(t)=>u.names[t.os][0];
const CH=u.WHO; const segs=(t,h)=>h.replace(/<button type="button" data-seg="(\d)" aria-pressed="\w+" style="[^"]*">/g,(_,i)=>`<button type="button" aria-pressed="{{ seg${i}.on }}" onClick="{{ seg${i}.pick }}" style="{{ seg${i}.look }}">`);
const swJs=(t)=>`const track = (on) => ({ flex: 'none', boxSizing: 'border-box', width: 40, height: ${m(t)?22:20}, borderRadius: 11, padding: ${m(t)?2:3}, display: 'flex', alignItems: 'center', justifyContent: on ? 'flex-end' : 'flex-start', background: on ? '${t.accent}' : '${m(t)?t.control:t.card}', border: '1px solid ' + (on ? '${t.accent}' : '${t.quiet}') }), knob = (on) => ({ width: ${m(t)?16:12}, height: ${m(t)?16:12}, borderRadius: '50%', display: 'block', background: on || ${m(t)} ? '#ffffff' : '${t.quiet}' });
    const pickLook = (on) => ({ height: ${m(t)?22:26}, padding: '0 13px', border: 0, borderRadius: ${t.rb-1}, whiteSpace: 'nowrap', font: (on ? 600 : 400) + " 13px ${t.font}", background: on ? '${t.accent}' : 'none', color: on ? '#ffffff' : '${t.text}' });`;
const segBox=(t,list,label)=>`<div role="group" aria-label="${label}" ${s(`${row}box-sizing:border-box;gap:2px;padding:2px;border:1px solid ${t.line};border-radius:${t.rb+1}px;background:${t.control};flex:none`)}><sc-for list="{{ ${list} }}" as="o" hint-placeholder-count="2"><button type="button" aria-pressed="{{ o.on }}" onClick="{{ o.pick }}" style="{{ o.look }}">{{ o.label }}</button></sc-for></div>`;

// ---- The stage, with slang marked in what is typed ----
const stageHtml=(t,h)=>rep(P.html(key(t),h),'{{ typed }}','<sc-for list="{{ paper }}" as="p" hint-placeholder-count="1"><span style="{{ p.look }}">{{ p.text }}</span></sc-for>');
const slangDemos=JSON.stringify(Object.fromEntries(SETS.map(x=>[x.id,{say:x.eg.replace(/\*/g,'').split(' '),out:x.eg.replace(/\*/g,''),lang:x.lang.toUpperCase(),marks:x.eg.split('*').filter((_,i)=>i%2)}])));
const stageJs=(code)=>{
  code=rep(code,'const D = {',`const D = { ...${slangDemos},`);
  code=rep(code,"return { typed, words, wave,",`let paper = [[typed, 0]];
    for (const k of d.marks || []) paper = paper.flatMap(([x, on]) => { const at = on ? -1 : x.indexOf(k); return at < 0 ? [[x, on]] : [[x.slice(0, at), 0], [k, 1], [x.slice(at + k.length), 0]]; });
    paper = paper.filter((x) => x[0]).map(([text, on]) => ({ text, look: { fontWeight: on ? 600 : 400, color: on ? '#0058a8' : '#1a1a1a' } }));
    return { typed, paper, words, wave,`);
  return code;};

// ---- Everything it can do: a tile for each, which opens it in the settings ----
const ALL=(t)=>[
 ['free','Hands-free','Tap the key twice, then just talk','Dictation'],['cmd','Spoken commands','“New line”, “undo that”','Dictation'],
 ['um','Leave out “um”','Hesitation isn’t typed','Dictation'],[0,'Undo key','One press takes the last text back','Languages'],
 [0,'Your words','Names and terms, spelled your way','Words'],['slang','Slang','Ready words for IT, games and more','Words'],
 [0,'Snippets','A short phrase types a longer text','Words'],[0,'App rules','No full stop in chats, and the like','Words'],
 ['ai','Rewrite with AI','Friendlier, shorter, or in English','AI'],[0,'Look','Themes, size and colours on screen','Look'],
 [0,'94 languages','Each with a key of its own','Languages'],[0,'Learns from you','Correct a word by the '+(m(t)?'menu bar':'tray')+' icon','Help']];
const grid=(t)=>`<div ${s('display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:8px')}><sc-for list="{{ all }}" as="a" hint-placeholder-count="12"><button type="button" class="tile" onClick="{{ a.open }}" ${s(`${col}gap:1px;box-sizing:border-box;min-height:56px;justify-content:center;padding:7px 12px;border:1px solid ${t.line};border-radius:${t.rc}px;background:${t.card};color:${t.text};font:400 14px/20px ${t.font};text-align:left`)}><span ${s(`${row}justify-content:space-between;gap:8px`)}><span ${s('font-weight:600')}>{{ a.name }}</span><span style="{{ a.look }}">{{ a.state }}</span></span><span ${s(`font-size:12.5px;line-height:17px;color:${t.quiet};white-space:nowrap;overflow:hidden;text-overflow:ellipsis`)}>{{ a.text }}</span></button></sc-for></div>`;
const allJs=(t)=>`all: ${JSON.stringify(ALL(t))}.map(([k, name, text, tab]) => { const n = k === 'slang' ? Object.values(this.state.sets || {}).filter(Boolean).length : 0, on = k === 'slang' ? n > 0 : !!this.state[k];
        return { name, text, state: k === 'ai' ? 'Needs a key' : n ? n + (n > 1 ? ' sets on' : ' set on') : on ? 'On' : k ? 'Off' : '', look: { fontSize: 12, lineHeight: '16px', color: on ? '${t.dark?t.good:m(t)?'#1f7a37':t.good}' : '${t.quiet}', whiteSpace: 'nowrap' }, open: () => this.setState({ opened: name === 'Learns from you' ? 'It’s in the ${m(t)?'menu bar':'tray'} panel, under the last text.' : 'Opens the settings: ' + tab + '.' }) }; })`;

// ---- The tour ----
const head=(t,title,text)=>`<div ${s(`${col}gap:6px;align-items:center;text-align:center`)}><h1 ${s('margin:0;font-size:22px;line-height:28px;font-weight:700')}>${title}</h1><p ${s(`margin:0;max-width:450px;color:${t.quiet};text-wrap:balance`)}>${text}</p></div>`;
const body=(t,h,c)=>`<div class="step" ${s(`${col}gap:14px;padding:20px 24px 0;flex:1`)}>${h}${c}</div>`;
const tour=(t,w)=>{ const st=u.STEPS(t), n=6;
  const words=st.find(x=>x.id==='words'), ask=st.find(x=>x.id==='ask');
  const steps=[
   body(t,head(t,'Hold, speak, let go',`Hold ${key(t)} in any app and talk. Your words are typed when you let go. With hands-free on, two quick taps do it too.`),u.list(t,[u.r44(t,u.keycap(t,KEY(t))+'<span>English</span>',u.state(t)),u.r44(t,'<span>Hands-free</span>',flip('free','Hands-free'))])),
   body(t,head(t,'Say the line breaks too','“New line”, “new paragraph” and “undo that” do what they say. “Um” can be left out.'),u.list(t,[u.r44(t,'<span>Spoken commands</span>',flip('cmd','Spoken commands')),u.r44(t,'<span>Leave out “um”</span>',flip('um','Leave out um'))])),
   body(t,head(t,words.title,words.text),u.card(t,words.ctl)),
   body(t,head(t,'It knows your slang','Ready lists for the way you talk, so that these words are heard and spelled right. Switch on the ones that are yours.'),u.list(t,[
     `<div ${s(`${row}gap:14px;min-height:56px;justify-content:space-between`)}><span ${s(`${col}gap:1px;min-width:0;flex:1`)}><span ${s('font-weight:600')}>{{ set.name }}</span><span ${s(`font-size:12.5px;line-height:17px;color:${t.quiet};white-space:nowrap;overflow:hidden;text-overflow:ellipsis`)}>{{ set.few }}</span></span>${flip('set','Use this set')}</div>`,
     u.r44(t,segBox(t,'langs','Language of the slang'),act(t,'All the words…','allWords'))])),
   body(t,head(t,ask.title,ask.text),u.card(t,segs(t,ask.ctl).replace(u.askNote(t,0),'{{ sent }}'))),
   body(t,head(t,'Everything it can do','Most of it is off until you want it. Click one to set it up.'),`${grid(t)}${u.note(t,'{{ tip }}','text-align:center')}`)];
  const foot=`<div ${s('display:grid;grid-template-columns:1fr auto 1fr;align-items:center;padding:14px 24px 20px')}><div>${iff('notLast',act(t,'Skip to the list','skip','link'),true)}</div><div ${s(row)}><sc-for list="{{ dots }}" as="d" hint-placeholder-count="${n}"><button type="button" aria-label="{{ d.label }}" onClick="{{ d.go }}" ${s(`${row}justify-content:center;height:32px;padding:0 4px;border:0;background:none`)}><span style="{{ d.look }}"></span></button></sc-for></div><div ${s(`${row}gap:10px;justify-content:flex-end`)}>${iff('notFirst',act(t,'Back','back'))}${iff('notLast',act(t,'Next','next','accent'),true)}${iff('last',act(t,'Done','again','accent'))}</div></div>`;
  const render=`  renderVals() {
    const S = this.state, { i } = S, go = (n) => () => this.setState({ i: n, seen: 0, opened: '' }, () => this.play(this.groups()[n].ids[0], true)), text = (k, id) => (e) => { const v = e.target.value; this.setState({ [k]: v }, () => id && this.play(id)); };
    ${swJs(t)}
    const sw = (k, id, off) => { const on = !!S[k]; return { on, track: track(on), knob: knob(on), flip: () => this.setState({ [k]: !on }, () => this.play(on && off ? off : id)) }; };
    const SETS = ${JSON.stringify(SETS.map(({id,lang,name,few})=>({id,lang,name,few})))}, set = SETS.find((x) => x.id === S.id) || SETS.find((x) => x.lang === S.sl), sets = S.sets || {}, on = !!sets[set.id];
    const st = this.stage(), G = this.groups()[i];
    if (i === 3) st.chips = st.chips.map((c, n) => ({ ...c, label: (sets[G.ids[n]] ? '✓ ' : '') + c.label }));
    return { ...st, ${[0,1,2,3,4,5].map(k=>`at${k}: i === ${k}`).join(', ')}, staged: i < 5,
      notFirst: i > 0, notLast: i < 5, last: i === 5, next: go(Math.min(i + 1, 5)), back: go(Math.max(i - 1, 0)), skip: go(5), again: go(0),
      say: S.say, type: S.type, name: S.name, setSay: text('say'), setType: text('type'), setName: text('name', 'kind'), add: () => this.play('mine'),
      sent: ${JSON.stringify([0,1,2].map(i=>u.askNote(t,i)))}[S.who],
      ${[0,1,2].map(k=>`seg${k}: { on: S.who === ${k}, pick: () => this.setState({ who: ${k} }, () => this.play('kind')), look: { ...pickLook(S.who === ${k}), flex: 1 } }`).join(',\n      ')},
      free: sw('free', 'free', 'hold'), cmd: sw('cmd', 'line'), um: sw('um', 'um'),
      set: { name: set.name, few: set.few, on, track: track(on), knob: knob(on), flip: () => this.setState({ sets: { ...sets, [set.id]: !on } }, () => this.play(set.id)) },
      langs: [['en', 'English'], ['uk', 'Ukrainian']].map(([v, label]) => ({ label, on: S.sl === v, look: pickLook(S.sl === v), pick: () => this.setState({ sl: v }, () => this.play(SETS.find((x) => x.lang === v).id)) })),
      allWords: () => this.setState({ i: 5, opened: 'Opens the settings: Words, with this set.' }),
      tip: S.opened || 'You’ll find this list again in the settings, under Help.', ${allJs(t)},
      dots: [0, 1, 2, 3, 4, 5].map((k) => ({ label: 'Step ' + (k + 1), go: go(k), look: { display: 'block', width: k === i ? 20 : 8, height: 8, borderRadius: 4, transition: 'width .2s', background: k === i ? '${t.accent}' : '${t.quiet}', opacity: k === i ? 1 : 0.45 } })) };
  }`;
  const g=[{ids:['hold','free'],key:1,about:'Hold the key while speaking, or tap it twice'},P.TOUR[2],P.TOUR[3],{},P.TOUR[4],{ids:['hold'],about:''}];
  let code=stageJs(P.build(t,g,render,{sl:'uk',sets:{},opened:'',ai:false}));
  const by=(l)=>JSON.stringify({ids:SETS.filter(x=>x.lang===l).map(x=>x.id),labels:SETS.filter(x=>x.lang===l).map(x=>x.name),about:'What the slang sets are for'});
  code=rep(code,'groups() { return ','groups() { const g = ').replace(/(groups\(\) \{ const g = .*); \}\n/,(_,a)=>`${a}; g[3] = this.state.sl === 'en' ? ${by('en')} : ${by('uk')}; return g; }\n`);
  return [u.frame(t,'Hovirka Tour',w,iff('staged',stageHtml(t,300),true)+steps.map((x,i)=>iff('at'+i,x,i===0)).join('\n'),foot),code];};

// ---- What's new: shorter, and with slang on the stage ----
const news=(t)=>{ const f=(a,b,c)=>u.feature(t,a,b,c);
  const html=u.frame(t,'New in Hovirka',560,`${stageHtml(t,290)}<div ${s(`${col}gap:16px;padding:22px 24px 0;flex:1`)}>${head(t,'New in Hovirka 1.1','Rewriting, slang and hands-free dictation. Everything here is off until you want it.')}${u.list(t,[
   f('Rewrite with AI','With Claude, GPT or a server of your own.',u.button(t,'Set it up…')),f('Slang','Ready words for IT, games, friends and more.',u.button(t,'Choose…')),
   f('Hands-free','Tap the key twice, then speak without holding it.',flip('free','Hands-free')),f('Spoken commands','Say “new line”, “new paragraph” or “undo that”.',flip('cmd','Spoken commands')),
   f('And more','Undo key, snippets, app rules, themes.',u.button(t,'See everything'))])}</div>`,`<div ${s(`${row}justify-content:space-between;padding:18px 24px 20px`)}><div ${s(`${row}gap:18px`)}>${u.button(t,'All changes','link')}${u.button(t,'Take the tour','link')}</div>${u.button(t,'Got it','accent')}</div>`);
  const render=`  renderVals() {
    ${swJs(t)}
    const sw = (k, id) => { const on = !!this.state[k]; return { on, track: track(on), knob: knob(on), flip: () => this.setState({ [k]: !on }, () => this.play(id)) }; };
    return { ...this.stage(), free: sw('free', 'free'), cmd: sw('cmd', 'line') };
  }`;
  return [html,stageJs(P.build(t,[{ids:['kind','uk-it','free','line','sign'],labels:['Rewrite','Slang','Hands-free','New line','Snippet'],about:'What is new, played'}],render))];};

// ---- The settings ----
const TABS=['Languages','Dictation','Words','AI','Look','Help'];
const tabs=(t,now)=>`<div role="tablist" ${s(`${row}gap:2px;padding:4px ${m(t)?20:24}px 0;border-bottom:1px solid ${t.line}`)}>${TABS.map(n=>{const on=n===now;return `<button type="button" role="tab" aria-selected="${on}" ${s(`height:34px;padding:0 11px;border:0;background:none;color:${on?t.text:t.quiet};font:${on?600:400} 14px ${t.font};border-bottom:2px solid ${on?t.link:'transparent'}`)}>${n}</button>`}).join('')}</div>`;
const settings=(t,w,tab,inner)=>u.frame(t,'Hovirka Settings',w,`${tabs(t,tab)}<div ${s(`${col}gap:8px;padding:12px ${m(t)?20:24}px 24px`)}>${inner}</div>`);
const help=(t,w)=>[settings(t,w,'Help',`${u.heading(t,'What Hovirka can do')}${grid(t)}${u.note(t,'{{ tip }}','padding:0 4px')}${u.heading(t,'Help')}${u.list(t,[u.r44(t,'<span>See it played, step by step</span>',u.button(t,'Take the tour')),u.r44(t,'<span>What’s new in 1.1</span>',u.button(t,'Show')),u.r44(t,'<span>Write to us: @jstginger on Telegram</span>',u.button(t,'Open Telegram'))])}<div ${s('padding-top:8px;text-align:center')}>${u.note(t,`Changes are saved right away. Your voice never leaves this ${m(t)?'Mac':'computer'}.<br>Hovirka 1.1.0`)}</div>`),
`class Component extends DCLogic {
  constructor(p) { super(p); this.state = { free: true, cmd: true, sets: { 'uk-it': true }, opened: '' }; }
  renderVals() { return { tip: this.state.opened || 'Click one to go to its settings.', ${allJs(t)} }; }
}`];
const sample=(t)=>m(t)?'Telegram':'telegram';
const wordsNow=(t,w)=>settings(t,w,'Words',`${u.heading(t,'Snippets')}${u.box(t,'n1','Snippets','my signature = Best regards,\\nOlena\nmy address = 12 Garden Street, Kyiv',62)}${u.note(t,'Say the phrase, and the longer text is typed. \\n starts a new line:<br>my signature = Best regards,\\nOlena','padding:0 4px')}${u.heading(t,'App rules')}${u.box(t,'n2','App rules',sample(t)+' = no-period, lowercase\nslack = no-breaks',62)}${u.note(t,`How to type in one program, by its name: ${sample(t)} = no-period, lowercase. The rules are no-period (no full stop at the end), lowercase (no capital at the start) and no-breaks (spaces instead of line breaks).`,'padding:0 4px')}`);
const x=(t,h,what)=>u.cross(t,what).replace('type="button"',`type="button" onClick="{{ ${h} }}"`);
const inp=(t,id,label,val,set,ph,w)=>`<label for="${id}" ${s(hidden)}>${label}</label><input id="${id}" value="{{ ${val} }}" onInput="{{ ${set} }}" placeholder="${ph}" ${s(`box-sizing:border-box;${w?`width:${w}px;flex:none`:'flex:1;min-width:0'};height:${m(t)?28:32}px;border:1px solid ${t.line};border-radius:${t.rb}px;background:${t.control};color:${t.text};padding:0 10px;font:400 ${m(t)?13:14}px ${t.font}`)}>`;
const wordsNew=(t,w)=>[settings(t,w,'Words',`${u.heading(t,'Snippets')}${u.card(t,`<sc-for list="{{ snips }}" as="n" hint-placeholder-count="2"><div ${s(`display:grid;grid-template-columns:130px 26px minmax(0,1fr) 28px;align-items:center;gap:12px;min-height:44px;border-bottom:1px solid ${t.line};padding:6px 0;box-sizing:border-box`)}><span ${s('font-weight:600;overflow-wrap:anywhere')}>{{ n.say }}</span>${u.arrow||`<svg aria-hidden="true" width="26" height="12" viewBox="0 0 26 12" fill="none" stroke="${t.quiet}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M1 6h23M19 1l5 5-5 5"/></svg>`}<span ${s('white-space:pre-line;overflow-wrap:anywhere')}>{{ n.type }}</span>${x(t,'n.drop','{{ n.say }}')}</div></sc-for><div ${s(`${row}gap:10px;min-height:52px`)}>${inp(t,'ns','When I say','say','setSay','When I say',142)}${inp(t,'nt','Type this','type','setType','type this')}${act(t,'Add','addSnip')}</div>`,'0 14px')}${u.note(t,'Say the phrase, and the longer text is typed.','padding:0 4px')}
${u.heading(t,'App rules')}${u.card(t,`<sc-for list="{{ apps }}" as="a" hint-placeholder-count="2"><div ${s(`${row}gap:8px;min-height:48px;border-bottom:1px solid ${t.line}`)}><span ${s('font-weight:600;flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis')}>{{ a.name }}</span><sc-for list="{{ a.rules }}" as="r" hint-placeholder-count="3"><button type="button" aria-pressed="{{ r.on }}" onClick="{{ r.flip }}" style="{{ r.look }}">{{ r.label }}</button></sc-for>${x(t,'a.drop','{{ a.name }}')}</div></sc-for><div ${s(`${row}gap:10px;min-height:52px`)}>${inp(t,'na','Program','app','setApp','Program, such as '+sample(t))}${act(t,'Add','addApp')}</div>`,'0 14px')}${u.note(t,'How to type in one program. Nothing changes in the others.','padding:0 4px')}`),
`class Component extends DCLogic {
  constructor(p) { super(p); this.state = { say: '', type: '', app: '', snips: [['my signature', 'Best regards,\\nOlena'], ['my address', '12 Garden Street, Kyiv']], apps: [['${sample(t)}', [1, 1, 0]], ['slack', [0, 0, 1]]] }; }
  renderVals() {
    const S = this.state, set = (k) => (e) => this.setState({ [k]: e.target.value });
    return { say: S.say, type: S.type, app: S.app, setSay: set('say'), setType: set('type'), setApp: set('app'),
      addSnip: () => S.say.trim() && S.type.trim() && this.setState({ snips: S.snips.concat([[S.say.trim(), S.type.trim()]]), say: '', type: '' }),
      addApp: () => S.app.trim() && this.setState({ apps: S.apps.concat([[S.app.trim(), [1, 0, 0]]]), app: '' }),
      snips: S.snips.map(([say, type], i) => ({ say, type, drop: () => this.setState({ snips: S.snips.filter((_, k) => k !== i) }) })),
      apps: S.apps.map(([name, on], i) => ({ name, drop: () => this.setState({ apps: S.apps.filter((_, k) => k !== i) }), rules: ['No full stop', 'No capital', 'In one line'].map((label, r) => ({ label, on: !!on[r], flip: () => this.setState({ apps: S.apps.map((a, k) => k === i ? [name, on.map((v, q) => q === r ? 1 - v : v)] : a) }), look: { flex: 'none', height: 28, padding: '0 11px', borderRadius: 14, whiteSpace: 'nowrap', font: (on[r] ? 600 : 400) + " 12.5px ${t.font}", background: on[r] ? '${t.accent}' : 'transparent', color: on[r] ? '#ffffff' : '${t.quiet}', border: '1px solid ' + (on[r] ? '${t.accent}' : '${t.line}') } })) })) };
  }
}`];
const tipCard=(t,x)=>u.card(t,`<div ${s(`${row}justify-content:space-between;min-height:28px`)}><span ${s(`font-size:11px;font-weight:600;color:${t.quiet}`)}>DID YOU KNOW</span>${u.cross(t,'this tip')}</div><div ${s('padding-bottom:8px')}>${x}</div><div ${s(`${row}gap:16px;padding-bottom:6px`)}>${u.button(t,'Try it','link')}${u.button(t,'All it can do','link')}</div>`,'4px 8px 4px 12px');
const panel=(t,x)=>{const h=u.panel(t),cut=h.lastIndexOf(u.line(t));return h.slice(0,cut)+tipCard(t,x)+h.slice(cut)};

const D=T['win-dark'],W=T['win-light'],L=T['mac-light'],LD=T['mac-dark'];
const B=[]; const still=(p,st)=>P.still(p[0],p[1],st);
const play=(r,file,title,w,p,st)=>B.push({r,file,title,w,html:p[0],js:p[1],is_interactive:true,plain:still(p,st)}), flat=(r,file,title,w,html)=>B.push({r,file,title,w,html,plain:html});
const mid={down:500,up:9e3}, end={down:500,up:2600,t:9e3};
const tw=tour(D,600),tl=tour(W,600),tm=tour(L,560),td=tour(LD,560);
play(0,'TourNew','The new tour: press Play, then try everything (Windows)',600,tw,{i:0,...mid,t:2050});
flat(0,'TourNewSlang','New step 4: slang, played with a set’s own sentence',600,still(tw,{i:3,id:'uk-it',...end,sets:{'uk-it':true}}));
flat(0,'TourNewAll','New last step: everything it can do, a click away',600,still(tw,{i:5,...end,sets:{'uk-it':true},free:true,cmd:true}));
[['Speak',0,{...mid,t:2050}],['SayIt',1,{...mid,t:2150}],['Words',2,{id:'sign',...end}],['Slang',3,{id:'uk-youth',...end,sets:{'uk-youth':true,'uk-it':true}}],['Ask',4,{...mid,t:2450}],['All',5,{...end,sets:{'uk-youth':true,'uk-it':true},free:true}]].forEach(([f,i,st])=>flat(1,'TourNewMac'+f,`${i+1} · ${['Speak: hold, or hands-free','Spoken commands','Words and snippets','Slang','Rewriting','Everything'][i]} (macOS)`,560,still(tm,{i,...st})));
const hw=help(D,600),hm=help(L,560),nw=news(D);
play(2,'HelpAll','Help: the same list, always there (Windows)',600,hw,{});
flat(2,'HelpAllMac','The same on macOS',560,still(hm,{}));
play(2,'NewsShort','What’s new: shorter, and slang plays too',560,nw,{id:'uk-it',...end});
flat(2,'PanelTip','A tip by the tray icon, one at a time (Windows)',340,panel(D,'Tap a key twice, and talk without holding it.'));
flat(2,'PanelTipMac','The same in the menu bar (macOS)',320,panel(L,'Do you talk about code? Switch on the IT slang.'));
const ww=wordsNew(D,600),wm=wordsNew(L,560);
flat(3,'WordsNow','Now: a syntax to remember',600,wordsNow(D,600));
play(3,'WordsEasy','Instead: fields and buttons. Press Play, then try it (Windows)',600,ww,{});
flat(3,'WordsEasyMac','The same on macOS',560,still(wm,{}));

const fonts='family=Inter:wght@400;500;600;700';
const CSS=P.CSS+`\n.tile{cursor:pointer;transition:filter .12s}.tile:hover{filter:brightness(1.12)}button{cursor:pointer}textarea:focus-visible{outline:2px solid #4da3ff;outline-offset:2px}`;
const doc=(b)=>`<!doctype html>
<html lang="en">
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
const chrome=(a)=>execFileSync('C:/Program Files/Google/Chrome/Application/chrome.exe',['--headless=new','--disable-gpu','--hide-scrollbars','--user-data-dir='+path.join(__dirname,'../chrome-profile'),'--virtual-time-budget=6000',...a],{timeout:50000,encoding:'utf8',maxBuffer:1e8,stdio:['ignore','pipe','ignore']});
// Every step of the clickable ones counts for its height.
const poses=(b)=>b.file==='TourNew'?[0,1,2,3,4,5].map(i=>still(tw,{i,...end,...(i===3?{id:'uk-military'}:{})})):b.file.startsWith('TourNewMac')||b.file==='TourNewSlang'||b.file==='TourNewAll'?[b.plain]:[b.plain];
const M=B.flatMap((b,i)=>poses(b).map(h=>[i,h,b.w])),mf=path.join(__dirname,'tour-measure.html');
fs.writeFileSync(mf,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0}</style>${M.map(([,h,w])=>`<div class=m style="width:${w}px">${h}</div>`).join('')}<pre id=o></pre><script>onload=()=>document.fonts.ready.then(()=>{o.textContent='@@'+[...document.querySelectorAll('.m')].map(e=>[Math.ceil(e.getBoundingClientRect().height),e.scrollWidth].join(':')).join(',')+'@@'+[...document.querySelectorAll('span')].filter(e=>getComputedStyle(e).textOverflow==='ellipsis'&&e.scrollWidth>e.clientWidth).map(e=>e.textContent.slice(0,60)).join('|')+'##'})</script>`);
const dom=chrome(['--dump-dom','file:///'+mf.replace(/\\/g,'/')]);
const dims=/@@([\d:,]+)@@/.exec(dom)[1].split(',').map(x=>x.split(':').map(Number));console.log('cut:',/@@([^@]*)##/.exec(dom)[1]);
console.log(M.map(([i],k)=>B[i].file+' '+dims[k][0]).join(', '));
M.forEach(([i],k)=>{B[i].h=Math.max(B[i].h||0,dims[k][0]);if(dims[k][1]>B[i].w)console.log('WIDE',B[i].file,dims[k][1])});
const same=(re)=>{const x=B.filter(b=>re.test(b.file)),h=Math.max(...x.map(b=>b.h));x.forEach(b=>b.h=h)};same(/^TourNew($|Slang|All)/);same(/^TourNewMac/);same(/^HelpAll/);same(/^Words/);
const cf=path.join(out,'canvas.json'),idx=JSON.parse(fs.readFileSync(cf,'utf8'));
for(const k of Object.keys(idx.boards))if(idx.boards[k].page==='tour')delete idx.boards[k];
idx.order=idx.order.filter(k=>idx.boards[k]);idx.pages=[{id:'tour',name:'New: tour and features'},...idx.pages.filter(p=>p.id!=='tour')];idx.launch={view:'canvas',page:'tour'};
const H=['The tour, with slang and a list of everything','The six steps on macOS','Where people find it all later','Snippets and app rules, without a syntax'];let y=0;
for(let r=0;r<4;r++){const q=B.filter(b=>b.r===r);y+=240;let X=0;for(const b of q){b.x=X;b.y=y;X+=b.w+80;const k=b.file+'.dc.html';idx.boards[k]={x:b.x,y:b.y,w:b.w,h:b.h,title:b.title,page:'tour',...(b.is_interactive?{is_interactive:true}:{})};idx.order.push(k);fs.writeFileSync(path.join(out,k),doc(b))}
 idx.notes['tour'+r]={x:0,y:y-230,text:H[r],kind:'title1',maxW:Math.max(X-80,1000),page:'tour'};y+=Math.max(...q.map(b=>b.h))+120}
fs.writeFileSync(cf,JSON.stringify(idx,null,1));
for(let r=0;r<4;r++){const q=B.filter(b=>b.r===r),f=path.join(__dirname,`tour${r}.html`);fs.writeFileSync(f,`<!doctype html><meta charset=utf-8>${link}<style>body{margin:0;background:#8a8f98;position:relative}${CSS}.word,.step,.caret{animation:none!important}</style>${q.map(b=>`<div style="position:absolute;left:${b.x+20}px;top:20px;width:${b.w}px;height:${b.h}px;overflow:hidden;display:grid">${b.plain}</div>`).join('')}`);
 chrome([`--window-size=${Math.max(...q.map(b=>b.x+b.w))+40},${Math.max(...q.map(b=>b.h))+40}`,'--screenshot='+path.join(__dirname,`tour${r}.png`),'file:///'+f.replace(/\\/g,'/')])}
