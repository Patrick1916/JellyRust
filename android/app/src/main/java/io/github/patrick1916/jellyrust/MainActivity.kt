package io.github.patrick1916.jellyrust

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.toRoute
import io.github.patrick1916.jellyrust.data.LocalNetwork
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.DetailRoute
import io.github.patrick1916.jellyrust.ui.FavoritesRoute
import io.github.patrick1916.jellyrust.ui.HomeRoute
import io.github.patrick1916.jellyrust.ui.JellyRustTheme
import io.github.patrick1916.jellyrust.ui.JrColors
import io.github.patrick1916.jellyrust.ui.LibraryRoute
import io.github.patrick1916.jellyrust.ui.Navigator
import io.github.patrick1916.jellyrust.ui.SearchRoute
import io.github.patrick1916.jellyrust.ui.SettingsRoute
import io.github.patrick1916.jellyrust.ui.components.JrIcon
import io.github.patrick1916.jellyrust.ui.screens.DetailScreen
import io.github.patrick1916.jellyrust.ui.screens.FavoritesScreen
import io.github.patrick1916.jellyrust.ui.screens.HomeScreen
import io.github.patrick1916.jellyrust.ui.screens.LibraryScreen
import io.github.patrick1916.jellyrust.ui.screens.LoginScreen
import io.github.patrick1916.jellyrust.ui.screens.SearchScreen
import io.github.patrick1916.jellyrust.ui.screens.SettingsScreen
import io.github.patrick1916.jellyrust.ui.screens.UpdateBanner

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Session.init(this)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        // Bereits angemeldet (z. B. nach einem Update): Heimnetz-Zugriff gleich erfragen.
        if (Session.api != null && !LocalNetwork.granted(this)) {
            requestPermissions(arrayOf(LocalNetwork.PERMISSION), 1)
        }
        setContent { JellyRustRoot() }
    }
}

/** Ganze Oberfläche: Anmeldung oder Hauptbereich. */
@Composable
fun JellyRustRoot() {
    JellyRustTheme {
        Box(Modifier.fillMaxSize().background(JrColors.bg)) {
            if (Session.api == null) LoginScreen() else MainScaffold()
        }
    }
}

private data class Tab(val label: String, val icon: Int, val route: Any)

private val tabs = listOf(
    Tab("Start", R.drawable.ic_home, HomeRoute),
    Tab("Suche", R.drawable.ic_search, SearchRoute),
    Tab("Favoriten", R.drawable.ic_favorite, FavoritesRoute),
    Tab("Einstellungen", R.drawable.ic_settings, SettingsRoute),
)

@Composable
private fun MainScaffold() {
    val nav = rememberNavController()
    val context = LocalContext.current
    val navigator = remember(nav) { Navigator(nav, context) }
    val entry by nav.currentBackStackEntryAsState()
    val dest = entry?.destination
    // Breite Bildschirme (Tablet, Fernseher): Leiste links statt unten.
    val wide = LocalConfiguration.current.screenWidthDp >= 720

    // Ein Reiter führt immer zu seiner Startseite zurück (wie bei Streaming-Apps üblich).
    fun select(tab: Tab) {
        val start = nav.graph.findStartDestination().id
        if (tab.route == HomeRoute) {
            nav.popBackStack(start, inclusive = false)
            return
        }
        nav.navigate(tab.route) {
            popUpTo(start)
            launchSingleTop = true
        }
    }

    fun isSelected(tab: Tab): Boolean = dest?.hasRoute(tab.route::class) == true

    val host = @Composable { modifier: Modifier ->
        NavHost(nav, startDestination = HomeRoute, modifier = modifier) {
            composable<HomeRoute> { HomeScreen(navigator) }
            composable<SearchRoute> { SearchScreen(navigator) }
            composable<FavoritesRoute> { FavoritesScreen(navigator) }
            composable<SettingsRoute> { SettingsScreen() }
            composable<LibraryRoute> { LibraryScreen(it.toRoute(), navigator) }
            composable<DetailRoute> { DetailScreen(it.toRoute(), navigator) }
        }
    }

    if (wide) {
        Row(Modifier.fillMaxSize()) {
            NavigationRail(
                containerColor = JrColors.sidebar,
                modifier = Modifier.windowInsetsPadding(WindowInsets.safeDrawing),
            ) {
                tabs.forEach { tab ->
                    NavigationRailItem(
                        selected = isSelected(tab),
                        onClick = { select(tab) },
                        icon = { JrIcon(tab.icon, null, tint = Color.Unspecified) },
                        label = { Text(tab.label) },
                        colors = NavigationRailItemDefaults.colors(
                            selectedIconColor = Color.White,
                            indicatorColor = JrColors.accentSoft,
                            unselectedIconColor = JrColors.muted,
                            unselectedTextColor = JrColors.muted,
                        ),
                    )
                }
            }
            Box(Modifier.weight(1f)) {
                host(Modifier.fillMaxSize())
                UpdateBanner()
            }
        }
    } else {
        Scaffold(
            containerColor = JrColors.bg,
            bottomBar = {
                NavigationBar(containerColor = JrColors.sidebar) {
                    tabs.forEach { tab ->
                        NavigationBarItem(
                            selected = isSelected(tab),
                            onClick = { select(tab) },
                            icon = { JrIcon(tab.icon, tab.label) },
                            label = { Text(tab.label) },
                            colors = NavigationBarItemDefaults.colors(
                                selectedIconColor = Color.White,
                                selectedTextColor = Color.White,
                                indicatorColor = JrColors.accentSoft,
                                unselectedIconColor = JrColors.muted,
                                unselectedTextColor = JrColors.muted,
                            ),
                        )
                    }
                }
            },
        ) { pad ->
            Box(Modifier.fillMaxSize().padding(bottom = pad.calculateBottomPadding())) {
                host(Modifier.fillMaxSize())
                UpdateBanner()
            }
        }
    }
}
