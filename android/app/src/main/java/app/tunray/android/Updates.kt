// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.content.pm.Signature
import android.net.ConnectivityManager
import android.os.Build
import android.os.SystemClock
import android.util.Log
import androidx.annotation.VisibleForTesting
import androidx.core.content.IntentCompat
import app.tunray.android.engine.Engine
import app.tunray.android.engine.EngineError
import app.tunray.android.engine.json
import app.tunray.android.ui.MainActivity
import app.tunray.android.vpn.Notify
import app.tunray.android.vpn.Tunnel
import java.io.File
import java.io.IOException
import kotlin.time.Duration.Companion.hours
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/** Where a new version is on its way to the phone. */
sealed interface Update {
    data object Idle : Update
    data object Checking : Update
    data object None : Update
    /** Found, and waiting for Wi-Fi or for the user to ask for it. */
    data class Out(val version: String, val size: Long?) : Update
    data class Downloading(val version: String, val done: Long, val total: Long?) : Update
    data class Ready(val version: String) : Update
    data class Installing(val version: String) : Update
    data class Failed(val why: String) : Update
}

@Serializable
data class Release(val version: String, val sha256: String, val size: Long? = null, val here: Boolean = false)

/**
 * New versions from GitHub. The engine looks for them and downloads them, and Android installs them: from Android 12 on
 * without a question, before that after the user confirms it. Android refuses an app signed with another key.
 */
object Updates {
    private val FIRST_CHECK = 5.seconds
    private val EVERY = 6.hours
    private val ON_OPEN = 1.hours
    /** How long the app has to be out of sight before it's replaced, since the user may only be copying a link. */
    private val AWAY = 1.minutes

    private val now = MutableStateFlow<Update>(Update.Idle)
    val phase: StateFlow<Update> = now

    private val one = Mutex()
    private var checkedAt: Long? = null
    private var found: Release? = null
    private var file: File? = null
    private var session = -1
    /** Android wanted to ask first for this version, so TunRay doesn't try it behind the user's back again. */
    private val asks = MutableStateFlow<String?>(null)

    fun start(context: Context, scope: CoroutineScope) {
        scope.launch {
            Engine.ready.first { it }
            delay(FIRST_CHECK)
            while (true) {
                if (Prefs.autoUpdate.value) refresh(context)
                delay(EVERY)
            }
        }
        scope.launch { Prefs.autoUpdate.collect { UpdateJob.plan(context, it) } }
        scope.launch {
            combine(now, MainActivity.shown) { phase, shown -> phase is Update.Downloading && !shown }.distinctUntilChanged().collect { if (it) UpdateJob.now(context) }
        }
        scope.launch {
            combine(now, Tunnel.status, MainActivity.shown, asks) { phase, status, shown, asks ->
                (phase as? Update.Ready)?.takeIf { !shown && Prefs.autoUpdate.value }?.let { it.version to (status == Status.Off && asks != it.version && Build.VERSION.SDK_INT >= 31) }
            }.collectLatest { (version, quietly) ->
                if (version == null) return@collectLatest
                if (quietly) {
                    UpdateJob.now(context)
                    delay(AWAY)
                    install(context)
                } else if (Prefs.told != "$version ready") {
                    Prefs.told = "$version ready"
                    Notify.updateReady(context, version)
                }
            }
        }
    }

    private operator fun Pair<String, Boolean>?.component1() = this?.first
    private operator fun Pair<String, Boolean>?.component2() = this?.second == true

    @VisibleForTesting
    internal fun reset() {
        now.value = Update.Idle
        asks.value = null
        checkedAt = null
        found = null
        file = null
    }

    /** The app came to the front. The first time is left to the check at the start. */
    fun opened(context: Context) {
        val last = checkedAt ?: return
        if (Prefs.autoUpdate.value && SystemClock.elapsedRealtime() - last > ON_OPEN.inWholeMilliseconds) App.scope.launch { refresh(context) }
    }

    /** The user asked for a check, so problems are shown too. */
    fun check(context: Context) = App.scope.launch { refresh(context, quiet = false) }

    /** Downloads the version that was found, on any network. */
    fun download(context: Context) = App.scope.launch { one.withLock { found?.let { fetch(context, it, quiet = false) } } }

    suspend fun refresh(context: Context, quiet: Boolean = true) = one.withLock {
        val before = now.value
        if (before is Update.Installing || quiet && checkedAt?.let { SystemClock.elapsedRealtime() - it < 60_000 } == true) return@withLock
        if (!quiet) now.value = Update.Checking
        val release = try {
            Engine.request("check_release") {
                put("from", BuildConfig.RELEASES)
                put("current", BuildConfig.VERSION_NAME)
            }.takeIf { it !is JsonNull }?.let { json.decodeFromJsonElement<Release>(it) }
        } catch (e: EngineError) {
            now.value = if (quiet) before else Update.Failed(t(e.message.orEmpty()))
            return@withLock
        }
        checkedAt = SystemClock.elapsedRealtime()
        found = release
        when {
            release == null -> now.value = Update.None
            before == Update.Ready(release.version) -> now.value = before
            !release.here && context.getSystemService(ConnectivityManager::class.java).isActiveNetworkMetered -> now.value = Update.Out(release.version, release.size)
            else -> fetch(context, release, quiet)
        }
    }

    private suspend fun fetch(context: Context, release: Release, quiet: Boolean) {
        now.value = Update.Downloading(release.version, 0, release.size)
        now.value = try {
            val got = File(
                Engine.request("download_release") {
                    put("from", BuildConfig.RELEASES)
                    put("version", release.version)
                    put("sha256", release.sha256)
                }.jsonObject.getValue("path").jsonPrimitive.content,
            )
            val problem = withContext(Dispatchers.IO) { problemWith(context, got) }
            file = got
            if (problem == null) Update.Ready(release.version) else Update.Failed(problem)
        } catch (e: EngineError) {
            if (quiet) Update.Out(release.version, release.size) else Update.Failed(t(e.message.orEmpty()))
        }
    }

