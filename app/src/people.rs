//! Besetzung und Team: Reihe auf der Detailseite, Personen in der Suche und
//! die Personenseite mit Filmografie (Bibliothek und, mit Seerr, fehlende Titel).

use std::rc::Rc;

use jf_api::models::{BaseItemDto, BaseItemPerson};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::images::{self, ImageSpec};
use crate::state::{AppState, Route, run_ui};
use crate::{AppWindow, DetailState, PersonCard, PersonState, SearchState, cards, util};

/// Höhe der Personenfotos (rund, ca. 116 px, doppelt für scharfe Anzeige).
const PHOTO_HEIGHT: u32 = 240;
/// Größeres Foto auf der Personenseite.
const PORTRAIT_HEIGHT: u32 = 600;
/// So viele Personen zeigt die Reihe auf der Detailseite höchstens.
const MAX_PEOPLE: usize = 40;

/// Person mit ihren Funktionen bzw. Rollen („Regie, Drehbuch“).
pub type Arranged = (BaseItemPerson, String);

/// Gehört die Person zur Besetzung (vor der Kamera)?
fn is_cast(kind: &str) -> bool {
    matches!(kind, "Actor" | "GuestStar")
}

/// Personen auf der Detailseite: dieselbe Person nur einmal, mit allen
/// Funktionen („Regie, Drehbuch“). Regie zuerst, dann die Besetzung, dann
/// das übrige Team.
#[cfg(test)]
fn arrange(people: &[BaseItemPerson]) -> Vec<(BaseItemPerson, String)> {
    arrange_filtered(people, |_| true)
}

/// Besetzung und Team getrennt; dieselbe Person erscheint je Gruppe nur
/// einmal, mit allen Funktionen.
pub fn split(people: &[BaseItemPerson]) -> (Vec<Arranged>, Vec<Arranged>) {
    (
        arrange_filtered(people, |p| is_cast(&p.kind)),
        arrange_filtered(people, |p| !is_cast(&p.kind)),
    )
}

fn arrange_filtered(
    people: &[BaseItemPerson],
    keep: impl Fn(&BaseItemPerson) -> bool,
) -> Vec<(BaseItemPerson, String)> {
    fn rank(kind: &str) -> u8 {
        match kind {
            "Director" => 0,
            "Creator" => 1,
            "Actor" => 2,
            "GuestStar" => 3,
            "Writer" => 4,
            "Producer" => 5,
            _ => 6,
        }
    }
    let mut out: Vec<(BaseItemPerson, String, u8)> = Vec::new();
    for p in people.iter().filter(|p| keep(p)) {
        let label = match p.role.as_deref().map(str::trim) {
            Some(role) if !role.is_empty() && is_cast(&p.kind) => role.to_string(),
            _ => p.kind_label().to_string(),
        };
        let r = rank(&p.kind);
        if let Some(existing) = out.iter_mut().find(|(e, _, _)| e.id == p.id) {
            if !label.is_empty() && !existing.1.split(", ").any(|l| l == label) {
                existing.1 = if existing.1.is_empty() {
                    label
                } else {
                    format!("{}, {label}", existing.1)
                };
            }
            existing.2 = existing.2.min(r);
            continue;
        }
        out.push((p.clone(), label, r));
    }
    // Stabil sortieren: innerhalb einer Gruppe bleibt die Reihenfolge des Servers.
    out.sort_by_key(|(_, _, r)| *r);
    out.into_iter()
        .take(MAX_PEOPLE)
        .map(|(p, l, _)| (p, l))
        .collect()
}

fn tile(id: &str, name: &str, role: &str) -> PersonCard {
    PersonCard {
        id: id.into(),
        name: name.into(),
        role: role.into(),
        initial: util::initial(name).into(),
        image: Default::default(),
        has_image: false,
    }
}

fn set_tile_image(model: &VecModel<PersonCard>, index: usize, id: &str, image: slint::Image) {
    if let Some(mut card) = model.row_data(index)
        && card.id.as_str() == id
    {
        card.image = image;
        card.has_image = true;
        model.set_row_data(index, card);
    }
}

