// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import java.util.Locale
import java.util.concurrent.ConcurrentHashMap

private val flag = Regex("""[\x{1F1E6}-\x{1F1FF}]{2}""")

/**
 * What servers are called in names: a country's code, then its names and cities in the app's languages. Places few
 * providers use are left out, as are words that mean something else.
 */
private const val PLACES = """
AE|uae|emirates|united arab emirates|dubai|abu dhabi|امارات|دبی|эмираты|оаэ|дубай|阿联酋|迪拜
AL|albania|tirana|آلبانی|албания|阿尔巴尼亚
AM|armenia|yerevan|ارمنستان|ایروان|армения|ереван|亚美尼亚
AR|argentina|buenos aires|آرژانتین|аргентина|阿根廷
AT|austria|vienna|wien|اتریش|وین|австрия|вена|奥地利|维也纳
AU|australia|sydney|melbourne|perth|استرالیا|سیدنی|австралия|сидней|澳大利亚|澳洲|悉尼
AZ|azerbaijan|baku|آذربایجان|باکو|азербайджан|баку|阿塞拜疆
BA|bosnia|sarajevo|بوسنی|босния|波黑
BE|belgium|brussels|بلژیک|بروکسل|бельгия|брюссель|比利时
BG|bulgaria|sofia|بلغارستان|صوفیه|болгария|софия|保加利亚
BH|bahrain|بحرین|бахрейн|巴林
BR|brazil|brasil|sao paulo|برزیل|бразилия|巴西|圣保罗
BY|belarus|minsk|بلاروس|беларусь|минск|白俄罗斯
CA|canada|toronto|montreal|vancouver|کانادا|تورنتو|канада|торонто|монреаль|加拿大|多伦多
CH|switzerland|swiss|zurich|zürich|geneva|سوئیس|زوریخ|ژنو|швейцария|цюрих|瑞士|苏黎世
CL|chile|santiago|شیلی|чили|智利
CN|china|beijing|shanghai|guangzhou|shenzhen|چین|китай|пекин|шанхай|中国|北京|上海|广州|深圳
CO|colombia|bogota|کلمبیا|колумбия|哥伦比亚
CY|cyprus|nicosia|limassol|قبرس|кипр|塞浦路斯
CZ|czechia|czech|prague|praha|چک|پراگ|чехия|прага|捷克|布拉格
DE|germany|deutschland|frankfurt|berlin|munich|nuremberg|nurnberg|falkenstein|dusseldorf|düsseldorf|hamburg|limburg|آلمان|المان|فرانکفورت|برلین|مونیخ|نورنبرگ|فالکنشتاین|германия|франкфурт|берлин|мюнхен|нюрнберг|德国|法兰克福|柏林
DK|denmark|copenhagen|دانمارک|کپنهاگ|дания|копенгаген|丹麦
EE|estonia|tallinn|استونی|эстония|таллин|爱沙尼亚
EG|egypt|cairo|مصر|قاهره|египет|埃及
ES|spain|madrid|barcelona|اسپانیا|مادرید|بارسلونا|испания|мадрид|барселона|西班牙|马德里
FI|finland|helsinki|فنلاند|هلسینکی|финляндия|хельсинки|芬兰|赫尔辛基
FR|france|paris|marseille|strasbourg|gravelines|roubaix|فرانسه|پاریس|франция|париж|法国|巴黎
GB|united kingdom|great britain|britain|england|london|manchester|scotland|انگلیس|انگلستان|بریتانیا|لندن|великобритания|англия|британия|лондон|英国|伦敦
GE|georgia|tbilisi|گرجستان|تفلیس|грузия|тбилиси|格鲁吉亚
GR|greece|athens|یونان|آتن|греция|афины|希腊
HK|hong kong|hongkong|هنگ کنگ|هنگکنگ|гонконг|香港
HR|croatia|zagreb|کرواسی|хорватия|загреб|克罗地亚
HU|hungary|budapest|مجارستان|بوداپست|венгрия|будапешт|匈牙利
ID|indonesia|jakarta|اندونزی|جاکارتا|индонезия|印尼|印度尼西亚|雅加达
IE|ireland|dublin|ایرلند|دوبلین|ирландия|дублин|爱尔兰
IL|israel|tel aviv|اسرائیل|израиль|以色列
IN|india|mumbai|bangalore|delhi|هند|بمبئی|индия|мумбаи|印度|孟买
IQ|iraq|baghdad|عراق|بغداد|ирак|багдад|伊拉克
IR|iran|tehran|ایران|تهران|иран|тегеран|伊朗|德黑兰
IS|iceland|reykjavik|ایسلند|исландия|冰岛
IT|italy|italia|milan|milano|rome|ایتالیا|میلان|رم|италия|милан|рим|意大利|米兰
JP|japan|tokyo|osaka|ژاپن|توکیو|اوزاکا|япония|токио|осака|日本|东京|大阪
KR|south korea|korea|seoul|کره جنوبی|کره|سئول|корея|сеул|韩国|首尔
KZ|kazakhstan|almaty|astana|قزاقستان|آلماتی|казахстан|алматы|астана|哈萨克斯坦
LT|lithuania|vilnius|لیتوانی|литва|вильнюс|立陶宛
LU|luxembourg|لوکزامبورگ|люксембург|卢森堡
LV|latvia|riga|لتونی|ریگا|латвия|рига|拉脱维亚
MD|moldova|chisinau|مولداوی|молдова|кишинев|摩尔多瓦
MX|mexico|queretaro|مکزیک|мексика|墨西哥
MY|malaysia|kuala lumpur|مالزی|کوالالامپور|малайзия|马来西亚|吉隆坡
NL|netherlands|the netherlands|holland|nederland|amsterdam|rotterdam|هلند|آمستردام|امستردام|нидерланды|голландия|амстердам|荷兰|阿姆斯特丹
NO|norway|oslo|نروژ|اسلو|норвегия|осло|挪威
NZ|new zealand|auckland|نیوزیلند|новая зеландия|新西兰
OM|oman|muscat|عمان|مسقط|оман|阿曼
PH|philippines|manila|فیلیپین|مانیل|филиппины|菲律宾
PL|poland|polska|warsaw|warszawa|لهستان|ورشو|польша|варшава|波兰|华沙
PT|portugal|lisbon|پرتغال|لیسبون|португалия|лиссабон|葡萄牙
QA|qatar|doha|قطر|دوحه|катар|卡塔尔
RO|romania|bucharest|رومانی|بخارست|румыния|бухарест|罗马尼亚
RS|serbia|belgrade|صربستان|بلگراد|сербия|белград|塞尔维亚
RU|russia|moscow|saint petersburg|st petersburg|novosibirsk|روسیه|مسکو|россия|москва|санкт петербург|俄罗斯|莫斯科
SA|saudi arabia|saudi|riyadh|jeddah|عربستان|ریاض|саудовская аравия|沙特|沙特阿拉伯
SE|sweden|stockholm|سوئد|استکهلم|швеция|стокгольм|瑞典|斯德哥尔摩
SG|singapore|سنگاپور|сингапур|新加坡|狮城
SI|slovenia|ljubljana|اسلوونی|словения|斯洛文尼亚
SK|slovakia|bratislava|اسلواکی|словакия|斯洛伐克
TH|thailand|bangkok|تایلند|بانکوک|таиланд|бангкок|泰国|曼谷
TR|turkey|turkiye|türkiye|istanbul|ankara|izmir|ترکیه|استانبول|آنکارا|ازمیر|турция|стамбул|анкара|土耳其|伊斯坦布尔
TW|taiwan|taipei|تایوان|тайвань|тайбэй|台湾|台北
UA|ukraine|kyiv|kiev|اوکراین|کیف|украина|киев|乌克兰
US|usa|united states|america|new york|los angeles|chicago|dallas|miami|seattle|ashburn|atlanta|san jose|silicon valley|virginia|california|texas|oregon|آمریکا|امریکا|نیویورک|لس آنجلس|сша|америка|нью йорк|美国|洛杉矶|纽约|硅谷
VN|vietnam|hanoi|ویتنام|вьетнам|越南
ZA|south africa|johannesburg|cape town|آفریقای جنوبی|юар|南非
"""

