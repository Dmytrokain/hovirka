// The interactive guide and the visitor's system. T, the texts, comes from build.mjs.
const $ = (id) => document.getElementById(id);
const looks = [['#0a1630', '#fafafc', '#a9bbdc', '#5ac8fa'], ['#2a130c', '#fff6ee', '#eccebc', '#ffb066'], ['#0b2419', '#f3fbf6', '#bee0cc', '#6fdc9a'], ['#fbfaf7', '#1a1a1a', '#464540', '#0067c0']];
const ua = navigator.userAgent, touch = navigator.maxTouchPoints > 1;
const os = /Android|iPhone|iPad/.test(ua) || (/Mac/.test(ua) && touch) ? '' : /Windows/.test(ua) ? 'win' : /Mac/.test(ua) ? 'mac' : /Linux|X11/.test(ua) ? 'lin' : '';
if (os) {
  const link = $(os);
  $('first').href = link.href;
  $('first').textContent += ': ' + link.dataset.name;
  link.classList.remove('calm');
  link.parentNode.querySelector('.mine').hidden = false;
}
document.querySelectorAll('.lang a').forEach((a) => a.addEventListener('click', () => { try { localStorage.lang = a.lang; } catch {} }));

const menu = [...$('menu').children], off = {}, choice = {}, own = {};
const still = matchMedia('(prefers-reduced-motion: reduce)'), phone = matchMedia('(max-width: 700px)');
let now = 0, timers = [], held = false, phase = '', taps = 0, tried = false;
const text = (id, value) => { $(id).textContent = value; };
const later = (f, ms) => timers.push(setTimeout(f, ms));
const stop = () => { timers.forEach(clearTimeout); timers = []; };
const plain = (s) => s.replace(/[[\]~]/g, '');
const el = (name, value) => { const e = document.createElement(name); e.textContent = value; return e; };

