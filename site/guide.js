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

const menu = [...$('menu').children], off = {}, choice = {};
const still = matchMedia('(prefers-reduced-motion: reduce)');
let now = 0, timer;
function text(id, value) { $(id).textContent = value; }
function show() {
  const f = T.f[now], on = !off[now], pick = choice[now] || 0, talk = !!f.l;
  menu.forEach((b, i) => { b.setAttribute('aria-pressed', i === now); b.lastChild.hidden = !off[i]; });
  text('n', f.n); text('w', f.w); text('app', f.a); text('state', on ? T.on : T.off);
  $('sw').setAttribute('aria-checked', on); $('sw').setAttribute('aria-label', f.n);
  $('opts').hidden = !f.p || !on;
  $('opts').replaceChildren(...(f.p || []).map((n, i) => {
    const b = document.createElement('button');
    b.type = 'button'; b.textContent = n; b.setAttribute('aria-pressed', i === pick);
    b.onclick = () => { choice[now] = i; show(); $('opts').children[i].focus(); };
    return b;
  }));
  $('stage').hidden = talk; $('lines').hidden = !talk || !on; $('typed').hidden = talk; $('none').hidden = !talk || on;
  clearInterval(timer);
  if (talk) {
    $('lines').replaceChildren(...f.l[pick].flatMap(([who, said]) => {
      const a = document.createElement('dt'), b = document.createElement('dd');
      a.textContent = who; b.textContent = said;
      return [a, b];
    }));
    text('heard', on ? '' : T.noTalk);
    return;
  }
  const look = looks[f.id === 'look' ? pick : 0];
  ['--bg', '--fg', '--pale', '--wave'].forEach((v, i) => $('stage').style.setProperty(v, look[i]));
  text('key', (f.id === 'free' && on ? T.twice : T.hold).replace('{key}', os === 'mac' ? 'Option' : 'Ctrl'));
  text('said', f.s); $('said').hidden = f.id === 'look' && !on;
  const out = on ? (Array.isArray(f.o) ? f.o[pick] : f.o) : f.s;
  text('heard', out);
  if (still.matches) { text('typed', out); return; }
  let n = 0;
  text('typed', '');
  timer = setInterval(() => { text('typed', out.slice(0, ++n)); if (n >= out.length) clearInterval(timer); }, 28);
}
menu.forEach((b, i) => { b.onclick = () => { now = i; show(); }; });
$('sw').onclick = () => { off[now] = !off[now]; show(); };
show();
