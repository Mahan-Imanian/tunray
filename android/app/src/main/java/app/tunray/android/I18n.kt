// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.app.LocaleManager
import android.content.Context
import android.icu.text.BreakIterator
import android.os.Build
import android.os.LocaleList
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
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
        forgetNames()
    }

    private fun byTag(tag: String) = Lang.entries.firstOrNull { it.tag == tag } ?: Lang.En

    fun get(text: String) = if (lang == Lang.En) text else words[text] ?: text
}

private val hole = Regex("""\{(\w+)\}""")
private val one = Regex("""(^|[^\d.,])1 (server|subscription|link|site|rule|app|group|minute|hour|day)s\b""")

private val context = Regex("""@\w+$""")

/** Finished texts. A screen asks for the same ones every time it's drawn, and working them out takes several searches. */
private val kept = Lang.entries.map { ConcurrentHashMap<String, String>() }

/** The text in the app's language, with `{name}` filled in. A key may end in @context. */
fun t(text: String, vararg vars: Pair<String, Any>): String {
    // Also tells Compose to draw the text again when the language changes.
    val said = kept[I18n.lang.ordinal]
    if (vars.isEmpty()) return said[text] ?: tidy(plain(text)).also { said[text] = it }
    val key = vars.joinToString("\u0000", text + "\u0000") { it.second.toString() }
    said[key]?.let { return it }
    val values = vars.toMap()
    val filled = hole.replace(plain(text)) { values[it.groupValues[1]]?.toString() ?: it.value }
    if (said.size > 2000) said.clear()
    return tidy(if (I18n.lang == Lang.En) one.replace(filled) { "${it.groupValues[1]}1 ${it.groupValues[2]}" } else filled).also { said[key] = it }
}

private fun plain(text: String) = I18n.get(text).let { if ('@' in it) it.replace(context, "") else it }

private val numberAndWord = Regex("""(?<=[\d۰-۹]) (?=\p{L})""")
private val shortWord = Regex("""(?<![\p{L}\d])([А-яЁё]{1,2}|a|an|و) (?=\S)""", RegexOption.IGNORE_CASE)
// Only short pairs: a long pair on a narrow screen would have to break inside a word.
private val lastWords = Regex("""^((?:\S+\s){3,}\S{1,6}) (\S{1,9})$""")
private val word = Regex("""\u2068[^\u2069]*\u2069|[A-Za-z0-9](?:[\w.:/=-]*[A-Za-z0-9])?(?: \u2060?[A-Za-z]+)?""")

/** Keeps words that belong together on one line: a number and its unit, a short word and the next, the last two. */
private fun tidy(text: String): String {
    // Android breaks a right-to-left line at a no-break space, so Persian gets a space with a word joiner.
    val tie = if (I18n.lang == Lang.Fa) " \u2060" else "\u00A0"
    var out = text.replace(numberAndWord, tie).replace(shortWord, "$1$tie").replace(lastWords, "$1$tie$2")
    if (I18n.lang == Lang.Zh) out = wholeWords(out).replace("不", "不\u2060")
    if (I18n.lang == Lang.Fa) out = persianDigits(out.replace(" را ", "${tie}را "))
    return out
}

/** Chinese has no spaces, so its words are found with a dictionary and kept on one line. */
private fun wholeWords(text: String): String {
    val words = BreakIterator.getWordInstance(Locale.CHINESE).apply { setText(text) }
    val out = StringBuilder()
    var from = words.first()
    var to = words.next()
    while (to != BreakIterator.DONE) {
        val word = text.substring(from, to)
        if (word.length in 2..6 && word.all { Character.isIdeographic(it.code) }) word.toList().joinTo(out, "\u2060") else out.append(word)
        from = to
        to = words.next()
    }
    return out.toString()
}

/** Counts in a Persian sentence use Persian digits. Addresses and numbers with a Latin unit stay as they are. */
private fun persianDigits(text: String) =
    if (text.none { it in '\u0600'..'\u06EF' }) text
    else word.replace(text) { m -> if (m.value.all { it.isDigit() || it == ':' }) m.value.map { if (it == ':') it else '۰' + (it - '0') }.joinToString("") else m.value }

private val flag = Regex("""([\x{1F1E6}-\x{1F1FF}]) """)

/** A server's name with its flag kept on the same line. */
fun unbroken(name: String) = name.replace(flag, "$1\u00A0")

/** Units keep their Latin names, except in Russian, which has its own. */
fun unit(name: String) = if (I18n.lang != Lang.Ru) name else when (name) {
    "B" -> "Б"
    "KB" -> "КБ"
    "MB" -> "МБ"
    "GB" -> "ГБ"
    "TB" -> "ТБ"
    "ms" -> "мс"
    "Kbps" -> "Кбит/с"
    "Mbps" -> "Мбит/с"
    else -> name
}

fun ms(n: Int) = "$n ${unit("ms")}"

/** A count that stands alone, in the digits of the language. */
fun digits(n: Int) = if (I18n.lang == Lang.Fa) n.toString().map { '۰' + (it - '0') }.joinToString("") else n.toString()

/** Keeps an address, a server name or a number with its unit in its own direction inside a Persian sentence. */
fun iso(text: String) = if (I18n.rtl) "\u2068$text\u2069" else text

/** Sentences one after another. Chinese puts no space between them. */
fun joined(vararg sentences: String) = sentences.filter { it.isNotEmpty() }.joinToString(if (I18n.lang == Lang.Zh) "" else " ")
