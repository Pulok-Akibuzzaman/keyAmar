#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct KeyMyFcitxHandle KeyMyFcitxHandle;

typedef struct KeyMyFfiResult {
    bool consumed;
    char *preedit_utf8;
    char *commit_utf8;
    char *suggestions_tsv_utf8;
    size_t selected_index;
} KeyMyFfiResult;

KeyMyFcitxHandle *keymy_fcitx5_create(const char *layout_id_utf8);
void keymy_fcitx5_destroy(KeyMyFcitxHandle *handle);
bool keymy_fcitx5_switch_layout(KeyMyFcitxHandle *handle, const char *layout_id_utf8);
KeyMyFfiResult keymy_fcitx5_process_key(
    KeyMyFcitxHandle *handle,
    uint32_t keysym,
    bool shift,
    bool ctrl,
    bool alt,
    bool alt_gr
);
KeyMyFfiResult keymy_fcitx5_select_candidate(KeyMyFcitxHandle *handle, size_t index);
KeyMyFfiResult keymy_fcitx5_commit(KeyMyFcitxHandle *handle);
void keymy_fcitx5_reload_layouts(KeyMyFcitxHandle *handle);
void keymy_fcitx5_reset(KeyMyFcitxHandle *handle);
void keymy_fcitx5_free_result(KeyMyFfiResult result);

#ifdef __cplusplus
}
#endif