/// Lädt die Fotos der Personen in eine Reihe (mit unscharfer Vorschau).
fn load_photos(
    state: &Rc<AppState>,
    model: &Rc<VecModel<PersonCard>>,
    photos: Vec<(usize, String, String, Option<String>)>,
) {
    for (index, id, tag, hash) in photos {
        let spec = ImageSpec {
            item_id: id.clone(),
            image_type: "Primary",
            tag,
            height: PHOTO_HEIGHT,
            index: None,
        };
        if !images::is_cached(state, &spec)
            && let Some(blur) = hash.as_deref().and_then(images::placeholder_from_hash)
        {
            set_tile_image(model, index, &id, blur);
        }
        let weak = Rc::downgrade(model);
        images::load(state, spec, None, move |_s, image| {
            if let (Some(model), Some(image)) = (weak.upgrade(), image) {
                set_tile_image(&model, index, &id, image);
            }
        });
    }
}

// --- Detailseite --------------------------------------------------------------

pub fn clear_detail(state: &Rc<AppState>, ui: &AppWindow) {
    {
        let mut d = state.detail.borrow_mut();
        d.people.clear();
        d.crew.clear();
    }
    state.people_model.set_vec(Vec::new());
    state.crew_model.set_vec(Vec::new());
    let d = ui.global::<DetailState>();
    d.set_people(ModelRc::from(state.people_model.clone()));
    d.set_crew(ModelRc::from(state.crew_model.clone()));
}

/// Füllt eine Personenreihe, wenn sich die Personen geändert haben.
fn fill_row(
    state: &Rc<AppState>,
    model: &Rc<VecModel<PersonCard>>,
    current: &[BaseItemPerson],
    arranged: &[(BaseItemPerson, String)],
) -> bool {
    let same = current.len() == arranged.len()
        && current
            .iter()
            .zip(arranged)
            .all(|(a, (b, _))| a.id == b.id && a.role == b.role);
    if same {
        return false;
    }
    model.set_vec(
        arranged
            .iter()
            .map(|(p, l)| tile(&p.id, &p.name, l))
            .collect::<Vec<_>>(),
    );
    let photos = arranged
        .iter()
        .enumerate()
        .filter_map(|(i, (p, _))| {
            let tag = p.primary_image_tag.clone()?;
            Some((i, p.id.clone(), tag, p.blur_hash().map(str::to_owned)))
        })
        .collect();
    load_photos(state, model, photos);
    true
}

/// Zeigt Besetzung und Team eines Films, einer Serie oder Folge.
pub fn show_on_detail(state: &Rc<AppState>, item: &BaseItemDto) {
    show_people(state, &item.people);
}

/// Wie [`show_on_detail`], mit einer eigenen Personenliste (z. B. der
/// Besetzung einer Staffel).
pub fn show_people(state: &Rc<AppState>, people: &[BaseItemPerson]) {
    let (cast, crew) = split(people);
    let (old_cast, old_crew) = {
        let d = state.detail.borrow();
        (d.people.clone(), d.crew.clone())
    };
    if fill_row(state, &state.people_model, &old_cast, &cast) {
        state.detail.borrow_mut().people = cast.into_iter().map(|(p, _)| p).collect();
    }
    if fill_row(state, &state.crew_model, &old_crew, &crew) {
        state.detail.borrow_mut().crew = crew.into_iter().map(|(p, _)| p).collect();
    }
}

pub fn open_from_detail(state: &Rc<AppState>, ui: &AppWindow, index: i32, crew: bool) {
    let id = {
        let d = state.detail.borrow();
        let list = if crew { &d.crew } else { &d.people };
        list.get(index.max(0) as usize).map(|p| p.id.clone())
    };
    if let Some(id) = id {
        crate::nav::push(state, ui, Route::Person { id });
    }
}

// --- Suche ----------------------------------------------------------------------

pub fn attach_search(state: &Rc<AppState>, ui: &AppWindow) {
    ui.global::<SearchState>()
        .set_people(ModelRc::from(state.search_people_model.clone()));
}

pub fn clear_search(state: &Rc<AppState>) {
    state.search.borrow_mut().people.clear();
    state.search_people_model.set_vec(Vec::new());
}

