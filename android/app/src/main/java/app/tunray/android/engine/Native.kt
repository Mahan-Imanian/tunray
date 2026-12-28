// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.engine

/** What the app tells the engine. Tests put their own in place of the real one. */
interface Bridge {
    fun send(line: String)
    fun setTun(fd: Int, mtu: Int, ipv6: Boolean)
    fun reopen()
    fun setNetwork(json: String)
}

internal object NativeBridge : Bridge {
    override fun send(line: String) = Native.send(line)
    override fun setTun(fd: Int, mtu: Int, ipv6: Boolean) = Native.setTun(fd, mtu, ipv6)
    override fun reopen() = Native.reopen()
    override fun setNetwork(json: String) = Native.setNetwork(json)
}

/** The Rust engine, the same one as on Windows. See core/crates/vpn-android. */
object Native {
    init {
        System.loadLibrary("tunray")
    }

    interface Sink {
        /** One reply or event, as a JSON line. */
        fun onLine(line: String)
    }

    @JvmStatic external fun start(data: String, libs: String, exports: String, sink: Sink)
    @JvmStatic external fun send(line: String)
    @JvmStatic external fun setTun(fd: Int, mtu: Int, ipv6: Boolean)
    @JvmStatic external fun reopen()
    @JvmStatic external fun setNetwork(json: String)
}
