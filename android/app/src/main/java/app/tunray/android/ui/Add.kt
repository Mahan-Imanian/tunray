// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.Manifest
import android.content.ClipboardManager
import android.content.Context
import android.graphics.BitmapFactory
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import app.tunray.android.R
import app.tunray.android.engine.Engine
import app.tunray.android.looksImportable
import app.tunray.android.subscriptionUrl
import app.tunray.android.t
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.LuminanceSource
import com.google.zxing.MultiFormatReader
import com.google.zxing.NotFoundException
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.RGBLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.multi.qrcode.QRCodeMultiReader
import java.util.concurrent.Executors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

private enum class Way { Pick, Scan, Type, WarpHow, Warp, WarpByHand }

@Composable
fun AddSheet(model: AppModel) {
    val context = LocalContext.current
    val s by Engine.state.collectAsState()
    var way by rememberSaveable { mutableStateOf(Way.Pick) }
    val close = {
        model.adding = false
        model.importProblem = null
    }

    // The engine's own background scan doesn't count.
    val searching = s.warpScan?.let { it.running && !it.background } == true
    val warp = {
        way = if (searching) Way.Warp else Way.WarpHow
        model.importProblem = null
    }
    LaunchedEffect(model.wantsWarp) {
        if (model.wantsWarp) {
            model.wantsWarp = false
            warp()
        }
    }

    val photo = rememberLauncherForActivityResult(ActivityResultContracts.PickMultipleVisualMedia(20)) { uris ->
        if (uris.isNotEmpty()) model.run {
            val text = withContext(Dispatchers.Default) { uris.mapNotNull { readPhoto(context, it) }.joinToString("\n") }
            if (text.isEmpty()) model.say(t("No QR code found in that image")) else model.import(text, close)
        }
    }
    val file = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) model.run {
            val read = withContext(Dispatchers.IO) { uris.mapNotNull { readFile(context, it) } }
            if (read.isEmpty()) model.say(t("That file couldn't be read"))
            else model.import(read.map { (name, data) -> buildJsonObject { put("from", "file"); put("name", name); put("base64", data) } }, close)
        }
    }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { allowed ->
        if (allowed) way = Way.Scan else model.say(t("TunRay needs the camera to scan. You can also open a picture of the code."))
    }

    when (way) {
        Way.Pick -> Sheet(close, t("Add servers"), t("Subscriptions, share links, Clash and sing-box configs all work.")) {
            if (model.busy) {
                Box(Modifier.fillMaxWidth().padding(40.dp), Alignment.Center) { Reaching(40.dp) }
                return@Sheet
            }
            model.importProblem?.let { Problem(it, Modifier.padding(16.dp, 4.dp, 16.dp, 8.dp)) { model.importProblem = null } }
            Panel(Modifier.padding(horizontal = 16.dp)) {
            // Free servers come first until there are some, and then the way most servers come in.
            val used = s.servers.any { it.warp != null }
            val free = @Composable { SettingRow(t("Free WARP from Cloudflare"), note = t("Finds a WARP connection that works on this network"), icon = R.drawable.ic_cloud, trailing = {}, onClick = { warp() }) }
            if (!used) free()
            SettingRow(t("Paste from the clipboard"), note = t("A subscription address or one or more links"), icon = R.drawable.ic_clipboard, trailing = {}, onClick = {
                val text = clipboard(context)
                if (text.isNullOrBlank()) model.say(t("The clipboard is empty")) else if (!looksImportable(text)) way = Way.Type else model.import(text, close)
            })
            if (used) free()
            SettingRow(t("Scan a QR code"), icon = R.drawable.ic_qr_code, trailing = {}, onClick = { camera.launch(Manifest.permission.CAMERA) })
            SettingRow(t("Open a picture of a QR code"), icon = R.drawable.ic_photo, trailing = {}, onClick = {
                photo.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
            })
            SettingRow(t("Open a file"), icon = R.drawable.ic_folder_open, trailing = {}, onClick = { file.launch(arrayOf("*/*")) })
            SettingRow(t("Type or edit it"), icon = R.drawable.ic_pencil, trailing = {}, onClick = { way = Way.Type })
            }
        }
        Way.WarpHow -> Sheet(close, t("Free WARP from Cloudflare"), t("How do you want to set it up?")) {
            Panel(Modifier.padding(horizontal = 16.dp)) {
                SettingRow(t("Scan automatically"), note = t("TunRay tries many ways in at once and keeps the fastest that carries data."), icon = R.drawable.ic_magnifying_glass) {
                    way = Way.Warp
                    model.run { Engine.request("scan_warp") }
                }
                SettingRow(t("Set it up by hand"), note = t("Choose the transport, address and port yourself"), icon = R.drawable.ic_adjustments_vertical) { way = Way.WarpByHand }
            }
        }
        Way.Warp -> Sheet(close, t("Free WARP from Cloudflare"), t("TunRay tries many ways in at once and keeps the fastest that carries data.")) {
            model.importProblem?.let { Problem(it, Modifier.padding(16.dp, 0.dp, 16.dp, 12.dp)) { model.importProblem = null } }
            WarpButton(model, s, Modifier.padding(horizontal = 16.dp), onDone = close)
            if (!searching) QuietButton(t("Set it up by hand"), Modifier.fillMaxWidth().padding(16.dp, 8.dp), R.drawable.ic_adjustments_vertical) { way = Way.WarpByHand }
        }
        Way.WarpByHand -> WarpByHand(model, null, close)
        Way.Type -> Sheet(close, t("Links or subscription address")) { TypeIn(model, remember { clipboard(context)?.takeIf(::looksImportable).orEmpty() }, close) }
        Way.Scan -> Sheet(close, t("Scan a QR code"), t("Hold the code inside the frame.")) {
            Scanner(Modifier.padding(horizontal = 16.dp).widthIn(max = 420.dp).fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(20.dp)).align(Alignment.CenterHorizontally), {
                way = Way.Pick
                model.say(t("The camera didn't start. Open a picture of the code instead."))
            }) { text ->
                way = Way.Pick
                model.import(text, close)
            }
        }
    }
}

