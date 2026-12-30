// What the Rust app offers the native windows: see macos_bridge.rs. Strings it returns are freed with tad_free.
#include <stdbool.h>
#include <stdint.h>

char *tad_state(void);
char *tad_languages(void);
char *tad_microphones(void);
void tad_free(char *text);

void tad_set_key(int32_t index, int32_t key);
void tad_add_language(const char *code);
void tad_remove_language(int32_t index);
void tad_set_mic(const char *id);
void tad_set_live(bool on);
void tad_set_words(const char *text);
void tad_set_snippets(const char *text);
void tad_set_rules(const char *text);
void tad_set_hands_free(bool on);
void tad_set_commands(bool on);
void tad_set_fillers(bool on);
void tad_set_undo_key(int32_t key);
void tad_set_cloud(bool on);
void tad_read_key(void);
void tad_save_key(const char *key);
void tad_remove_key(void);
bool tad_set_autostart(bool on);
void tad_set_paused(bool on);
void tad_retry(int32_t index);
void tad_delete_unused(void);
void tad_ask_permission(int32_t need);
void tad_quit(void);
