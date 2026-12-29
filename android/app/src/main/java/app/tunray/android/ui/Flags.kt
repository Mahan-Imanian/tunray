// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.content.Context
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tunray.android.R
import app.tunray.android.engine.Server
import app.tunray.android.land

private val flags = LruCache<String, ImageBitmap>(96)

internal fun flagOf(context: Context, code: String?): ImageBitmap? = if (code == null) null else flags[code]
    ?: runCatching { context.assets.open("flags/${code.lowercase()}.webp").use(BitmapFactory::decodeStream).asImageBitmap() }.getOrNull()?.also { flags.put(code, it) }

private val coins = LruCache<String, ImageBitmap>(48)

/** The square flag, for a coin. Its signs are placed so that the circle doesn't cut them. */
internal fun coinOf(context: Context, code: String): ImageBitmap? = coins[code]
    ?: runCatching { context.assets.open("coins/${code.lowercase()}.webp").use(BitmapFactory::decodeStream).asImageBitmap() }.getOrNull()?.also { coins.put(code, it) }

/** A country's flag, flat and with soft corners, or the same shape with a globe while the country isn't known. [width] sets its size. */
@Composable
fun Flag(country: String?, width: Dp, modifier: Modifier = Modifier, tint: Color = MaterialTheme.colorScheme.onSurfaceVariant, unknown: Int = R.drawable.ic_globe_alt) {
    val context = LocalContext.current
    val image = remember(country) { flagOf(context, country) }
    Box(modifier.size(width, width * .75f), Alignment.Center) {
        val shape = RoundedCornerShape(width * .14f)
        if (image == null) {
            Box(Modifier.size(width, width * .75f).background(tint.copy(alpha = .13f), shape), Alignment.Center) { Glyph(unknown, size = width * .54f / grown(1.dp).value, tint = tint) }
            return@Box
        }
        Image(image, null, Modifier.size(width, width * .75f).clip(shape).border(1.dp, LocalInk.current.flagEdge, shape), contentScale = ContentScale.Crop)
    }
}

@Composable
fun ServerFlag(server: Server, width: Dp, modifier: Modifier = Modifier, tint: Color = MaterialTheme.colorScheme.onSurfaceVariant) = Flag(server.land, width, modifier, tint, signOf(server))

/** What stands on a server's card while its country isn't known. */
internal fun signOf(server: Server) = if (server.warp != null) R.drawable.ic_cloud else R.drawable.ic_globe_alt
