package org.keymy.ime

import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import android.widget.Button
import android.widget.RadioGroup
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.app.AppCompatDelegate

/**
 * Offline settings panel for KeyMy Android IME.
 * Zero analytics, zero internet access, zero accounts.
 */
class SettingsActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val prefs = getSharedPreferences("keymy_prefs", MODE_PRIVATE)

        val root = android.widget.LinearLayout(this).apply {
            orientation = android.widget.LinearLayout.VERTICAL
            setPadding(48, 48, 48, 48)
        }

        val title = TextView(this).apply {
            text = getString(R.string.app_name) + " — Offline Privacy Settings"
            textSize = 20f
        }
        val privacyNote = TextView(this).apply {
            text = getString(R.string.privacy_banner)
            setPadding(0, 16, 0, 24)
        }

        val enableBtn = Button(this).apply {
            text = "Enable keyAmar in Android Keyboard Settings"
            setOnClickListener {
                startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
            }
        }

        val themeBtn = Button(this).apply {
            text = "Toggle Light / Dark Theme"
            setOnClickListener {
                val dark = prefs.getBoolean("dark_theme", false)
                prefs.edit().putBoolean("dark_theme", !dark).apply()
                AppCompatDelegate.setDefaultNightMode(
                    if (!dark) AppCompatDelegate.MODE_NIGHT_YES else AppCompatDelegate.MODE_NIGHT_NO
                )
            }
        }

        val layoutGroup = RadioGroup(this).apply {
            val layouts = listOf(
                "avro-phonetic" to "Avro Phonetic",
                "bijoy-classic" to "Bijoy Classic",
                "unijoy" to "Unijoy (ইউনিজয়)",
                "probhat" to "Probhat",
                "national-jatiya" to "National (Jatiya)",
            )
            val current = prefs.getString("layout", "avro-phonetic")
            layouts.forEachIndexed { idx, (id, label) ->
                val rb = android.widget.RadioButton(this@SettingsActivity).apply {
                    this.id = idx + 100
                    text = label
                    tag = id
                    isChecked = (id == current)
                }
                addView(rb)
            }
            setOnCheckedChangeListener { group, checkedId ->
                val chosen = group.findViewById<android.widget.RadioButton>(checkedId)?.tag as? String
                if (chosen != null) {
                    prefs.edit().putString("layout", chosen).apply()
                    RustBridge.switchLayout(chosen)
                }
            }
        }

        val clearClipBtn = Button(this).apply {
            text = "Clear Local Clipboard History"
            setOnClickListener { ClipboardStore.clear() }
        }

        root.addView(title)
        root.addView(privacyNote)
        root.addView(enableBtn)
        root.addView(themeBtn)
        root.addView(layoutGroup)
        root.addView(clearClipBtn)
        setContentView(root)
    }
}
