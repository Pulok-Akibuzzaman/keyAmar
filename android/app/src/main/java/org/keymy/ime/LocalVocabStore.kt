package org.keymy.ime

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper

/**
 * 100% offline local SQLite + SharedPreferences store for user-learned Bangla
 * vocabulary and bigram frequencies. Never synced or transmitted over any network.
 */
class LocalVocabStore(context: Context) :
    SQLiteOpenHelper(context, "keymy_local_vocab.db", null, 1) {

    private val prefs = context.getSharedPreferences("keymy_local_prefs", Context.MODE_PRIVATE)

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS vocab_snapshot (
                id INTEGER PRIMARY KEY,
                vocab_json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            )
            """.trimIndent()
        )
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) = Unit

    fun saveVocabJson(json: String) {
        val values = ContentValues().apply {
            put("id", 1)
            put("vocab_json", json)
            put("updated_at", System.currentTimeMillis())
        }
        writableDatabase.insertWithOnConflict(
            "vocab_snapshot",
            null,
            values,
            SQLiteDatabase.CONFLICT_REPLACE
        )
        prefs.edit().putString("active_layout", getActiveLayout()).apply()
    }

    fun loadVocabJson(): String? {
        readableDatabase.rawQuery(
            "SELECT vocab_json FROM vocab_snapshot WHERE id = 1",
            null
        ).use { cursor ->
            if (cursor.moveToFirst()) {
                return cursor.getString(0)
            }
        }
        return null
    }

    fun setActiveLayout(layoutId: String) {
        prefs.edit().putString("active_layout", layoutId).apply()
    }

    fun getActiveLayout(): String =
        prefs.getString("active_layout", "avro-phonetic") ?: "avro-phonetic"
}
