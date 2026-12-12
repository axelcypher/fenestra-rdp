//! Tests des unabhängigen Reviews „Knöpfe in der Liste und Status beim Verbinden“, Versuch 2.
//!
//! Nicht eingebunden. Zum Ausführen in ein Testverzeichnis kopieren, z. B.
//! `cp review-tests/fix-list-connect_attempt_2.rs tests/fix_list_connect_attempt_2.rs`, dann
//! `cargo test --test fix_list_connect_attempt_2` (nur unter Unix: die Sitzungstests nutzen ein
//! Shell-Skript als Stellvertreter für FreeRDP). Wer die Befunde behebt, übernimmt die Tests in
//! die regulären Suites.
//!
//! `ui::kit` ist privat; die Oberflächentests bauen deshalb `kit::clickable_card` und
//! `kit::single_click` im Stand von `527743f` und die Zeile der Liste (`ui::App::list_page`) mit
//! egui nach, headless über `egui::Context::run` mit simulierten Zeigerereignissen wie die Tests
//! in `src/ui/kit.rs`. Dieselben Fälle für Dreifachklick und langsamen Doppelklick hat der
//! Reviewer zusätzlich in einer Kopie des Repos direkt gegen `kit::single_click` geprüft.
//!
//! Auf dem geprüften Stand (`527743f`) bestehen alle 9 Tests. Sie belegen die Behebung von
//! FR1-M1 (`a_double_click_on_connect_connects_once`), FR1-M2
//! (`a_double_click_on_any_text_of_the_card_connects`, `the_menu_still_works_on_the_card`),
//! FR1-N1 (`a_reconnect_that_passes_the_check_starts_again`,
//! `a_disconnect_during_the_check_of_a_reconnect_ends_at_once`) und FR1-N2
//! (`reach_follows_port_and_own_server`, `an_own_title_must_match_exactly`). Zwei Tests halten
//! den Rest von FR2-N1 fest und bestehen, solange es ihn gibt:
//! `a_triple_click_on_connect_still_disconnects` und
//! `a_slow_double_click_on_connect_still_disconnects`; nach einer Behebung sind ihre Erwartungen
//! umzudrehen.
#![cfg(unix)]
// Helpers outside `#[test]` functions unwrap as well (clippy exempts only test functions).
#![allow(clippy::unwrap_used)]

use std::cell::Cell;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Sense, Vec2};
use fenestra::config::{Profile, ToolbarMode};
use fenestra::session::{Ending, Launch, Notify, Payload, Phase, Session};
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

/// Clicks `count` times at `pos`; each click is a press and, 0.05 s later, a release; clicks
/// start `gap` seconds apart. Returns the time after the last frame.
fn clicks(
    ctx: &egui::Context,
    mut time: f64,
    pos: Pos2,
    count: usize,
    gap: f64,
    run: &mut impl FnMut(&mut egui::Ui),
) -> f64 {
    time += 0.05;
    frame(ctx, time, vec![Event::PointerMoved(pos)], run);
    for i in 0..count {
        let start = time + 0.05 + gap * i as f64;
        frame(ctx, start, vec![press(pos, true)], run);
        frame(ctx, start + 0.05, vec![press(pos, false)], run);
    }
    time += 0.05 + gap * count as f64 + 0.1;
    frame(ctx, time, vec![], run);
    time
}

/// `kit::card` (ohne Farben) wie auf dem geprüften Stand.
fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    })
}

/// `kit::clickable_card` wie auf dem geprüften Stand (`src/ui/kit.rs:45-50`).
fn clickable_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    ui.scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| {
        ui.style_mut().interaction.selectable_labels = false;
        card(ui, add).inner
    })
}

/// `kit::single_click` wie auf dem geprüften Stand (`src/ui/kit.rs:55-57`).
fn single_click(response: &egui::Response) -> bool {
    response.clicked() && !response.double_clicked()
}

/// What happened in the replica of a row of the list.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Row {
    connects: usize,
    disconnects: usize,
    card_double: bool,
}

/// The rects of a row: name, `benutzer@rechner`, status, the connect button, the menu, the card.
#[derive(Debug, Clone, Copy)]
struct RowRects {
    name: Rect,
    describe: Rect,
    status: Rect,
    connect: Rect,
    menu: Rect,
    card: Rect,
}