@Composable
private fun TypeIn(model: AppModel, start: String, done: () -> Unit) {
    var text by rememberSaveable { mutableStateOf(start) }
    val ready = looksImportable(text)
    Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(12.dp)) {
        OutlinedTextField(
            text, { text = it }, Modifier.fillMaxWidth().typed().heightIn(min = 120.dp, max = 240.dp), keyboardOptions = exact.copy(imeAction = ImeAction.Default),
            placeholder = { Text("vless://…", style = MaterialTheme.typography.bodyMedium) },
            textStyle = MaterialTheme.typography.bodyMedium.copy(textDirection = TextDirection.Ltr, lineBreak = LineBreak.Simple), shape = RoundedCornerShape(16.dp),
            supportingText = {
                Text(if (text.isBlank()) t("One link per line, or a whole subscription.") else if (!ready) t("This doesn't look like server links yet.") else if (subscriptionUrl(text) != null) t("A subscription address. It updates by itself from now on.") else t("Ready to add"))
            },
        )
        model.importProblem?.let { Problem(it) { model.importProblem = null } }
        MainButton(if (model.busy) t("Adding…") else t("Add"), Modifier.fillMaxWidth(), enabled = ready && !model.busy) { model.import(text, done) }
    }
}

/** Links another app opened with TunRay. Nothing is added without a yes. */
@Composable
fun Offer(model: AppModel, text: String) {
    val close = {
        model.offer = null
        model.importProblem = null
    }
    val sub = subscriptionUrl(text)
    Ask(
        if (sub != null) t("Add this subscription?") else t("Add these servers?"),
        if (looksImportable(text)) t("Another app sent this to TunRay. Add it only if you trust where it came from.") else t("This doesn't look like server links."),
        if (model.busy) t("Adding…") else t("Add"), close, { model.import(text, close) }, enabled = !model.busy && looksImportable(text),
    ) {
        Column(Modifier.padding(20.dp, 0.dp), Arrangement.spacedBy(8.dp)) {
            Ltr(text.trim().take(160), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            model.importProblem?.let { Problem(it) }
        }
    }
}

fun clipboard(context: Context): String? =
    context.getSystemService(ClipboardManager::class.java).primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(context)?.toString()

private const val MAX_FILE = 8 * 1024 * 1024

internal fun readShared(context: Context, uris: List<Uri>): String = uris.take(20).mapNotNull { uri ->
    if (context.contentResolver.getType(uri)?.startsWith("image/") == true) readPhoto(context, uri)
    else readFile(context, uri)?.let { Base64.decode(it.second, Base64.NO_WRAP).decodeToString() }
}.joinToString("\n")

private fun readFile(context: Context, uri: Uri): Pair<String, String>? = runCatching {
    val name = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "file"
    val data = context.contentResolver.openInputStream(uri)!!.use { input ->
        val buffer = java.io.ByteArrayOutputStream()
        val chunk = ByteArray(64 * 1024)
        while (true) {
            val n = input.read(chunk)
            if (n < 0) break
            buffer.write(chunk, 0, n)
            if (buffer.size() > MAX_FILE) return null
        }
        buffer.toByteArray()
    }
    name to Base64.encodeToString(data, Base64.NO_WRAP)
}.getOrNull()

internal fun decode(source: LuminanceSource): String? {
    val reader = MultiFormatReader().apply { setHints(mapOf(DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE), DecodeHintType.TRY_HARDER to true)) }
    for (s in listOf(source, source.invert())) {
        try {
            return reader.decodeWithState(BinaryBitmap(HybridBinarizer(s))).text
        } catch (_: NotFoundException) {
            reader.reset()
        }
    }
    return null
}

