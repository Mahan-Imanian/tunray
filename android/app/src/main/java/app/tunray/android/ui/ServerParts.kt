// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
package app.tunray.android.ui

import app.tunray.android.speed
import app.tunray.android.ms
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.ui.text.style.TextAlign
import androidx.core.graphics.createBitmap
import androidx.core.graphics.set
import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import app.tunray.android.SANE_TIME
import app.tunray.android.R
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.border
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import app.tunray.android.ago
import app.tunray.android.engine.Engine
import app.tunray.android.engine.EngineError
import app.tunray.android.engine.Server
import app.tunray.android.iso
import app.tunray.android.mbps
import app.tunray.android.t
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/** Equal tiles side by side, or one under the other when large text would cut them. */
@Composable
internal fun Tiles(modifier: Modifier = Modifier, content: @Composable (part: Modifier) -> Unit) {
    if (largeText()) Column(modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) { content(Modifier.fillMaxWidth()) }
    else Row(modifier.fillMaxWidth().height(IntrinsicSize.Max), Arrangement.spacedBy(8.dp)) { content(Modifier.weight(1f).fillMaxHeight()) }
}

/** The two numbers people look at first: how quickly it answers and how fast it downloads. */
@Composable
internal fun Results(server: Server, testing: String?, onDelay: () -> Unit, onSpeed: () -> Unit, modifier: Modifier = Modifier) = Tiles(modifier) { part ->
    val now = System.currentTimeMillis()
    val delay = server.real
    Stat(
        t("Delay"),
        when {
            delay == null -> "–"
            delay.ok -> iso(ms(delay.ms ?: 0))
            else -> t("No answer")
        },
        server.testedAt?.takeIf { it > SANE_TIME }?.let { ago(it, now) } ?: if (delay == null) t("Not tested") else "",
        delayColor(delay),
        part,
        running = testing == "real",
        enabled = testing == null,
        onClick = onDelay,
    )
    val speed = server.speed
    Stat(
        t("Speed"),
        when {
            speed?.bytesPerSec != null -> iso(speed(speed.bytesPerSec))
            speed != null && !speed.ok -> t("Failed")
            else -> "–"
        },
        server.speedAt?.takeIf { it > SANE_TIME }?.let { ago(it, now) } ?: if (speed == null) t("Not tested") else "",
        null,
        part,
        running = testing == "speed",
        enabled = testing == null,
        onClick = onSpeed,
    )
}

/** A result that is also its own test button: tap it to measure again. */
@Composable
private fun Stat(label: String, value: String, note: String, color: androidx.compose.ui.graphics.Color?, modifier: Modifier, running: Boolean, enabled: Boolean, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Column(
        modifier.squish(press).clip(RoundedCornerShape(14.dp)).background(MaterialTheme.colorScheme.surfaceContainerHigh)
            .clickable(press, null, enabled = enabled, role = Role.Button, onClickLabel = t("Test again")) { onClick() }
            .padding(14.dp, 10.dp).semantics(mergeDescendants = true) {},
        Arrangement.spacedBy(1.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(label, Modifier.weight(1f), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (running) CircularProgressIndicator(Modifier.size(14.dp), strokeWidth = 2.dp)
            else Glyph(R.drawable.ic_arrow_path, size = 16.dp, tint = if (enabled) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline)
        }
        Text(value, style = MaterialTheme.typography.titleMedium.tabular, color = color ?: MaterialTheme.colorScheme.onSurface, maxLines = 1)
        Text(if (running) t("Testing…") else note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
    }
}

/** One of three equal ways to pass a server on. */
@Composable
internal fun ShareTile(text: String, @DrawableRes icon: Int, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Column(
        modifier.squish(press).clip(RoundedCornerShape(14.dp)).border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(14.dp))
            .clickable(press, null, role = Role.Button, onClick = onClick).heightIn(min = 64.dp).padding(8.dp, 10.dp),
        Arrangement.spacedBy(4.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        Glyph(icon, size = 22.dp, tint = MaterialTheme.colorScheme.primary)
        Text(text, textAlign = TextAlign.Center, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurface, maxLines = 2)
    }
}

/** The link as a QR code, for another phone to scan. */
@Composable
internal fun QrDialog(name: String, link: String, onClose: () -> Unit) {
    val image = remember(link) {
        val m = QRCodeWriter().encode(link, BarcodeFormat.QR_CODE, 0, 0, mapOf(EncodeHintType.MARGIN to 2))
        val bmp = createBitmap(m.width, m.height)
        for (x in 0 until m.width) for (y in 0 until m.height) bmp[x, y] = if (m[x, y]) 0xFF000000.toInt() else 0xFFFFFFFF.toInt()
        bmp.asImageBitmap()
    }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(name, style = MaterialTheme.typography.titleLarge, maxLines = 2) },
        text = {
            Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                // Always black on white, in either theme, so every scanner reads it.
                Image(
                    image, null,
                    Modifier.widthIn(max = 280.dp).fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(12.dp)).semantics { contentDescription = t("QR code") },
                    filterQuality = FilterQuality.None,
                )
                Text(t("Scan it in TunRay on another phone. Anyone with this code can use the server."), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        },
        confirmButton = { TextButton(onClose) { Text(t("Done")) } },
    )
}

/** Trusts the certificate a server shows now, for links that turn certificate checks off. */
@Composable
internal fun TrustDialog(model: AppModel, server: Server, onClose: () -> Unit) {
    var sha by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(server.id) {
        try {
            sha = Engine.request("cert_fingerprint") { put("id", server.id) }.jsonObject["sha256"]?.jsonPrimitive?.contentOrNull
        } catch (e: EngineError) {
            error = t(e.message ?: "Something went wrong")
        }
    }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(t("Trust the certificate of {name}?", "name" to iso(server.name)), style = MaterialTheme.typography.titleLarge) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(t("This server's link turns certificate checks off, which Xray no longer allows. TunRay can trust the certificate the server shows now, and refuse any other from then on."))
                when {
                    error != null -> Text(error!!, color = MaterialTheme.colorScheme.error)
                    sha == null -> Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                        CircularProgressIndicator(Modifier.padding(2.dp).widthIn(max = 18.dp), strokeWidth = 2.dp)
                        Text(t("Reading the certificate…"), style = MaterialTheme.typography.bodySmall)
                    }
                    else -> Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text(t("SHA-256 fingerprint"), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Text(sha!!.chunked(2).joinToString(":"), style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace))
                        Text(
                            t("Trust it only if you expect this server to use its own certificate. If someone on the network was in the way just now, this is their certificate. To be sure, compare it with the fingerprint your provider gives."),
                            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        },
        dismissButton = { TextButton(onClose) { Text(t("Cancel")) } },
        confirmButton = {
            TextButton({
                val value = sha ?: return@TextButton
                onClose()
                model.run { Engine.request("pin_certificate") { put("id", server.id); put("sha256", value) } }
            }, enabled = sha != null) { Text(t("Trust certificate")) }
        },
    )
}
