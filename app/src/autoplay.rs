//! „Nächste Folge automatisch abspielen“: ein Schalter im Player.
//!
//! Gespeichert wird das in der Kontoeinstellung von Jellyfin
//! (`EnableNextEpisodeAutoPlay`). Es gilt damit für dein Konto auf jedem
//! Rechner, und auch die Weboberfläche hält sich daran.

use std::rc::Rc;

use slint::ComponentHandle;

use crate::state::{AppState, run_ui};
use crate::{AppWindow, PlayerState};

/// Nach der Anmeldung: Einstellung vom Server holen.
pub fn load(state: &Rc<AppState>) {
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        match client.next_episode_autoplay().await {
            Ok(on) => run_ui(move |_, ui| ui.global::<PlayerState>().set_autoplay(on)),
            Err(e) => tracing::warn!("Autoplay-Einstellung nicht geladen: {e}"),
        }
    });
}

pub fn enabled(ui: &AppWindow) -> bool {
    ui.global::<PlayerState>().get_autoplay()
}

/// Schalter im Player: sofort umschalten, dann beim Server speichern.
pub fn toggle(state: &Rc<AppState>, ui: &AppWindow) {
    let on = !enabled(ui);
    ui.global::<PlayerState>().set_autoplay(on);
    let Some(client) = state.client() else { return };
    state.rt.spawn(async move {
        if let Err(e) = client.set_next_episode_autoplay(on).await {
            tracing::warn!("Autoplay-Einstellung nicht gespeichert: {e}");
            // Zurück auf den alten Stand, damit Anzeige und Konto übereinstimmen.
            run_ui(move |_, ui| ui.global::<PlayerState>().set_autoplay(!on));
        }
    });
}
