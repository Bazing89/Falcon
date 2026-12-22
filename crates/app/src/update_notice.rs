use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

use falcon_engine::update_check::{self, Release};
use rune::{Align, Cursor, El, Side, Waker, el, row, spacer, text};
use rune_kit::glyphs;
use serde_json::{Value, json};

use crate::shell::State;
use crate::shell::feedback::Kind;
use crate::shell::chrome::{Weight, button, icon_button, surface};
use crate::theme::{motion, radius, size, space, step, text as ty};

const FILE: &str = "kelvin.json";
const RUNNING: &str = env!("CARGO_PKG_VERSION");
const CARD_W: f32 = 320.0;

#[derive(Default)]
pub struct Updates {
    pub found: Option<Release>,
    pub card: bool,
    asked: Option<(mpsc::Receiver<Release>, PathBuf)>,
}

fn read(dir: &Path) -> Value {
    crate::falcon_json::read(dir)
}

pub fn section(dir: &Path, name: &str) -> serde_json::Map<String, Value> {
    read(dir).get(name).and_then(Value::as_object).cloned().unwrap_or_default()
}

pub fn remember_in(dir: &Path, name: &str, key: &str, value: Value) {
    let section = name.to_owned();
    let key = key.to_owned();
    if let Err(error) = crate::falcon_json::update(dir, |settings| {
        let mut held = settings.get(&section).and_then(Value::as_object).cloned().unwrap_or_default();
        held.insert(key, value);
        settings[&section] = Value::Object(held);
    }) {
        eprintln!("falcon: the {name} setting could not be saved to {FILE}: {error}");
    }
}

fn remember(dir: &Path, key: &str, value: Value) {
    remember_in(dir, "update", key, value);
}

