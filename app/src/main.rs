// Unter Windows ohne Konsolenfenster starten (nur im Release-Build).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod autoplay;
mod awake;
mod cache;
mod cards;
mod chapters;
mod config;
mod desktop;
mod detail;
mod discord;
mod episode_panel;
mod history;
mod home;
mod images;
mod imdb_ratings;
mod library;
mod lists;
mod nav;
mod people;
mod playback;
mod prefetch;
mod scroll;
mod search;
mod seerr_ui;
mod session;
mod similar;
mod sleep;
mod state;
mod syncplay;
mod track_prefs;
mod trailer;
mod trickplay;
mod update;
mod util;
mod video;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Mutex;

use jr_player::{Player, PlayerEvent, PlayerOptions, TrackKind};
use slint::ComponentHandle;

use crate::config::{Config, Paths};
use crate::state::{AppState, run_ui, state};

slint::include_modules!();

/// Log auf stderr und zusätzlich in `jellyrust.log` im Cache-Ordner, damit
/// es sich unter Windows (ohne Konsole) bei Problemen mitschicken lässt.
fn init_logging() {
    use tracing_subscriber::prelude::*;
    let filter = || {
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "info,wgpu=warn,zbus=warn".into())
    };
    let file = directories::ProjectDirs::from("org", "JellyRust", "JellyRust").and_then(|d| {
        std::fs::create_dir_all(d.cache_dir()).ok()?;
        // Das Log des letzten Starts bleibt als jellyrust.old.log erhalten.
        let log = d.cache_dir().join("jellyrust.log");
        let _ = std::fs::rename(&log, d.cache_dir().join("jellyrust.old.log"));
        std::fs::File::create(log).ok()
    });
    let file_layer = file.map(|f| {
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(std::sync::Mutex::new(f))
            .with_filter(filter())
    });
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_filter(filter()))
        .with(file_layer)
        .init();
}

/// Symbol-Ressource 1 der exe (von `winresource` in build.rs eingebettet).
#[cfg(windows)]
fn windows_icons(
    attrs: slint::winit_030::winit::window::WindowAttributes,
) -> slint::winit_030::winit::window::WindowAttributes {
    use slint::winit_030::winit::dpi::PhysicalSize;
    use slint::winit_030::winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
    use slint::winit_030::winit::window::Icon;

    let load = |size: u32| Icon::from_resource(1, Some(PhysicalSize::new(size, size)));
    let attrs = match load(256) {
        Ok(big) => attrs.with_taskbar_icon(Some(big)),
        Err(e) => {
            tracing::warn!("Großes Fenstersymbol nicht ladbar: {e}");
            attrs
        }
    };
    match load(32) {
        Ok(small) => attrs.with_window_icon(Some(small)),
        Err(e) => {
            tracing::warn!("Kleines Fenstersymbol nicht ladbar: {e}");
            attrs
        }
    }
}

