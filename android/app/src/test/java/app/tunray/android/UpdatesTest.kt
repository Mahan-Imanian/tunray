// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.app.NotificationManager
import android.app.job.JobScheduler
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.Signature
import android.content.pm.SigningInfo
import android.net.ConnectivityManager
import android.net.NetworkInfo
import android.os.Build
import android.os.Looper
import androidx.test.core.app.ApplicationProvider
import app.tunray.android.engine.Bridge
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.json
import app.tunray.android.ui.MainActivity
import app.tunray.android.vpn.BootReceiver
import java.io.File
import java.time.Duration
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadow.api.Shadow
import org.robolectric.shadows.ShadowNetworkInfo
import org.robolectric.shadows.ShadowSigningInfo
import org.robolectric.util.ReflectionHelpers

/** From a release on GitHub to Android's answer, with a made-up engine. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class UpdatesTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val apk = File(context.filesDir, "new.apk")
    private var release: String? = """{"version":"9.0.0","sha256":"00","size":3,"here":false}"""
    private var downloads = 0
    private val mine = Signature("aa")

    private val engine = object : Bridge {
        override fun send(line: String) {
            val message = json.parseToJsonElement(line).jsonObject
            val id = message.getValue("id").jsonPrimitive.content
            val answer = when (message.getValue("req").jsonObject.getValue("type").jsonPrimitive.content) {
                "check_release" -> release?.let { """"ok":true,"data":$it""" } ?: """"ok":false,"data":"Couldn't reach GitHub. Check your connection and try again.""""
                "download_release" -> {
                    downloads++
                    """"ok":true,"data":{"path":${kotlinx.serialization.json.JsonPrimitive(apk.path)}}"""
                }
                else -> """"ok":true,"data":null"""
            }
            Engine.receive("""{"id":$id,$answer}""")
        }

        override fun setTun(fd: Int, mtu: Int, ipv6: Boolean) = Unit
        override fun reopen() = Unit
        override fun setNetwork(json: String) = Unit
    }

    @Before
    fun setUp() {
        // Android makes the installer on first use without a lock, and two threads at once would each get their own list of sessions.
        context.packageManager.packageInstaller
        Prefs.load(context)
        I18n.use(context, Lang.En)
        App.broken.value = null
        Engine.bridge = engine
        Engine.state.value = Snapshot()
        Engine.ready.value = true
        MainActivity.shown.value = false
        Updates.reset()
        apk.writeText("apk")
        signed(mine)
        metered(false)
    }

    @After
    fun tearDown() {
        scope.cancel()
        MainActivity.shown.value = false
        Engine.ready.value = false
    }

    private fun signing(by: Signature) = (Shadow.newInstanceOf(SigningInfo::class.java) as SigningInfo).also { (Shadow.extract(it) as ShadowSigningInfo).setSignatures(arrayOf(by)) }

    /** The installed app is always signed with [mine], and the downloaded one with [by]. */
    private fun signed(by: Signature) {
        val pm = shadowOf(context.packageManager)
        pm.getInternalMutablePackageInfo(context.packageName).signingInfo = signing(mine)
        pm.setPackageArchiveInfo(apk.path, PackageInfo().apply { packageName = context.packageName; signingInfo = signing(by) })
    }

    private fun metered(on: Boolean) = shadowOf(context.getSystemService(ConnectivityManager::class.java)).setActiveNetworkInfo(ShadowNetworkInfo.newInstance(NetworkInfo.DetailedState.CONNECTED, if (on) ConnectivityManager.TYPE_MOBILE else ConnectivityManager.TYPE_WIFI, 0, true, NetworkInfo.State.CONNECTED))

    private fun idle(ms: Long = 0) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms))

    /** Files are read on another thread, so what follows from them is waited for. */
    private fun until(what: String, done: () -> Boolean) {
        val end = System.nanoTime() + 30_000_000_000
        while (!done()) {
            assertTrue("$what, but it is ${Updates.phase.value}", System.nanoTime() < end)
            idle()
            Thread.sleep(5)
        }
    }

    private fun becomes(phase: Update) = until("waited for $phase") { Updates.phase.value == phase }
    private fun check() = Updates.check(context)
    private fun sessions() = context.packageManager.packageInstaller.mySessions

    private fun answer(status: Int) {
        val session = context.packageManager.packageInstaller.mySessions.single().sessionId
        Updates.answered(context, Intent().putExtra(PackageInstaller.EXTRA_SESSION_ID, session).putExtra(PackageInstaller.EXTRA_STATUS, status).putExtra(Intent.EXTRA_INTENT, Intent("confirm")))
        idle()
    }

    @Test fun `the used file is removed after an update`() {
        val used = File(context.filesDir, "engine/update/TunRay_9.0.0_android-universal.apk")
        used.parentFile!!.mkdirs()
        used.writeText("apk")
        BootReceiver().onReceive(context, Intent(Intent.ACTION_MY_PACKAGE_REPLACED))
        assertTrue(!used.exists())
    }

    @Test fun `a new version is downloaded and ready`() {
        check()
        becomes(ready)
        // Asking again doesn't download it again.
        check()
        idle()
        becomes(ready)
        assertEquals(1, downloads)
    }

    @Test fun `mobile data is left alone until the user asks`() {
        metered(true)
        check()
        becomes(Update.Out("9.0.0", 3))
        assertEquals(0, downloads)
        Updates.download(context)
        becomes(ready)
    }

    @Test fun `no new version and no connection`() {
        release = "null"
        check()
        becomes(Update.None)
        release = null
        check()
        becomes(Update.Failed(t("Couldn't reach GitHub. Check your connection and try again.")))
    }

    @Test fun `a version signed with another key is never handed to Android`() {
        signed(Signature("bb"))
        check()
        until("waited for a problem") { Updates.phase.value is Update.Failed }
        assertTrue((Updates.phase.value as Update.Failed).why.startsWith("This copy of TunRay was signed with another key"))
        Updates.install(context)
        idle()
        assertTrue(sessions().isEmpty())
    }

    @Test fun `Android's question opens while the app is shown`() {
        MainActivity.shown.value = true
        check()
        becomes(ready)
        Updates.install(context)
        until("waited for the install") { committed() }
        answer(PackageInstaller.STATUS_PENDING_USER_ACTION)
        assertEquals("confirm", shadowOf(context as android.app.Application).nextStartedActivity.action)
        assertEquals(ready, Updates.phase.value)
        answer(PackageInstaller.STATUS_FAILURE_STORAGE)
        assertEquals(Update.Failed(t("There isn't enough free space to install it")), Updates.phase.value)
    }

    @Test fun `it goes in by itself once the app is out of sight`() {
        MainActivity.shown.value = true
        Updates.start(context, scope)
        idle(6_000)
        becomes(ready)
        idle(120_000)
        assertTrue(sessions().isEmpty())
        MainActivity.shown.value = false
        idle(30_000)
        assertTrue(sessions().isEmpty())
        idle(31_000)
        until("waited for the install") { committed() }
        assertNull(note())
        // Android wants to ask after all, which it can only do while the app is open.
        answer(PackageInstaller.STATUS_PENDING_USER_ACTION)
        assertNull(shadowOf(context as android.app.Application).nextStartedActivity)
        assertEquals(t("TunRay {v} is ready", "v" to "9.0.0"), note())
        idle(120_000)
        assertEquals(ready, Updates.phase.value)
    }

    @Test fun `an older Android is asked from a notification`() {
        val real = Build.VERSION.SDK_INT
        ReflectionHelpers.setStaticField(Build.VERSION::class.java, "SDK_INT", 30)
        try {
            Updates.start(context, scope)
            idle(6_000)
            becomes(ready)
            idle(120_000)
            assertEquals(t("TunRay {v} is ready", "v" to "9.0.0"), note())
            assertTrue(sessions().isEmpty())
        } finally {
            ReflectionHelpers.setStaticField(Build.VERSION::class.java, "SDK_INT", real)
        }
    }

    @Test fun `switched off it neither looks nor plans to`() {
        Updates.start(context, scope)
        idle()
        val jobs = context.getSystemService(JobScheduler::class.java)
        assertNotNull(jobs.getPendingJob(1))
        Prefs.setAutoUpdate(false)
        idle(6_000)
        assertNull(jobs.getPendingJob(1))
        assertEquals(Update.Idle, Updates.phase.value)
    }

    private val ready = Update.Ready("9.0.0")
    /** The file is handed over on another thread, which has nothing else to show for it. */
    private fun committed() = (Updates.phase.value is Update.Installing && sessions().isNotEmpty()).also { if (it) Thread.sleep(500) }
    private fun note() = shadowOf(context.getSystemService(NotificationManager::class.java)).allNotifications.firstOrNull()?.extras?.getString("android.title")
}
