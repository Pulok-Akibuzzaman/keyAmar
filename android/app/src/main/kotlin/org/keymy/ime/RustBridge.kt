package org.keymy.ime

import org.json.JSONObject

data class KeyProcessResult(
    val consumed: Boolean,
    val preedit: String,
    val commit: String,
)

/**
 * Thin JNI bridge to Rust `libkeymy_android.so`.
 * All typing logic and offline word suggestions stay in `keymy-core`.
 */
object RustBridge {
    init {
        System.loadLibrary("keymy_android")
        nativeInit()
    }

    private external fun nativeInit(): String
    private external fun nativeProcessKey(keyCode: Int, shift: Boolean): String
    private external fun nativeGetSuggestions(partial: String): Array<String>
    private external fun nativeSwitchLayout(layoutName: String): Boolean
    private external fun nativeCommit(): String
    private external fun nativeReset()

    fun processKey(keyCode: Int): String {
        return nativeProcessKey(keyCode, false)
    }

    fun processKeyStructured(keyCode: Int, shift: Boolean = false): KeyProcessResult {
        val raw = nativeProcessKey(keyCode, shift)
        val obj = JSONObject(raw)
        return KeyProcessResult(
            consumed = obj.optBoolean("consumed", false),
            preedit = obj.optString("preedit", ""),
            commit = obj.optString("commit", ""),
        )
    }

    fun getSuggestions(partial: String): List<String> {
        return nativeGetSuggestions(partial).toList()
    }

    fun switchLayout(layoutName: String): Boolean {
        return nativeSwitchLayout(layoutName)
    }

    fun commit(): String = nativeCommit()

    fun reset() = nativeReset()
}
