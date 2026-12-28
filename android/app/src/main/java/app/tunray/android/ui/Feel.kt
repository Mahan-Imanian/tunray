// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.annotation.SuppressLint
import android.view.HapticFeedbackConstants
import android.view.View
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalView

/**
 * What a touch feels like. Each sign means one thing everywhere: a press was taken, something went on or off, one step
 * further, done, or refused. Only what the user just did is answered, never something in the background, and never with
 * a long buzz. Android leaves out what the phone can't play cleanly or what the user turned off.
 */
@SuppressLint("InlinedApi")
class Feel(private val view: View) {
    fun press() = play(HapticFeedbackConstants.CONTEXT_CLICK)
    fun switch(on: Boolean) = play(if (on) HapticFeedbackConstants.TOGGLE_ON else HapticFeedbackConstants.TOGGLE_OFF)
    fun step() = play(HapticFeedbackConstants.SEGMENT_TICK)
    fun edge() = play(HapticFeedbackConstants.GESTURE_THRESHOLD_ACTIVATE)
    fun done() = play(HapticFeedbackConstants.CONFIRM)
    fun refused() = play(HapticFeedbackConstants.REJECT)

    // An older Android doesn't know the newer signs and answers them with nothing.
    private fun play(sign: Int) {
        view.performHapticFeedback(sign)
    }
}

@Composable
fun rememberFeel(): Feel = LocalView.current.let { view -> remember(view) { Feel(view) } }
