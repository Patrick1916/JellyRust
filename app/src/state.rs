//! Zentrale App-Zustand, der nur im UI-Thread lebt.
//!
//! Hintergrundaufgaben (Netzwerk, Bilder dekodieren) laufen in Tokio und
//! melden ihre Ergebnisse über [`run_ui`] zurück in den UI-Thread.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use jf_api::Client;
use jr_player::Player;
use slint::VecModel;

use crate::config::{Config, Paths, TokenStore};
use crate::{AppWindow, ItemCard};

/// Was im rechten Bereich gerade angezeigt wird.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewKind {
    /// Bibliothek mit ihrem Sammlungstyp (movies, tvshows, ...).
    Library {
        id: String,
        collection_type: Option<String>,
    },
    /// Alle Folgen einer Serie.
    Series { id: String },
    /// Inhalt eines Ordners, einer Staffel oder Sammlung.
    Folder { id: String },
}

#[derive(Debug, Clone)]
pub struct View {
    pub kind: ViewKind,
    pub title: String,
}

#[derive(Default)]
pub struct BrowseState {
    pub libraries: Vec<jf_api::models::BaseItemDto>,
    pub selected_library: Option<usize>,
    pub stack: Vec<View>,
    pub items: Vec<jf_api::models::BaseItemDto>,
    /// Wird bei jedem Ansichtswechsel erhöht, damit verspätete Antworten
    /// einer alten Ansicht verworfen werden.
    pub generation: u64,
}

/// Mit Tokio geteilter Teil des Bildzustands: welcher Bereich sichtbar ist.
#[derive(Debug, Default, Clone, Copy)]
pub struct VisibleWindow {
    pub generation: u64,
    pub first: usize,
    pub last: usize,
}

#[derive(Default)]
pub struct PosterState {
    pub loaded: std::collections::HashSet<usize>,
    pub pending: std::collections::HashSet<usize>,
    pub first: usize,
    pub last: usize,
}

/// Laufende Wiedergabe.
pub struct PlaybackSession {
    pub item: jf_api::models::BaseItemDto,
    pub media_source_id: Option<String>,
    pub play_session_id: Option<String>,
    pub method: Option<jf_api::models::PlayMethod>,
    pub position: f64,
    pub duration: f64,
    pub paused: bool,
    pub started: bool,
    /// Folgen, die danach automatisch abgespielt werden.
    pub queue: Vec<jf_api::models::BaseItemDto>,
}

pub struct AppState {
    pub rt: tokio::runtime::Handle,
    pub paths: Paths,
    pub config: RefCell<Config>,
    pub tokens: TokenStore,
    pub client: RefCell<Option<Client>>,
    pub ui: slint::Weak<AppWindow>,
    pub items_model: Rc<VecModel<ItemCard>>,
    pub browse: RefCell<BrowseState>,
    pub posters: RefCell<PosterState>,
    pub visible: Arc<Mutex<VisibleWindow>>,
    pub image_limit: Arc<tokio::sync::Semaphore>,
    pub player: Option<Player>,
    pub playback: RefCell<Option<PlaybackSession>>,
    /// Ob mpv gerade ins Fenster zeichnen soll.
    pub video_active: Rc<Cell<bool>>,
    pub hide_controls_timer: slint::Timer,
    pub progress_timer: slint::Timer,
}

thread_local! {
    static STATE: OnceCell<Rc<AppState>> = const { OnceCell::new() };
}

pub fn install(state: AppState) -> Rc<AppState> {
    let state = Rc::new(state);
    STATE.with(|s| {
        if s.set(state.clone()).is_err() {
            panic!("AppState wurde zweimal angelegt");
        }
    });
    state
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
    pub fn client(&self) -> Option<Client> {
        self.client.borrow().clone()
    }

    pub fn save_config(&self) {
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
