// Every text of the site, in both languages. The features go from the biggest to the smallest.
export const files = { win: 'Hovirka-Setup.exe', mac: 'Hovirka.dmg', lin: 'hovirka_amd64.deb', tar: 'hovirka-linux-x86_64.tar.gz' };

export const words = {
  uk: {
    title: 'Hovirka: диктування без інтернету', about: 'Говори, а Hovirka надрукує в будь-якій програмі. Працює без інтернету, безкоштовна, з відкритим кодом. Для Windows, macOS і Linux.',
    nav: ['Переваги', 'Що вона вміє', 'Завантажити'], skip: 'До змісту',
    h1: 'Говори. Hovirka надрукує.', lead: 'Затисни клавішу, скажи, відпусти. Текст з’явиться там, де курсор, у будь-якій програмі.', free: 'Безкоштовна, з відкритим кодом', film: 'Ролик про Hovirka, 60 секунд',
    whyH: 'Чому саме Hovirka',
    table: {
      heads: ['Hovirka', 'Голосове введення Windows', 'Хмарні сервіси', 'Програми на Whisper'],
      rows: [
        ['Працює без інтернету', 'Так', 'Ні', 'Ні', 'Так'],
        ['Голос лишається на комп’ютері', 'Так', 'Ні', 'Ні', 'Так'],
        ['Живі слова, поки говориш', 'Так', 'Так', 'Деякі', 'Відрізками по 30 с'],
        ['Завантаження', '30–40 МБ на мову', 'Немає', 'Сама програма', '75 МБ – 2,9 ГБ'],
        ['Швидкість залежить від', 'Процесора', 'Інтернету', 'Інтернету', 'Відеокарти й моделі'],
        ['Ціна', 'Безкоштовно', 'Безкоштовно', 'Часто підписка', 'По-різному'],
      ],
    },
    errH: 'помилкових слів українською', err: ['6,5%', '12,9%'], src: 'Частка помилкових слів, менше краще. Дані автора моделі tinyasr.',
    fast: '0,3 с', fastH: 'або швидше, і текст готовий', fastP: 'Розпізнає, поки ти говориш. Не чекає ні на інтернет, ні на відеокарту.',
    key: '94 мови', keyH: 'і в кожної своя клавіша', keyP: 'Мову не треба вгадувати, тож і помилитися з нею не можна.',
    guideH: 'Спробуй, що вона вміє', guideP: 'Вибери функцію, натисни клавішу й подивися, що Hovirka зробить зі сказаним. Це лише показ: мікрофон не потрібен.', more: 'Ще є звуки, віхи, виправлення слів, клавіша скасування і 94 мови.',
    on: 'Увімкнено', off: 'Вимкнено', say: 'Ти кажеш', call: 'Онлайн-дзвінок', right: 'правий', hold: 'Натисни й тримай', letgo: 'Тепер відпусти', twice: 'Торкнись двічі', once: 'І ще раз', hears: 'Слухає…', stop: 'Натисни, щоб завершити', without: 'Без цієї функції друкується все, як сказано.', next: 'Далі', back: 'Назад',
    getH: 'Завантаж Hovirka', getP: 'Мови вибереш під час першого запуску, кожна 30–40 МБ.', yours: 'Твоя система', other: 'Інший файл: .tar.gz',
    unsH: 'Програма поки не підписана', unsP: 'Цифровий підпис платний, і його ще немає, тому система першого разу попередить. Код відкритий, і його можна перевірити.',
    os: { win: ['Windows', '10 або 11', 'Натисни «Докладніше», потім «Усе одно запустити».'], mac: ['macOS', '14.6 або новіша', 'Якщо не відкривається, дозволь у System Settings → Privacy & Security.'], lin: ['Linux', 'X11, пакет .deb', 'Встанови пакет. Попередження зазвичай немає.'] },
    code: 'Код на GitHub', lic: 'Ліцензія GPL-3.0', voices: 'Голоси в ролику: ШІ-голоси Respeecher',
    // id, name, what it does, kind and name of the program, a field to fill in, what changed (c) and without it (x),
    // examples: name, said, typed, text before. [..] is what Hovirka changes, ~..~ what it deletes, {} what is filled in.
    features: [
      { id: 'talk', n: 'Розмови', w: 'Онлайн-дзвінок стає текстом. Звук не зберігається.', k: 'call', a: 'Розмови', c: 'Видно, хто що сказав. Підсумок робить ШІ, якщо попросиш.', x: 'Розмова не записується.', v: [
        { n: 'Розмова', l: [['Я', 'Чи встигаємо з макетами до п’ятниці?'], ['Олена', 'Головний екран готовий, лишилися налаштування.'], ['Я', 'Чудово. Покажемо клієнту в п’ятницю.']] },
        { n: 'Підсумок ШІ', l: [['Коротко', 'Макети майже готові, лишилися налаштування.'], ['Домовилися', 'Показати клієнту в п’ятницю.']] }] },
      { id: 'ai', n: 'Переписати з ШІ', w: 'Лише на прохання: через Claude, GPT чи твій сервер, з твоїм ключем.', k: 'chat', a: 'Чат', c: 'Прохання наприкінці не друкується, а виконується.', v: [
        { n: 'Дружніше', s: 'Звіт сьогодні не встигну. [Говірка, зроби дружнім.]', o: '[Привіт! Зі звітом трохи затримуюсь, скоро надішлю.]' },
        { n: 'Коротше', s: 'Звіт сьогодні, на жаль, я вже точно не встигну. [Говірка, зроби коротше.]', o: '[Звіт сьогодні не встигну.]' },
        { n: 'Переклад', s: 'Звіт сьогодні не встигну. [Говірка, переклади англійською.]', o: '[I won’t finish the report today.]' }] },
      { id: 'word', n: 'Власні слова', w: 'Імена й терміни пишуться так, як у тебе.', k: 'chat', a: 'Чат', i: ['Як писати «гітхаб»', 'GitHub'], c: 'Почуте слово замінено на твоє написання.', v: [{ s: 'Відкрий [гітхаб].', o: 'Відкрий [{}].' }] },
      { id: 'cmd', n: 'Голосові команди', w: 'Скажи «новий рядок», «новий абзац» або «скасуй».', k: 'mail', a: 'Лист', c: 'Команда виконалася, а не надрукувалася.', v: [
        { n: 'Новий рядок', s: 'Привіт! [Новий рядок.] Буду о п’ятій.', o: 'Привіт![↵]\nБуду о п’ятій.' },
        { n: 'Скасуй', s: '[Скасуй.]', b: 'Привіт! Буду о п’ятій.', o: '~Привіт! Буду о п’ятій.~' }] },
      { id: 'slang', n: 'Сленг', w: 'Готові набори: IT, ігри, молодіжний, військовий.', k: 'chat', a: 'Чат', c: 'Слово з набору записане правильно.', v: [
        { n: 'пул-реквест', s: 'Глянь мій [пул реквест].', o: 'Глянь мій [пул-реквест].' },
        { n: 'pull request', s: 'Глянь мій [пул реквест].', o: 'Глянь мій [pull request].' }] },
      { id: 'free', n: 'Без рук', w: 'Двічі торкнись клавіші й говори, не тримаючи.', k: 'list', a: 'Список', c: 'Клавішу відпущено, а запис триває.', x: 'Клавішу треба тримати весь час, поки говориш.', v: [{ s: 'Молоко, хліб і дві кави.', o: 'Молоко, хліб і дві кави.' }] },
      { id: 'snip', n: 'Шаблони', w: 'Кажеш коротко, друкується довго.', k: 'mail', a: 'Лист', i: ['Твоє ім’я в підписі', 'Олена Коваль'], c: 'Два слова стали готовим текстом.', v: [{ s: '[Мій підпис.]', o: '[З повагою,\n{}]' }] },
      { id: 'rule', n: 'Правила для програм', w: 'У кожній програмі друкується по-своєму, наприклад у Telegram.', k: 'tg', a: 'Telegram', c: 'Без великої літери на початку й крапки в кінці.', v: [{ s: '[Т]ак, буду за десять хвилин[.]', o: '[т]ак, буду за десять хвилин' }] },
      { id: 'look', n: 'Вигляд', w: 'Теми, розмір і місце напису. Або зовсім без живих слів.', k: 'note', a: 'Нотатки', c: 'Так слова виглядають на екрані, поки говориш.', x: 'Живих слів немає, текст з’являється одразу в програмі.', v: ['Ніч', 'Жарина', 'Ліс', 'Папір'].map((n) => ({ n, s: 'Пишу саме так.', o: 'Пишу саме так.' })) },
      { id: 'fill', n: 'Без «е-е»', w: 'Звуки вагання не друкуються.', k: 'note', a: 'Нотатки', c: '«Е-е» в тексті немає.', v: [{ s: 'Зустріч[, е-е,] о третій.', o: 'Зустріч о третій.' }] },
    ],
  },
  en: {
    title: 'Hovirka: dictation that works offline', about: 'Speak, and Hovirka types it in any app. Works offline, free and open source. For Windows, macOS and Linux.',
    nav: ['Why Hovirka', 'What it does', 'Download'], skip: 'Skip to the content',
    h1: 'Just speak. Hovirka types.', lead: 'Hold a key, speak, let go. The text appears at the cursor, in any app.', free: 'Free and open source', film: 'A film about Hovirka, 60 seconds',
    whyH: 'Why Hovirka',
    table: {
      heads: ['Hovirka', 'Windows voice typing', 'Cloud services', 'Apps built on Whisper'],
      rows: [
        ['Works offline', 'Yes', 'No', 'No', 'Yes'],
        ['Your voice stays on the computer', 'Yes', 'No', 'No', 'Yes'],
        ['Live words while you speak', 'Yes', 'Yes', 'Some', 'In 30-second pieces'],
        ['Download', '30–40 MB per language', 'None', 'The app itself', '75 MB – 2.9 GB'],
        ['Speed depends on', 'Your processor', 'Your connection', 'Your connection', 'Graphics card and model'],
        ['Price', 'Free', 'Free', 'Often a subscription', 'Varies'],
      ],
    },
    errH: 'wrong words in Ukrainian', err: ['6.5%', '12.9%'], src: 'Share of wrong words, lower is better. Published by the author of the tinyasr model.',
    fast: '0.3 s', fastH: 'or less, and the text is ready', fastP: 'It recognizes while you speak. No waiting for a connection or a graphics card.',
    key: '94 languages', keyH: 'and a key for each', keyP: 'Nothing has to guess the language, so nothing can guess it wrong.',
    guideH: 'Try what it does', guideP: 'Pick a feature, press the key and see what Hovirka does with the words. This only shows it: no microphone needed.', more: 'There are also sounds, milestones, word fixes, an undo key and 94 languages.',
    on: 'On', off: 'Off', say: 'You say', call: 'An online call', right: 'Right', hold: 'Press and hold', letgo: 'Now let go', twice: 'Tap twice', once: 'Once more', hears: 'Listening…', stop: 'Press to finish', without: 'Without it, everything is typed just as it was said.', next: 'Next', back: 'Back',
    getH: 'Get Hovirka', getP: 'You choose the languages at the first start, 30–40 MB each.', yours: 'Your system', other: 'Another file: .tar.gz',
    unsH: 'The app isn’t signed yet', unsP: 'A digital signature costs money and it has none so far, so the system warns you the first time. The code is open for anyone to check.',
    os: { win: ['Windows', '10 or 11', 'Choose “More info”, then “Run anyway”.'], mac: ['macOS', '14.6 or later', 'If it won’t open, allow it in System Settings → Privacy & Security.'], lin: ['Linux', 'X11, a .deb package', 'Install the package. There is usually no warning.'] },
    code: 'Code on GitHub', lic: 'GPL-3.0 license', voices: 'Voices in the film: AI voices by Respeecher',
    features: [
      { id: 'talk', n: 'Conversations', w: 'An online call becomes text. The sound is never kept.', k: 'call', a: 'Conversations', c: 'You see who said what. AI sums it up if you ask.', x: 'The conversation isn’t written down.', v: [
        { n: 'Conversation', l: [['Me', 'Are we on time with the mockups for Friday?'], ['Olena', 'The main screen is ready, settings are left.'], ['Me', 'Great. We’ll show the client on Friday.']] },
        { n: 'AI summary', l: [['In short', 'The mockups are almost ready, settings are left.'], ['Agreed', 'Show the client on Friday.']] }] },
      { id: 'ai', n: 'Rewrite with AI', w: 'Only when you ask: through Claude, GPT or your own server, with your key.', k: 'chat', a: 'Chat', c: 'The request at the end is carried out, not typed.', v: [
        { n: 'Friendlier', s: 'The report will be late. [Hovirka, make it friendlier.]', o: '[Just a heads-up: the report will take a little longer!]' },
        { n: 'Shorter', s: 'Unfortunately, I’m afraid the report is going to be late. [Hovirka, make it shorter.]', o: '[The report will be late.]' },
        { n: 'Translation', s: 'The report will be late. [Hovirka, translate it into Spanish.]', o: '[El informe se retrasará.]' }] },
      { id: 'word', n: 'Your own words', w: 'Names and terms are spelled your way.', k: 'chat', a: 'Chat', i: ['How to spell “git hub”', 'GitHub'], c: 'The word it heard is replaced by your spelling.', v: [{ s: 'Open [git hub].', o: 'Open [{}].' }] },
      { id: 'cmd', n: 'Voice commands', w: 'Say “new line”, “new paragraph” or “undo that”.', k: 'mail', a: 'Mail', c: 'The command is carried out, not typed.', v: [
        { n: 'New line', s: 'Hi! [New line.] I’ll be there at five.', o: 'Hi![↵]\nI’ll be there at five.' },
        { n: 'Undo that', s: '[Undo that.]', b: 'Hi! I’ll be there at five.', o: '~Hi! I’ll be there at five.~' }] },
      { id: 'slang', n: 'Slang', w: 'Ready sets: tech, games, internet, business.', k: 'chat', a: 'Chat', c: 'A word from the set is written correctly.', v: [{ s: 'Look at my [pool request].', o: 'Look at my [pull request].' }] },
      { id: 'free', n: 'Hands-free', w: 'Tap the key twice and speak without holding it.', k: 'list', a: 'List', c: 'The key is up, and it still listens.', x: 'The key has to stay down for as long as you speak.', v: [{ s: 'Milk, bread and two coffees.', o: 'Milk, bread and two coffees.' }] },
      { id: 'snip', n: 'Snippets', w: 'Say a little, type a lot.', k: 'mail', a: 'Mail', i: ['Your name in the signature', 'Olena Koval'], c: 'Two words became a ready text.', v: [{ s: '[My signature.]', o: '[Best wishes,\n{}]' }] },
      { id: 'rule', n: 'App rules', w: 'Each program gets its own way of typing, Telegram for example.', k: 'tg', a: 'Telegram', c: 'No capital at the start, no full stop at the end.', v: [{ s: '[Y]es, be there in ten minutes[.]', o: '[y]es, be there in ten minutes' }] },
      { id: 'look', n: 'The look', w: 'Themes, size and place of the words. Or no live words at all.', k: 'note', a: 'Notes', c: 'This is how the words look while you speak.', x: 'No live words: the text goes straight into the program.', v: ['Night', 'Ember', 'Forest', 'Paper'].map((n) => ({ n, s: 'Written my way.', o: 'Written my way.' })) },
      { id: 'fill', n: 'No “um”', w: 'Sounds of hesitation aren’t typed.', k: 'note', a: 'Notes', c: 'There is no “um” in the text.', v: [{ s: 'The meeting is[, um,] at three.', o: 'The meeting is at three.' }] },
    ],
  },
};