    internal fun arrived(done: Long, total: Long?) = now.update { if (it is Update.Downloading) it.copy(done = done, total = total ?: it.total) else it }

    /** What would make Android refuse the file, in the user's language. */
    private fun problemWith(context: Context, apk: File): String? {
        val pm = context.packageManager
        val new = pm.getPackageArchiveInfo(apk.path, SIGNERS)
        if (new == null || new.packageName != context.packageName) return t("Android couldn't install it")
        val signers = signers(new)
        if (signers.isEmpty() || signers.any(signers(pm.getPackageInfo(context.packageName, SIGNERS))::contains)) return null
        return otherKey()
    }

    private fun otherKey() = t("This copy of TunRay was signed with another key, so new versions can't replace it. Save a backup, remove TunRay and install the new version from GitHub.")

    @Suppress("DEPRECATION")
    private val SIGNERS = if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES else PackageManager.GET_SIGNATURES

    @Suppress("DEPRECATION")
    private fun signers(p: PackageInfo): List<Signature> {
        val all = if (Build.VERSION.SDK_INT >= 28) p.signingInfo?.run { if (hasMultipleSigners()) apkContentsSigners else signingCertificateHistory } else p.signatures
        return all.orEmpty().toList()
    }

    /** Hands the downloaded version to Android. When it works, Android ends this process and starts the new version. */
    fun install(context: Context) {
        val version = (now.value as? Update.Ready)?.version ?: return
        val apk = file ?: return
        now.value = Update.Installing(version)
        App.scope.launch {
            try {
                withContext(Dispatchers.IO) { commit(context, apk) }
            } catch (e: IOException) {
                failed(e)
            } catch (e: RuntimeException) {
                failed(e)
            }
        }
    }

    private fun failed(e: Exception) {
        Log.w("TunRay", "the new version wasn't installed", e)
        now.value = Update.Failed(if (e is IOException) t("There isn't enough free space to install it") else t("Android couldn't install it"))
    }

    // The status goes to a receiver that only Android and TunRay reach, and Android has to be able to add to it.
    @SuppressLint("RequestInstallPackagesPolicy")
    private fun commit(context: Context, apk: File) {
        val installer = context.packageManager.packageInstaller
        for (old in installer.mySessions) runCatching { installer.abandonSession(old.sessionId) }
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(context.packageName)
            setSize(apk.length())
            if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val id = installer.createSession(params)
        session = id
        installer.openSession(id).use { s ->
            s.openWrite("tunray", 0, apk.length()).use { out ->
                apk.inputStream().use { it.copyTo(out, 256 * 1024) }
                s.fsync(out)
            }
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
            s.commit(PendingIntent.getBroadcast(context, id, Intent(context, InstallReceiver::class.java), flags).intentSender)
        }
    }

    internal fun answered(context: Context, intent: Intent) {
        val id = intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1)
        if (id != session) return
        val version = found?.version ?: return
        when (val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                val question = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java)
                if (MainActivity.visible && question != null) {
                    runCatching { context.startActivity(question.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                } else {
                    asks.value = version
                    runCatching { context.packageManager.packageInstaller.abandonSession(id) }
                }
                now.value = Update.Ready(version)
            }
            PackageInstaller.STATUS_SUCCESS, PackageInstaller.STATUS_FAILURE_ABORTED -> now.value = Update.Ready(version)
            else -> {
                Log.w("TunRay", "Android refused the new version: $status ${intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
                now.value = Update.Failed(
                    when (status) {
                        PackageInstaller.STATUS_FAILURE_STORAGE -> t("There isn't enough free space to install it")
                        PackageInstaller.STATUS_FAILURE_CONFLICT -> otherKey()
                        PackageInstaller.STATUS_FAILURE_BLOCKED -> t("This device doesn't let TunRay install new versions")
                        else -> t("Android couldn't install it")
                    },
                )
            }
        }
    }
}

/** Hears from Android how an install went. */
class InstallReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) = Updates.answered(context.applicationContext, intent)
}

/**
 * Looks for a new version once a day on Wi-Fi, also when nobody opened the app. [now] finishes one that is under way,
 * because Android stops an app that is out of sight unless a job runs.
 */
class UpdateJob : JobService() {
    private var work: Job? = null

    override fun onStartJob(params: JobParameters): Boolean {
        work = App.scope.launch {
            withTimeoutOrNull(9.minutes) {
                Updates.refresh(applicationContext)
                // Long enough for a version that is ready to go in by itself.
                if (Updates.phase.value is Update.Ready) delay(2.minutes)
            }
            jobFinished(params, false)
        }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean {
        work?.cancel()
        return false
    }

    companion object {
        private const val DAILY = 1
        private const val NOW = 2

        fun plan(context: Context, on: Boolean) {
            val jobs = context.getSystemService(JobScheduler::class.java)
            if (!on) return jobs.cancelAll()
            if (jobs.getPendingJob(DAILY) != null) return
            jobs.schedule(
                JobInfo.Builder(DAILY, ComponentName(context, UpdateJob::class.java))
                    .setPeriodic(24.hours.inWholeMilliseconds).setRequiredNetworkType(JobInfo.NETWORK_TYPE_UNMETERED).setPersisted(true).build(),
            )
        }

        fun now(context: Context) {
            context.getSystemService(JobScheduler::class.java).schedule(JobInfo.Builder(NOW, ComponentName(context, UpdateJob::class.java)).setOverrideDeadline(0).build())
        }
    }
}
