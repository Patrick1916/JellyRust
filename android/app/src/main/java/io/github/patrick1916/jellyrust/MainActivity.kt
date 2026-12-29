package io.github.patrick1916.jellyrust

import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.core.tween
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.saveable.rememberSaveable
import io.github.patrick1916.jellyrust.ui.components.PageFocus
import io.github.patrick1916.jellyrust.ui.components.LocalPageFocus
import io.github.patrick1916.jellyrust.ui.components.isTv
import io.github.patrick1916.jellyrust.ui.TvShell
import io.github.patrick1916.jellyrust.ui.TvMenuEntry
import androidx.compose.foundation.focusGroup
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.unit.dp
import io.github.patrick1916.jellyrust.ui.components.Refresh
import io.github.patrick1916.jellyrust.ui.screens.isWideLayout
import io.github.patrick1916.jellyrust.ui.screens.libraryIcon
import io.github.patrick1916.jellyrust.ui.screens.isVideoLibrary
import io.github.patrick1916.jellyrust.api.Item
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.layout.width
import androidx.compose.material3.HorizontalDivider
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Column
import android.os.Bundle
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
import io.github.patrick1916.jellyrust.ui.RemoteActivity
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

class MainActivity : RemoteActivity() {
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

/** Seite mit eigenem Cursor-Gedächtnis (siehe [PageFocus]). */
@Composable
private fun Page(id: String, pages: MutableMap<String, PageFocus>, content: @Composable () -> Unit) {
    val focus = rememberSaveable(saver = PageFocus.Saver) { PageFocus() }
    DisposableEffect(id) {
        pages[id] = focus
        onDispose { pages.remove(id) }
    }
    CompositionLocalProvider(LocalPageFocus provides focus, content = content)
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
    val wide = isWideLayout()
    val tv = isTv()
    val pages = remember { mutableStateMapOf<String, PageFocus>() }
    // Bibliotheken für die Seitenleiste (nur breite Darstellung).
    var libraries by remember { mutableStateOf<List<Item>>(emptyList()) }
    LaunchedEffect(wide, Refresh.version) {
        if (wide) libraries = runCatching { Session.requireApi().views().items.filter { isVideoLibrary(it) } }.getOrDefault(libraries)
    }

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
        // Am Fernseher ohne Überblendung: Sonst träfe ein schneller Druck auf OK noch die alte Seite.
        NavHost(
            nav, startDestination = HomeRoute, modifier = modifier,
            enterTransition = { if (tv) EnterTransition.None else fadeIn(tween(300)) },
            exitTransition = { if (tv) ExitTransition.None else fadeOut(tween(300)) },
        ) {
            composable<HomeRoute> { Page(it.id, pages) { HomeScreen(navigator) } }
            composable<SearchRoute> { Page(it.id, pages) { SearchScreen(navigator) } }
            composable<FavoritesRoute> { Page(it.id, pages) { FavoritesScreen(navigator) } }
            composable<SettingsRoute> { Page(it.id, pages) { SettingsScreen() } }
            composable<LibraryRoute> { Page(it.id, pages) { LibraryScreen(it.toRoute(), navigator) } }
            composable<DetailRoute> { Page(it.id, pages) { DetailScreen(it.toRoute(), navigator) } }
        }
    }

    fun openLibrary(lib: Item) = nav.navigate(LibraryRoute(lib.name, lib.id, lib.collectionType)) {
        popUpTo(nav.graph.findStartDestination().id)
    }

    if (tv) {
        // Auf Unterseiten bleibt der Bereich markiert, aus dem man kam.
        var section by rememberSaveable { mutableStateOf("Start") }
        val library = entry?.takeIf { dest?.hasRoute(LibraryRoute::class) == true }?.toRoute<LibraryRoute>()?.parentId
        LaunchedEffect(entry?.id, libraries) {
            tabs.firstOrNull { isSelected(it) }?.let { section = it.label }
            if (library != null && libraries.any { it.id == library }) section = library
        }
        fun entryFor(tab: Tab) = TvMenuEntry(tab.label, tab.icon, section == tab.label) { select(tab) }
        TvShell(
            pageId = entry?.id,
            page = { entry?.id?.let { pages[it] } },
            isHome = dest?.hasRoute(HomeRoute::class) == true,
            top = tabs.filter { it.route != SettingsRoute }.map { entryFor(it) },
            libraries = libraries.map { lib -> TvMenuEntry(lib.name, libraryIcon(lib.collectionType), section == lib.id) { openLibrary(lib) } },
            bottom = entryFor(tabs.first { it.route == SettingsRoute }),
        ) {
            host(Modifier.fillMaxSize())
            UpdateBanner()
        }
    } else if (wide) {
        Row(Modifier.fillMaxSize()) {
            // Fernbedienung: Links aus dem Inhalt landet auf dem gewählten Eintrag der Leiste,
            // Rechts aus der Leiste wieder dort, wo man im Inhalt war.
            val selectedFocus = remember { FocusRequester() }
            NavigationRail(
                containerColor = JrColors.sidebar,
                modifier = Modifier.windowInsetsPadding(WindowInsets.safeDrawing)
                    .focusRestorer(selectedFocus).focusGroup(),
            ) {
                val railColors = NavigationRailItemDefaults.colors(
                    selectedIconColor = Color.White,
                    indicatorColor = JrColors.accentSoft,
                    unselectedIconColor = JrColors.muted,
                    unselectedTextColor = JrColors.muted,
                )
                @Composable
                fun RailItem(label: String, icon: Int, selected: Boolean, onClick: () -> Unit) {
                    NavigationRailItem(
                        selected = selected,
                        onClick = onClick,
                        modifier = if (selected) Modifier.focusRequester(selectedFocus) else Modifier,
                        icon = { JrIcon(icon, null, tint = Color.Unspecified) },
                        label = { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        colors = railColors,
                    )
                }
                // Oben die Reiter, darunter die Bibliotheken (scrollbar), ganz unten die Einstellungen.
                Column(
                    Modifier.weight(1f).verticalScroll(rememberScrollState()),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    tabs.filter { it.route != SettingsRoute }.forEach { tab ->
                        RailItem(tab.label, tab.icon, isSelected(tab)) { select(tab) }
                    }
                    if (libraries.isNotEmpty()) {
                        HorizontalDivider(Modifier.padding(horizontal = 16.dp, vertical = 8.dp).width(48.dp), color = JrColors.surface2)
                    }
                    libraries.forEach { lib ->
                        val current = entry?.takeIf { dest?.hasRoute(LibraryRoute::class) == true }?.toRoute<LibraryRoute>()
                        RailItem(lib.name, libraryIcon(lib.collectionType), current?.parentId == lib.id) { openLibrary(lib) }
                    }
                }
                tabs.first { it.route == SettingsRoute }.let { tab ->
                    RailItem(tab.label, tab.icon, isSelected(tab)) { select(tab) }
                }
            }
            Box(Modifier.weight(1f).focusRestorer().focusGroup()) {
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
