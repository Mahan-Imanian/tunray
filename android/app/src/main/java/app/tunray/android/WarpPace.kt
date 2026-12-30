// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import app.tunray.android.engine.WarpScan
import kotlin.math.exp

/** The four steps of a WARP search, in order. */
internal val WarpSteps = listOf("keys", "search", "confirm", "upload")

/** When each step of a search began, in ms since 1970. 0 when it hasn't, or nobody saw it. */
data class WarpTimes(val startedAt: Long, val began: List<Long> = listOf(0, 0, 0, 0), val ended: Long = 0) {
    /** How long a finished step took. */
    fun took(step: Int): Long? {
        val from = began[step].takeIf { it > 0 } ?: return null
        val to = began.drop(step + 1).firstOrNull { it > 0 } ?: ended
        return (to - from).takeIf { to > 0 && it >= 0 }
    }

    fun after(scan: WarpScan, now: Long): WarpTimes {
        val step = WarpSteps.indexOf(scan.stage)
        return when {
            step < 0 -> if (ended > 0) this else copy(ended = now)
            // It can go back for fresh keys, and what came after counts again then.
            began[step] == 0L || began.drop(step + 1).any { it > 0 } -> copy(began = began.mapIndexed { i, at -> if (i < step) at else if (i == step) now else 0 }, ended = 0)
            else -> this
        }
    }
}

internal fun WarpTimes?.next(scan: WarpScan, now: Long) = (this?.takeIf { it.startedAt == scan.startedAt } ?: WarpTimes(scan.startedAt)).after(scan, now)

/** How long the steps take, learned from the searches on this phone. The start is a guess within the 21 to 42 s measured on a filtered line. */
internal object WarpPace {
    val Guess = listOf(3000L, 8000L, 9000L, 8000L)

    /** What is left of a search that has been in [step] for [spent] ms. */
    fun left(usual: List<Long>, step: Int, spent: Long) = (usual[step] - spent).coerceAtLeast(1000) + usual.drop(step + 1).sum()

    /** How full the bar of a running step is. It slows down and never claims to be done. */
    fun part(usual: Long, spent: Long) = .96f * (1 - exp(-1.7f * spent / usual))

    fun late(usual: Long, spent: Long) = spent > usual * 2 + 3000

    /** Times in steps of 5 s, so the text doesn't change all the time. Null for the last few seconds. */
    fun round(left: Long): Int? = ((left + 2500) / 5000 * 5).toInt().takeIf { it > 0 }

    fun learn(usual: List<Long>, times: WarpTimes): List<Long> {
        val took = List(4) { times.took(it) ?: return usual }
        return usual.mapIndexed { i, old -> ((old + took[i]) / 2).coerceIn(500, 20_000) }
    }
}