/// Sucht Personen passend zum Suchbegriff (parallel zur Titelsuche).
pub fn search(state: &Rc<AppState>, term: &str, generation: u64) {
    let Some(client) = state.client() else { return };
    let term = term.to_string();
    state.rt.spawn(async move {
        let result = client.search_people(&term, 20).await;
        run_ui(move |st, _ui| {
            if st.search.borrow().generation != generation {
                return;
            }
            let people = match result {
                Ok(r) => r.items,
                Err(e) => {
                    tracing::warn!("Personensuche fehlgeschlagen: {e}");
                    Vec::new()
                }
            };
            st.search_people_model.set_vec(
                people
                    .iter()
                    .map(|p| tile(&p.id, &p.name, ""))
                    .collect::<Vec<_>>(),
            );
            let photos = people
                .iter()
                .enumerate()
                .filter_map(|(i, p)| {
                    let tag = p.primary_image_tag()?.to_string();
                    Some((
                        i,
                        p.id.clone(),
                        tag,
                        p.primary_blur_hash().map(str::to_owned),
                    ))
                })
                .collect();
            st.search.borrow_mut().people = people;
            let model = st.search_people_model.clone();
            load_photos(st, &model, photos);
        });
    });
}

pub fn open_from_search(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    let id = state
        .search
        .borrow()
        .people
        .get(index.max(0) as usize)
        .map(|p| p.id.clone());
    if let Some(id) = id {
        crate::nav::push(state, ui, Route::Person { id });
    }
}

// --- Personenseite ------------------------------------------------------------------

/// „Geboren am 12. April 1985 in Hamburg“ bzw. Lebensdaten.
fn facts(person: &BaseItemDto) -> String {
    let date = |d: &str| -> Option<String> {
        let date = chrono::NaiveDate::parse_from_str(d.get(..10)?, "%Y-%m-%d").ok()?;
        const MONTHS: [&str; 12] = [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ];
        use chrono::Datelike;
        Some(format!(
            "{}. {} {}",
            date.day(),
            MONTHS[date.month0() as usize],
            date.year()
        ))
    };
    let born = person.premiere_date.as_deref().and_then(date);
    let died = person.end_date.as_deref().and_then(date);
    let place = person.production_locations.first().cloned();
    let mut parts = Vec::new();
    match (born, place) {
        (Some(b), Some(p)) => parts.push(format!("Geboren am {b} in {p}")),
        (Some(b), None) => parts.push(format!("Geboren am {b}")),
        (None, Some(p)) => parts.push(format!("Geboren in {p}")),
        (None, None) => {}
    }
    if let Some(d) = died {
        parts.push(format!("gestorben am {d}"));
    }
    parts.join(", ")
}