private fun decodeAll(source: LuminanceSource): String? {
    val several = runCatching { QRCodeMultiReader().decodeMultiple(BinaryBitmap(HybridBinarizer(source)), mapOf(DecodeHintType.TRY_HARDER to true)) }.getOrNull().orEmpty()
    return several.map { it.text }.distinct().takeIf { it.size > 1 }?.joinToString("\n") ?: decode(source)
}

private fun readPhoto(context: Context, uri: Uri): String? = runCatching {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    context.contentResolver.openInputStream(uri)!!.use { BitmapFactory.decodeStream(it, null, bounds) }
    var sample = 1
    while (maxOf(bounds.outWidth, bounds.outHeight) / sample > 2400) sample *= 2
    val bitmap = context.contentResolver.openInputStream(uri)!!.use { BitmapFactory.decodeStream(it, null, BitmapFactory.Options().apply { inSampleSize = sample }) }!!
    val pixels = IntArray(bitmap.width * bitmap.height)
    bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
    decodeAll(RGBLuminanceSource(bitmap.width, bitmap.height, pixels))
}.getOrNull()

@Composable
private fun Scanner(modifier: Modifier, onFail: () -> Unit, onFound: (String) -> Unit) {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val view = remember { PreviewView(context).apply { implementationMode = PreviewView.ImplementationMode.COMPATIBLE } }
    AndroidView({ view }, modifier)
    DisposableEffect(owner) {
        val worker = Executors.newSingleThreadExecutor()
        val main = ContextCompat.getMainExecutor(context)
        val pending = ProcessCameraProvider.getInstance(context)
        var over = false
        pending.addListener({
            if (over) return@addListener
            val preview = Preview.Builder().build().apply { surfaceProvider = view.surfaceProvider }
            val analysis = ImageAnalysis.Builder().setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST).build()
            analysis.setAnalyzer(worker) { frame ->
                val text = frame.use {
                    val plane = it.planes[0]
                    val data = ByteArray(plane.buffer.remaining()).also(plane.buffer::get)
                    runCatching { decode(PlanarYUVLuminanceSource(data, plane.rowStride, it.height, 0, 0, it.width, it.height, false)) }.getOrNull()
                }
                if (text != null) main.execute {
                    if (!over) {
                        over = true
                        onFound(text)
                    }
                }
            }
            runCatching { pending.get().bindToLifecycle(owner, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis) }.onFailure { onFail() }
        }, main)
        onDispose {
            over = true
            if (pending.isDone) runCatching { pending.get().unbindAll() }
            worker.shutdown()
        }
    }
}
