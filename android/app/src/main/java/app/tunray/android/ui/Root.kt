// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tunray.android.I18n
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Status
import app.tunray.android.engine.Engine
import app.tunray.android.explain
import app.tunray.android.t
import app.tunray.android.vpn.Tunnel

val Ease = CubicBezierEasing(.2f, 0f, 0f, 1f)

private data class TabInfo(val tab: Tab, val icon: Int, val picked: Int, val label: String)

private fun tabs() = listOf(
    TabInfo(Tab.Home, R.drawable.ic_home, R.drawable.ic_home_solid, t("Home")),
    TabInfo(Tab.Servers, R.drawable.ic_server_stack, R.drawable.ic_server_stack_solid, t("Servers")),
    TabInfo(Tab.Rules, R.drawable.ic_funnel, R.drawable.ic_funnel_solid, t("Rules")),
    TabInfo(Tab.Settings, R.drawable.ic_cog_6_tooth, R.drawable.ic_cog_6_tooth_solid, t("Settings")),
)

@Composable
fun Root(model: AppModel) {
    // A connection that came up, from anywhere, answers the last problem, so it doesn't come back after a disconnect.
    LaunchedEffect(model) { Tunnel.status.collect { if (it == Status.On) model.problem = null } }
    LaunchedEffect(model) {
        Engine.notices.collect { n ->
            // Home and the server list already show that a connection began, ended or came back.
            if (n.level in setOf("info", "success") && n.kind == null) return@collect
            val m = explain(n)
            val stays = m.error && n.kind != "sub_expiring" && n.kind != "sub_quota"
            if (stays) model.problem = m
            // Home shows a problem in place. Other screens get a short message.
            if (!stays || model.tab != Tab.Home) model.say(listOfNotNull(m.title, m.body).joinToString("\n"))
        }
    }
    BackHandler(model.pages.isNotEmpty() || model.tab != Tab.Home) {
        if (model.pages.isNotEmpty()) model.back() else model.open(Tab.Home)
    }
    // Going back to a screen finds it where it was left.
    val kept = rememberSaveableStateHolder()
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    Frame(model) { wide ->
        AnimatedContent(
            model.pages.lastOrNull()?.name ?: model.tab.name,
            // Tabs to the right and pages deeper in come from the end side; going back comes from the start.
            transitionSpec = {
                val forward = depth(targetState) >= depth(initialState)
                val sign = (if (forward) 1 else -1) * (if (rtl) -1 else 1)
                (fadeIn(tween(220, 40, Ease)) + slideInHorizontally(tween(340, easing = Ease)) { it * sign / 12 }) togetherWith
                    (fadeOut(tween(110)) + slideOutHorizontally(tween(340, easing = Ease)) { -it * sign / 16 })
            },
            label = "page",
        ) { where -> kept.SaveableStateProvider(where) { Box(Modifier.oneColumn(wide, where)) { Screen(where, model, wide) } } }
    }
    if (model.adding) CompositionLocalProvider(LocalMessages provides model.snackbar) { AddSheet(model) }
    model.offer?.let { Offer(model, it) }
    model.explainVpn?.let { next ->
        ExplainVpn({ model.explainVpn = null }) {
            model.explainVpn = null
            Prefs.setWelcomed()
            next()
        }
    }
}

/**
 * Home and Servers fill a wide screen with two parts. The other screens keep one, starting at the same edge. What
 * scrolls runs on under the menu, so each screen leaves the bottom of [LocalRoom] free itself.
 */
@Composable
fun Modifier.oneColumn(wide: Boolean, where: String): Modifier {
    // Home draws to the edges of the screen and keeps its own distance from them.
    if (where == Tab.Home.name) return this
    val room = LocalRoom.current
    val side = LocalLayoutDirection.current
    val inner = padding(room.calculateStartPadding(side), room.calculateTopPadding(), room.calculateEndPadding(side), 0.dp)
    val whole = where == Tab.Servers.name || roomy() && Tab.entries.any { it.name == where }
    return if (wide && !whole) inner.widthIn(max = 732.dp).padding(start = 12.dp) else inner
}

/** What the system bars and the menu cover at each side of a screen. */
val LocalRoom = staticCompositionLocalOf { PaddingValues(0.dp) }

