package io.github.patrick1916.jellyrust.ui.screens

import io.github.patrick1916.jellyrust.ui.components.JrIconButton
import io.github.patrick1916.jellyrust.ui.components.pageFocus
import io.github.patrick1916.jellyrust.ui.components.requestFocusSoon
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import io.github.patrick1916.jellyrust.R
import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.JrColors
import io.github.patrick1916.jellyrust.ui.LibraryRoute
import io.github.patrick1916.jellyrust.ui.Navigator
import io.github.patrick1916.jellyrust.ui.components.EmptyHint
import io.github.patrick1916.jellyrust.ui.components.JrIcon
import io.github.patrick1916.jellyrust.ui.components.LoadingBox
import io.github.patrick1916.jellyrust.ui.components.PersonCard
import io.github.patrick1916.jellyrust.ui.components.PosterCard
import io.github.patrick1916.jellyrust.ui.components.SectionTitle
import io.github.patrick1916.jellyrust.ui.components.TvTextField
import io.github.patrick1916.jellyrust.ui.components.isTv
import io.github.patrick1916.jellyrust.ui.components.userMessage
import androidx.compose.foundation.layout.Row
import androidx.compose.ui.Alignment
import io.github.patrick1916.jellyrust.api.Person
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay

private data class SearchResult(val items: List<Item>, val people: List<Item>)

@Composable
fun SearchScreen(nav: Navigator) {
    var query by rememberSaveable { mutableStateOf("") }
    var result by remember { mutableStateOf<SearchResult?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val focus = remember { FocusRequester() }

    LaunchedEffect(query) {
        val q = query.trim()
        if (q.length < 2) {
            result = null
            return@LaunchedEffect
        }
        delay(350) // erst suchen, wenn kurz nicht getippt wurde
        busy = true
        try {
            val api = Session.requireApi()
            result = coroutineScope {
                val items = async { api.search(q).items }
                val people = async { runCatching { api.searchPeople(q, 16).items }.getOrDefault(emptyList()) }
                SearchResult(items.await(), people.await())
            }
            error = null
        } catch (e: Exception) {
            error = e.userMessage()
        } finally {
            busy = false
        }
    }
    val tv = isTv()
    LaunchedEffect(Unit) { if (!tv && query.isEmpty()) focus.requestFocusSoon() }

    Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars)) {
        val clear = @Composable {
            if (query.isNotEmpty()) JrIconButton(onClick = { query = "" }, contentColor = JrColors.muted) { JrIcon(R.drawable.ic_close, "Leeren") }
        }
        // Am Fernseher steht „Leeren“ neben dem Feld, damit das Steuerkreuz es erreicht.
        Row(Modifier.fillMaxWidth().padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
            TvTextField(
                value = query,
                onValueChange = { query = it },
                description = "Suche, $query",
                placeholder = { Text("Filme, Serien, Folgen, Personen") },
                leadingIcon = { JrIcon(R.drawable.ic_search, null, tint = JrColors.muted) },
                trailingIcon = if (tv) null else clear,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                modifier = Modifier.weight(1f).pageFocus("query", initial = true).focusRequester(focus),
            )
            if (tv) clear()
        }
        val r = result
        when {
            error != null -> EmptyHint(error!!)
            busy && r == null -> LoadingBox()
            r == null -> EmptyHint("${if (tv) "OK öffnet die Tastatur. " else ""}Mindestens zwei Buchstaben eingeben.")
            r.items.isEmpty() && r.people.isEmpty() -> EmptyHint("Nichts gefunden für „${query.trim()}“.")
            else -> LazyVerticalGrid(
                columns = GridCells.Adaptive(112.dp),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 24.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                // Meist sucht man Filme und Serien; Personen stehen deshalb darunter.
                if (r.items.isNotEmpty()) {
                    item(span = { GridItemSpan(maxLineSpan) }) { SectionTitle("Titel", Modifier.padding(start = 0.dp)) }
                }
                items(r.items, key = { it.id }) { PosterCard(it, onClick = { nav.open(it) }, modifier = Modifier.pageFocus(it.id), width = null) }
                if (r.people.isNotEmpty()) {
                    item(span = { GridItemSpan(maxLineSpan) }) {
                        Column {
                            SectionTitle("Personen", Modifier.padding(start = 0.dp))
                            LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                items(r.people, key = { it.id }) { p ->
                                    PersonCard(
                                        Person(id = p.id, name = p.name, primaryImageTag = p.imageTags["Primary"]),
                                        onClick = { nav.openLibrary(LibraryRoute(title = p.name, personId = p.id)) },
                                        modifier = Modifier.pageFocus("person/${p.id}"),
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
