//! Tests des unabhängigen Reviews „Knöpfe in der Liste und Status beim Verbinden“, Versuch 1.
//!
//! Nicht eingebunden. Zum Ausführen in ein Testverzeichnis kopieren, z. B.
//! `cp review-tests/fix-list-connect_attempt_1.rs tests/fix_list_connect_attempt_1.rs`, dann
//! `cargo test --test fix_list_connect_attempt_1` (nur unter Unix: die Sitzungstests nutzen ein
//! Shell-Skript als Stellvertreter für FreeRDP). Wer die Befunde behebt, übernimmt die Tests in
//! die regulären Suites.
//!
//! `ui::kit` ist privat; die Oberflächentests bauen deshalb die beiden Muster (vorher: `card` +
//! `Response::interact`, nachher: `kit::clickable_card`) und die Zeile der Liste
//! (`ui::App::list_page`) mit egui nach, headless über `egui::Context::run` mit simulierten
//! Zeigerereignissen wie die Tests in `src/ui/kit.rs`.
//!
//! Auf dem geprüften Stand (`b5a754b`) bestehen alle 7 Tests. Sie belegen die Ursache von Fehler
//! (1) samt Gegenprobe (`the_old_card_takes_the_click_of_its_button`), die Behebung auch für das
//! Menü (`menu_and_buttons_on_the_new_card_work`), den Abbruch während der Prüfung
//! (`a_disconnect_during_the_check_ends_at_once_without_freerdp`) und die Meldung bei
//! Zeitüberschreitung (`a_computer_that_does_not_answer_times_out`). Drei Tests halten Mängel fest
//! und bestehen, solange es sie gibt: FR1-M1 (`a_double_click_on_connect_lands_on_disconnect`),
//! FR1-M2 (`a_double_click_on_the_name_does_not_reach_the_card`) und FR1-N1
//! (`a_reconnect_skips_the_check`); nach der Behebung sind ihre Erwartungen umzudrehen.
#![cfg(unix)]
// Helpers outside `#[test]` functions unwrap as well (clippy exempts only test functions).
#![allow(clippy::unwrap_used)]

use std::cell::Cell;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Sense, Vec2};
use fenestra::config::ToolbarMode;
use fenestra::session::{self, Ending, Launch, Notify, Payload, Phase, Session};
use zeroize::Zeroizing;

// ---------------------------------------------------------------------------------------------
// Oberfläche (headless egui).
// ---------------------------------------------------------------------------------------------

fn frame(ctx: &egui::Context, time: f64, events: Vec<Event>, run: &mut impl FnMut(&mut egui::Ui)) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
        time: Some(time),
        events,
        ..RawInput::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| run(ui));
    });
}

fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::default() }
}

/// Clicks `count` times at `pos`, one event per frame, starting at `time`; returns the new time.
fn clicks(ctx: &egui::Context, mut time: f64, pos: Pos2, count: usize, run: &mut impl FnMut(&mut egui::Ui)) -> f64 {
    time += 0.05;
    frame(ctx, time, vec![Event::PointerMoved(pos)], run);
    for _ in 0..count {
        for pressed in [true, false] {
            time += 0.05;
            frame(ctx, time, vec![press(pos, pressed)], run);
        }
    }
    time += 0.05;
    frame(ctx, time, vec![], run);
    time
}

/// `kit::card` as on the reviewed commit.
fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    })
}

/// `kit::clickable_card` as on the reviewed commit.
fn clickable_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    ui.scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| card(ui, add).inner)
}

/// Befund (1), Ursache: `Frame::show` meldet die Fläche der Karte erst nach ihrem Inhalt an
/// (`Prepared::end` → `allocate_rect`); `Response::interact` macht diese Fläche klickbar, und sie
/// liegt damit über den Knöpfen. So war `list_page` vor `b5a754b` gebaut.
#[test]
fn the_old_card_takes_the_click_of_its_button() {
    for old in [true, false] {
        let ctx = egui::Context::default();
        let (rect, clicked) = (Cell::new(Rect::NOTHING), Cell::new(false));
        let mut run = |ui: &mut egui::Ui| {
            let content = |ui: &mut egui::Ui| {
                let b = ui.button("Bearbeiten");
                rect.set(b.rect);
                clicked.set(clicked.get() || b.clicked());
            };
            if old {
                let response = card(ui, content);
                let _ = response.response.interact(Sense::click()).double_clicked();
            } else {
                let _ = clickable_card(ui, content).response.double_clicked();
            }
        };
        frame(&ctx, 0.0, vec![], &mut run);
        frame(&ctx, 0.1, vec![], &mut run);
        assert!(rect.get().is_positive());
        clicks(&ctx, 0.2, rect.get().center(), 1, &mut run);
        // Old pattern: the card takes the click. New pattern (positive control): the button.
        assert_eq!(clicked.get(), !old, "old pattern: {old}");
    }
}

