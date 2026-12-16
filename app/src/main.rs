// Unter Windows ohne Konsolenfenster starten (nur im Release-Build).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod browse;
mod config;
mod images;
mod playback;
mod session;
mod state;
mod util;
mod video;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use jr_player::{Player, PlayerEvent, PlayerOptions, TrackKind};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::config::{Config, Paths, TokenStore};
use crate::state::{AppState, run_ui, state};

slint::include_modules!();

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,wgpu=warn,zbus=warn".into()),
        )
        .init();

    // Video braucht OpenGL (femtovg-Renderer), damit mpv ins Fenster zeichnen kann.
    if let Err(e) = slint::BackendSelector::new().require_opengl().select() {
        tracing::warn!("OpenGL-Backend nicht verfügbar ({e}), Video wird nicht angezeigt");
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("jellyrust-net")
        .enable_all()
        .build()?;

    let paths = Paths::new()?;
    let config = Config::load(&paths);
    let ui = AppWindow::new()?;

    // mpv-Ereignisse kommen aus einem eigenen Thread; Positionsänderungen werden
    // gedrosselt, damit die Oberfläche nicht bei jedem Videobild neu rechnet.
    let last_position = Mutex::new(-1.0f64);
    let player = Player::new(
        PlayerOptions {
            config_dir: Some(paths.mpv_dir()),
            hwdec: None,
        },
        move |event| {
            if let PlayerEvent::Position(p) = event {
                let mut last = last_position.lock().unwrap();
                if (p - *last).abs() < 0.25 {
                    return;
                }
                *last = p;
            }
            run_ui(move |s, ui| playback::on_player_event(s, ui, event));
        },
    );
    let player = match player {
        Ok(p) => Some(p),
        Err(e) => {
            tracing::error!("libmpv konnte nicht gestartet werden: {e}");
            None
        }
    };
    if let (Some(p), Some(v)) = (&player, config.volume) {
        let _ = p.set_volume(v);
    }

    let items_model = Rc::new(VecModel::<ItemCard>::default());
    ui.set_items(ModelRc::from(items_model.clone()));

    let video_active = Rc::new(Cell::new(false));
    if let Some(p) = &player
        && let Err(e) = video::install(&ui, p.clone(), video_active.clone())
    {
        tracing::error!("Video-Underlay nicht verfügbar: {e:?}");
    }

    let state = state::install(AppState {
        rt: runtime.handle().clone(),
        tokens: TokenStore::new(&paths),
        paths,
        config: RefCell::new(config),
        client: RefCell::new(None),
        ui: ui.as_weak(),
        items_model,
        browse: Default::default(),
        posters: Default::default(),
        visible: Arc::new(Mutex::new(Default::default())),
        image_limit: Arc::new(tokio::sync::Semaphore::new(6)),
        player,
        playback: RefCell::new(None),
        video_active,
        hide_controls_timer: slint::Timer::default(),
        progress_timer: slint::Timer::default(),
    });

    wire_callbacks(&ui);
    session::restore(&state, &ui);

    ui.run()?;

    // Beim Schließen eine laufende Wiedergabe sauber beim Server abmelden.
    playback::close(&state, &ui);
    state.save_config();
    runtime.shutdown_timeout(std::time::Duration::from_secs(2));
    Ok(())
}

/// Verbindet die Callbacks der Oberfläche mit der Logik.
fn wire_callbacks(ui: &AppWindow) {
    macro_rules! on {
        ($setter:ident, |$s:ident, $ui:ident $(, $arg:ident)*| $body:expr) => {{
            let weak = ui.as_weak();
            ui.$setter(move |$($arg),*| {
                if let Some($ui) = weak.upgrade() {
                    let $s = state();
                    let _ = (&$s, &$ui);
                    $body;
                }
            });
        }};
    }

    on!(on_login, |s, ui| session::login(&s, &ui));
    on!(on_logout, |s, ui| session::logout(&s, &ui));

    on!(on_select_library, |s, ui, index| browse::select_library(
        &s,
        &ui,
        index.max(0) as usize
    ));
    on!(on_open_item, |s, ui, index| browse::open_item(
        &s,
        &ui,
        index.max(0) as usize
    ));
    on!(on_go_back, |s, ui| browse::go_back(&s, &ui));
    on!(on_reload, |s, ui| browse::reload(&s, &ui));
    on!(
        on_visible_range,
        |s, ui, first, last| images::visible_range(&s, first.max(0) as usize, last.max(0) as usize)
    );

    on!(on_player_toggle_pause, |s, ui| playback::toggle_pause(&s));
    on!(on_player_seek, |s, ui, v| playback::seek(&s, v as f64));
    on!(on_player_seek_relative, |s, ui, v| playback::seek_relative(
        &s, v as f64
    ));
    on!(on_player_set_volume, |s, ui, v| playback::set_volume(
        &s, v as f64
    ));
    on!(on_player_change_volume, |s, ui, v| playback::change_volume(
        &s, &ui, v as f64
    ));
    on!(on_player_toggle_mute, |s, ui| playback::toggle_mute(&s));
    on!(on_player_cycle_audio, |s, ui| playback::cycle_track(
        &s,
        &ui,
        TrackKind::Audio
    ));
    on!(on_player_cycle_subtitle, |s, ui| playback::cycle_track(
        &s,
        &ui,
        TrackKind::Subtitle
    ));
    on!(on_player_toggle_fullscreen, |s, ui| {
        playback::toggle_fullscreen(&ui)
    });
    on!(on_player_close, |s, ui| playback::close(&s, &ui));
    on!(on_player_activity, |s, ui| playback::show_controls(&s, &ui));
}