private val rows by lazy { PLACES.trim().lines().map { it.split('|') } }
private val words by lazy { rows.flatMap { r -> r.drop(1).filter { !it.isChinese() }.map { it to r[0] } }.toMap() }
/** Chinese has no spaces, so its names are looked for anywhere, the longest first. */
private val chinese by lazy { rows.flatMap { r -> r.drop(1).filter { it.isChinese() }.map { it to r[0] } }.sortedByDescending { it.first.length } }
private val codes by lazy { Locale.getISOCountries().toSet() + "XK" }

private fun String.isChinese() = any { it in '\u4E00'..'\u9FFF' }

/** Pairs of capitals that mean something else in a server's name. */
private val notCountries = setOf("WS", "TV", "IP", "ID", "SS", "CF", "LA", "AI", "TG", "PM", "MS")
/** Codes that are also words count only beside a number or a separator, as in NO-1. */
private val alsoWords = setOf("AM", "AS", "AT", "BE", "DO", "IN", "IS", "IT", "ME", "MY", "NO", "SO", "TO")
private val capitals = Regex("""(?<![A-Za-z0-9])(?:[A-Z]{2}|USA)(?![A-Za-z])""")
/** Names such as de1.example or nl-ams-02. */
private val small = Regex("""^([a-z]{2})(?:[-_]|\d)""")
private val notLetters = Regex("""[^\p{L}\p{M}]+""")
private val spaces = Regex("""\s{2,}""")