fn main() -> anyhow::Result<()> {
    init_logging();

    // Video braucht OpenGL (femtovg-Renderer), damit mpv ins Fenster zeichnen kann.
    desktop::install_desktop_entry();
    let selector = slint::BackendSelector::new()
        .require_opengl()
        .with_winit_window_attributes_hook(|attrs| {
            // Wayland: App-ID; X11: WM_CLASS. Beides passend zur .desktop-Datei.
            #[cfg(target_os = "linux")]
            let attrs = {
                use slint::winit_030::winit::platform::wayland::WindowAttributesExtWayland;
                use slint::winit_030::winit::platform::x11::WindowAttributesExtX11;
                let attrs =
                    WindowAttributesExtWayland::with_name(attrs, desktop::APP_ID, "jellyrust");
                WindowAttributesExtX11::with_name(attrs, desktop::APP_ID, "jellyrust")
            };
            // Windows: Taskleiste und Alt+Tab zeigen das große Fenstersymbol (ICON_BIG).
            // Slint setzt es nur, wenn sich das Symbol nach dem Öffnen des Fensters
            // ändert, ein festes `icon:` landet daher nur in der Titelleiste. Deshalb
            // beide Größen direkt aus der in die exe eingebetteten Ressource (build.rs).
            #[cfg(windows)]
            let attrs = windows_icons(attrs);
            attrs
        });
    if let Err(e) = selector.select() {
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
    scroll::install(&ui);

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
    if let Some(p) = &player
        && config.normalize_audio.unwrap_or(false)
        && let Err(e) = p.set_normalize(true)
    {
        tracing::warn!("Lautstärke angleichen nicht möglich: {e}");
    }

    let video_active = Rc::new(Cell::new(false));
    let video_texture = Rc::new(Cell::new(None));
    if let Some(p) = &player
        && let Err(e) = video::install(&ui, p.clone(), video_active.clone(), video_texture.clone())
    {
        tracing::error!("Video-Underlay nicht verfügbar: {e:?}");
    }

    let state = AppState::install(
        runtime.handle().clone(),
        paths,
        config,
        &ui,
        player,
        video_active,
        video_texture,
    );

    wire_callbacks(&ui);
    session::restore(&state, &ui);
    update::init(&state, &ui);

    ui.run()?;

    // Beim Schließen eine laufende Wiedergabe sauber beim Server abmelden.
    playback::close(&state, &ui);
    state.save_config();
    runtime.shutdown_timeout(std::time::Duration::from_secs(2));
    update::run_after_exit(&state);
    Ok(())
}

/// Verbindet die Callbacks der Oberfläche mit der Logik.
fn wire_callbacks(ui: &AppWindow) {
    // `on!(Global, on_callback, |s, ui, args...| body)`
    macro_rules! on {
        ($global:ident, $setter:ident, |$s:ident, $ui:ident $(, $arg:ident)*| $body:expr) => {{
            let weak = ui.as_weak();
            ui.global::<$global>().$setter(move |$($arg),*| {
                if let Some($ui) = weak.upgrade() {
                    let $s = state();
                    let _ = (&$s, &$ui);
                    $body;
                }
            });
        }};
    }

    on!(LoginState, on_login, |s, ui| session::login(&s, &ui));
    on!(LoginState, on_cancel, |s, ui| session::cancel_add(&s, &ui));
    on!(
        LoginState,
        on_pick_saved,
        |s, ui, i| session::switch_server(&s, &ui, i)
    );
    on!(NavState, on_switch_server, |s, ui, i| {
        session::switch_server(&s, &ui, i)
    });
    on!(NavState, on_add_server, |s, ui| session::add_server(
        &s, &ui
    ));
    on!(NavState, on_remove_server, |s, ui, i| {
        session::remove_server(&s, &ui, i)
    });
    on!(
        LoginState,
        on_quick_connect,
        |s, ui| session::quick_connect(&s, &ui)
    );
    on!(LoginState, on_cancel_quick_connect, |s, ui| {
        session::cancel_quick_connect(&s, &ui)
    });

    on!(NavState, on_show_home, |s, ui| nav::show_home(&s, &ui));
    on!(NavState, on_show_search, |s, ui| nav::show_search(&s, &ui));
    on!(HomeState, on_toggle_trailer_sound, |s, ui| {
        trailer::toggle_sound(&s)
    });
    on!(PlayerState, on_minimize, |s, ui| playback::minimize(
        &s, &ui
    ));
    on!(PlayerState, on_expand, |s, ui| playback::expand(&s, &ui));
    on!(NavState, on_show_settings, |s, ui| nav::show_settings(
        &s, &ui
    ));
    on!(SearchState, on_open_seerr, |s, ui, index| seerr_ui::open(
        &s, &ui, index
    ));
    on!(
        SearchState,
        on_send_request,
        |s, ui| seerr_ui::send_request(&s, &ui)
    );
    on!(SearchState, on_toggle_request_season, |s, ui, i| {
        seerr_ui::toggle_season(&s, &ui, i)
    });
    on!(SearchState, on_toggle_request_tag, |s, ui, i| {
        seerr_ui::toggle_tag(&s, &ui, i)
    });
    on!(SearchState, on_request_4k_changed, |s, ui| {
        seerr_ui::quality_changed(&s, &ui)
    });
    on!(SearchState, on_request_server_changed, |s, ui| {
        seerr_ui::server_changed(&s, &ui)
    });
    on!(SearchState, on_close_request, |s, ui| {
        seerr_ui::close_request(&s, &ui)
    });
    on!(DetailState, on_open_person, |s, ui, i| {
        people::open_from_detail(&s, &ui, i, false)
    });
    on!(DetailState, on_open_series, |s, ui| detail::open_series(
        &s, &ui
    ));
    on!(DetailState, on_open_studio, |s, ui, i| detail::open_studio(
        &s, &ui, i
    ));
    on!(DetailState, on_open_link, |_s, _ui, url| detail::open_link(
        &url
    ));
    on!(DetailState, on_open_crew, |s, ui, i| {
        people::open_from_detail(&s, &ui, i, true)
    });
    on!(SearchState, on_open_person, |s, ui, i| {
        people::open_from_search(&s, &ui, i)
    });
    on!(PersonState, on_open_item, |s, ui, i| people::open_item(
        &s, &ui, i
    ));
    on!(PersonState, on_play_item, |s, ui, i| people::play_item(
        &s, &ui, i
    ));
    on!(PersonState, on_open_missing, |s, ui, i| {
        seerr_ui::open_person_missing(&s, &ui, i)
    });
    on!(SyncPlayState, on_show, |s, ui| syncplay::show(&s, &ui));
    on!(SyncPlayState, on_close, |_s, ui| syncplay::close_dialog(
        &ui
    ));
    on!(SyncPlayState, on_refresh, |s, ui| syncplay::refresh(
        &s, &ui
    ));
    on!(SyncPlayState, on_create, |s, ui| syncplay::create(&s, &ui));
    on!(SyncPlayState, on_join, |s, ui, index| syncplay::join(
        &s, &ui, index
    ));
    on!(SyncPlayState, on_leave, |s, ui| syncplay::leave(&s, &ui));
    on!(SettingsState, on_update_check, |s, ui| update::check(
        &s, &ui, true
    ));
    on!(SettingsState, on_update_install, |s, ui| update::install(
        &s, &ui
    ));
    on!(SettingsState, on_update_auto_toggled, |s, ui| {
        update::set_auto(&s, &ui)
    });
    on!(SettingsState, on_update_open_page, |s, _ui| {
        update::open_release_page(&s)
    });
    on!(SettingsState, on_normalize_toggled, |s, ui| {
        let on = ui.global::<SettingsState>().get_normalize_audio();
        s.config.borrow_mut().normalize_audio = Some(on);
        s.save_config();
        if let Some(player) = &s.player
            && let Err(e) = player.set_normalize(on)
        {
            tracing::warn!("Lautstärke angleichen nicht möglich: {e}");
        }
    });
    on!(SettingsState, on_cache_images_toggled, |s, ui| {
        let on = ui.global::<SettingsState>().get_cache_images();
        s.config.borrow_mut().cache_all_images = Some(on);
        s.save_config();
        prefetch::set_enabled(&s, &ui, on);
    });
    on!(PlayerState, on_toggle_autoplay, |s, ui| autoplay::toggle(
        &s, &ui
    ));
    on!(SleepState, on_choose, |_s, ui, choice| sleep::choose(
        &ui, choice
    ));
    on!(SleepState, on_cancel, |_s, ui| sleep::cancel(&ui));
    on!(SleepState, on_shutdown_now, |s, ui| sleep::shutdown_now(
        &s, &ui
    ));
    on!(
        SettingsState,
        on_clear_image_cache,
        |s, ui| prefetch::clear(&s, &ui)
    );
    on!(SettingsState, on_discord_toggled, |s, ui| {
        let on = ui.global::<SettingsState>().get_discord_enabled();
        s.config.borrow_mut().discord_presence = Some(on);
        s.save_config();
        s.discord.set_enabled(on);
    });
    on!(SettingsState, on_seerr_connect, |s, ui| seerr_ui::connect(
        &s, &ui
    ));
    on!(SettingsState, on_seerr_connect_password, |s, ui| {
        seerr_ui::connect_password(&s, &ui)
    });
    on!(SettingsState, on_seerr_disconnect, |s, ui| {
        seerr_ui::disconnect(&s, &ui)
    });
    on!(NavState, on_select_library, |s, ui, index| {
        nav::select_library(&s, &ui, index.max(0) as usize)
    });
    on!(NavState, on_go_back, |s, ui| nav::go_back(&s, &ui));
    on!(NavState, on_logout, |s, ui| session::logout(&s, &ui));

    on!(
        HomeState,
        on_open_item,
        |s, ui, row, index| home::open_item(&s, &ui, row, index)
    );
    on!(
        HomeState,
        on_play_item,
        |s, ui, row, index| home::play_item(&s, &ui, row, index)
    );
    on!(HomeState, on_open_hero, |s, ui| home::open_hero(&s, &ui));
    on!(HomeState, on_play_hero, |s, ui| home::play_hero(&s, &ui));
    on!(HomeState, on_hero_step, |s, ui, delta| home::step_hero(
        &s, &ui, delta
    ));
    on!(HomeState, on_reload, |s, ui| home::load(&s, &ui));

    on!(LibraryState, on_open_item, |s, ui, index| {
        library::open_item(&s, &ui, index)
    });
    on!(LibraryState, on_play_item, |s, ui, index| {
        library::play_item(&s, &ui, index)
    });
    on!(LibraryState, on_visible_range, |s, ui, first, last| {
        library::visible_range(&s, first.max(0) as usize, last.max(0) as usize)
    });
    on!(LibraryState, on_sort_changed, |s, ui| library::reload(
        &s, &ui
    ));
    on!(LibraryState, on_reload, |s, ui| library::reload(&s, &ui));
    on!(LibraryState, on_reset_filters, |s, ui| {
        library::clear_filters(&s, &ui)
    });
    on!(LibraryState, on_play_all, |s, ui| lists::play_all(&s, &ui));
    on!(LibraryState, on_rename_list, |s, ui| lists::show_rename(
        &s, &ui
    ));
    on!(LibraryState, on_delete_list, |s, ui| lists::ask_delete(
        &s, &ui
    ));
    on!(NavState, on_show_history, |s, ui| nav::show_history(
        &s, &ui
    ));
    on!(HistoryState, on_open, |s, ui, i| history::open(&s, &ui, i));
    on!(HistoryState, on_play, |s, ui, i| history::play(&s, &ui, i));
    on!(HistoryState, on_reload, |s, ui| history::show(&s, &ui));
    on!(NavState, on_show_favorites, |s, ui| nav::show_favorites(
        &s, &ui
    ));
    on!(NavState, on_select_list, |s, ui, index| {
        lists::select(&s, &ui, index.max(0) as usize)
    });
    on!(ListsState, on_show_create, |s, ui| lists::show_create(
        &s, &ui
    ));
    on!(ListsState, on_toggle, |s, ui, index| {
        lists::toggle(&s, &ui, index.max(0) as usize)
    });
    on!(ListsState, on_submit, |s, ui| lists::submit(&s, &ui));
    on!(ListsState, on_close, |s, ui| lists::close(&ui));
    on!(
        ListsState,
        on_confirm_delete,
        |s, ui| lists::confirm_delete(&s, &ui)
    );
    on!(ListsState, on_cancel_delete, |s, ui| lists::cancel_delete(
        &s, &ui
    ));
    on!(DetailState, on_add_to_list, |s, ui| lists::show_add(
        &s, &ui
    ));
    on!(DetailState, on_open_similar, |s, ui, i| similar::open(
        &s, &ui, i
    ));
    on!(DetailState, on_play_similar, |s, ui, i| similar::play(
        &s, &ui, i
    ));

    on!(DetailState, on_play, |s, ui| detail::play(&s, &ui, false));
    on!(DetailState, on_play_from_start, |s, ui| detail::play(
        &s, &ui, true
    ));
    on!(
        DetailState,
        on_toggle_played,
        |s, ui| detail::toggle_played(&s, &ui)
    );
    on!(DetailState, on_toggle_favorite, |s, ui| {
        detail::toggle_favorite(&s, &ui)
    });
    on!(DetailState, on_select_season, |s, ui, index| {
        detail::select_season(&s, &ui, index)
    });
    on!(DetailState, on_play_episode, |s, ui, index| {
        detail::play_episode(&s, &ui, index)
    });
    on!(DetailState, on_open_episode, |s, ui, index| {
        detail::open_episode(&s, &ui, index)
    });
    on!(DetailState, on_toggle_episode_played, |s, ui, index| {
        detail::toggle_episode_played(&s, index)
    });

    on!(
        SearchState,
        on_query_changed,
        |s, ui| search::query_changed(&s, &ui)
    );
    on!(SearchState, on_open_item, |s, ui, index| search::open_item(
        &s, &ui, index
    ));
    on!(SearchState, on_play_item, |s, ui, index| search::play_item(
        &s, &ui, index
    ));

    on!(
        PlayerState,
        on_toggle_pause,
        |s, ui| playback::toggle_pause(&s)
    );
    on!(PlayerState, on_seek, |s, ui, v| playback::seek(
        &s, v as f64
    ));
    on!(PlayerState, on_seek_relative, |s, ui, v| {
        playback::seek_relative(&s, v as f64)
    });
    on!(PlayerState, on_set_volume, |s, ui, v| playback::set_volume(
        &s, v as f64
    ));
    on!(PlayerState, on_change_volume, |s, ui, v| {
        playback::change_volume(&s, &ui, v as f64)
    });
    on!(PlayerState, on_toggle_mute, |s, ui| playback::toggle_mute(
        &s
    ));
    on!(PlayerState, on_select_audio, |s, ui, id| {
        playback::select_audio(&s, &ui, id)
    });
    on!(PlayerState, on_select_subtitle, |s, ui, id| {
        playback::select_subtitle(&s, &ui, id)
    });
    on!(PlayerState, on_cycle_audio, |s, ui| playback::cycle_track(
        &s,
        &ui,
        TrackKind::Audio
    ));
    on!(PlayerState, on_cycle_subtitle, |s, ui| {
        playback::cycle_track(&s, &ui, TrackKind::Subtitle)
    });
    on!(PlayerState, on_toggle_fullscreen, |s, ui| {
        playback::toggle_fullscreen(&ui)
    });
    on!(PlayerState, on_play_next, |s, ui| playback::play_next(
        &s, &ui
    ));
    on!(
        PlayerState,
        on_skip_segment,
        |s, ui| playback::skip_segment(&s, &ui)
    );
    on!(PlayerState, on_preview_at, |s, ui, v| {
        chapters::preview(&s, &ui, v as f64);
        trickplay::preview_at(&s, &ui, v as f64)
    });
    on!(PlayerState, on_seek_chapter, |s, _ui, i| chapters::seek_to(
        &s, i
    ));
    on!(PlayerState, on_chapter_step, |s, _ui, d| chapters::step(
        &s, d
    ));
    on!(PlayerState, on_close, |s, ui| playback::close(&s, &ui));
    on!(PlayerState, on_change_speed, |s, _ui, d| {
        playback::change_speed(&s, d as f64)
    });
    on!(PlayerState, on_set_speed, |s, _ui, v| playback::set_speed(
        &s, v as f64
    ));
    on!(PlayerState, on_reset_speed, |s, _ui| playback::reset_speed(
        &s
    ));
    on!(
        PlayerState,
        on_up_next_play,
        |s, ui| playback::up_next_play(&s, &ui)
    );
    on!(PlayerState, on_up_next_cancel, |s, ui| {
        playback::up_next_cancel(&s, &ui)
    });
    on!(PlayerState, on_open_episodes, |s, ui| episode_panel::open(
        &s, &ui
    ));
    on!(PlayerState, on_select_ep_season, |s, ui, i| {
        episode_panel::select_season(&s, &ui, i)
    });
    on!(PlayerState, on_play_ep, |s, ui, i| episode_panel::play_at(
        &s, &ui, i
    ));
    on!(PlayerState, on_activity, |s, ui| playback::show_controls(
        &s, &ui
    ));
}
