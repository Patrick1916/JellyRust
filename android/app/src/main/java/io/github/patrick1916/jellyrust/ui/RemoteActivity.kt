package io.github.patrick1916.jellyrust.ui

import android.view.KeyEvent
import androidx.activity.ComponentActivity

/**
 * Activity, in der die Zurück-Taste immer ankommt.
 *
 * Compose deutet „Zurück“ zuerst als „Fokus auf das umgebende Element setzen“ und
 * verbraucht den Tastendruck, wenn es eines gibt. Auf dem Fernseher wirkt die Taste
 * dann wie ignoriert. Deshalb geht sie hier an Compose vorbei direkt an den
 * OnBackPressedDispatcher (BackHandler, Navigation). Dialoge haben ein eigenes
 * Fenster und sind nicht betroffen.
 */
abstract class RemoteActivity : ComponentActivity() {
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.keyCode == KeyEvent.KEYCODE_BACK) {
            return event.dispatch(this, window.decorView.keyDispatcherState, this)
        }
        return super.dispatchKeyEvent(event)
    }
}