/** The navigation around a screen: a bar at the bottom of a phone, or at the side of anything wider. */
@Composable
fun Frame(model: AppModel, content: @Composable (wide: Boolean) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        val rail = maxWidth >= 600.dp
        val low = maxHeight < 480.dp
        val wide = maxWidth >= 840.dp || rail && low
        val safe = WindowInsets.safeDrawing.asPaddingValues()
        val side = LocalLayoutDirection.current
        val size = labelSize(if (rail) RAIL - 8.dp else maxWidth / 4 - 8.dp)
        val bar = grown(64.dp, 1.25f)
        val room = if (rail) {
            PaddingValues(safe.calculateStartPadding(side) + RAIL, safe.calculateTopPadding(), safe.calculateEndPadding(side), safe.calculateBottomPadding())
        } else {
            // With the keyboard up the menu is behind it, so nothing has to stay clear of it.
            val keys = WindowInsets.ime.asPaddingValues().calculateBottomPadding()
            PaddingValues(safe.calculateStartPadding(side), safe.calculateTopPadding(), safe.calculateEndPadding(side), if (keys > 0.dp) keys else safe.calculateBottomPadding() + bar)
        }
        CompositionLocalProvider(LocalRoom provides room, LocalMessages provides model.snackbar, LocalContentColor provides MaterialTheme.colorScheme.onBackground) { content(wide) }
        val home = model.tab == Tab.Home && model.pages.isEmpty()
        // Home has its main button at the bottom, so messages come in under the top bar there.
        SnackbarHost(model.snackbar, (if (home) Modifier.align(Alignment.TopCenter).padding(room).padding(top = 64.dp) else Modifier.align(Alignment.BottomCenter).padding(room)).widthIn(max = 600.dp))
        val navigation = WindowInsets.navigationBars.asPaddingValues()
        val fill = MaterialTheme.colorScheme.surfaceContainer
        if (rail) {
            Column(
                Modifier.align(Alignment.CenterStart).fillMaxHeight().background(fill).padding(start = safe.calculateStartPadding(side), top = safe.calculateTopPadding(), bottom = navigation.calculateBottomPadding())
                    .width(RAIL).verticalScroll(rememberScrollState()).padding(vertical = if (low) 4.dp else 16.dp).selectableGroup(),
                Arrangement.spacedBy(if (low) 0.dp else 8.dp),
            ) { for (i in tabs()) TabItem(i, model.tab == i.tab, size, Modifier.fillMaxWidth().heightIn(min = if (low) 56.dp else 68.dp)) { model.open(i.tab) } }
        } else {
            Row(
                Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(fill).padding(start = safe.calculateStartPadding(side), end = safe.calculateEndPadding(side), bottom = navigation.calculateBottomPadding())
                    .height(bar).padding(horizontal = 8.dp).selectableGroup(),
            ) { for (i in tabs()) TabItem(i, model.tab == i.tab, size, Modifier.weight(1f).fillMaxHeight()) { model.open(i.tab) } }
        }
    }
}

private val RAIL = 88.dp

@Composable
private fun Screen(where: String, model: AppModel, wide: Boolean) = when (where) {
    Tab.Home.name -> HomeScreen(model, wide)
    Tab.Servers.name -> ServersScreen(model, wide)
    Tab.Rules.name -> RulesScreen(model)
    Tab.Settings.name -> SettingsScreen(model)
    Page.Apps.name -> AppsScreen(model)
    Page.Logs.name -> LogsScreen(model)
    Page.Activity.name -> ActivityScreen(model)
    Page.Advanced.name -> AdvancedScreen(model)
    Page.Connection.name -> ConnectionScreen(model)
    Page.Switching.name -> SwitchingScreen(model)
    else -> LicencesScreen(model)
}

/** The largest size at which the longest tab label still fits, so all four match. */
@Composable
private fun labelSize(room: Dp): TextUnit {
    val style = MaterialTheme.typography.labelSmall
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    return remember(room, style, density, I18n.lang) {
        val px = with(density) { room.toPx() }
        val full = style.fontSize.value
        generateSequence(full) { it - .25f }.takeWhile { it > 10f }
            .firstOrNull { size -> tabs().all { measurer.measure(it.label, style.copy(fontSize = size.sp), maxLines = 1, softWrap = false).size.width <= px - 4 } }?.sp ?: 10.sp
    }
}

/** Where a screen sits: tabs in their order, any page past them all. */
private fun depth(where: String) = Tab.entries.indexOfFirst { it.name == where }.takeIf { it >= 0 } ?: Tab.entries.size

/** The same artwork as the Windows icon. */
@Composable
fun Mark(modifier: Modifier = Modifier, size: Dp = 36.dp) =
    Image(painterResource(R.drawable.logo), null, modifier.size(size))

@Composable
private fun TabItem(info: TabInfo, on: Boolean, size: TextUnit, modifier: Modifier, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val press = remember { MutableInteractionSource() }
    val shown by animateFloatAsState(if (on) 1f else 0f, spring(.8f, Spring.StiffnessMediumLow), label = "tab")
    val back = scheme.primaryContainer
    Column(
        modifier.focusRing(press).selectable(on, press, null, role = Role.Tab, onClick = onClick).padding(vertical = 4.dp),
        Arrangement.spacedBy(2.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        Box(
            Modifier.size(grown(56.dp, 1.25f), grown(32.dp, 1.25f)).drawBehind {
                // The pill grows from its middle.
                val room = this.size
                val w = room.width * (.5f + .5f * shown)
                drawRoundRect(back, Offset((room.width - w) / 2, 0f), Size(w, room.height), CornerRadius(room.height / 2), alpha = shown.coerceIn(0f, 1f))
            },
            Alignment.Center,
        ) { Icon(painterResource(if (on) info.picked else info.icon), null, Modifier.size(grown(22.dp, 1.25f)), tint = if (on) scheme.onPrimaryContainer else scheme.onSurfaceVariant) }
        Text(
            info.label, style = if (on) MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight(750)) else MaterialTheme.typography.labelSmall, fontSize = size, textAlign = TextAlign.Center, maxLines = 1, softWrap = false,
            color = if (on) scheme.onSurface else scheme.onSurfaceVariant,
        )
    }
}

@Composable
fun ExplainVpn(onClose: () -> Unit, onNext: () -> Unit) = AlertDialog(
    onDismissRequest = onClose,
    title = { Text(t("Android will ask about a VPN"), style = MaterialTheme.typography.titleLarge) },
    text = {
        val scroll = rememberScrollState()
        Text(t("TunRay uses Android's VPN to send your apps' traffic through the servers you added. TunRay has no servers of its own, no account and no analytics. You can disconnect at any time."), Modifier.fadeEnd(scroll, MaterialTheme.colorScheme.surfaceContainerHigh).verticalScroll(scroll))
    },
    confirmButton = { TextButton(onNext) { Text(t("Continue")) } },
    dismissButton = { TextButton(onClose) { Text(t("Not now")) } },
    containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
)