/** A server's name as the app shows it, without its flag, and the country it stands for. */
class Named(val flag: String?, val name: String, val country: String?)

private val known = ConcurrentHashMap<String, Named>()

/** Kept, since every row, label and test asks for it again. */
fun named(name: String): Named = known[name] ?: read(name).also {
    if (known.size > 4000) known.clear()
    known[name] = it
}

/** A name that is only a flag shows its country in the language of the app. */
internal fun forgetNames() = known.clear()

private fun read(name: String): Named {
    val all = flag.findAll(name).map { it.value }.toList()
    // A way through Iran is named after both ends, and the far one is where sites see it.
    val sign = all.firstOrNull { codeOf(it) != "IR" } ?: all.firstOrNull()
    val country = sign?.let(::codeOf)
    // The phone's own Iranian flag has an emblem on it, so it never shows.
    var rest = name.replace("🇮🇷", " ")
    if (sign != null) rest = rest.replaceFirst(sign, " ")
    rest = if (rest == name) name else rest.replace(spaces, " ").trim()
    return Named(sign, rest.ifEmpty { country?.let(::countryName) ?: name }, country ?: fromWords(rest))
}

private fun codeOf(flag: String) = flag.codePoints().toArray().map { 'A' + (it - 0x1F1E6) }.joinToString("")

private fun fromWords(name: String): String? {
    val found = mutableListOf<String>()
    val plain = name.lowercase(Locale.ROOT).replace('ي', 'ی').replace('ك', 'ک').replace('\u200C', ' ')
    val parts = plain.split(notLetters).filter { it.isNotEmpty() }
    var i = 0
    while (i < parts.size) {
        val longest = (minOf(3, parts.size - i) downTo 1).firstOrNull { words[parts.subList(i, i + it).joinToString(" ")] != null }
        if (longest != null) found += words.getValue(parts.subList(i, i + longest).joinToString(" "))
        i += longest ?: 1
    }
    if (plain.isChinese()) chinese.filter { it.first in plain }.sortedBy { plain.indexOf(it.first) }.forEach { found += it.second }
    if (found.isEmpty()) {
        for (m in capitals.findAll(name)) {
            val code = when (m.value) { "USA" -> "US"; "UK" -> "GB"; else -> m.value }
            val before = name.substring(0, m.range.first).trimEnd()
            val after = name.substring(m.range.last + 1).trimStart()
            if (code in notCountries || code !in codes) continue
            // 50 GB is an amount of data.
            if (m.value == "GB" && before.lastOrNull()?.isDigit() == true) continue
            if (code in alsoWords && after.firstOrNull()?.let { it.isDigit() || it in "-_|])" } != true && before.lastOrNull()?.let { it in "-_|[(" } != true) continue
            found += code
        }
        small.find(name)?.groupValues?.get(1)?.uppercase(Locale.ROOT)?.let { if (it == "UK") "GB" else it }?.takeIf { it in codes && it !in notCountries }?.let { found += it }
    }
    return found.firstOrNull { it != "IR" } ?: found.firstOrNull()
}

/** The flag in a server's name, and the name without it. */
fun flagged(name: String): Pair<String?, String> = named(name).let { it.flag to it.name }

/** The country a server's name gives, as two letters. */
fun countryOf(name: String): String? = named(name).country

/** A country in the app's language. */
fun countryName(code: String): String = Locale.Builder().setLanguage(I18n.locale.language).setRegion(code).build().let { it.getDisplayCountry(it) }
