//! Zentraler App-Zustand, der nur im UI-Thread lebt.
//!
//! Hintergrundaufgaben (Netzwerk, Bilder dekodieren) laufen in Tokio und
//! melden ihre Ergebnisse über [`run_ui`] zurück in den UI-Thread.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use jf_api::Client;
use jf_api::models::BaseItemDto;
use jr_player::Player;
use slint::VecModel;

use crate::config::{Config, Paths, TokenStore};
use crate::images::ImageCache;
use crate::{AppWindow, ItemCard};

/// Eine Bibliothek oder ein Ordner, dessen Inhalt als Raster gezeigt wird.
#[derive(Debug, Clone, PartialEq)]
pub struct LibView {
    pub id: String,
    pub title: String,
    pub collection_type: Option<String>,
    /// Unterordner oder Sammlung statt Bibliothekswurzel.
    pub folder: bool,
    pub kind: LibKind,
}

/// Was eine Rasteransicht zeigt.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LibKind {
    /// Bibliothek, Ordner oder Sammlung.
    #[default]
    Library,
    /// Alle Favoriten über alle Bibliotheken.
    Favorites,
    /// Eine eigene Liste (Jellyfin-Wiedergabeliste).
    Playlist,
    /// Alle Filme und Serien eines Studios.
    Studio,
}

impl LibView {
    pub fn studio(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: name.into(),
            collection_type: None,
            folder: false,
            kind: LibKind::Studio,
        }
    }

    pub fn favorites() -> Self {
        Self {
            id: "favorites".into(),
            title: "Favoriten".into(),
            collection_type: None,
            folder: false,
            kind: LibKind::Favorites,
        }
    }

    pub fn playlist(id: &str, name: &str) -> Self {
        Self {
            id: id.into(),
            title: name.into(),
            collection_type: None,
            folder: false,
            kind: LibKind::Playlist,
        }
    }
}

/// Eine Seite im Navigationsverlauf.
#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    Home,
    Search,
    Library(LibView),
    Detail { id: String },
    Person { id: String },
    Settings,
    History,
}

#[derive(Default)]
pub struct HomeData {
    pub generation: u64,
    /// Einträge je Zeile, passend zu `models`.
    pub rows: Vec<Vec<BaseItemDto>>,
    pub models: Vec<Rc<VecModel<ItemCard>>>,
    pub hero: Option<BaseItemDto>,
    /// Wechselnde Titel im großen Titelbild (zufällig aus allen Bibliotheken).
    pub heroes: Vec<BaseItemDto>,
    pub hero_index: usize,
    /// Wann die Zufallstitel geladen wurden; bis dahin bleiben sie beim
    /// Zurückkehren zur Startseite stehen.
    pub heroes_loaded: Option<std::time::Instant>,
}

#[derive(Default)]
pub struct LibraryData {
    pub generation: u64,
    /// Welche Ansicht gerade geladen ist.
    pub view: Option<LibView>,
    pub items: Vec<BaseItemDto>,
    pub wide: bool,
    /// Bilder: geladen bzw. unterwegs (Indizes im Modell).
    pub loaded: HashSet<usize>,
    pub pending: HashSet<usize>,
    pub first: usize,
    pub last: usize,
    /// Ansichten (nach Id), in denen „Nur ungesehene“ an war, als sie
    /// verlassen wurden; beim Zurückgehen gilt der Filter dort wieder.
    pub unplayed_views: HashSet<String>,
    /// Zuletzt aus dem Raster geöffneter Titel (Id).
    pub opened: Option<String>,
    /// Abschnitte (Favoriten nach Bibliothek), sonst leer.
    pub groups: Rc<VecModel<crate::LibGroup>>,
}

/// Mit Tokio geteilt: welcher Bereich der Bibliothek gerade sichtbar ist.
#[derive(Debug, Default, Clone, Copy)]
pub struct VisibleWindow {
    pub generation: u64,
    pub first: usize,
    pub last: usize,
}

