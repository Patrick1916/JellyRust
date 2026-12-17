//! Mausrad, Maustasten und Tastenkürzel, die überall gelten.
//!
//! - Maustasten „Zurück“ und „Vor“ (Daumentasten) blättern wie im Browser.
//! - Strg+F (und Strg+K wie im Browser) öffnet die Suche von überall.
//!
//! - Ein Rad-Schritt scrollt weiter als Slints Vorgabe (60 px), damit lange
//!   Seiten nicht zäh wirken.
//! - Mittlere Maustaste: Klick schaltet automatisches Scrollen ein (wie im
//!   Browser). Je weiter die Maus vom Startpunkt weg ist, desto schneller
//!   läuft die Seite. Ein weiterer Klick beendet es. Gedrückt halten,
//!   ziehen und loslassen geht auch.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::WindowEvent;
use slint::winit_030::winit::event::{
    ElementState, MouseButton, MouseScrollDelta, WindowEvent as WinitEvent,
};
use slint::winit_030::winit::keyboard::{Key, KeyCode, ModifiersState, PhysicalKey};
use slint::winit_030::winit::window::CursorIcon;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, LogicalPosition, Timer, TimerMode};

use crate::AppWindow;

/// Pixel je Rad-Schritt (Slint selbst nimmt 60).
const WHEEL_STEP: f32 = 150.0;
/// Um den Startpunkt herum passiert beim automatischen Scrollen nichts.
const DEAD_ZONE: f32 = 12.0;
/// Pixel pro Bild (16 ms) je Pixel Abstand vom Startpunkt.
const SPEED: f32 = 0.18;
/// Unterhalb dieser Zeit gilt Drücken und Loslassen als Klick.
const CLICK_TIME: Duration = Duration::from_millis(250);

#[derive(Default)]
struct Auto {
    /// Startpunkt, solange automatisches Scrollen läuft.
    anchor: Option<LogicalPosition>,
    pressed_at: Option<Instant>,
}

#[derive(Default)]
struct ScrollState {
    cursor: LogicalPosition,
    modifiers: ModifiersState,
    auto: Auto,
}

pub fn install(ui: &AppWindow) {
    let state = Rc::new(RefCell::new(ScrollState::default()));
    let timer = Rc::new(Timer::default());
    let weak = ui.as_weak();

    ui.window()
        .on_winit_window_event(move |window, event| match event {
            WinitEvent::ModifiersChanged(m) => {
                state.borrow_mut().modifiers = m.state();
                EventResult::Propagate
            }
            WinitEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && state.borrow().modifiers == ModifiersState::CONTROL
                    && (matches!(
                        event.logical_key.as_ref(),
                        Key::Character("f" | "F" | "k" | "K")
                    ) || matches!(
                        event.physical_key,
                        PhysicalKey::Code(KeyCode::KeyF | KeyCode::KeyK)
                    )) =>
            {
                if later(&weak, crate::nav::focus_search) {
                    EventResult::PreventDefault
                } else {
                    EventResult::Propagate
                }
            }
            WinitEvent::MouseInput {
                state: ElementState::Pressed,
                button: button @ (MouseButton::Back | MouseButton::Forward),
                ..
            } => {
                let back = *button == MouseButton::Back;
                later(&weak, move |s, ui| {
                    if back {
                        crate::nav::go_back(s, ui);
                    } else {
                        crate::nav::go_forward(s, ui);
                    }
                });
                EventResult::PreventDefault
            }
            WinitEvent::CursorMoved { position, .. } => {
                let logical = position.to_logical::<f32>(window.scale_factor() as f64);
                state.borrow_mut().cursor = LogicalPosition::new(logical.x, logical.y);
                EventResult::Propagate
            }
            WinitEvent::MouseWheel {
                delta: MouseScrollDelta::LineDelta(dx, dy),
                ..
            } => {
                let position = state.borrow().cursor;
                window.dispatch_event(WindowEvent::PointerScrolled {
                    position,
                    delta_x: dx * WHEEL_STEP,
                    delta_y: dy * WHEEL_STEP,
                });
                EventResult::PreventDefault
            }
            WinitEvent::MouseInput {
                state: pressed,
                button,
                ..
            } => {
                let mut s = state.borrow_mut();
                match (button, pressed) {
                    (MouseButton::Middle, ElementState::Pressed) => {
                        if s.auto.anchor.is_some() {
                            drop(s);
                            stop(&state, &timer, &weak);
                        } else {
                            s.auto.anchor = Some(s.cursor);
                            s.auto.pressed_at = Some(Instant::now());
                            drop(s);
                            start(&state, &timer, &weak);
                        }
                        EventResult::PreventDefault
                    }
                    (MouseButton::Middle, ElementState::Released) => {
                        // Gedrückt gehalten und gezogen: beim Loslassen aufhören.
                        let held = s
                            .auto
                            .pressed_at
                            .take()
                            .is_some_and(|t| t.elapsed() > CLICK_TIME);
                        drop(s);
                        if held {
                            stop(&state, &timer, &weak);
                        }
                        EventResult::PreventDefault
                    }
                    // Jede andere Taste beendet das automatische Scrollen und
                    // löst nichts aus.
                    (_, ElementState::Pressed) if s.auto.anchor.is_some() => {
                        drop(s);
                        stop(&state, &timer, &weak);
                        EventResult::PreventDefault
                    }
                    _ => EventResult::Propagate,
                }
            }
            WinitEvent::Focused(false) => {
                stop(&state, &timer, &weak);
                EventResult::Propagate
            }
            _ => EventResult::Propagate,
        });
}

