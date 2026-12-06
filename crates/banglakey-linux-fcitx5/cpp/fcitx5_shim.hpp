#pragma once

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct BanglaKeyFcitxHandle BanglaKeyFcitxHandle;

typedef struct BanglaKeyFfiResult {
    bool consumed;
    char *preedit_utf8;
    char *commit_utf8;
    char *suggestions_tsv_utf8;
} BanglaKeyFfiResult;

BanglaKeyFcitxHandle *banglakey_fcitx5_create(const char *layout_id_utf8);
void banglakey_fcitx5_destroy(BanglaKeyFcitxHandle *handle);
bool banglakey_fcitx5_switch_layout(BanglaKeyFcitxHandle *handle, const char *layout_id_utf8);
BanglaKeyFfiResult banglakey_fcitx5_process_key(
    BanglaKeyFcitxHandle *handle,
    uint32_t keysym,
    bool shift,
    bool ctrl,
    bool alt,
    bool alt_gr
);
BanglaKeyFfiResult banglakey_fcitx5_commit(BanglaKeyFcitxHandle *handle);
void banglakey_fcitx5_reset(BanglaKeyFcitxHandle *handle);
void banglakey_fcitx5_free_result(BanglaKeyFfiResult result);

#ifdef __cplusplus
}
#endif
