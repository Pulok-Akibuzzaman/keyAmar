package org.banglakey.ime

import android.content.ClipboardManager
import android.content.Context

/**
 * Strictly local-only clipboard history kept in app volatile memory.
 * Never persisted to external storage, never synced, never uploaded.
 */
object ClipboardStore {
    private const val MAX_ITEMS = 20
    private val history = ArrayDeque<String>(MAX_ITEMS)

    fun recordCurrentSystemClipboard(context: Context) {
        val mgr = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
        val clip = mgr.primaryClip ?: return
        if (clip.itemCount <= 0) return
        val text = clip.getItemAt(0).coerceToText(context)?.toString()?.trim().orEmpty()
        if (text.isEmpty()) return
        history.remove(text)
        if (history.size >= MAX_ITEMS) {
            history.removeLast()
        }
        history.addFirst(text)
    }

    fun items(): List<String> = history.toList()

    fun clear() {
        history.clear()
    }
}
