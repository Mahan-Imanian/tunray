// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.app.LocaleManager
import android.content.Context
import android.os.Build
import android.os.LocaleList
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.Locale
import kotlinx.serialization.json.Json

enum class Lang(val tag: String, val label: String) {
    En("en", "English"),
    Fa("fa", "فارسی"),
    Zh("zh", "中文"),
    Ru("ru", "Русский"),
}

/**
 * Translations with the English text as the key, the same way and mostly the same words as the Windows app.
 * scripts/android-strings.mjs builds the dictionaries from its locales and android/i18n.
 */
object I18n {
    var lang by mutableStateOf(Lang.En)
        private set
    private var words: Map<String, String> = emptyMap()

    val rtl get() = lang == Lang.Fa
    val locale: Locale get() = Locale.forLanguageTag(lang.tag)

    fun load(context: Context) {
        val picked = if (Build.VERSION.SDK_INT >= 33) {
            context.getSystemService(LocaleManager::class.java).applicationLocales.takeIf { !it.isEmpty }?.get(0)?.language
        } else {
            Prefs.lang
        }
        use(context, byTag(picked ?: Locale.getDefault().language))
    }

    fun pick(context: Context, next: Lang) {
        Prefs.lang = next.tag
        use(context, next)
        if (Build.VERSION.SDK_INT >= 33) context.getSystemService(LocaleManager::class.java).applicationLocales = LocaleList.forLanguageTags(next.tag)
    }

    fun use(context: Context, next: Lang) {
        val read: Map<String, String> = if (next == Lang.En) emptyMap() else context.assets.open("i18n/${next.tag}.json").use { Json.decodeFromString(it.readBytes().decodeToString()) }
        // A Persian sentence that opens with "TunRay" would otherwise be laid out left to right.
        words = if (next == Lang.Fa) read.mapValues { "\u200F" + it.value } else read
        lang = next
    }

    private fun byTag(tag: String) = Lang.entries.firstOrNull { it.tag == tag } ?: Lang.En

    fun get(text: String) = if (lang == Lang.En) text else words[text] ?: text
}

private val hole = Regex("""\{(\w+)\}""")
private val one = Regex("""(^|[^\d.,])1 (server|subscription|link|site|rule|app|group|minute|hour|day)s\b""")

/** The text in the app's language, with `{name}` filled in. A key may end in @context. */
fun t(text: String, vararg vars: Pair<String, Any>): String {
    val out = I18n.get(text).replace(Regex("""@\w+$"""), "")
    if (vars.isEmpty()) return out
    val values = vars.toMap()
    val filled = hole.replace(out) { values[it.groupValues[1]]?.toString() ?: it.value }
    return if (I18n.lang == Lang.En) one.replace(filled) { "${it.groupValues[1]}1 ${it.groupValues[2]}" } else filled
}

/** Keeps an address, a server name or a number with its unit in its own direction inside a Persian sentence. */
fun iso(text: String) = if (I18n.rtl) "\u2068$text\u2069" else text
