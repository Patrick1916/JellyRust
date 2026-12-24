package io.github.patrick1916.jellyrust.player

import android.app.PendingIntent
import android.app.PictureInPictureParams
import android.app.RemoteAction
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.graphics.drawable.Icon
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.util.Rational
import android.view.KeyEvent
import android.view.WindowManager
import androidx.activity.compose.setContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.lifecycleScope
import io.github.patrick1916.jellyrust.R
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.JellyRustTheme
import io.github.patrick1916.jellyrust.ui.RemoteActivity

/** Vollbild-Player mit mpv. */
class PlayerActivity : RemoteActivity() {
    companion object {
        private const val EXTRA_ID = "item_id"
        private const val EXTRA_START = "start_ticks"
        private const val ACTION_PIP = "io.github.patrick1916.jellyrust.PIP_PLAY_PAUSE"

        private val nextUpKeys = setOf(
            KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT,
            KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER,
        )

        fun start(context: Context, itemId: String, startTicks: Long?) {
            val i = Intent(context, PlayerActivity::class.java)
                .putExtra(EXTRA_ID, itemId)
                .apply { if (startTicks != null) putExtra(EXTRA_START, startTicks) }
            context.startActivity(i)
        }
    }

    private var player: MpvPlayer? = null
    private var controller: PlayerController? = null
    private var inPip by mutableStateOf(false)
    private val ui = PlayerUiState()
    private var focusRequest: AudioFocusRequest? = null
    private var wasPlayingBeforeFocusLoss = false

    private val audioManager by lazy { getSystemService(AUDIO_SERVICE) as AudioManager }

