# Сховище ключа

Твої файли: `src/platform/windows/secret.rs`, `src/platform/macos_secret.rs`, `src/platform/linux/secret.rs`. Тест: `src/accept/secret.rs`.

Ключ API зберігає система, а не `settings.ini`. `secret(name)` читає, `set_secret(name, Some(value))` записує або замінює, `set_secret(name, None)` видаляє; якщо видаляти нічого, це не помилка. Імена записів починаються з «Hovirka», щоб людина впізнала їх у системі.

- **Windows**: `CredReadW`, `CredWriteW`, `CredDeleteW`, тип GENERIC, `CRED_PERSIST_LOCAL_MACHINE`. Можливості `windows-sys` уже ввімкнено. Прочитане звільняй `CredFree`.
- **macOS**: Keychain через Security.framework, власні `extern "C"`, без нових залежностей. Програму `security` не використовуй: ключ було б видно в її аргументах.
- **Linux**: `secret-tool` (libsecret), значення через стандартний ввід. Якщо програми немає, помилка каже, що встановити. Не зависай, якщо сховище заблоковане й ніхто не відповідає: обмеж час.

Значення ніколи не потрапляє в помилки, журнал чи аргументи. macOS і Linux тут не збираються: пиши обережно, звіряй сигнатури з документацією і скажи у звіті, що не перевірено.