/// FR1-M2: Labels sind in egui standardmäßig auswählbar (`Interaction::selectable_labels`) und
/// nehmen dann Klicks und Ziehen an. Sie liegen über dem Hintergrund der neuen Karte: Ein
/// Doppelklick auf den Namen der Verbindung erreicht die Karte nicht (er markiert ein Wort), nur
/// ein Doppelklick auf eine freie Stelle verbindet. Mit der alten Karte lag die Fläche über allem.
/// Der Test hält den Mangel fest (er besteht, solange es ihn gibt).
#[test]
fn a_double_click_on_the_name_does_not_reach_the_card() {
    for (on_text, expected) in [(true, false), (false, true)] {
        let ctx = egui::Context::default();
        let (label_rect, card_rect) = (Cell::new(Rect::NOTHING), Cell::new(Rect::NOTHING));
        let double = Cell::new(false);
        let mut run = |ui: &mut egui::Ui| {
            let card = clickable_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        label_rect.set(ui.label("Arbeitsplatz").rect);
                        ui.label("user@pc.example.internal");
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let _ = ui.button("Verbinden");
                    });
                });
            });
            card_rect.set(card.response.rect);
            double.set(double.get() || card.response.double_clicked());
        };
        frame(&ctx, 0.0, vec![], &mut run);
        frame(&ctx, 0.1, vec![], &mut run);
        assert!(label_rect.get().is_positive());
        let pos = if on_text { label_rect.get().center() } else { card_rect.get().center() };
        clicks(&ctx, 0.2, pos, 2, &mut run);
        assert_eq!(double.get(), expected, "double click on the text: {on_text}");
    }
}

/// Die Behebung gilt auch für das Menü der Karte (`menu_button`, Eintrag „Bearbeiten“), nicht nur
/// für einfache Knöpfe.
#[test]
fn menu_and_buttons_on_the_new_card_work() {
    let ctx = egui::Context::default();
    let menu_rect = Cell::new(Rect::NOTHING);
    let item_rect = Cell::new(Rect::NOTHING);
    let edit = Cell::new(false);
    let mut run = |ui: &mut egui::Ui| {
        clickable_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Arbeitsplatz");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let menu = ui.menu_button("…", |ui| {
                        let item = ui.button("Bearbeiten");
                        item_rect.set(item.rect);
                        edit.set(edit.get() || item.clicked());
                    });
                    menu_rect.set(menu.response.rect);
                });
            });
        });
    };
    frame(&ctx, 0.0, vec![], &mut run);
    frame(&ctx, 0.1, vec![], &mut run);
    let time = clicks(&ctx, 0.2, menu_rect.get().center(), 1, &mut run);
    assert!(item_rect.get().is_positive(), "the menu opened");
    clicks(&ctx, time + 1.0, item_rect.get().center(), 1, &mut run);
    assert!(edit.get(), "the menu entry got its click");
}

/// FR1-M1: Wie in `list_page` stehen „Verbinden“ und „Trennen“ an derselben Stelle (rechtsbündig
/// neben „Bearbeiten“). Ein Doppelklick auf den rechten Teil von „Verbinden“ verbindet mit dem
/// ersten Klick und trennt mit dem zweiten. Der Test hält den Mangel fest (er besteht, solange
/// es ihn gibt).
#[test]
fn a_double_click_on_connect_lands_on_disconnect() {
    let ctx = egui::Context::default();
    let connect_rect = Cell::new(Rect::NOTHING);
    let (running, connects, disconnects) = (Cell::new(false), Cell::new(0), Cell::new(0));
    let mut run = |ui: &mut egui::Ui| {
        clickable_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label("Arbeitsplatz");
                    ui.label("user@pc.example.internal");
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button("…", |ui| {
                        let _ = ui.button("Bearbeiten");
                    });
                    let _ = ui.button("Bearbeiten");
                    if running.get() {
                        if ui.button("Trennen").clicked() {
                            disconnects.set(disconnects.get() + 1);
                            running.set(false);
                        }
                    } else {
                        let b = ui.button("Verbinden");
                        connect_rect.set(b.rect);
                        if b.clicked() {
                            connects.set(connects.get() + 1);
                            running.set(true);
                        }
                    }
                });
            });
        });
    };
    frame(&ctx, 0.0, vec![], &mut run);
    frame(&ctx, 0.1, vec![], &mut run);
    let r = connect_rect.get();
    assert!(r.is_positive());
    let pos = Pos2::new(r.right() - 4.0, r.center().y);
    clicks(&ctx, 0.2, pos, 2, &mut run);
    assert_eq!((connects.get(), disconnects.get()), (1, 1), "the second click disconnects");
}

