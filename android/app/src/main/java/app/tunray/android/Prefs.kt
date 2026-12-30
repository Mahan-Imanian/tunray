// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.content.Context
import android.content.SharedPreferences
import androidx.core.content.edit
import kotlinx.coroutines.flow.MutableStateFlow

enum class Theme { System, Light, Dark }

/** Which apps use the VPN. Android takes a list of one kind only, so it's either one. */
enum class AppMode { All, Only, Except }

data class Pick(val group: String = "", val server: String? = null)

enum class OnOpen { Nothing, Last, Fastest }

/** Choices that belong to the phone app and not to the engine. */
object Prefs {
    private lateinit var p: SharedPreferences

    val theme = MutableStateFlow(Theme.System)
    val reduceMotion = MutableStateFlow(false)
    val pick = MutableStateFlow(Pick())
    val appMode = MutableStateFlow(AppMode.All)
    val apps = MutableStateFlow<Set<String>>(emptySet())
    val onBoot = MutableStateFlow(false)
    /** Keep apps off the internet when the connection ends without the user asking. */
    val holdTraffic = MutableStateFlow(false)
    val welcomed = MutableStateFlow(false)
    val onOpen = MutableStateFlow(OnOpen.Nothing)
    val autoUpdate = MutableStateFlow(true)
    /** What each step of a WARP search usually takes here, in ms. */
    internal val warpPace = MutableStateFlow(WarpPace.Guess)

    fun load(context: Context) {
        p = context.getSharedPreferences("app", Context.MODE_PRIVATE)
        theme.value = enumOf(p.getString("theme", null), Theme.System)
        reduceMotion.value = p.getBoolean("reduceMotion", false)
        pick.value = Pick(p.getString("group", "").orEmpty(), p.getString("server", null))
        appMode.value = enumOf(p.getString("appMode", null), AppMode.All)
        apps.value = p.getStringSet("apps", null).orEmpty().toSet()
        onBoot.value = p.getBoolean("onBoot", false)
        holdTraffic.value = p.getBoolean("holdTraffic", false)
        welcomed.value = p.getBoolean("welcomed", false)
        onOpen.value = enumOf(p.getString("onOpen", null), OnOpen.Nothing)
        autoUpdate.value = p.getBoolean("autoUpdate", true)
        warpPace.value = p.getString("warpPace", null)?.split(',')?.mapNotNull { it.toLongOrNull() }?.takeIf { it.size == WarpSteps.size } ?: WarpPace.Guess
    }

    var lang: String?
        get() = p.getString("lang", null)
        set(v) = p.edit { putString("lang", v) }

    /** The last connection was still wanted, so a restarted phone or app may bring it back. */
    var wanted: Boolean
        get() = p.getBoolean("wanted", false)
        set(v) = p.edit { putBoolean("wanted", v) }

    /** The version the user last saw, to tell them once about a new one. */
    var seen: String?
        get() = p.getString("seen", null)
        set(v) = p.edit { putString("seen", v) }

    /** The new version the user was last told about. */
    var told: String?
        get() = p.getString("told", null)
        set(v) = p.edit { putString("told", v) }

    fun set(theme: Theme) = save(this.theme, theme) { putString("theme", theme.name) }
    fun setReduceMotion(on: Boolean) = save(reduceMotion, on) { putBoolean("reduceMotion", on) }
    fun set(pick: Pick) = save(this.pick, pick) { putString("group", pick.group).putString("server", pick.server) }
    fun set(mode: AppMode) = save(appMode, mode) { putString("appMode", mode.name) }
    fun setApps(list: Set<String>) = save(apps, list) { putStringSet("apps", list) }
    fun setOnBoot(on: Boolean) = save(onBoot, on) { putBoolean("onBoot", on) }
    fun setHoldTraffic(on: Boolean) = save(holdTraffic, on) { putBoolean("holdTraffic", on) }
    fun set(open: OnOpen) = save(onOpen, open) { putString("onOpen", open.name) }
    fun setAutoUpdate(on: Boolean) = save(autoUpdate, on) { putBoolean("autoUpdate", on) }
    fun learnWarp(times: WarpTimes) = WarpPace.learn(warpPace.value, times).let { pace -> save(warpPace, pace) { putString("warpPace", pace.joinToString(",")) } }
    fun setWelcomed() = save(welcomed, true) { putBoolean("welcomed", true) }

    private fun <T> save(flow: MutableStateFlow<T>, value: T, write: SharedPreferences.Editor.() -> Unit) {
        flow.value = value
        p.edit { write() }
    }

    private inline fun <reified E : Enum<E>> enumOf(name: String?, or: E) = enumValues<E>().firstOrNull { it.name == name } ?: or
}
