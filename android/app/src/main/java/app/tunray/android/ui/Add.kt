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
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import app.tunray.android.R
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Snapshot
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
import java.util.concurrent.Executors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

private enum class Way { Pick, Scan, Type }

/** One place for every way to bring servers in. */
@Composable
fun AddSheet(model: AppModel) {
    val context = LocalContext.current
    var way by remember { mutableStateOf(Way.Pick) }
    val close = {
        model.adding = false
        model.importProblem = null
    }

    val photo = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) model.run {
            val text = withContext(Dispatchers.Default) { readPhoto(context, uri) }
            if (text == null) model.say(t("No QR code found in that image")) else model.import(text, close)
        }
    }
    val file = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.run {
            val read = withContext(Dispatchers.IO) { readFile(context, uri) }
            if (read == null) model.say(t("That file couldn't be read"))
            else model.import(buildJsonObject { put("from", "file"); put("name", read.first); put("base64", read.second) }, close)
        }
    }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { allowed ->
        if (allowed) way = Way.Scan else model.say(t("TunRay needs the camera to scan. You can also open a picture of the code."))
    }

    when (way) {
        Way.Pick -> Sheet(close, t("Add servers"), t("Subscriptions, share links, Clash and sing-box configs all work.")) {
            if (model.busy) {
                Box(Modifier.fillMaxWidth().padding(40.dp), Alignment.Center) { CircularProgressIndicator() }
                return@Sheet
            }
            model.importProblem?.let { Problem(it, Modifier.padding(16.dp, 4.dp, 16.dp, 8.dp)) { model.importProblem = null } }
            SettingRow(t("Paste from the clipboard"), note = t("A subscription address or one or more links"), icon = R.drawable.ic_clipboard_document, trailing = {}, onClick = {
                val text = clipboard(context)
                if (text.isNullOrBlank()) model.say(t("The clipboard is empty")) else if (!looksImportable(text)) way = Way.Type else model.import(text, close)
            })
            SettingRow(t("Scan a QR code"), icon = R.drawable.ic_qr_code, trailing = {}, onClick = { camera.launch(Manifest.permission.CAMERA) })
            SettingRow(t("Open a picture of a QR code"), icon = R.drawable.ic_photo, trailing = {}, onClick = {
                photo.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
            })
            SettingRow(t("Open a file"), icon = R.drawable.ic_folder_open, trailing = {}, onClick = { file.launch(arrayOf("*/*")) })
            SettingRow(t("Type or edit it"), icon = R.drawable.ic_pencil, trailing = {}, onClick = { way = Way.Type })
        }
        Way.Type -> Sheet(close, t("Links or subscription address")) { TypeIn(model, remember { clipboard(context)?.takeIf(::looksImportable).orEmpty() }, close) }
        Way.Scan -> Sheet(close, t("Scan a QR code"), t("Hold the code inside the frame.")) {
            Scanner(Modifier.padding(horizontal = 16.dp).widthIn(max = 420.dp).fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(20.dp)).align(Alignment.CenterHorizontally)) { text ->
                way = Way.Pick
                model.import(text, close)
            }
        }
    }
}

@Composable
private fun TypeIn(model: AppModel, start: String, done: () -> Unit) {
    var text by remember { mutableStateOf(start) }
    val ready = looksImportable(text)
    Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(12.dp)) {
        OutlinedTextField(
            text, { text = it }, Modifier.fillMaxWidth().heightIn(min = 120.dp, max = 240.dp),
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
    AlertDialog(
        onDismissRequest = close,
        title = { Text(if (sub != null) t("Add this subscription?") else t("Add these servers?"), style = MaterialTheme.typography.titleLarge) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(if (looksImportable(text)) t("Another app sent this to TunRay. Add it only if you trust where it came from.") else t("This doesn't look like server links."))
                Ltr(text.trim().take(160), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                model.importProblem?.let { Problem(it) }
            }
        },
        confirmButton = { TextButton({ model.import(text, close) }, enabled = !model.busy && looksImportable(text)) { Text(if (model.busy) t("Adding…") else t("Add")) } },
        dismissButton = { TextButton(close) { Text(t("Cancel")) } },
        containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
    )
}

/** Looks for a WARP connection that works here, and adds what it finds. */
@Composable
fun WarpButton(model: AppModel, s: Snapshot, modifier: Modifier = Modifier) {
    val scan = s.warpScan?.takeIf { !it.background }
    Column(modifier, Arrangement.spacedBy(8.dp)) {
        if (scan?.running == true) {
            QuietButton(
                when (scan.stage) {
                    "keys" -> t("Getting keys from Cloudflare…")
                    "search" -> t("Trying ways to reach WARP…")
                    else -> t("Checking the best ones…")
                },
                Modifier.fillMaxWidth(), R.drawable.ic_x_mark,
            ) { model.run { Engine.request("cancel_warp_scan") } }
        } else {
            QuietButton(t("Find a WARP connection"), Modifier.fillMaxWidth(), R.drawable.ic_cloud) { model.run { Engine.request("scan_warp") } }
            if (scan?.stage == "failed") Text(t("Nothing got through on this network. Try again later, or on another network."), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
            if (scan?.stage == "done" && scan.found.isNotEmpty()) Text(t("Found {n} that work", "n" to scan.found.size), style = MaterialTheme.typography.bodySmall, color = LocalSignal.current.goText)
        }
    }
}

private fun clipboard(context: Context): String? =
    context.getSystemService(ClipboardManager::class.java).primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(context)?.toString()

private const val MAX_FILE = 8 * 1024 * 1024

/** The file's name and its content as base64. */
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

private fun readPhoto(context: Context, uri: Uri): String? = runCatching {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    context.contentResolver.openInputStream(uri)!!.use { BitmapFactory.decodeStream(it, null, bounds) }
    var sample = 1
    while (maxOf(bounds.outWidth, bounds.outHeight) / sample > 2400) sample *= 2
    val bitmap = context.contentResolver.openInputStream(uri)!!.use { BitmapFactory.decodeStream(it, null, BitmapFactory.Options().apply { inSampleSize = sample }) }!!
    val pixels = IntArray(bitmap.width * bitmap.height)
    bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
    decode(RGBLuminanceSource(bitmap.width, bitmap.height, pixels))
}.getOrNull()

@Composable
private fun Scanner(modifier: Modifier, onFound: (String) -> Unit) {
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
            runCatching { pending.get().bindToLifecycle(owner, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis) }
        }, main)
        onDispose {
            over = true
            if (pending.isDone) runCatching { pending.get().unbindAll() }
            worker.shutdown()
        }
    }
}
