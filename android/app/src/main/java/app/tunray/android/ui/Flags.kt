// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.content.Context
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Image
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

/** A country's flag from the app's own drawings. */
internal fun flagOf(context: Context, code: String?): ImageBitmap? = if (code == null) null else flags[code]
    ?: runCatching { context.assets.open("flags/${code.lowercase()}.webp").use(BitmapFactory::decodeStream).asImageBitmap() }.getOrNull()?.also { flags.put(code, it) }

/** A country's flag, flat and with soft corners, or the sign for a server when there is none. [width] sets its size. */
@Composable
fun Flag(country: String?, width: Dp, modifier: Modifier = Modifier, tint: Color = MaterialTheme.colorScheme.onSurfaceVariant) {
    val context = LocalContext.current
    val image = remember(country) { flagOf(context, country) }
    Box(modifier.size(width, width * .75f), Alignment.Center) {
        if (image == null) return@Box Glyph(R.drawable.ic_server_stack, size = width * .7f / grown(1.dp).value, tint = tint)
        val shape = RoundedCornerShape(width * .14f)
        Image(image, null, Modifier.size(width, width * .75f).clip(shape).border(1.dp, LocalInk.current.flagEdge, shape), contentScale = ContentScale.Crop)
    }
}

/** The same for a server. */
@Composable
fun ServerFlag(server: Server, width: Dp, modifier: Modifier = Modifier, tint: Color = MaterialTheme.colorScheme.onSurfaceVariant) = Flag(server.land, width, modifier, tint)