/// Führt `f` nach dem Ereignis aus, nur auf der Hauptseite (nicht im
/// Player oder bei der Anmeldung). `false`, wenn nichts passiert.
fn later(
    weak: &slint::Weak<AppWindow>,
    f: impl FnOnce(&Rc<crate::state::AppState>, &AppWindow) + 'static,
) -> bool {
    let Some(ui) = weak.upgrade() else {
        return false;
    };
    if ui.get_page() != crate::Page::Main {
        return false;
    }
    let weak = weak.clone();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(ui) = weak.upgrade() {
            f(&crate::state::state(), &ui);
        }
    });
    true
}

fn set_cursor(weak: &slint::Weak<AppWindow>, icon: CursorIcon) {
    if let Some(ui) = weak.upgrade() {
        ui.window().with_winit_window(|w| w.set_cursor(icon));
    }
}

fn start(state: &Rc<RefCell<ScrollState>>, timer: &Rc<Timer>, weak: &slint::Weak<AppWindow>) {
    set_cursor(weak, CursorIcon::AllScroll);
    let state = state.clone();
    let weak = weak.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        let (anchor, cursor) = {
            let s = state.borrow();
            let Some(anchor) = s.auto.anchor else { return };
            (anchor, s.cursor)
        };
        let speed = |offset: f32| {
            let far = (offset.abs() - DEAD_ZONE).max(0.0);
            -offset.signum() * far * SPEED
        };
        let delta_x = speed(cursor.x - anchor.x);
        let delta_y = speed(cursor.y - anchor.y);
        if let Some(ui) = weak.upgrade() {
            // Slint setzt den Mauszeiger beim Bewegen zurück.
            ui.window()
                .with_winit_window(|w| w.set_cursor(CursorIcon::AllScroll));
            if delta_x == 0.0 && delta_y == 0.0 {
                return;
            }
            // Am Startpunkt scrollen: dort liegt die Fläche, die gemeint ist.
            ui.window().dispatch_event(WindowEvent::PointerScrolled {
                position: anchor,
                delta_x,
                delta_y,
            });
        }
    });
}

fn stop(state: &Rc<RefCell<ScrollState>>, timer: &Timer, weak: &slint::Weak<AppWindow>) {
    let was_active = state.borrow_mut().auto.anchor.take().is_some();
    state.borrow_mut().auto.pressed_at = None;
    timer.stop();
    if was_active {
        set_cursor(weak, CursorIcon::Default);
    }
}
