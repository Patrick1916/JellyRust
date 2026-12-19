package io.github.patrick1916.jellyrust.data

import android.content.Context
import android.content.pm.PackageManager
import android.os.Build

/**
 * Ab Android 17 (API 37) braucht der Zugriff auf Adressen im Heimnetz die
 * Laufzeit-Berechtigung ACCESS_LOCAL_NETWORK. Ohne sie laufen Verbindungen
 * zum Jellyfin-Server im eigenen Netz ins Leere, im Browser aber nicht.
 */
object LocalNetwork {
    const val PERMISSION = "android.permission.ACCESS_LOCAL_NETWORK"

    val needed: Boolean get() = Build.VERSION.SDK_INT >= 37

    fun granted(context: Context): Boolean =
        !needed || context.checkSelfPermission(PERMISSION) == PackageManager.PERMISSION_GRANTED
}