// ---------------------------------------------------------------------------------------------
// Sitzung: Prüfung der Erreichbarkeit.
// ---------------------------------------------------------------------------------------------

/// A stand-in for FreeRDP that writes `out` and then sleeps for `sleep` seconds.
fn fake_freerdp(dir: &Path, sleep: u32) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let script = dir.join("fake-freerdp");
    let out = dir.join("out");
    std::fs::write(
        &script,
        format!("#!/bin/sh\necho started >> '{}'\ncat > /dev/null\nsleep {sleep}\n", out.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

fn starts(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("out")).map(|s| s.lines().count()).unwrap_or(0)
}

/// A port on 127.0.0.1 that takes no new connection: a listener that never accepts, its queue
/// filled; further connection attempts hang until their timeout (Linux drops the SYN).
fn silent_port() -> (TcpListener, Vec<TcpStream>, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    let mut held = Vec::new();
    for _ in 0..400 {
        match TcpStream::connect_timeout(&addr, Duration::from_millis(50)) {
            Ok(s) => held.push(s),
            Err(_) => break,
        }
    }
    (listener, held, addr.port())
}

fn wait_end(session: &Session, limit: Duration) -> Ending {
    let started = Instant::now();
    loop {
        if let Phase::Ended(e) = &session.control().state().phase {
            return e.clone();
        }
        assert!(started.elapsed() < limit, "the session did not end in {limit:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn payload() -> Payload {
    Box::new(|| Ok(Zeroizing::new("/v:pc\n".to_owned())))
}

/// *Trennen* während *Prüft, ob der Rechner antwortet* beendet die Sitzung sofort als vom
/// Benutzer getrennt, ohne auf das Ende der Prüfung zu warten; FreeRDP startet nicht.
#[test]
fn a_disconnect_during_the_check_ends_at_once_without_freerdp() {
    let dir = std::env::temp_dir().join(format!("fenestra-review-fr1-cancel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let program = fake_freerdp(&dir, 0);
    let (_listener, _held, port) = silent_port();
    let notify: Notify = Arc::new(|_| {});
    let launch = Launch {
        program,
        payload: payload(),
        reach: Some(("127.0.0.1".into(), port)),
        title: fenestra::platform::SESSION_TITLE.to_owned(),
    };
    let session = Session::start(1, "x".into(), ToolbarMode::Off, launch, notify).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(session.control().state().phase, Phase::Checking, "the check still runs");
    let asked = Instant::now();
    session.control().disconnect();
    let ending = wait_end(&session, Duration::from_secs(2));
    assert!(asked.elapsed() < Duration::from_secs(1), "ended at once, not after the check");
    assert_eq!(ending, Ending { code: None, by_user: true, error: None });
    assert_eq!(starts(&dir), 0, "FreeRDP must not start");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Die Meldung bei Zeitüberschreitung nennt den Rechner und die Wartezeit.
#[test]
fn a_computer_that_does_not_answer_times_out() {
    let (_listener, _held, port) = silent_port();
    let started = Instant::now();
    let error = session::reachable("127.0.0.1", port, Duration::from_secs(1)).unwrap_err();
    assert!(started.elapsed() >= Duration::from_millis(900));
    assert!(error.starts_with(&format!("127.0.0.1:{port} antwortet nicht")), "{error}");
}

/// FR1-N1: *Neu verbinden* startet FreeRDP ohne neue Prüfung, auch wenn der Rechner inzwischen
/// nicht mehr antwortet (hier: der Port lehnt ab).
#[test]
fn a_reconnect_skips_the_check() {
    let dir = std::env::temp_dir().join(format!("fenestra-review-fr1-reconnect-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let program = fake_freerdp(&dir, 30);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let events = Arc::new(Mutex::new(Vec::new()));
    let seen = events.clone();
    let notify: Notify = Arc::new(move |e| seen.lock().unwrap().push(e));
    let launch = Launch {
        program,
        payload: payload(),
        reach: Some(("127.0.0.1".into(), port)),
        title: fenestra::platform::SESSION_TITLE.to_owned(),
    };
    let session = Session::start(2, "x".into(), ToolbarMode::Off, launch, notify).unwrap();
    let started = Instant::now();
    while session.control().state().starts < 1 {
        assert!(started.elapsed() < Duration::from_secs(10), "no first start");
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(listener);
    assert!(session::reachable("127.0.0.1", port, Duration::from_secs(1)).is_err());
    session.control().reconnect();
    while session.control().state().starts < 2 {
        assert!(started.elapsed() < Duration::from_secs(15), "no second start");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(session.control().state().phase, Phase::Starting, "started again without a check");
    session.control().disconnect();
    let _ = wait_end(&session, Duration::from_secs(10));
    std::fs::remove_dir_all(&dir).unwrap();
}
