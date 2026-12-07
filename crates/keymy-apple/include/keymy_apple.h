#ifndef KEYMY_APPLE_H
#define KEYMY_APPLE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct KeyMyAppleSession KeyMyAppleSession;

typedef struct KeyMyAppleResult {
    bool consumed;
    char *preedit_utf8;
    char *commit_utf8;
    char *auxiliary_utf8;
    char *suggestions_tsv_utf8;
    size_t selected_index;
} KeyMyAppleResult;

typedef struct KeyMyAppleStats {
    uint64_t words_committed;
    uint64_t bangla_chars_committed;
    uint64_t autocorrects_applied;
} KeyMyAppleStats;

KeyMyAppleSession *keymy_apple_create(const char *layout_id_utf8);
void keymy_apple_destroy(KeyMyAppleSession *session);
bool keymy_apple_switch_layout(KeyMyAppleSession *session, const char *layout_id_utf8);

KeyMyAppleResult keymy_apple_process_key(
    KeyMyAppleSession *session,
    const char *key_utf8,
    bool shift,
    bool ctrl,
    bool alt
);
KeyMyAppleResult keymy_apple_backspace(KeyMyAppleSession *session);
size_t keymy_apple_smart_backspace_committed_utf16(const char *text_before_cursor_utf8);
KeyMyAppleResult keymy_apple_move_selection(KeyMyAppleSession *session, int32_t delta);
KeyMyAppleResult keymy_apple_select_candidate(KeyMyAppleSession *session, size_t index);
char *keymy_apple_commit(KeyMyAppleSession *session);
void keymy_apple_reset(KeyMyAppleSession *session);

char *keymy_apple_predict_next_tsv(KeyMyAppleSession *session, size_t limit);
bool keymy_apple_add_macro(
    KeyMyAppleSession *session,
    const char *trigger_utf8,
    const char *expansion_utf8
);
char *keymy_apple_export_vocab_json(KeyMyAppleSession *session);
bool keymy_apple_import_vocab_json(KeyMyAppleSession *session, const char *json_utf8);
void keymy_apple_set_config(
    KeyMyAppleSession *session,
    bool preview_enabled,
    bool autocorrect_enabled,
    bool ascii_digits,
    bool english_passthrough,
    bool bijoy_ansi_output
);
KeyMyAppleStats keymy_apple_get_stats(KeyMyAppleSession *session);
char *keymy_apple_unicode_to_bijoy(const char *text_utf8);
char *keymy_apple_bijoy_to_unicode(const char *text_utf8);
char *keymy_apple_spellcheck_summary(const char *text_utf8);

void keymy_apple_free_result(KeyMyAppleResult result);
void keymy_apple_free_string(char *ptr);

#ifdef __cplusplus
}
#endif

#endif /* KEYMY_APPLE_H */
