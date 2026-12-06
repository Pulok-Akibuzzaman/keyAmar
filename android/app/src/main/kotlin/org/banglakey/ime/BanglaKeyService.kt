package org.banglakey.ime

import android.inputmethodservice.InputMethodService
import android.view.LayoutInflater
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView

/**
 * Thin Android InputMethodService delegating all phonetic, fixed-layout,
 * Unicode conjunct, and offline suggestion logic to Rust (`RustBridge`).
 */
class BanglaKeyService : InputMethodService() {

    private var rootView: View? = null
    private var candidateContainer: LinearLayout? = null
    private var emojiPanel: View? = null
    private var isShiftActive: Boolean = false

    override fun onCreate() {
        super.onCreate()
        val prefs = getSharedPreferences("banglakey_prefs", MODE_PRIVATE)
        val layout = prefs.getString("layout", "avro-phonetic") ?: "avro-phonetic"
        RustBridge.switchLayout(layout)
    }

    override fun onCreateInputView(): View {
        val inflater = LayoutInflater.from(this)
        val view = inflater.inflate(R.layout.keyboard_view, null)
        rootView = view
        candidateContainer = view.findViewById(R.id.candidate_bar_items)
        emojiPanel = view.findViewById(R.id.emoji_panel_root)

        wireLetterButtons(view)
        wireActionButtons(view)
        return view
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        RustBridge.reset()
        ClipboardStore.recordCurrentSystemClipboard(this)
        refreshSuggestions("")
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        val pending = RustBridge.commit()
        if (pending.isNotEmpty()) {
            currentInputConnection?.commitText(pending, 1)
        }
        super.onFinishInputView(finishingInput)
    }

    private fun wireLetterButtons(view: View) {
        val keys = listOf(
            R.id.key_q to 'q', R.id.key_w to 'w', R.id.key_e to 'e', R.id.key_r to 'r',
            R.id.key_t to 't', R.id.key_y to 'y', R.id.key_u to 'u', R.id.key_i to 'i',
            R.id.key_o to 'o', R.id.key_p to 'p',
            R.id.key_a to 'a', R.id.key_s to 's', R.id.key_d to 'd', R.id.key_f to 'f',
            R.id.key_g to 'g', R.id.key_h to 'h', R.id.key_j to 'j', R.id.key_k to 'k',
            R.id.key_l to 'l',
            R.id.key_z to 'z', R.id.key_x to 'x', R.id.key_c to 'c', R.id.key_v to 'v',
            R.id.key_b to 'b', R.id.key_n to 'n', R.id.key_m to 'm',
        )
        for ((id, ch) in keys) {
            view.findViewById<Button?>(id)?.setOnClickListener {
                val outChar = if (isShiftActive) ch.uppercaseChar() else ch
                handleKey(outChar.code)
                if (isShiftActive) isShiftActive = false
            }
        }
    }

    private fun wireActionButtons(view: View) {
        view.findViewById<Button?>(R.id.key_shift)?.setOnClickListener {
            isShiftActive = !isShiftActive
        }
        view.findViewById<Button?>(R.id.key_backspace)?.setOnClickListener {
            handleKey(-5)
        }
        view.findViewById<Button?>(R.id.key_space)?.setOnClickListener {
            handleKey(' '.code)
        }
        view.findViewById<Button?>(R.id.key_enter)?.setOnClickListener {
            val pending = RustBridge.commit()
            if (pending.isNotEmpty()) {
                currentInputConnection?.commitText(pending, 1)
            }
            sendDownUpKeyEvents(android.view.KeyEvent.KEYCODE_ENTER)
            refreshSuggestions("")
        }
        view.findViewById<Button?>(R.id.key_emoji_toggle)?.setOnClickListener {
            val panel = emojiPanel ?: return@setOnClickListener
            panel.visibility = if (panel.visibility == View.VISIBLE) View.GONE else View.VISIBLE
        }
        view.findViewById<Button?>(R.id.emoji_dari)?.setOnClickListener {
            currentInputConnection?.commitText("।", 1)
        }
        view.findViewById<Button?>(R.id.emoji_taka)?.setOnClickListener {
            currentInputConnection?.commitText("৳", 1)
        }
        view.findViewById<Button?>(R.id.emoji_smile)?.setOnClickListener {
            currentInputConnection?.commitText("😊", 1)
        }
    }

    private fun handleKey(codePoint: Int) {
        val ic = currentInputConnection ?: return
        val res = RustBridge.processKeyStructured(codePoint, isShiftActive)
        if (!res.consumed && codePoint == -5) {
            ic.deleteSurroundingText(1, 0)
            refreshSuggestions("")
            return
        }
        if (res.commit.isNotEmpty()) {
            ic.commitText(res.commit, 1)
            refreshSuggestions("")
        } else if (res.preedit.isNotEmpty()) {
            ic.setComposingText(res.preedit, 1)
            refreshSuggestions(res.preedit)
        } else {
            ic.setComposingText("", 1)
            refreshSuggestions("")
        }
    }

    private fun refreshSuggestions(partial: String) {
        val bar = candidateContainer ?: return
        bar.removeAllViews()
        if (partial.isEmpty()) return

        for (word in RustBridge.getSuggestions(partial)) {
            val tv = TextView(this).apply {
                text = word
                setPadding(24, 12, 24, 12)
                textSize = 16f
                setOnClickListener {
                    RustBridge.reset()
                    currentInputConnection?.commitText("$word ", 1)
                    refreshSuggestions("")
                }
            }
            bar.addView(tv)
        }
    }
}