fn remembered(settings: &Value) -> Option<Release> {
    let release = settings.pointer("/update/release")?;
    let notes = release["notes"].as_array().map(|notes| notes.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
    Some(Release { version: release["version"].as_str()?.to_owned(), page: release["page"].as_str()?.to_owned(), notes })
}

pub fn answer(dir: &Path) -> Option<bool> {
    read(dir).pointer("/update/enabled").and_then(Value::as_bool)
}

pub fn allowed(dir: &Path) -> bool {
    answer(dir) != Some(false)
}

pub fn set_answer(dir: &Path, allowed: bool) {
    remember(dir, "enabled", json!(allowed));
}

pub fn start(updates: &mut Updates, waker: Waker) {
    if crate::dialogs::session_only() || falcon_engine::offline::network_is_forbidden() {
        return;
    }
    let Some(dir) = falcon_engine::project::user_settings_dir() else { return };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    check(updates, &dir, now, waker, update_check::latest_release);
}

fn check(updates: &mut Updates, dir: &Path, now: u64, waker: Waker, ask: impl FnOnce() -> Result<Release, String> + Send + 'static) {
    if !allowed(dir) {
        return;
    }
    let settings = read(dir);
    updates.found = remembered(&settings).filter(|release| update_check::is_newer(release, RUNNING));
    if !update_check::due(settings.pointer("/update/checked").and_then(Value::as_u64), now) {
        return;
    }
    remember(dir, "checked", json!(now));
    let (send, receive) = mpsc::channel();
    updates.asked = Some((receive, dir.to_path_buf()));
    let started = std::thread::Builder::new().name("falcon-update-check".into()).spawn(move || match ask() {
        Ok(release) => {
            if send.send(release).is_ok() {
                waker();
            }
        }
        Err(error) => eprintln!("falcon: the update check got no answer: {error}"),
    });
    if let Err(error) = started {
        eprintln!("falcon: the update check did not start: {error}");
    }
}

pub fn poll(updates: &mut Updates) -> bool {
    let Some((receive, dir)) = &updates.asked else { return false };
    let release = match receive.try_recv() {
        Ok(release) => release,
        Err(mpsc::TryRecvError::Empty) => return false,
        Err(mpsc::TryRecvError::Disconnected) => {
            updates.asked = None;
            return false;
        }
    };
    remember(dir, "release", json!({ "version": release.version, "page": release.page, "notes": release.notes }));
    updates.asked = None;
    updates.found = Some(release).filter(|release| update_check::is_newer(release, RUNNING));
    updates.found.is_some()
}

pub fn scene(updates: &mut Updates) {
    let version = "0.3.0".to_owned();
    updates.found = Some(Release { page: format!("https://github.com/hridaya423/kelvin/releases/tag/v{version}"), version, notes: vec!["What changed is listed on the release page.".to_owned(), "The installer downloads from the same page.".to_owned()] });
    updates.card = true;
}

fn remind_later(s: &mut State) {
    s.updates.card = false;
    s.updates.found = None;
}

fn install(s: &mut State) {
    s.updates.card = false;
    let Some(release) = &s.updates.found else { return };
    let page = release.page.clone();
    if !crate::remote_symbols::open_in_browser(&page) {
        s.say(Kind::Refusal { near: None }, "Update", format!("The release page could not be opened: {page}"));
    }
}

pub fn card(s: &State) -> Option<El> {
    let release = s.updates.found.as_ref()?;
    if !s.updates.card {
        return None;
    }
    let c = &s.theme.c;
    let k = &s.theme.kit;
    let close = icon_button(c, "update-close".to_owned(), &glyphs::CLOSE, space::ICON_BUTTON, false)
        .label("Close")
        .help("Remind me later")
        .on_press(|s: &mut State| remind_later(s));
    let notes: Vec<El> = if release.notes.is_empty() {
        vec![text("The release page lists what changed in this version.").font(ty::LABEL).color(c.ink).wrap()]
    } else {
        release.notes.iter().map(|line| text(line.clone()).font(ty::LABEL).color(c.ink).wrap()).collect()
    };
    Some(
        surface(c)
            .key("update-card")
            .w(CARD_W)
            .px(step::S3)
            .py(step::S3)
            .gap(step::S2)
            .role("dialog")
            .label(format!("Falcon {} is available", release.version))
            .transition(motion::rise(motion::MODERATE, motion::MODERATE_EXIT, size::DOT))
            .child(row().gap(step::S2).items_center().child(text(format!("Falcon {} is available", release.version)).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(close))
            .children(notes)
            .child(text(format!("This copy is version {RUNNING}. Falcon does not install updates itself.")).font(ty::LABEL).color(c.ink))
            .child(
                row()
                    .gap(step::S2)
                    .pt(step::S1)
                    .child(button(k, "update-later", "Remind me later", Weight::Secondary).on_press(remind_later))
                    .child(button(k, "update-install", "Open release page", Weight::Primary).on_press(install)),
            )
            .anchored_fit("status-update", Side::Top, Align::End, step::S1H)
            .modal_tx(true, |s: &mut State, _tx| s.updates.card = false),
    )
}

pub fn notice(s: &State) -> Option<El> {
    let release = s.updates.found.as_ref()?;
    let c = &s.theme.c;
    let words = format!("Falcon {} is available", release.version);
    Some(
        row().key("status-update")
            .px(step::S1H)
            .h(space::STATUS_H - 4.0)
            .gap(step::S1H)
            .items_center()
            .radius(radius::ROW)
            .hover(c.hover).press(c.pressed)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(words.clone())
            .help("About this update")
            .on_press(|s: &mut State| s.updates.card = !s.updates.card)
            .child(el().size(6.0, 6.0).radius(radius::FULL).fill(c.accent))
            .child(text(words).font(ty::LABEL).color(c.ink)),
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use super::*;

    fn release(version: &str) -> Release {
        Release { version: version.to_owned(), page: format!("https://github.com/hridaya423/kelvin/releases/tag/v{version}"), notes: Vec::new() }
    }

    fn settle(updates: &mut Updates) {
        let started = Instant::now();
        while updates.asked.is_some() {
            poll(updates);
            assert!(started.elapsed() < Duration::from_secs(10), "the check did not end");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_settings_file_edited_into_another_shape_does_not_stop_the_start() {
        let dir = crate::test_ref::scratch("update-shape");
        std::fs::create_dir_all(&dir).unwrap();
        for text in ["[]", "{ not json"] {
            std::fs::write(dir.join(FILE), text).unwrap();
            remember(&dir, "checked", json!(7));
            assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), text, "a file that is not a JSON object is left as it is: {text}");
            assert_eq!(read(&dir).pointer("/update/checked"), None, "reading still answers with defaults: {text}");
            assert!(crate::preferences::appearance::save(&dir, crate::theme::Appearance::Cold).is_err(), "{text}");
            assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), text, "{text}");
        }
        let text = r#"{"update":5}"#;
        std::fs::write(dir.join(FILE), text).unwrap();
        remember(&dir, "checked", json!(7));
        assert_eq!(read(&dir).pointer("/update/checked"), Some(&json!(7)), "{text}");
        crate::preferences::appearance::save(&dir, crate::theme::Appearance::Cold).unwrap();
        assert_eq!(crate::preferences::appearance::load(&dir), crate::theme::Appearance::Cold, "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fresh_settings_folder_checks_and_only_an_explicit_no_stops_it() {
        let dir = crate::test_ref::scratch("update-default");
        let asked = Arc::new(AtomicUsize::new(0));
        let waker: Waker = Arc::new(|| {});
        let mut at = 1_000_000;
        let mut requests = move |dir: &Path| {
            at += 100_000;
            let counted = asked.clone();
            let mut updates = Updates::default();
            check(&mut updates, dir, at, waker.clone(), move || {
                counted.fetch_add(1, Ordering::SeqCst);
                Ok(release("99.0.0"))
            });
            settle(&mut updates);
            asked.load(Ordering::SeqCst)
        };
        assert_eq!(answer(&dir), None);
        assert_eq!(requests(&dir), 1, "no answer means yes");
        set_answer(&dir, false);
        assert_eq!(requests(&dir), 1, "the switch is off");
        set_answer(&dir, true);
        assert_eq!(requests(&dir), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_newer_release_is_noticed_once_a_day_remembered_and_switched_off_by_the_preference() {
        let dir = crate::test_ref::scratch("update-notice");
        crate::preferences::appearance::save(&dir, crate::theme::Appearance::Cold).unwrap();
        set_answer(&dir, true);
        let asked = Arc::new(AtomicUsize::new(0));
        let ask = |version: &'static str| {
            let asked = asked.clone();
            move || {
                asked.fetch_add(1, Ordering::SeqCst);
                Ok(release(version))
            }
        };
        let waker: Waker = Arc::new(|| {});

        let mut first = Updates::default();
        check(&mut first, &dir, 1_000_000, waker.clone(), ask("99.0.0"));
        settle(&mut first);
        assert_eq!(first.found, Some(release("99.0.0")));

        let mut same_day = Updates::default();
        check(&mut same_day, &dir, 1_000_000 + 3_600, waker.clone(), ask("99.1.0"));
        settle(&mut same_day);
        assert_eq!((asked.load(Ordering::SeqCst), same_day.found), (1, Some(release("99.0.0"))), "no second request on the same day; the notice stays");

        let mut next_day = Updates::default();
        check(&mut next_day, &dir, 1_000_000 + 90_000, waker.clone(), ask(RUNNING));
        settle(&mut next_day);
        assert_eq!((asked.load(Ordering::SeqCst), next_day.found), (2, None), "the running version is the latest one: no notice");
        assert_eq!(crate::preferences::appearance::load(&dir), crate::theme::Appearance::Cold, "the other settings of kelvin.json stay");

        set_answer(&dir, false);
        let mut off = Updates::default();
        check(&mut off, &dir, 9_000_000, waker, ask("99.2.0"));
        settle(&mut off);
        assert_eq!((asked.load(Ordering::SeqCst), off.found), (2, None), "switched off: no request and no notice");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