#[derive(Default)]
pub struct DetailData {
    pub generation: u64,
    pub item: Option<BaseItemDto>,
    pub seasons: Vec<BaseItemDto>,
    pub episodes: Vec<BaseItemDto>,
    pub episodes_generation: u64,
    /// Besetzung und Team, passend zu `people_model`.
    pub people: Vec<jf_api::models::BaseItemPerson>,
    /// Team (Regie, Drehbuch …), passend zu `crew_model`.
    pub crew: Vec<jf_api::models::BaseItemPerson>,
    /// Ähnliche Titel, passend zu `similar_model`.
    pub similar: Vec<BaseItemDto>,
    /// Bewertungen aus Seerr für die angezeigte Seite.
    pub seerr_ratings: Option<seerr::Ratings>,
    /// IMDb-Wertung der angezeigten Seite (und Kennung der Folge für den Link).
    pub imdb_rating: Option<(f64, Option<String>)>,
}

/// Eigene Listen und der Dialog dazu.
#[derive(Default)]
pub struct ListsData {
    /// Alle Listen des Benutzers, passend zur Seitenleiste.
    pub lists: Vec<BaseItemDto>,
    /// Für den Dialog: welche Einträge hinzugefügt werden (ein Film oder
    /// alle Folgen einer Serie) und in welchen Listen sie schon stehen.
    pub target: Vec<String>,
    pub target_name: String,
    pub member: Vec<bool>,
    /// Liste, die gelöscht werden soll (nach Rückfrage).
    pub delete: Option<(String, String)>,
}

/// Werte für die Filter der aktuellen Bibliothek.
#[derive(Default)]
pub struct FilterData {
    pub genres: Vec<String>,
    /// Jahrzehnte, z. B. 2020 für 2020–2029.
    pub decades: Vec<i32>,
    /// Jahre, die es in der Bibliothek gibt.
    pub years: Vec<i32>,
    /// Studios (Kennung, Name).
    pub studios: Vec<(String, String)>,
}

#[derive(Default)]
pub struct PersonData {
    pub generation: u64,
    pub person: Option<BaseItemDto>,
    /// Titel in der Bibliothek, passend zu `person_model`.
    pub items: Vec<BaseItemDto>,
    /// Fehlende Titel aus Seerr, passend zu `person_missing_model`.
    pub missing: Vec<seerr::SearchResult>,
}

#[derive(Default)]
pub struct SearchData {
    pub generation: u64,
    pub items: Vec<BaseItemDto>,
    /// Fehlende Titel aus Seerr, passend zu `seerr_model`.
    pub seerr_items: Vec<seerr::SearchResult>,
    /// Gefundene Personen, passend zu `search_people_model`.
    pub people: Vec<BaseItemDto>,
    /// Eintrag im offenen Anfrage-Dialog.
    pub request_item: Option<seerr::SearchResult>,
    /// Auswahl im Anfrage-Dialog (Staffeln, Server, Profile …).
    pub request: crate::seerr_ui::RequestForm,
}

/// Laufende Wiedergabe.
pub struct PlaybackSession {
    pub item: BaseItemDto,
    /// Zeitpunkt des Klicks auf „Abspielen“ (für die Zeitmessung im Log).
    pub requested: std::time::Instant,
    /// Externe Untertitel (URL, Titel, Sprache), werden nach dem Laden ergänzt.
    pub pending_subtitles: Vec<(String, String, String)>,
    pub started_logged: bool,
    pub media_source_id: Option<String>,
    pub play_session_id: Option<String>,
    pub method: Option<jf_api::models::PlayMethod>,
    pub position: f64,
    pub duration: f64,
    pub paused: bool,
    pub started: bool,
    /// Folgen, die danach automatisch abgespielt werden.
    pub queue: Vec<BaseItemDto>,
    /// Intro, Abspann usw. (vom Server, z. B. Plugin „Intro Skipper“).
    pub segments: Vec<jf_api::models::MediaSegment>,
    /// Vorschaubilder für die Zeitleiste.
    pub trickplay: Option<crate::trickplay::Trickplay>,
    /// Kapitelmarken (sortiert, mindestens zwei).
    pub chapters: Vec<jf_api::models::ChapterInfo>,
    /// Position, ab der der Countdown zur nächsten Folge läuft.
    pub up_next_from: Option<f64>,
    /// Countdown für diese Folge abgebrochen.
    pub up_next_dismissed: bool,
    pub speed: f64,
}

/// Laufende Quick-Connect-Anmeldung.
pub struct QuickConnect {
    pub client: Client,
    pub secret: String,
    pub server_name: String,
}

