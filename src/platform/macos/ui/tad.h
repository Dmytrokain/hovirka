// What the Rust app offers the native windows: see `bridge`. Strings it returns are freed with tad_free.
#include <stdbool.h>
#include <stdint.h>

char *tad_state(void);
char *tad_languages(void);
char *tad_microphones(void);
void tad_free(char *text);
// A text of the windows in the language of now.
char *tad_tr(const char *text);
// "en", "uk", or anything else for the system's.
void tad_set_ui(const char *code);
void tad_close_tip(const char *id);

void tad_add_language(const char *code);
void tad_remove_language(int32_t index);
void tad_set_mic(const char *id);
// The check of the microphone: it's open only from start to stop or forget, 20 seconds at most. Forget drops what was told.
void tad_mic_start(void);
void tad_mic_stop(void);
void tad_mic_forget(void);
char *tad_mic(void);
// The menu bar icon now, size by size pixels of RGBA. 0 at rest, 1 paused (nothing drawn), 2 drawn, 3 drawn and moving.
int32_t tad_icon(uint8_t *pixels, int32_t size, bool dark);
void tad_set_live(bool on);
void tad_set_hands_free(bool on);
void tad_set_commands(bool on);
void tad_set_fillers(bool on);
void tad_set_greet(bool on);
// One of the four sets of sounds, which is played once.
void tad_set_sounds(int32_t set);
void tad_set_moving(bool on);
void tad_set_milestones(bool on);
void tad_set_cloud(bool on);
// Services are 0 Claude, 1 GPT, 2 the user's own server.
void tad_set_service(int32_t service);
void tad_read_key(void);
void tad_save_key(int32_t service, const char *key);
void tad_remove_key(int32_t service);
void tad_set_server(const char *address);
void tad_set_model(const char *model);
void tad_test(const char *key);
void tad_set_name(const char *name);
void tad_say_name(const char *lang);
bool tad_set_autostart(bool on);
void tad_set_paused(bool on);
void tad_retry(int32_t index);
void tad_delete_unused(void);
void tad_ask_permission(int32_t need);
void tad_quit(void);

// Choosing a hotkey. A slot is a language's place, or -1 for undoing.
void tad_record(int32_t slot);
void tad_record_stop(void);
void tad_swap_keys(void);
void tad_reset_key(int32_t slot);

// The settings with these words, as JSON.
char *tad_find(const char *typed);

// The words. A removed one gives its place, to be brought back to; -1 if it wasn't there.
bool tad_add_word(const char *word, const char *sounds);
bool tad_paste_words(const char *text);
int32_t tad_remove_word(const char *entry);
void tad_restore_word(const char *entry, int32_t at);
// The open programs that have no rules yet. It may take a while: not on the main thread.
char *tad_open_apps(void);

// The snippets and the app rules. Rules are 0 no full stop, 1 no capital, 2 in one line.
bool tad_add_snippet(const char *phrase, const char *text);
void tad_remove_snippet(const char *entry);
bool tad_add_rule(const char *app);
void tad_switch_rule(const char *app, int32_t rule, bool on);
void tad_remove_rule(const char *app);

// What can be remembered from a corrected text, and words to add, one in each line.
char *tad_suggest(const char *typed, const char *corrected);
void tad_add_words(const char *text);

// The user's own styles, "name = how" in each line.
void tad_set_styles(const char *text);
char *tad_style_error(const char *name, const char *how);
void tad_try_style(const char *name, const char *how);

// The ready sets of slang, each by its id. What the user adds is a word, or "how it sounds = how to write it".
char *tad_slang_set(const char *id);
void tad_slang_switch(const char *id, bool on);
void tad_slang_latin(const char *id, bool on);
void tad_slang_leave_out(const char *id, const char *word, bool out);
void tad_slang_all_back(const char *id);
bool tad_slang_can_add(const char *id, const char *typed);
void tad_slang_add(const char *id, const char *typed);
void tad_slang_remove(const char *id, const char *entry);

// The look. Names and values are those of the settings file.
char *tad_looks(void);
void tad_set_look(const char *name, const char *value);
void tad_reset_look(void);

// The stage of the tour (window 0) and of "What's new" (window 1).
void tad_stage_open(int32_t window, int32_t group, bool still, bool fresh);
void tad_stage_play(int32_t window, int32_t demo);
void tad_stage_press(int32_t window);
void tad_stage_release(int32_t window);
char *tad_stage_view(int32_t window, const char *say, const char *types);
