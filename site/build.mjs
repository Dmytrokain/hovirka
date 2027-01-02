// node site/build.mjs: makes the site in site/out, two ready pages with everything inside. No packages needed.
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { files, words } from './words.mjs';

const here = dirname(fileURLToPath(import.meta.url)), out = join(here, 'out');
const address = 'https://dmytrokain.github.io/hovirka/';
const code = 'https://github.com/Dmytrokain/hovirka', load = code + '/releases/latest/download/';
const read = (name) => readFileSync(join(here, name), 'utf8').replace(/\r\n/g, '\n');
const css = read('style.css').replace(/\/\*.*?\*\//gs, '').replace(/\s*\n\s*/g, '').trim();
const guide = read('guide.js').replace(/^\s*\/\/.*$/gm, '').replace(/^\s+/gm, '').trim();
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');
const hash = (s) => `'sha256-${createHash('sha256').update(s).digest('base64')}'`;
const mark = '<svg class="mark" viewBox="0 0 24 24" aria-hidden="true"><path d="M7.5 5H5v14h2.5M16.5 5H19v14h-2.5" stroke="#1c1c1e" stroke-width="1.8"/><path d="M8 12q1-2.6 2 0t2 0t2 0t2 0" stroke="#3fb4f5" stroke-width="1.7"/></svg>';
const wave = `<div class="wave"><svg viewBox="0 0 264 28" aria-hidden="true"><path d="M0 14q11-9 22 0${'t22 0'.repeat(11)}"/></svg></div>`;
// A visitor whose browser lists Ukrainian goes to the Ukrainian page, unless they chose a language themselves.
const turn = "let l;try{l=localStorage.lang}catch{}if(l?l==='uk':navigator.languages.some(x=>/^uk\\b/i.test(x)))location.replace('uk/'+location.hash)";

function page(lang) {
  const t = words[lang], up = lang === 'uk' ? '../' : '', first = t.features[0];
  const script = `const T=${JSON.stringify({ f: t.features, on: t.on, off: t.off, noTalk: t.noTalk, hold: t.hold, twice: t.twice }).replace(/</g, '\\u003c')};\n${guide}`;
  const scripts = lang === 'en' ? [turn, script] : [script];
  const other = (l, name, href) => `<a href="${href}" lang="${l}" hreflang="${l}"${l === lang ? ' aria-current="page"' : ''}>${name}</a>`;
  const row = ([name, ...cells]) => `<tr><th scope="row">${name}</th>${cells.map((c) => `<td>${c}</td>`).join('')}</tr>`;
  const item = (os) => { const [name, version, how] = t.os[os]; return `<div><div><h3>${name}<span>${version}</span><span class="mine" hidden>${t.yours}</span></h3><p>${esc(how)}${os === 'lin' ? ` <a href="${load + files.tar}">${t.other}</a>` : ''}</p></div><a class="btn calm" id="${os}" data-name="${name}" aria-label="${t.nav[2]}: ${name}" href="${load + files[os]}">${t.nav[2]}</a></div>`; };
  return `<!doctype html>
<html lang="${lang}">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${hash(css)}; script-src ${scripts.map(hash).join(' ')}; img-src 'self'; media-src 'self'; base-uri 'none'; form-action 'none'">
${lang === 'en' ? `<script>${turn}</script>\n` : ''}<meta name="viewport" content="width=device-width,initial-scale=1">
<title>${t.title}</title>
<meta name="description" content="${esc(t.about)}">
<link rel="preload" as="image" href="${up}film-${lang}.webp" fetchpriority="high">
<link rel="icon" href="${up}icon.svg" type="image/svg+xml">
<link rel="canonical" href="${address}${lang === 'uk' ? 'uk/' : ''}">
<link rel="alternate" hreflang="uk" href="${address}uk/">
<link rel="alternate" hreflang="en" href="${address}">
<link rel="alternate" hreflang="x-default" href="${address}">
<meta property="og:type" content="website">
<meta property="og:title" content="${esc(t.title)}">
<meta property="og:description" content="${esc(t.about)}">
<meta property="og:image" content="${address}film-${lang}.webp">
<meta name="twitter:card" content="summary_large_image">
<meta name="theme-color" content="#f3f3f3">
<style>${css}</style>
</head>
<body>
<a class="skip" href="#main">${t.skip}</a>
<header class="in"><div class="name">${mark}Hovirka</div><nav><a href="#why">${t.nav[0]}</a><a href="#guide">${t.nav[1]}</a><a href="#get">${t.nav[2]}</a></nav><div class="lang">${other('uk', 'Українська', lang === 'uk' ? './' : 'uk/')}${other('en', 'English', lang === 'uk' ? '../' : './')}</div></header>
<main id="main">
<section class="in top"><div><h1>${t.h1}</h1><p class="p">${t.lead}</p><a class="btn" id="first" href="#get">${t.nav[2]}</a><p class="s">${t.free}</p></div>
<figure class="win"><figcaption class="bar">${mark}${t.film}</figcaption><video controls playsinline preload="none" width="1280" height="720" poster="${up}film-${lang}.webp" aria-label="${t.film}"><source src="${up}film-${lang}.mp4" type="video/mp4"></video></figure></section>
<section class="in" id="why"><h2>${t.whyH}</h2>
<div class="scroll" tabindex="0" role="region" aria-label="${t.whyH}"><table><thead><tr><td></td>${t.table.heads.map((h) => `<th scope="col">${h}</th>`).join('')}</tr></thead><tbody>${t.table.rows.map(row).join('')}</tbody></table></div>
<div class="stats"><div><p class="num">${t.err[0]}</p><h3>${t.errH}</h3><div class="err"><span>Hovirka</span><i></i></div><div class="err"><span>Apple, ${t.err[1]}</span><i></i></div><p class="s">${t.src}</p></div><div><p class="num">${t.fast}</p><h3>${t.fastH}</h3><p>${t.fastP}</p></div><div><p class="num">${t.key}</p><h3>${t.keyH}</h3><p>${t.keyP}</p></div></div></section>
<section class="in" id="guide"><h2>${t.guideH}</h2><p class="p">${t.guideP}</p>
<div class="win guide"><div class="bar">${mark}Hovirka</div><div class="body"><div class="menu" id="menu">${t.features.map((f, i) => `<button type="button" aria-pressed="${!i}">${esc(f.n)}<small hidden>${t.off}</small></button>`).join('')}</div>
<div class="show"><div class="row"><div><h3 id="n">${first.n}</h3><p class="s" id="w">${first.w}</p></div><span class="s" id="state" aria-hidden="true">${t.on}</span><button type="button" class="sw" id="sw" role="switch" aria-checked="true" aria-label="${first.n}"><i></i></button></div>
<div class="opts" id="opts"></div>
<div class="stage" id="stage" hidden><small id="key"></small><b id="said"></b>${wave}</div>
<div class="paper"><div class="bar"><span id="app">${first.a}</span></div><p id="typed" aria-hidden="true" hidden></p><p class="s" id="none" hidden>${t.noTalk}</p><dl id="lines">${first.l[0].map(([who, said]) => `<dt>${who}</dt><dd>${said}</dd>`).join('')}</dl></div><p class="seen" id="heard" aria-live="polite"></p></div></div></div>
<p class="s more">${t.more}</p></section>
<section class="in get" id="get"><div><h2>${t.getH}</h2><p class="p">${t.getP}</p><h3 class="uns">${t.unsH}</h3><p>${t.unsP}</p></div><div class="list">${['win', 'mac', 'lin'].map(item).join('')}</div></section>
</main>
<footer><div class="in"><a href="${code}">${t.code}</a><a href="${code}/blob/main/LICENSE">${t.lic}</a><span>${t.voices}</span></div></footer>
<script>${script}</script>
</body>
</html>
`;
}

rmSync(out, { recursive: true, force: true });
mkdirSync(join(out, 'uk'), { recursive: true });
for (const lang of ['en', 'uk']) {
  const html = page(lang);
  writeFileSync(join(out, lang === 'uk' ? 'uk/index.html' : 'index.html'), html);
  console.log(lang, 'page', html.length, 'characters,', gzipSync(html).length, 'bytes sent');
  for (const kind of ['webp', 'mp4']) existsSync(join(here, 'assets', `film-${lang}.${kind}`)) ? copyFileSync(join(here, 'assets', `film-${lang}.${kind}`), join(out, `film-${lang}.${kind}`)) : console.log('missing', `film-${lang}.${kind}`);
}
copyFileSync(join(here, '../res/icon.svg'), join(out, 'icon.svg'));
