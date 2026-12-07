package org.keymy.ime

object RustBridge {
    init {
        System.loadLibrary("keymy_android")
    }

    external fun nativeInit(): String
    external fun nativeProcessKey(keyCode: Int, shift: Boolean): String
    external fun nativeGetSuggestions(partial: String): Array<String>
    external fun nativeSwitchLayout(layoutName: String): Boolean
    external fun nativeCommit(): String
    external fun nativeReset()

    // Glide typing, smart grapheme backspace, spacebar drag, bigrams, macros & local vocab
    external fun nativeProcessGlidePath(xs: FloatArray, ys: FloatArray): Array<String>
    external fun nativeSmartBackspaceCommitted(textBeforeCursor: String): Int
    external fun nativeSpacebarDragStep(deltaXPx: Float, thresholdPx: Float): Int
    external fun nativePredictNextWords(): Array<String>
    external fun nativeAddMacro(trigger: String, expansion: String): Boolean
    external fun nativeExportVocabJson(): String
    external fun nativeImportVocabJson(vocabJson: String): Boolean
}
