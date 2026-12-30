# Диктувати однією мовою, друкувати іншою (стан на 30.12.2026)

**Порада: робити, але малою необов'язковою функцією і лише після короткої перевірки рушія.** Моделі Firefox Translations з рушієм [fxtranslate](https://crates.io/crates/fxtranslate) (Rust) підходять за розміром і ліцензією. Пам'ять може подвоїтися, а рушій ще сирий.

## Моделі

МБ = 10⁶ байтів. «Вага у програмі» значить, чи можна роздавати з програмою під Apache 2.0, зокрема комерційно.

| Модель | Розмір | Пам'ять, швидкість на CPU | Ліцензія, вага у програмі |
|---|---|---|---|
| **Firefox (Bergamot)** | завантаження [uk→en 14, en→uk 24, pl→en 24, en→pl 24 МБ](https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models-v2/records); розпаковані 22–37 МБ | див. нижче | [MPL 2.0](https://github.com/mozilla/translations/blob/main/README.md). Так: MPL [можна поєднувати з Apache](https://www.mozilla.org/en-US/MPL/2.0/FAQ/), зберігши ліцензію моделей |
| **Opus-MT** | [305 МБ](https://huggingface.co/Helsinki-NLP/opus-mt-uk-en/tree/main) (PyTorch); [ONNX int8 ≈110 МБ](https://huggingface.co/Xenova/opus-mt-uk-en/tree/main/onnx) | en→de, int8, 4 потоки Xeon: [696 токенів/с, 516 МБ](https://github.com/OpenNMT/CTranslate2#benchmarks) | [Apache 2.0 або CC BY 4.0](https://github.com/Helsinki-NLP/Opus-MT#readme). Так, із зазначенням авторства |
| **NLLB-200 600M** | [int8 623 МБ](https://huggingface.co/JustFrederik/nllb-200-distilled-600M-ct2-int8/tree/main) | [4438 МБ у fp32](https://huggingface.co/qvac/TranslatePsy-EuroNano) (чужий замір); для int8 не знайшов | [CC BY-NC 4.0](https://huggingface.co/facebook/nllb-200-distilled-600M). **Ні** |
| **MADLAD-400 3B** | [GGUF q2k 965 МБ](https://huggingface.co/google/madlad400-3b-mt/tree/main), [CT2 int8 2,95 ГБ](https://huggingface.co/Nextcloud-AI/madlad400-3b-mt-ct2-int8/tree/main) | не знайшов | [Apache 2.0](https://huggingface.co/google/madlad400-3b-mt). Так, але завелика |

**Новіше:**
- [Hy-MT3 1.8B](https://huggingface.co/tencent/Hy-MT3-1.8B) (11.2026): 102 мови з uk і pl, [Apache 2.0](https://huggingface.co/tencent/Hy-MT3-1.8B/blob/main/LICENSE.txt), але [Q4 1,35 ГБ](https://huggingface.co/tencent/Hy-MT3-1.8B-GGUF/tree/main). Перевага над комерційними перекладачами є лише заявою авторів.
- [Hy-MT2 1.8B, 1,25 біта](https://huggingface.co/tencent/Hy-MT2-1.8B-1.25Bit-GGUF): 440 МБ, але потребує [ще не прийнятої на час їхнього опису зміни llama.cpp](https://github.com/ggml-org/llama.cpp/pull/22836) (чи прийнята тепер, не перевіряв).
- Стару HY-MT1.5 брати не можна: [її ліцензія не діє в ЄС, Британії та Південній Кореї](https://huggingface.co/tencent/HY-MT1.5-1.8B/blob/main/License.txt).
- [TranslateGemma 4B](https://huggingface.co/google/translategemma-4b-it): [8,6 ГБ](https://huggingface.co/google/translategemma-4b-it/tree/main), [умови Gemma](https://ai.google.dev/gemma/terms) з обмеженнями використання.
- [TranslatePsy-EuroNano](https://huggingface.co/qvac/TranslatePsy-EuroNano) (Bergamot, Apache 2.0): у списку мов немає uk і pl.

## Якість

COMET-22 ×100, більше краще. Набори FLORES200-plus / WMT24++. Це [оцінки самої Mozilla](https://mozilla.github.io/translations/final-evals/) ([сирі дані](https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data/db/db.sqlite)); Google тут лише орієнтир.

| Напрям | Firefox | Opus-MT | NLLB 600M | Google (онлайн) |
|---|---|---|---|---|
| uk→en | 84,6 / 78,7 | 81,6 / 71,6 | немає / 75,2 | 88,5 / 84,0 |
| en→uk | 87,9 / 78,3 | 81,6 / 66,4 | 84,0 / 70,8 | 91,6 / 86,2 |
| pl→en | 84,7 / 80,1 | 83,8 / 77,0 | 84,1 / 75,7 | 87,2 / 83,7 |
| en→pl | 86,8 / 77,8 | не оцінено | 83,6 / 70,6 | 91,2 / 85,8 |

**uk↔pl.** Прямої моделі Firefox у [реєстрі](https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data/db/models.json) немає, лише через англійську; якості такого ланцюжка не знайшов. Прямі Opus-MT, BLEU / chrF:
- [uk→pl](https://huggingface.co/Helsinki-NLP/opus-mt-uk-pl): 49,9 / 0,685 на Tatoeba (короткі прості речення);
- [pl→uk](https://huggingface.co/Helsinki-NLP/opus-mt-pl-uk): 47,1 / 0,665 там само;
- більші [zle→zlw](https://huggingface.co/Helsinki-NLP/opus-mt-tc-big-zle-zlw) і [zlw→zle](https://huggingface.co/Helsinki-NLP/opus-mt-tc-big-zlw-zle): на FLORES101 лише 18,8 / 0,488 (uk→pl) і 18,3 / 0,483 (pl→uk).

Для MADLAD по цих напрямах чисел не знайшов. NLLB має для uk↔en [chrF++ 61,1 (uk→en) і 50,5 (en→uk)](https://dl.fbaipublicfiles.com/large_objects/nllb/models/nllb_200_dense_distill_600m/metrics.csv), але через ліцензію це неважливо.

**Ніхто з цих джерел не міряв переклад розпізнаного мовлення.** Помилки розпізнавання переходитимуть у переклад, і їх важче помітити.

## Пам'ять і швидкість Firefox

Заміри [автора fxtranslate](https://github.com/gregtatum/translations/blob/inference-rs/inference-rs/benchmarks.md), Apple Silicon, модель en→ru 28 МіБ:
- 1267 слів/с в один потік, 149 МіБ усталеної пам'яті, пік 164 МіБ (суцільний переклад великого тексту);
- одне коротке речення: [32 мс декодування](https://github.com/gregtatum/translations/blob/inference-rs/inference-rs/notes/11-threading-opportunities.md).

[Живої купи після завантаження близько 89 МБ на модель](https://github.com/gregtatum/translations/blob/inference-rs/inference-rs/pivot-translations.md), ланцюжок із двох близько 178 МБ. Отже, до нинішніх 65–85 МБ додасться приблизно стільки ж або вдвічі більше (для меншої uk→en, мабуть, менше). Замірів на x86, для моделей uk/pl і часу завантаження не знайшов.

## Чим запускати з Rust

| Рушій | Для чого | Додасть до програми | Зауваги |
|---|---|---|---|
| [fxtranslate](https://crates.io/crates/fxtranslate) 0.5.1, MPL 2.0 | Firefox | моя оцінка: до 2 МБ (весь [Python-пакет 1,4–1,7 МБ](https://pypi.org/project/fxtranslate/#files)) | Rust і трохи C++ |
| [bergamot-translator](https://github.com/browsermt/bergamot-translator), MPL 2.0 | Firefox | не знайшов | C++/CMake, останні зміни 2024; готова обгортка [translator-rs](https://github.com/DavidVentura/translator-rs) (MIT) |
| [ct2rs](https://github.com/jkawamoto/ctranslate2-rs), MIT | Opus, NLLB, MADLAD | орієнтир: [пакет CTranslate2 2–31 МБ](https://pypi.org/project/ctranslate2/#files), залежно від системи | CMake і C++ |
| [ort](https://github.com/pykeio/ort) (ONNX Runtime) | Opus ONNX | орієнтир: [пакет 16–28 МБ](https://pypi.org/project/onnxruntime/#files) | цикл генерації писати самим |
| llama.cpp | Hy-MT | не знайшов | модель усе одно завелика |

Зараз локальна release-збірка для Windows має 14,3 МБ, інсталятор 8,4 МБ.

**Ризики fxtranslate** (з коду, не запускав):
- Ядро ARM [збирається з i8mm](https://github.com/gregtatum/translations/blob/inference-rs/inference-rs/crates/fxtranslate/build.rs), а перевірки процесора під час роботи я не знайшов. [Apple A14, основа M1, i8mm не має](https://github.com/llvm/llvm-project/blob/main/llvm/lib/Target/AArch64/AArch64Processors.td). Тож на M1 і частині ARM Linux програма, ймовірно, впаде.
- На x86 [потрібен AVX2](https://github.com/gregtatum/translations/blob/inference-rs/inference-rs/gemm-backends.md).
- Windows пакет має, але в [CI з тестами ядра](https://github.com/gregtatum/translations/blob/inference-rs/.github/workflows/inference-rs.yml) її немає. Прапорець `-mavx2` не для MSVC, тож можливий тихий повільний режим.
- Проєкт молодий і [написаний значною мірою ШІ під наглядом фахівця](https://github.com/gregtatum/translations/blob/inference-rs/inference-rs/benchmarks.md).

## Найменша перша версія

**0. Перевірка до будь-якого інтерфейсу.** Зібрати fxtranslate на Windows, Intel/M-Mac і Linux; перекласти uk→en і pl→en з десятки справжніх диктовок. Пропоную йти далі, якщо речення на 20 слів перекладається швидше за 150 мс, пам'яті додається не більш як 100 МБ і M1 не падає (своя перевірка процесора або скалярний режим; його швидкість теж заміряти).

**1. Лише в англійську:** uk→en і pl→en, одна модель на клавішу, без ланцюжків.
- Перемикач біля клавіші: «Друкувати англійською». За замовчуванням вимкнено, і тоді нічого не завантажується й не займає пам'яті.
- Переклад фінального тексту по реченнях; напис під час мовлення лишається оригіналом.
- Модель (+[14 або 24 МБ](https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models-v2/records)) копіювати у свій реліз `models` із SHA-256. Автор fxtranslate [радить не покладатися на сервери Mozilla](https://crates.io/crates/fxtranslate).
- Якщо перекласти не вдалося, надрукувати оригінал і сказати про це.

**Пізніше:** en→uk; uk→pl ланцюжком ([≈38 МБ](https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models-v2/records), дві моделі в пам'яті) лише після перевірки якості людиною.

**Відкласти все**, якщо перевірка не пройде: ct2rs з Opus-MT дає гіршу якість за більший розмір.
