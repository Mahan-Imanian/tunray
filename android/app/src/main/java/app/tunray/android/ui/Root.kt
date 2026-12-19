// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.engine.Engine
import app.tunray.android.explain
import app.tunray.android.t

val Ease = CubicBezierEasing(.2f, 0f, 0f, 1f)

private data class TabInfo(val tab: Tab, val icon: Int, val label: String)

private fun tabs() = listOf(
    TabInfo(Tab.Home, R.drawable.ic_house, t("Home")),
    TabInfo(Tab.Servers, R.drawable.ic_server, t("Servers")),
    TabInfo(Tab.Rules, R.drawable.ic_arrow_left_right, t("Rules")),
    TabInfo(Tab.Settings, R.drawable.ic_settings, t("Settings")),
)

@Composable
fun Root(model: AppModel) {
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
        if (model.pages.isNotEmpty()) model.pages.removeAt(model.pages.lastIndex) else model.open(Tab.Home)
    }
    // Going back to a screen finds it where it was left.
    val kept = rememberSaveableStateHolder()
    Frame(model) { wide ->
        AnimatedContent(
            model.pages.lastOrNull()?.name ?: model.tab.name,
            transitionSpec = { fadeIn(tween(160, easing = Ease)) togetherWith fadeOut(tween(90)) },
            label = "page",
        ) { where -> kept.SaveableStateProvider(where) { Screen(where, model, wide) } }
    }
    if (model.adding) AddSheet(model)
    model.offer?.let { Offer(model, it) }
    model.explainVpn?.let { next ->
        ExplainVpn({ model.explainVpn = null }) {
            model.explainVpn = null
            Prefs.setWelcomed()
            next()
        }
    }
}

/** The navigation around a screen: a bar at the bottom of a phone, a rail at the side of anything wider. */
@Composable
fun Frame(model: AppModel, content: @Composable (wide: Boolean) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        val rail = maxWidth >= 600.dp
        val wide = maxWidth >= 840.dp
        val sides = if (rail) WindowInsetsSides.Vertical + WindowInsetsSides.End else WindowInsetsSides.Horizontal + WindowInsetsSides.Top
        Row(Modifier.fillMaxSize()) {
            if (rail) Rail(model)
            Column(Modifier.weight(1f).fillMaxHeight()) {
                Box(Modifier.weight(1f).fillMaxWidth().windowInsetsPadding(WindowInsets.safeDrawing.only(sides))) {
                    Surface(color = MaterialTheme.colorScheme.background) { content(wide) }
                    SnackbarHost(model.snackbar, Modifier.align(Alignment.BottomCenter))
                }
                if (!rail) BottomBar(model)
            }
        }
    }
}

@Composable
private fun Screen(where: String, model: AppModel, wide: Boolean) = when (where) {
    Tab.Home.name -> HomeScreen(model, wide)
    Tab.Servers.name -> ServersScreen(model)
    Tab.Rules.name -> RulesScreen(model)
    Tab.Settings.name -> SettingsScreen(model)
    Page.Apps.name -> AppsScreen(model)
    Page.Logs.name -> LogsScreen(model)
    Page.Activity.name -> ActivityScreen(model)
    else -> LicencesScreen(model)
}

@Composable
private fun BottomBar(model: AppModel) = Surface(color = MaterialTheme.colorScheme.surfaceContainerLow) {
    Row(
        Modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom))
            .heightIn(min = 68.dp).padding(horizontal = 4.dp).selectableGroup(),
        verticalAlignment = Alignment.CenterVertically,
    ) { for (i in tabs()) TabItem(i, model.tab == i.tab, Modifier.weight(1f)) { model.open(i.tab) } }
}

@Composable
private fun Rail(model: AppModel) = Surface(color = MaterialTheme.colorScheme.surfaceContainerLow) {
    Column(
        Modifier.fillMaxHeight().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Vertical + WindowInsetsSides.Start))
            .width(96.dp).padding(vertical = 12.dp).selectableGroup(),
        Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally,
    ) {
        Mark(Modifier.padding(vertical = 8.dp))
        Spacer(Modifier.height(8.dp))
        for (i in tabs()) TabItem(i, model.tab == i.tab, Modifier.fillMaxWidth()) { model.open(i.tab) }
    }
}

@Composable
fun Mark(modifier: Modifier = Modifier) = Box(
    modifier.size(36.dp).clip(RoundedCornerShape(9.dp)).background(MaterialTheme.colorScheme.primary), Alignment.Center,
) { Glyph(R.drawable.ic_mark, size = 22.dp, tint = MaterialTheme.colorScheme.onPrimary) }

@Composable
private fun TabItem(info: TabInfo, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Column(
        modifier.clip(RoundedCornerShape(16.dp)).selectable(on, role = Role.Tab, onClick = onClick).padding(vertical = 8.dp),
        Arrangement.spacedBy(4.dp), Alignment.CenterHorizontally,
    ) {
        Box(
            Modifier.size(56.dp, 30.dp).clip(RoundedCornerShape(15.dp)).background(if (on) scheme.secondaryContainer else Color.Transparent),
            Alignment.Center,
        ) { Glyph(info.icon, tint = if (on) scheme.onSecondaryContainer else scheme.onSurfaceVariant) }
        Text(
            info.label, style = MaterialTheme.typography.labelSmall, textAlign = TextAlign.Center, maxLines = 1,
            color = if (on) scheme.onSurface else scheme.onSurfaceVariant,
        )
    }
}

@Composable
fun ExplainVpn(onClose: () -> Unit, onNext: () -> Unit) = AlertDialog(
    onDismissRequest = onClose,
    title = { Text(t("Android will ask about a VPN"), style = MaterialTheme.typography.titleLarge) },
    text = {
        Text(t("TunRay uses Android's VPN to send your apps' traffic through the servers you added. TunRay has no servers of its own, no account and no analytics. You can disconnect at any time."))
    },
    confirmButton = { TextButton(onNext) { Text(t("Continue")) } },
    dismissButton = { TextButton(onClose) { Text(t("Not now")) } },
    containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
)