pub fn show(state: &Rc<AppState>, ui: &AppWindow, id: &str, fresh: bool) {
    let generation = state.next_generation();
    {
        let mut p = state.person.borrow_mut();
        let same = p.person.as_ref().is_some_and(|x| x.id == id);
        p.generation = generation;
        if same && !fresh {
            attach(state, ui);
            return;
        }
        p.person = None;
        p.items.clear();
        p.missing.clear();
    }
    state.person_model.set_vec(Vec::new());
    state.person_missing_model.set_vec(Vec::new());
    let s = ui.global::<PersonState>();
    attach(state, ui);
    s.set_loading(true);
    s.set_name("".into());
    s.set_initial("".into());
    s.set_facts("".into());
    s.set_overview("".into());
    s.set_has_image(false);
    s.set_image(Default::default());
    s.set_status("".into());
    s.set_seerr_enabled(state.seerr.borrow().is_some());
    s.set_seerr_loading(false);
    s.set_seerr_status("".into());

    let Some(client) = state.client() else { return };
    let id = id.to_string();
    state.rt.spawn(async move {
        let (person, items) = tokio::join!(client.item(&id), client.person_items(&id));
        run_ui(move |st, ui| {
            if st.person.borrow().generation != generation {
                return;
            }
            let s = ui.global::<PersonState>();
            s.set_loading(false);
            let person = match person {
                Ok(p) => p,
                Err(e) => {
                    s.set_status(format!("Person nicht geladen: {e}").into());
                    return;
                }
            };
            s.set_name(person.name.clone().into());
            s.set_initial(util::initial(&person.name).into());
            s.set_facts(facts(&person).into());
            s.set_overview(person.overview.clone().unwrap_or_default().into());
            if let Some(tag) = person.primary_image_tag() {
                if let Some(blur) = person
                    .primary_blur_hash()
                    .and_then(images::placeholder_from_hash)
                {
                    s.set_image(blur);
                    s.set_has_image(true);
                }
                let spec = ImageSpec {
                    item_id: person.id.clone(),
                    image_type: "Primary",
                    tag: tag.to_string(),
                    height: PORTRAIT_HEIGHT,
                    index: None,
                };
                images::load(st, spec, None, move |st, image| {
                    if st.person.borrow().generation != generation {
                        return;
                    }
                    if let (Some(image), Some(ui)) = (image, st.ui.upgrade()) {
                        let s = ui.global::<PersonState>();
                        s.set_image(image);
                        s.set_has_image(true);
                    }
                });
            }
            let items = match items {
                Ok(r) => r.items,
                Err(e) => {
                    s.set_status(format!("Titel nicht geladen: {e}").into());
                    Vec::new()
                }
            };
            if items.is_empty() && s.get_status().is_empty() {
                s.set_status(
                    "Keine Filme oder Serien mit dieser Person in deiner Bibliothek.".into(),
                );
            }
            st.person_model
                .set_vec(items.iter().map(cards::card_for).collect::<Vec<_>>());
            let model = st.person_model.clone();
            cards::load_all_images(st, &model, &items, cards::CardImage::Poster, None);
            {
                let mut p = st.person.borrow_mut();
                p.person = Some(person.clone());
                p.items = items;
            }
            crate::seerr_ui::person_missing(st, ui, &person, generation);
        });
    });
}

fn attach(state: &Rc<AppState>, ui: &AppWindow) {
    let s = ui.global::<PersonState>();
    s.set_items(ModelRc::from(state.person_model.clone()));
    s.set_missing(ModelRc::from(state.person_missing_model.clone()));
}

fn item_at(state: &AppState, index: i32) -> Option<BaseItemDto> {
    state
        .person
        .borrow()
        .items
        .get(index.max(0) as usize)
        .cloned()
}

pub fn open_item(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(item) = item_at(state, index) {
        crate::nav::open_item(state, ui, &item);
    }
}

pub fn play_item(state: &Rc<AppState>, ui: &AppWindow, index: i32) {
    if let Some(item) = item_at(state, index) {
        crate::nav::play_item(state, ui, &item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: &str, kind: &str, role: Option<&str>) -> BaseItemPerson {
        BaseItemPerson {
            id: id.into(),
            name: id.into(),
            kind: kind.into(),
            role: role.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn splits_cast_and_crew() {
        let people = [
            p("a", "Actor", Some("Mara")),
            p("d", "Director", None),
            p("d", "Actor", Some("Cameo")),
            p("w", "Writer", None),
        ];
        let (cast, crew) = split(&people);
        let ids = |l: &[(BaseItemPerson, String)]| {
            l.iter().map(|(p, _)| p.id.clone()).collect::<Vec<_>>()
        };
        assert_eq!(ids(&cast), ["a", "d"]);
        assert_eq!(ids(&crew), ["d", "w"]);
        assert_eq!(cast[1].1, "Cameo");
        assert_eq!(crew[0].1, "Regie");
    }

    #[test]
    fn director_first_and_merged() {
        let people = [
            p("a", "Actor", Some("Mara")),
            p("b", "Actor", Some("")),
            p("d", "Director", None),
            p("d", "Writer", None),
            p("w", "Writer", None),
        ];
        let out = arrange(&people);
        let labels: Vec<_> = out
            .iter()
            .map(|(p, l)| (p.id.as_str(), l.as_str()))
            .collect();
        assert_eq!(
            labels,
            [
                ("d", "Regie, Drehbuch"),
                ("a", "Mara"),
                ("b", "Darsteller"),
                ("w", "Drehbuch")
            ]
        );
    }
}