/// A row of the list like `ui::App::list_page` (`src/ui/mod.rs:711-766`): name, description and
/// status on the left; menu, *Bearbeiten* and *Verbinden*/*Trennen* (with `single_click`) on the
/// right; a double click on the card connects while no session runs. `act(rects)` picks where
/// and how to click.
fn row(act: impl FnOnce(&egui::Context, RowRects, &mut dyn FnMut(&mut egui::Ui)) -> f64) -> (Row, f64) {
    let ctx = egui::Context::default();
    let running = Cell::new(false);
    let result = Cell::new(Row::default());
    let rects = Cell::new(RowRects {
        name: Rect::NOTHING,
        describe: Rect::NOTHING,
        status: Rect::NOTHING,
        connect: Rect::NOTHING,
        menu: Rect::NOTHING,
        card: Rect::NOTHING,
    });
    let mut run = |ui: &mut egui::Ui| {
        let (mut r, mut out) = (rects.get(), result.get());
        let mut connect = false;
        let mut disconnect = false;
        let card = clickable_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    r.name = ui.label("Arbeitsplatz").rect;
                    r.describe = ui.label("user@pc.example.internal").rect;
                    r.status = ui.label("Verbunden seit 0:01").rect;
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    r.menu = ui
                        .menu_button("…", |ui| {
                            let _ = ui.button("Bearbeiten");
                        })
                        .response
                        .rect;
                    let _ = ui.button("Bearbeiten");
                    if running.get() {
                        if single_click(&ui.button("Trennen")) {
                            disconnect = true;
                        }
                    } else {
                        let b = ui.button("Verbinden");
                        r.connect = b.rect;
                        if single_click(&b) {
                            connect = true;
                        }
                    }
                });
            });
        });
        r.card = card.response.rect;
        if card.response.double_clicked() {
            out.card_double = true;
            if !running.get() {
                connect = true;
            }
        }
        if connect {
            out.connects += 1;
            running.set(true);
        }
        if disconnect {
            out.disconnects += 1;
            running.set(false);
        }
        rects.set(r);
        result.set(out);
    };
    frame(&ctx, 0.0, vec![], &mut run);
    frame(&ctx, 0.1, vec![], &mut run);
    assert!(rects.get().connect.is_positive());
    let time = act(&ctx, rects.get(), &mut run);
    (result.get(), time)
}

/// Where a test clicks in a row.
type At = fn(RowRects) -> Pos2;

/// The right part of *Verbinden*, where the narrower *Trennen* lies after the first click.
fn right_of_connect(r: RowRects) -> Pos2 {
    Pos2::new(r.connect.right() - 4.0, r.connect.center().y)
}

/// FR1-M1 behoben: Ein Doppelklick auf „Verbinden“ (Mitte oder rechter Teil) verbindet einmal
/// und trennt nicht; der zweite Klick trifft „Trennen“ als Doppelklick und zählt nicht.
#[test]
fn a_double_click_on_connect_connects_once() {
    for at in [right_of_connect as At, |r: RowRects| r.connect.center()] {
        let (result, _) = row(|ctx, r, run| clicks(ctx, 0.2, at(r), 2, 0.1, &mut |ui| run(ui)));
        assert_eq!(result, Row { connects: 1, disconnects: 0, card_double: false });
    }
}

/// FR2-N1: `single_click` verwirft nur den Klick mit Zählung 2. Der dritte Klick eines
/// Dreifachklicks (Zählung 3) zählt wieder und trennt. Der Test hält den Mangel fest.
#[test]
fn a_triple_click_on_connect_still_disconnects() {
    let (result, _) = row(|ctx, r, run| clicks(ctx, 0.2, right_of_connect(r), 3, 0.1, &mut |ui| run(ui)));
    assert_eq!((result.connects, result.disconnects), (1, 1), "the third click disconnects");
}

/// FR2-N1: egui zählt zwei Klicks nur bis 0.3 s Abstand als Doppelklick
/// (`InputOptions::max_double_click_delay`), Windows standardmäßig bis 500 ms. Ein Doppelklick mit
/// 0.4 s Abstand gilt als zwei einfache Klicks: verbinden, dann trennen. Der Test hält den
/// Mangel fest.
#[test]
fn a_slow_double_click_on_connect_still_disconnects() {
    let (result, _) = row(|ctx, r, run| clicks(ctx, 0.2, right_of_connect(r), 2, 0.4, &mut |ui| run(ui)));
    assert_eq!((result.connects, result.disconnects), (1, 1), "two single clicks");
}

