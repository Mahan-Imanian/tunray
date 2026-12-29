// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown

/** The text field that is being typed in, if any. */
private var active: Place? = null

private class Place(var at: LayoutCoordinates? = null)

/** Marks a text field, so [leavesFields] knows where it is. */
@Composable
fun Modifier.typed(): Modifier {
    val place = remember { Place() }
    return onGloballyPositioned { place.at = it }.onFocusChanged { if (it.isFocused) active = place else if (active === place) active = null }
}

/** A tap beside the field that is being typed in lets go of it, and still does what it was for. Scrolling doesn't. */
@Composable
fun Modifier.leavesFields(): Modifier {
    val focus = LocalFocusManager.current
    val whole = remember { Place() }
    return onGloballyPositioned { whole.at = it }.pointerInput(focus) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            while (true) {
                // By then another field that was tapped has taken over.
                val finger = awaitPointerEvent(PointerEventPass.Final).changes.firstOrNull { it.id == down.id } ?: break
                if ((finger.position - down.position).getDistance() > viewConfiguration.touchSlop) break
                if (finger.pressed) continue
                val field = active?.at?.takeIf { it.isAttached } ?: break
                val here = whole.at?.takeIf { it.isAttached } ?: break
                val on = field.screenToLocal(here.localToScreen(finger.position))
                if (on.x < 0 || on.y < 0 || on.x > field.size.width || on.y > field.size.height) focus.clearFocus()
                break
            }
        }
    }
}

/** Closing the keyboard lets go of the field too. */
@Composable
fun KeyboardClosed(open: Boolean) {
    val focus = LocalFocusManager.current
    val was = remember { booleanArrayOf(open) }
    LaunchedEffect(open) {
        if (was[0] && !open) focus.clearFocus()
        was[0] = open
    }
}
