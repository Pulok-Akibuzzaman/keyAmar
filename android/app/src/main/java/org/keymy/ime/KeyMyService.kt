package org.keymy.ime

import android.inputmethodservice.InputMethodService
import android.view.MotionEvent
import android.view.View
import android.view.inputmethod.ExtractedTextRequest
import android.view.inputmethod.InputConnection
import android.widget.Button
import org.json.JSONObject

/**
 * Offline Android InputMethodService backed by `keymy-android` Rust JNI.
 * Zero INTERNET permission, zero telemetry.
 */
class KeyMyService : InputMethodService() {
    private lateinit var vocabStore: LocalVocabStore
    private var spacebarDragStartX: Float = 0f
    private var spacebarDragAccumPx: Float = 0f
    private val glideXs = ArrayList<Float>(64)
    private val glideYs = ArrayList<Float>(64)

    override fun onCreate() {
        super.onCreate()
        RustBridge.nativeInit()
        vocabStore = LocalVocabStore(this)
        vocabStore.loadVocabJson()?.let { RustBridge.nativeImportVocabJson(it) }
        RustBridge.nativeSwitchLayout(vocabStore.getActiveLayout())
    }

    override fun onCreateInputView(): View {
        val root = layoutInflater.inflate(R.layout.keyboard_view, null)
        setupDynamicIsland(root)
        return root
    }

    private fun setupDynamicIsland(root: View) {
        val modePill = root.findViewById<Button>(R.id.island_mode_pill) ?: return
        val expandBtn = root.findViewById<Button>(R.id.island_expand_btn) ?: return
        val expandedPanel = root.findViewById<View>(R.id.island_expanded_panel) ?: return

        val labelForLayout: (String) -> String = { layoutId ->
            when (layoutId) {
                "bijoy-classic" -> "বিজয় • BN"
                "unijoy" -> "ইউনিজয় • BN"
                "probhat" -> "প্রভাত • BN"
                "national-jatiya" -> "জাতীয় • BN"
                else -> "অভ্র • BN"
            }
        }
        modePill.text = labelForLayout(vocabStore.getActiveLayout())

        expandBtn.setOnClickListener {
            val showing = expandedPanel.visibility == View.VISIBLE
            expandedPanel.visibility = if (showing) View.GONE else View.VISIBLE
            expandBtn.text = if (showing) "Panel ▾" else "Panel ▴"
        }

        val bindLayout = { btnId: Int, layoutId: String ->
            root.findViewById<Button>(btnId)?.setOnClickListener {
                RustBridge.nativeSwitchLayout(layoutId)
                vocabStore.setActiveLayout(layoutId)
                modePill.text = labelForLayout(layoutId)
            }
        }
        bindLayout(R.id.island_layout_avro, "avro-phonetic")
        bindLayout(R.id.island_layout_bijoy, "bijoy-classic")
        bindLayout(R.id.island_layout_unijoy, "unijoy")
        bindLayout(R.id.island_layout_probhat, "probhat")
        bindLayout(R.id.island_layout_national, "national-jatiya")
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        super.onFinishInputView(finishingInput)
        val committed = RustBridge.nativeCommit()
        if (committed.isNotEmpty()) {
            currentInputConnection?.commitText(committed, 1)
        }
        vocabStore.saveVocabJson(RustBridge.nativeExportVocabJson())
    }

    fun handleSoftKey(codePoint: Int, shift: Boolean = false) {
        val ic = currentInputConnection ?: return
        if (codePoint == -5) {
            handleSmartBackspace(ic)
            return
        }
        val payload = JSONObject(RustBridge.nativeProcessKey(codePoint, shift))
        val consumed = payload.optBoolean("consumed", false)
        val commit = payload.optString("commit", "")
        val preedit = payload.optString("preedit", "")
        if (commit.isNotEmpty()) {
            ic.commitText(commit, 1)
        } else if (consumed) {
            ic.setComposingText(preedit, 1)
        }
    }

    fun handleSmartBackspace(ic: InputConnection) {
        val payload = JSONObject(RustBridge.nativeProcessKey(-5, false))
        if (payload.optBoolean("consumed", false)) {
            val preedit = payload.optString("preedit", "")
            ic.setComposingText(preedit, 1)
            return
        }
        val before = ic.getTextBeforeCursor(32, 0)?.toString().orEmpty()
        val deleteLen = RustBridge.nativeSmartBackspaceCommitted(before).coerceAtLeast(1)
        ic.deleteSurroundingText(deleteLen, 0)
    }

    fun onGlideTouchEvent(event: MotionEvent, widthPx: Float, heightPx: Float): Array<String> {
        if (widthPx <= 0f || heightPx <= 0f) return emptyArray()
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                glideXs.clear()
                glideYs.clear()
                glideXs.add((event.x / widthPx).coerceIn(0f, 1f))
                glideYs.add((event.y / heightPx).coerceIn(0f, 1f))
            }
            MotionEvent.ACTION_MOVE -> {
                glideXs.add((event.x / widthPx).coerceIn(0f, 1f))
                glideYs.add((event.y / heightPx).coerceIn(0f, 1f))
            }
            MotionEvent.ACTION_UP -> {
                glideXs.add((event.x / widthPx).coerceIn(0f, 1f))
                glideYs.add((event.y / heightPx).coerceIn(0f, 1f))
                return RustBridge.nativeProcessGlidePath(
                    glideXs.toFloatArray(),
                    glideYs.toFloatArray()
                )
            }
        }
        return emptyArray()
    }

    fun onSpacebarDragEvent(event: MotionEvent, stepThresholdPx: Float = 28f) {
        val ic = currentInputConnection ?: return
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                spacebarDragStartX = event.x
                spacebarDragAccumPx = 0f
            }
            MotionEvent.ACTION_MOVE -> {
                val delta = event.x - spacebarDragStartX
                spacebarDragStartX = event.x
                spacebarDragAccumPx += delta
                val steps = RustBridge.nativeSpacebarDragStep(spacebarDragAccumPx, stepThresholdPx)
                if (steps != 0) {
                    spacebarDragAccumPx -= steps * stepThresholdPx
                    val extracted = ic.getExtractedText(ExtractedTextRequest(), 0)
                    val cur = extracted?.selectionStart ?: return
                    val next = (cur + steps).coerceAtLeast(0)
                    ic.setSelection(next, next)
                }
            }
        }
    }
}