// What is said and typed for the chosen example. [..] is marked, ~..~ is struck out.
function example() {
  const f = T.f[now], on = !off[now], v = f.v[choice[now] || 0];
  if (v.l) return { f, on, v };
  const mine = (own[now] ?? f.i?.[1] ?? '').trim() || '…', before = v.b ? v.b + ' ' : '';
  return { f, on, v, said: on ? v.s : plain(v.s), typed: on ? v.o.replace('{}', () => mine) : before + plain(v.s), before: v.b || '' };
}
function paint(id, s, length = 1e9) {
  $(id).replaceChildren(...s.split(/(\[[^\]]*\]|~[^~]*~)/).filter(Boolean).map((part) => {
    const word = plain(part).slice(0, Math.max(0, length));
    length -= plain(part).length;
    return part[0] === '[' ? el('mark', word) : part[0] === '~' ? el('del', word) : document.createTextNode(word);
  }).filter((e) => e.textContent));
}
function lines(v, n = 99) {
  $('lines').replaceChildren(...v.l.slice(0, n).map(([who, said]) => { const d = document.createElement('div'); d.append(el('dt', who), el('dd', said)); return d; }));
}
function hint() {
  const { f, on, v } = example(), twice = f.id === 'free' && on;
  text('hint', v.l ? '' : phase === 'speak' ? T.hears : phase === 'wait' ? (twice ? T.stop : T.letgo) : twice ? (taps ? T.once : T.twice) : T.hold);
  $('stage').classList.toggle('live', phase === 'speak' || phase === 'wait');
  $('stage').classList.toggle('ask', !tried && !phase);
}
function done() {
  const { f, v, on, said, typed } = example(), played = phase;
  stop(); phase = ''; $('key').classList.remove('down');
  if (v.l) { if (on) lines(v); speaker(-1); text('heard', ''); } else { paint('said', said); paint('typed', typed); text('heard', typed.replace(/~[^~]*~/g, '').replace(/[[\]]/g, '')); }
  hint();
  // On a phone the examples follow one another by themselves, once.
  const then = (choice[now] || 0) + 1;
  if (phone.matches && played && f.v[then]) later(() => { choice[now] = then; show(); }, 2400);
}
function speaker(who) { [...$('call').children].forEach((e) => e.classList.toggle('on', e.lastChild.textContent === who)); }
// The key goes up: the text is typed into the program.
function type() {
  const { said, typed, v, on } = example(), length = plain(typed).length;
  stop(); phase = 'type'; $('key').classList.remove('down'); paint('said', said); hint();
  if (v.b && on) { later(done, 500); return; }
  let n = v.b ? v.b.length : 0;
  const step = () => { paint('typed', typed, ++n); n < length ? later(step, 24) : done(); };
  later(step, 200);
}
// by: the visitor presses the key, or the guide shows it by itself
function play(by) {
  const { f, on, v, said, before } = example();
  stop(); taps = 0;
  if (still.matches) { done(); return; }
  if (v.l) {
    if (!on) { done(); return; }
    phase = 'speak'; lines(v, 0); hint();
    v.l.forEach(([who], i) => { later(() => speaker(who), i * 1100); later(() => lines(v, i + 1), i * 1100 + 700); });
    later(done, v.l.length * 1100 + 300);
    return;
  }
  const free = f.id === 'free' && on, words = plain(said).split(/(?<=\s)/);
  let n = 0;
  phase = 'speak'; paint('said', ''); paint('typed', before); hint();
  if (!free) $('key').classList.add('down');
  const step = () => {
    paint('said', said, words.slice(0, ++n).join('').length);
    if (n < words.length) later(step, 190);
    else if (by && (held || free)) { phase = 'wait'; hint(); if (free) later(type, 4000); } else later(type, 450);
  };
  later(step, 250);
}
function show(run = true) {
  const { f, on, v } = example(), talk = !!v.l, i = now;
  held = false; taps = 0;
  menu.forEach((b, n) => { b.setAttribute('aria-pressed', n === i); b.lastChild.hidden = !off[n]; });
  $('box').dataset.f = f.id; $('paper').dataset.k = f.k; $('box').classList.toggle('without', !on);
  text('n', f.n); text('w', f.w); text('app', f.a); text('state', on ? T.on : T.off);
  text('from', phone.matches && v.n && (talk || f.id === 'look') ? v.n : talk ? T.call : T.say); text('note', on ? f.c : f.x || T.without);
  $('sw').setAttribute('aria-checked', on); $('sw').setAttribute('aria-label', f.n);
  $('opts').replaceChildren(...(on && f.v[1] ? f.v : []).map((e, n) => {
    const b = el('button', e.n);
    b.type = 'button'; b.setAttribute('aria-pressed', e === v);
    b.onclick = () => { choice[now] = n; show(); $('opts').children[n].focus(); };
    return b;
  }));
  $('field').hidden = !f.i || !on;
  $('opts').parentNode.classList.toggle('none', !on || !(f.v[1] || f.i));
  $('icon').replaceChildren(menu[i].firstChild.cloneNode(true));
  [...$('dots').children].forEach((d, n) => d.classList.toggle('on', n === i));
  $('menu').scrollTo({ left: menu[i].offsetLeft - $('menu').offsetLeft - 48 });
  if (f.i) { text('ask', f.i[0]); $('own').value = own[i] ?? f.i[1]; }
  $('call').hidden = $('lines').hidden = !talk; $('typed').hidden = $('said').hidden = talk;
  if (talk && !on) $('lines').replaceChildren();
  $('key').hidden = talk; $('said').classList.toggle('hide', f.id === 'look' && !on);
  text('next', T.next + ': ' + T.f[(i + 1) % T.f.length].n); $('next').hidden = false;
  const look = looks[f.id === 'look' ? choice[i] || 0 : 0];
  ['--bg', '--fg', '--pale', '--wave'].forEach((name, n) => $('stage').style.setProperty(name, look[n]));
  run ? play() : done();
}
text('cap', os === 'mac' ? '⌥ Option' : 'Ctrl');
menu.forEach((b, i) => { b.onclick = () => { now = i; show(); }; });
$('sw').onclick = () => { off[now] = !off[now]; show(); };
$('next').onclick = () => { now = (now + 1) % T.f.length; show(); if ($('box').getBoundingClientRect().top < 0) $('box').scrollIntoView(); };
// On a phone the features are cards, turned with a finger or the arrows.
function turn(by) {
  now = (now + by + T.f.length) % T.f.length; choice[now] = 0; off[now] = false; show();
  if (!still.matches) for (const id of ['row', 'flow', 'note']) $(id).animate([{ opacity: 0, transform: `translateX(${by * 32}px)` }, {}], { duration: 260, easing: 'ease-out' });
}
$('prev').onclick = () => turn(-1);
$('fwd').onclick = () => turn(1);
let from;
$('box').addEventListener('touchstart', (e) => { from = e.touches.length === 1 && phone.matches ? e.touches[0] : null; }, { passive: true });
$('box').addEventListener('touchend', (e) => {
  if (!from) return;
  const x = e.changedTouches[0].clientX - from.clientX, y = e.changedTouches[0].clientY - from.clientY;
  from = null;
  if (Math.abs(x) > 40 && Math.abs(x) > Math.abs(y) * 1.5) turn(x < 0 ? 1 : -1);
}, { passive: true });
$('flow').addEventListener('click', () => { if (!phone.matches) return; choice[now] = ((choice[now] || 0) + 1) % T.f[now].v.length; show(); });
$('own').oninput = (e) => { own[now] = e.target.value.replace(/[[\]~]/g, ''); done(); };

const key = $('key');
function press() {
  tried = true;
  if (phase === 'wait') { type(); return; }
  if (T.f[now].id === 'free' && !off[now]) {
    if (taps) { play(true); return; }
    stop(); phase = ''; taps = 1; hint(); later(() => { taps = 0; hint(); }, 1500);
    return;
  }
  held = true; play(true);
}
function release() { if (!held) return; held = false; if (phase === 'wait') type(); }
key.onpointerdown = (e) => { if (e.button) return; press(); };
key.onkeydown = (e) => { if (e.key !== ' ' && e.key !== 'Enter') return; e.preventDefault(); if (!e.repeat) press(); };
key.onkeyup = key.onblur = release;
key.oncontextmenu = (e) => e.preventDefault();
['pointerup', 'pointercancel'].forEach((name) => addEventListener(name, release));
// A screen reader clicks without a pointer or a key.
key.onclick = (e) => { if (!e.detail && !phase && !held && !e.pointerType) play(); };

show(false);
new IntersectionObserver(([e], self) => { if (e.isIntersecting) { self.disconnect(); if (!now && !off[0]) play(); } }, { threshold: .4 }).observe($('stage'));