pub struct AppState {
    pub rt: tokio::runtime::Handle,
    pub paths: Paths,
    pub config: RefCell<Config>,
    pub tokens: TokenStore,
    pub client: RefCell<Option<Client>>,
    pub ui: slint::Weak<AppWindow>,

    pub libraries: RefCell<Vec<BaseItemDto>>,
    pub stack: RefCell<Vec<Route>>,
    /// Seiten, zu denen „Vor“ zurückführt.
    pub forward: RefCell<Vec<Route>>,
    pub home: RefCell<HomeData>,
    pub library: RefCell<LibraryData>,
    pub library_model: Rc<VecModel<ItemCard>>,
    pub visible: Arc<Mutex<VisibleWindow>>,
    pub detail: RefCell<DetailData>,
    pub episodes_model: Rc<VecModel<ItemCard>>,
    pub search: RefCell<SearchData>,
    pub search_model: Rc<VecModel<ItemCard>>,
    pub search_people_model: Rc<VecModel<crate::PersonCard>>,
    pub people_model: Rc<VecModel<crate::PersonCard>>,
    pub crew_model: Rc<VecModel<crate::PersonCard>>,
    pub person: RefCell<PersonData>,
    pub history: RefCell<crate::history::HistoryData>,
    pub person_model: Rc<VecModel<ItemCard>>,
    pub person_missing_model: Rc<VecModel<ItemCard>>,
    pub similar_model: Rc<VecModel<ItemCard>>,
    pub lists: RefCell<ListsData>,
    pub filters: RefCell<FilterData>,
    pub search_timer: slint::Timer,

    pub images: RefCell<ImageCache>,
    pub image_limit: Arc<tokio::sync::Semaphore>,

    pub player: Option<Player>,
    pub playback: RefCell<Option<PlaybackSession>>,
    /// Ob mpv gerade ins Fenster zeichnen soll.
    pub video_active: Rc<Cell<bool>>,
    /// Größe der Video-Textur (Mini-Player, Trailer), `None` = aus.
    pub video_texture: Rc<Cell<Option<(u32, u32)>>>,
    pub hide_controls_timer: slint::Timer,
    pub progress_timer: slint::Timer,

    pub quick_connect: RefCell<Option<QuickConnect>>,
    pub quick_connect_timer: slint::Timer,

    /// Folgenliste im Player.
    pub episode_panel: RefCell<crate::episode_panel::Panel>,
    pub episode_panel_model: Rc<VecModel<ItemCard>>,
    /// Gemerkte Ton- und Untertitelspuren je Serie.
    pub track_prefs: RefCell<crate::track_prefs::TrackPrefs>,

    /// Gemeinsam schauen.
    pub syncplay: RefCell<crate::syncplay::SyncState>,
    pub update: RefCell<crate::update::UpdateState>,
    /// Startposition für die nächste Wiedergabe (SyncPlay), in Sekunden.
    pub sync_start: Cell<Option<f64>>,
    /// Discord-Status.
    pub discord: crate::discord::Discord,
    /// Trailer im Titelbild der Startseite.
    pub trailer: RefCell<Option<crate::trailer::Trailer>>,
    pub trailer_timer: slint::Timer,
    /// Wechselt das Titelbild der Startseite weiter.
    pub hero_timer: slint::Timer,
    pub trailer_seen: RefCell<std::collections::HashSet<String>>,
    /// Vorbereitete nächste Folge.
    pub prefetched: RefCell<Option<crate::playback::Prepared>>,
    pub prefetch_timer: slint::Timer,

    /// IMDb-Wertungen (Film, Serie, Staffel, Folge) mit Zwischenspeicher.
    pub imdb: crate::imdb_ratings::ImdbState,
    /// Angemeldeter Seerr-Client, falls eingerichtet.
    pub seerr: RefCell<Option<seerr::Client>>,
    pub seerr_tokens: TokenStore,
    pub seerr_model: Rc<VecModel<ItemCard>>,

    generation: Cell<u64>,
}

thread_local! {
    static STATE: OnceCell<Rc<AppState>> = const { OnceCell::new() };
}

/// Zugriff auf den App-Zustand (nur im UI-Thread).
pub fn state() -> Rc<AppState> {
    STATE.with(|s| s.get().expect("AppState noch nicht angelegt").clone())
}

