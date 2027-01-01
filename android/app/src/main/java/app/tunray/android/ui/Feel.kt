// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioAttributes
import android.os.Build
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.VibrationEffect.Composition.PRIMITIVE_CLICK
import android.os.VibrationEffect.Composition.PRIMITIVE_QUICK_FALL
import android.os.VibrationEffect.Composition.PRIMITIVE_QUICK_RISE
import android.os.VibrationEffect.Composition.PRIMITIVE_TICK
import android.os.Vibrator
import android.provider.Settings
import android.view.HapticFeedbackConstants
import android.view.View
import androidx.annotation.RequiresApi
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalView

/** One part of a touch: what it is, how strong from 0 to 1, and how many ms after the last one ended. */
private class Beat(val kind: Int, val strength: Float, val after: Int = 0)

/**
 * What a touch feels like. The more it changes, the stronger and longer it is: a step is a faint tick, a press a click,
 * and a connection a rise that ends in the strongest click of all. Going up means on, going down means off, and two
 * knocks mean no. [sign] is Android's nearest one, for a phone that can't play these parts.
 */
@SuppressLint("InlinedApi")
private enum class Touch(val sign: Int, vararg val beats: Beat) {
    Step(HapticFeedbackConstants.SEGMENT_TICK, Beat(PRIMITIVE_TICK, .4f)),
    Edge(HapticFeedbackConstants.GESTURE_THRESHOLD_ACTIVATE, Beat(PRIMITIVE_TICK, .75f)),
    On(HapticFeedbackConstants.TOGGLE_ON, Beat(PRIMITIVE_TICK, .3f), Beat(PRIMITIVE_CLICK, .6f, 40)),
    Off(HapticFeedbackConstants.TOGGLE_OFF, Beat(PRIMITIVE_CLICK, .4f)),
    Press(HapticFeedbackConstants.CONTEXT_CLICK, Beat(PRIMITIVE_CLICK, .7f)),
    Release(HapticFeedbackConstants.CONTEXT_CLICK, Beat(PRIMITIVE_CLICK, .5f), Beat(PRIMITIVE_QUICK_FALL, .35f, 20)),
    Found(HapticFeedbackConstants.SEGMENT_TICK, Beat(PRIMITIVE_TICK, .45f), Beat(PRIMITIVE_TICK, .8f, 70)),
    Land(HapticFeedbackConstants.SEGMENT_FREQUENT_TICK, Beat(PRIMITIVE_TICK, .3f)),
    Done(HapticFeedbackConstants.CONFIRM, Beat(PRIMITIVE_QUICK_RISE, .5f), Beat(PRIMITIVE_CLICK, 1f, 10)),
    Refused(HapticFeedbackConstants.REJECT, Beat(PRIMITIVE_CLICK, .8f), Beat(PRIMITIVE_CLICK, .55f, 110)),
}

/** Only what the user just did is answered, never something in the background. Android's own switch for touch feedback turns it off. */
class Feel(private val view: View) {
    @Suppress("DEPRECATION")
    private val motor = view.context.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator

    fun press() = play(Touch.Press)
    fun release() = play(Touch.Release)
    fun switch(on: Boolean) = play(if (on) Touch.On else Touch.Off)
    fun step() = play(Touch.Step)
    fun edge() = play(Touch.Edge)
    fun found() = play(Touch.Found)
    fun land() = play(Touch.Land)
    fun done() = play(Touch.Done)
    fun refused() = play(Touch.Refused)

    private fun play(touch: Touch) {
        if (Build.VERSION.SDK_INT < 30 || !compose(touch)) view.performHapticFeedback(touch.sign)
    }

    @RequiresApi(30)
    private fun compose(touch: Touch): Boolean {
        val motor = motor ?: return false
        if (!motor.areAllPrimitivesSupported(*IntArray(touch.beats.size) { touch.beats[it].kind })) return false
        val effect = VibrationEffect.startComposition().apply { for (b in touch.beats) addPrimitive(b.kind, b.strength, b.after) }.compose()
        if (Build.VERSION.SDK_INT >= 33) motor.vibrate(effect, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH))
        else {
            @Suppress("DEPRECATION")
            if (Settings.System.getInt(view.context.contentResolver, Settings.System.HAPTIC_FEEDBACK_ENABLED, 1) == 0) return true
            motor.vibrate(effect, AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).build())
        }
        return true
    }
}

@Composable
fun rememberFeel(): Feel = LocalView.current.let { view -> remember(view) { Feel(view) } }