    private val noisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            // Kopfhörer abgezogen: anhalten statt laut weiterzuspielen.
            if (intent.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) player?.pause(true)
        }
    }

    private val pipReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == ACTION_PIP) {
                player?.togglePause()
                updatePipParams()
            }
        }
    }

    private val focusListener = AudioManager.OnAudioFocusChangeListener { change ->
        val p = player ?: return@OnAudioFocusChangeListener
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS, AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
                wasPlayingBeforeFocusLoss = !p.paused
                p.pause(true)
            }
            AudioManager.AUDIOFOCUS_GAIN -> if (wasPlayingBeforeFocusLoss) {
                wasPlayingBeforeFocusLoss = false
                p.pause(false)
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Session.init(this)
        val api = Session.api
        val itemId = intent.getStringExtra(EXTRA_ID)
        if (api == null || itemId == null) {
            finish()
            return
        }
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        hideSystemBars()

        val p = MpvPlayer(this, Session.settings)
        player = p
        val c = PlayerController(api, p, Session.settings, lifecycleScope) { finish() }
        controller = c

        requestAudioFocus()
        ContextCompat.registerReceiver(this, noisyReceiver, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), ContextCompat.RECEIVER_NOT_EXPORTED)
        ContextCompat.registerReceiver(this, pipReceiver, IntentFilter(ACTION_PIP), ContextCompat.RECEIVER_NOT_EXPORTED)

        setContent {
            JellyRustTheme {
                PlayerScreen(c, ui, inPip, onBack = { finish() })
            }
        }
        val start = if (intent.hasExtra(EXTRA_START)) intent.getLongExtra(EXTRA_START, 0L) else null
        c.start(itemId, start)
        updatePipParams()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        val id = intent.getStringExtra(EXTRA_ID) ?: return
        val start = if (intent.hasExtra(EXTRA_START)) intent.getLongExtra(EXTRA_START, 0L) else null
        controller?.start(id, start)
    }

    private fun hideSystemBars() {
        WindowCompat.setDecorFitsSystemWindows(window, false)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
        WindowInsetsControllerCompat(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemBars()
    }

    private fun requestAudioFocus() {
        val req = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
                    .build(),
            )
            .setOnAudioFocusChangeListener(focusListener)
            .build()
        focusRequest = req
        audioManager.requestAudioFocus(req)
    }

    // ---- Bild-in-Bild ----

    private fun pipParams(): PictureInPictureParams {
        val p = player
        val aspect = (p?.videoAspect ?: (16.0 / 9.0)).coerceIn(0.42, 2.38)
        val playing = p != null && !p.paused
        val action = RemoteAction(
            Icon.createWithResource(this, if (playing) R.drawable.ic_pause else R.drawable.ic_play),
            if (playing) "Pause" else "Abspielen",
            if (playing) "Pause" else "Abspielen",
            PendingIntent.getBroadcast(this, 0, Intent(ACTION_PIP).setPackage(packageName), PendingIntent.FLAG_IMMUTABLE),
        )
        val b = PictureInPictureParams.Builder()
            .setAspectRatio(Rational((aspect * 1000).toInt(), 1000))
            .setActions(listOf(action))
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            b.setAutoEnterEnabled(playing && Session.settings.pictureInPicture)
            b.setSeamlessResizeEnabled(false)
        }
        return b.build()
    }

    fun updatePipParams() {
        if (!packageManager.hasSystemFeature("android.software.picture_in_picture")) return
        runCatching { setPictureInPictureParams(pipParams()) }
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        val p = player ?: return
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S && !p.paused && Session.settings.pictureInPicture &&
            packageManager.hasSystemFeature("android.software.picture_in_picture")
        ) {
            runCatching { enterPictureInPictureMode(pipParams()) }
        }
    }

    override fun onPictureInPictureModeChanged(isInPictureInPictureMode: Boolean, newConfig: Configuration) {
        super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
        inPip = isInPictureInPictureMode
        if (isInPictureInPictureMode) ui.controlsVisible = false
    }

    override fun onStop() {
        super.onStop()
        // Bild-in-Bild geschlossen oder App verlassen: anhalten und Stand melden.
        if (!isChangingConfigurations) {
            if (inPip || isFinishing) return
            player?.pause(true)
            controller?.pauseReport()
        }
    }

    override fun onPause() {
        super.onPause()
        updatePipParams()
    }

    override fun onResume() {
        super.onResume()
        updatePipParams()
    }

    // ---- Fernbedienung und Tastatur ----

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val c = controller ?: return super.dispatchKeyEvent(event)
        if (event.action == KeyEvent.ACTION_DOWN && handleKey(event.keyCode, c)) return true
        if (event.action == KeyEvent.ACTION_DOWN) ui.poke()
        return super.dispatchKeyEvent(event)
    }

    private fun handleKey(code: Int, c: PlayerController): Boolean {
        val p = c.player
        val s = Session.settings
        when (code) {
            KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, KeyEvent.KEYCODE_SPACE, KeyEvent.KEYCODE_HEADSETHOOK -> {
                p.togglePause(); ui.poke(); return true
            }
            KeyEvent.KEYCODE_MEDIA_PLAY -> { p.pause(false); return true }
            KeyEvent.KEYCODE_MEDIA_PAUSE -> { p.pause(true); ui.poke(); return true }
            KeyEvent.KEYCODE_MEDIA_FAST_FORWARD -> { p.seekBy(s.seekForwardSeconds.toDouble()); ui.poke(); return true }
            KeyEvent.KEYCODE_MEDIA_REWIND -> { p.seekBy(-s.seekBackSeconds.toDouble()); ui.poke(); return true }
            KeyEvent.KEYCODE_MEDIA_NEXT -> { c.playNext(); return true }
            KeyEvent.KEYCODE_MEDIA_STOP -> { finish(); return true }
        }
        // Ohne sichtbare Bedienelemente: Links/Rechts spult, OK zeigt sie an.
        // Eine Fehlermeldung hat eigene Knöpfe und braucht die Tasten selbst.
        if (!ui.controlsVisible && !ui.menuOpen && c.error == null) {
            // Karte „Nächste Folge“: Links/Rechts wählt den Knopf, OK drückt ihn.
            if (c.showNextUp() && code in nextUpKeys) return false
            when (code) {
                KeyEvent.KEYCODE_DPAD_LEFT -> { p.seekBy(-s.seekBackSeconds.toDouble()); ui.showSeekHint(-s.seekBackSeconds); return true }
                KeyEvent.KEYCODE_DPAD_RIGHT -> { p.seekBy(s.seekForwardSeconds.toDouble()); ui.showSeekHint(s.seekForwardSeconds); return true }
                KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> {
                    // Intro/Abspann per OK überspringen, wenn der Knopf gerade angeboten wird.
                    val seg = c.introSegment() ?: c.creditsSegment()?.takeIf { c.playing?.next == null }
                    if (seg != null) c.skipSegment(seg) else ui.show()
                    return true
                }
                KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_MENU -> { ui.show(); return true }
            }
        }
        return false
    }

    override fun onDestroy() {
        controller?.close()
        runCatching { unregisterReceiver(noisyReceiver) }
        runCatching { unregisterReceiver(pipReceiver) }
        focusRequest?.let { audioManager.abandonAudioFocusRequest(it) }
        player?.let { p ->
            p.stop()
            p.destroy()
        }
        player = null
        super.onDestroy()
    }
}