/// Führt `f` im UI-Thread aus, sofern das Fenster noch existiert.
pub fn run_ui(f: impl FnOnce(&Rc<AppState>, &AppWindow) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        let s = state();
        if let Some(ui) = s.ui.upgrade() {
            f(&s, &ui);
        }
    });
}

impl AppState {
    pub fn install(
        rt: tokio::runtime::Handle,
        paths: Paths,
        config: Config,
        ui: &AppWindow,
        player: Option<Player>,
        video_active: Rc<Cell<bool>>,
        video_texture: Rc<Cell<Option<(u32, u32)>>>,
    ) -> Rc<AppState> {
        let paths_for_prefs = paths.clone();
        let discord_enabled = config.discord_presence.unwrap_or(true);
        let state = Rc::new(AppState {
            rt,
            tokens: TokenStore::new(&paths),
            seerr_tokens: TokenStore::seerr(&paths),
            seerr: RefCell::new(None),
            imdb: Default::default(),
            prefetched: RefCell::new(None),
            syncplay: Default::default(),
            update: Default::default(),
            sync_start: Cell::new(None),
            discord: crate::discord::Discord::start(discord_enabled),
            trailer: RefCell::new(None),
            trailer_timer: Default::default(),
            hero_timer: Default::default(),
            trailer_seen: Default::default(),
            prefetch_timer: Default::default(),
            seerr_model: Rc::new(VecModel::default()),
            paths,
            config: RefCell::new(config),
            client: RefCell::new(None),
            ui: slint::ComponentHandle::as_weak(ui),
            libraries: Default::default(),
            stack: Default::default(),
            forward: Default::default(),
            home: Default::default(),
            library: Default::default(),
            library_model: Rc::new(VecModel::default()),
            visible: Default::default(),
            detail: Default::default(),
            episodes_model: Rc::new(VecModel::default()),
            search: Default::default(),
            search_model: Rc::new(VecModel::default()),
            search_people_model: Rc::new(VecModel::default()),
            people_model: Rc::new(VecModel::default()),
            crew_model: Rc::new(VecModel::default()),
            person: Default::default(),
            history: Default::default(),
            person_model: Rc::new(VecModel::default()),
            person_missing_model: Rc::new(VecModel::default()),
            similar_model: Rc::new(VecModel::default()),
            lists: Default::default(),
            filters: Default::default(),
            search_timer: Default::default(),
            images: Default::default(),
            image_limit: Arc::new(tokio::sync::Semaphore::new(10)),
            player,
            playback: RefCell::new(None),
            video_active,
            video_texture,
            hide_controls_timer: Default::default(),
            progress_timer: Default::default(),
            quick_connect: RefCell::new(None),
            quick_connect_timer: Default::default(),
            episode_panel: Default::default(),
            episode_panel_model: Rc::new(VecModel::default()),
            track_prefs: RefCell::new(crate::track_prefs::TrackPrefs::load(&paths_for_prefs)),
            generation: Cell::new(0),
        });
        STATE.with(|s| {
            if s.set(state.clone()).is_err() {
                panic!("AppState wurde zweimal angelegt");
            }
        });
        state
    }

    /// Fortlaufende Nummer, um verspätete Antworten alter Anfragen zu erkennen.
    pub fn next_generation(&self) -> u64 {
        let g = self.generation.get() + 1;
        self.generation.set(g);
        g
    }

    pub fn client(&self) -> Option<Client> {
        self.client.borrow().clone()
    }

    pub fn current_route(&self) -> Option<Route> {
        self.stack.borrow().last().cloned()
    }

    /// Speichert die Einstellungen; der aktive Server wird dabei in der
    /// Serverliste aktualisiert (z. B. Seerr-Adresse).
    pub fn save_config(&self) {
        self.config.borrow_mut().remember_active();
        if let Err(e) = self.config.borrow().save(&self.paths) {
            tracing::warn!("Einstellungen konnten nicht gespeichert werden: {e}");
        }
    }

    pub fn device_name() -> String {
        gethostname::gethostname().to_string_lossy().into_owned()
    }

    pub fn client_info(&self) -> jf_api::ClientInfo {
        jf_api::ClientInfo::new(
            "JellyRust",
            env!("CARGO_PKG_VERSION"),
            Self::device_name(),
            self.config.borrow().device_id.clone(),
        )
    }
}