/// FR1-M2 behoben: Ein Doppelklick auf jeden Text der Karte (Name, `benutzer@rechner`, Status)
/// und auf freie Fläche erreicht die Karte und verbindet einmal.
#[test]
fn a_double_click_on_any_text_of_the_card_connects() {
    let targets: [(&str, At); 4] = [
        ("name", |r| r.name.center()),
        ("describe", |r| r.describe.center()),
        ("status", |r| r.status.center()),
        ("free", |r| Pos2::new((r.status.right() + r.connect.left()) / 2.0, r.card.bottom() - 4.0)),
    ];
    for (what, at) in targets {
        let (result, _) = row(|ctx, r, run| clicks(ctx, 0.2, at(r), 2, 0.1, &mut |ui| run(ui)));
        assert_eq!(result, Row { connects: 1, disconnects: 0, card_double: true }, "{what}");
    }
}

/// Die nicht auswählbaren Labels ändern am Menü der Karte nichts: Es öffnet sich, und sein
/// Eintrag bekommt den Klick.
#[test]
fn the_menu_still_works_on_the_card() {
    let ctx = egui::Context::default();
    let (menu_rect, item_rect, edit) = (Cell::new(Rect::NOTHING), Cell::new(Rect::NOTHING), Cell::new(false));
    let mut run = |ui: &mut egui::Ui| {
        clickable_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Arbeitsplatz");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let menu = ui.menu_button("…", |ui| {
                        let item = ui.button("Duplizieren");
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
    let time = clicks(&ctx, 0.2, menu_rect.get().center(), 1, 0.1, &mut run);
    assert!(item_rect.get().is_positive(), "the menu opened");
    clicks(&ctx, time + 1.0, item_rect.get().center(), 1, 0.1, &mut run);
    assert!(edit.get(), "the menu entry got its click");
}

// ---------------------------------------------------------------------------------------------
// Sitzung: Prüfung bei „Neu verbinden“.
// ---------------------------------------------------------------------------------------------

/// A stand-in for FreeRDP that notes its start in `out`, reads its input and sleeps.
fn fake_freerdp(dir: &Path, sleep: u32) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let script = dir.join("fake-freerdp");
    let out = dir.join("out");
    std::fs::write(
        &script,
        format!("#!/bin/sh\necho started >> '{}'\ncat > /dev/null\nexec sleep {sleep}\n", out.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

fn starts(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("out")).map(|s| s.lines().count()).unwrap_or(0)
}

/// Fills the accept queue of `listener` (which never accepts): further connection attempts hang
/// until their timeout (Linux drops the SYN).
fn silence(listener: &TcpListener) -> Vec<TcpStream> {
    let addr: SocketAddr = listener.local_addr().unwrap();
    let mut held = Vec::new();
    for _ in 0..5000 {
        match TcpStream::connect_timeout(&addr, Duration::from_millis(50)) {
            Ok(s) => held.push(s),
            Err(_) => break,
        }
    }
    held
}

fn wait_for(session: &Session, limit: Duration, what: &str, mut done: impl FnMut(&Phase, u32) -> bool) {
    let started = Instant::now();
    loop {
        {
            let s = session.control().state();
            if done(&s.phase, s.starts) {
                return;
            }
        }
        assert!(started.elapsed() < limit, "{what}: not within {limit:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn wait_end(session: &Session, limit: Duration) -> Ending {
    let mut ending = None;
    wait_for(session, limit, "end", |phase, _| match phase {
        Phase::Ended(e) => {
            ending = Some(e.clone());
            true
        }
        _ => false,
    });
    ending.unwrap()
}

fn start(id: u64, program: PathBuf, port: u16) -> Session {
    let payload: Payload = Box::new(|| Ok(Zeroizing::new("/v:pc\n".to_owned())));
    let notify: Notify = Arc::new(|_| {});
    let launch = Launch {
        program,
        payload,
        reach: Some(("127.0.0.1".into(), port)),
        title: fenestra::platform::SESSION_TITLE.to_owned(),
    };
    Session::start(id, "x".into(), ToolbarMode::Off, launch, notify).unwrap()
}

/// FR1-N1, Gegenprobe zum regulären Test: Antwortet der Rechner bei *Neu verbinden* noch, startet
/// FreeRDP ein zweites Mal.
#[test]
fn a_reconnect_that_passes_the_check_starts_again() {
    let dir = std::env::temp_dir().join(format!("fenestra-review-fr2-again-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let session = start(21, fake_freerdp(&dir, 30), listener.local_addr().unwrap().port());
    wait_for(&session, Duration::from_secs(10), "first start", |_, n| n >= 1);
    session.control().reconnect();
    wait_for(&session, Duration::from_secs(10), "second start", |_, n| n >= 2);
    assert_eq!(session.control().state().phase, Phase::Starting);
    session.control().disconnect();
    let ending = wait_end(&session, Duration::from_secs(10));
    assert!(ending.by_user, "{ending:?}");
    assert_eq!(starts(&dir), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// FR1-N1: *Trennen* während der erneuten Prüfung bei *Neu verbinden* endet sofort als getrennt;
/// FreeRDP startet kein zweites Mal.
#[test]
fn a_disconnect_during_the_check_of_a_reconnect_ends_at_once() {
    let dir = std::env::temp_dir().join(format!("fenestra-review-fr2-cancel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let session = start(22, fake_freerdp(&dir, 30), listener.local_addr().unwrap().port());
    wait_for(&session, Duration::from_secs(10), "first start", |_, n| n >= 1);
    let _held = silence(&listener);
    session.control().reconnect();
    wait_for(&session, Duration::from_secs(5), "check of the reconnect", |phase, _| *phase == Phase::Checking);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(session.control().state().phase, Phase::Checking, "the check still runs");
    let asked = Instant::now();
    session.control().disconnect();
    let ending = wait_end(&session, Duration::from_secs(3));
    assert!(asked.elapsed() < Duration::from_secs(1), "ended at once, not after the check");
    assert_eq!(ending, Ending { code: None, by_user: true, error: None });
    assert_eq!(starts(&dir), 1, "FreeRDP must not start again");
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------------------------
// Ziel und Titel aus den weiteren Argumenten.
// ---------------------------------------------------------------------------------------------

/// FR1-N2: `/port:` gilt auch neben einem eigenen Port des Profils (FreeRDP wertet `/port:` erst
/// nach allen anderen Argumenten aus, `cmdline.c`: `CommandLineFindArgumentA(largs, "port")` am
/// Ende), das letzte `/port:` gewinnt, ein eigenes `/v:` oder ein ungültiger Port lässt die
/// Prüfung aus.
#[test]
fn reach_follows_port_and_own_server() {
    let p = |port: Option<u16>, extra: &[&str]| Profile {
        host: " pc ".into(),
        port,
        extra_args: extra.iter().map(|s| (*s).to_owned()).collect(),
        ..Profile::default()
    };
    let reach = fenestra::args::reach;
    assert_eq!(reach(&p(Some(3390), &["/port:3391"])), Some(("pc".into(), 3391)));
    assert_eq!(reach(&p(None, &["/port:3391", "/port: 3392"])), Some(("pc".into(), 3392)));
    assert_eq!(reach(&p(None, &["/gfx:AVC444", "/port:3391"])), Some(("pc".into(), 3391)));
    for skipped in [&["/v:other"][..], &["/port:0"], &["/port:70000"], &["/port"], &["/port:3391", "/v:x"]] {
        assert_eq!(reach(&p(None, skipped)), None, "{skipped:?}");
    }
}

/// FR1-N2: Mit eigenem `/t:` zählt nur der genau gleiche Titel; ohne `/t:` jeder, der mit
/// `FreeRDP:` beginnt. Die Dialoge des SDL-Clients („Connecting to '…'“, „Certificate for …“,
/// „Credentials required for …“, „Retry connection to …“) zählen nie.
#[test]
fn an_own_title_must_match_exactly() {
    use fenestra::platform::{SESSION_TITLE, is_session_title};
    let dialogs = [
        "Connecting to 'C'",
        "Connecting to 'FreeRDP: pc'",
        "Certificate for pc",
        "Credentials required for pc",
        "Retry connection to pc",
        "",
    ];
    for dialog in dialogs {
        assert!(!is_session_title(dialog, SESSION_TITLE), "{dialog}");
        assert!(!is_session_title(dialog, "C"), "{dialog}");
    }
    assert!(is_session_title("FreeRDP: pc:3390", SESSION_TITLE));
    assert!(is_session_title("Büro (Arbeit)", "Büro (Arbeit)"));
    assert!(!is_session_title("Büro (Arbeit) ", "Büro (Arbeit)"));
    let profile = Profile { extra_args: vec!["/t:Büro".into()], ..Profile::default() };
    assert!(is_session_title("Büro", &fenestra::args::window_title(&profile)));
}
