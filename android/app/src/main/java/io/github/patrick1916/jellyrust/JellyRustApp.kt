package io.github.patrick1916.jellyrust

import android.app.Application
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.disk.DiskCache
import coil3.disk.directory
import coil3.memory.MemoryCache
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import coil3.request.crossfade
import io.github.patrick1916.jellyrust.api.Jellyfin
import io.github.patrick1916.jellyrust.api.TrustedCerts
import io.github.patrick1916.jellyrust.data.Session

class JellyRustApp : Application(), SingletonImageLoader.Factory {
    override fun onCreate() {
        super.onCreate()
        TrustedCerts.init(this)
        Session.init(this)
    }

    override fun newImageLoader(context: PlatformContext): ImageLoader =
        ImageLoader.Builder(context)
            .components { add(OkHttpNetworkFetcherFactory(callFactory = { Jellyfin.defaultHttp })) }
            .memoryCache { MemoryCache.Builder().maxSizePercent(context, 0.25).build() }
            .diskCache {
                DiskCache.Builder()
                    .directory(context.cacheDir.resolve("images"))
                    .maxSizeBytes(300L * 1024 * 1024)
                    .build()
            }
            .crossfade(true)
            .build()
}
