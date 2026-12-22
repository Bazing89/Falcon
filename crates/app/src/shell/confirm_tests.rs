use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rune::{Key, KeyEvent, Mods, Tx};

use super::*;

fn press(s: &mut State, key: Key) {
    on_key(s, &KeyEvent { key, mods: Mods::default() }, &mut Tx::default());
}

fn labels(s: &State) -> Vec<String> {
    s.confirm.open.as_ref().expect("a dialog is open").buttons.iter().map(|(_, label)| label.clone()).collect()
}

fn answered<T: Copy + 'static>() -> (Rc<Cell<Option<T>>>, impl Fn(T) + 'static) {
    let cell = Rc::new(Cell::new(None));
    (cell.clone(), move |value| cell.set(Some(value)))
}



#[test]
fn unsaved_changes_offer_save_discard_and_cancel_and_remember_apply_to_all() {
    let mut s = State::blank();
    let (got, set) = answered();
    unsaved_changes(&mut s, "Save the board?", true, move |_, reply, all| set((reply, all)));
    assert_eq!(labels(&s), ["Save", "Discard Changes", "Cancel"]);
    assert_eq!(s.confirm.open.as_ref().unwrap().default, Some(Reply::Yes));
    s.confirm.open.as_mut().unwrap().check.as_mut().unwrap().checked = true;
    answer(&mut s, Reply::No);
    assert_eq!(got.get(), Some((Reply::No, true)));
    unsaved_changes(&mut s, "Save the next one?", true, |_, _, _| {});
    assert!(s.confirm.open.as_ref().unwrap().check.as_ref().unwrap().checked, "the second dialog starts with the last choice");
    press(&mut s, Key::Escape);
    unsaved_changes(&mut s, "Save the next one?", false, |_, _, _| {});
    assert!(s.confirm.open.as_ref().unwrap().check.is_none(), "no checkbox without the request");
}

#[test]
fn handle_unsaved_changes_saves_discards_or_stops_and_keeps_the_last_response() {
    for (reply, save_result, proceeds) in [(Reply::Yes, true, true), (Reply::Yes, false, false), (Reply::No, false, true), (Reply::Cancel, true, false)] {
        let mut s = State::blank();
        let saved = Rc::new(Cell::new(false));
        let went = Rc::new(Cell::new(false));
        let (saved_in, went_in) = (saved.clone(), went.clone());
        handle_unsaved_changes(
            &mut s,
            "Save?",
            move |_| {
                saved_in.set(true);
                save_result
            },
            move |_| went_in.set(true),
        );
        answer(&mut s, reply);
        assert_eq!((saved.get(), went.get()), (reply == Reply::Yes, proceeds), "{reply:?} {save_result}");
        assert_eq!(s.confirm.last_unsaved_changes_response(), Some(reply));
    }
}


#[test]
fn close_leaves_the_editor_for_the_project_manager_and_asks_about_unsaved_changes_first() {
    use crate::shell::View;
    use crate::shell::keymap::Action;
    use crate::test_ref::pic_project as pic_path;
    let path = std::path::Path::new(pic_path());
    let open = || {
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.manager.shown = false;
        s
    };
    let mut s = open();
    s.run(Action::QuitEditor);
    assert!(s.manager.shown && !s.confirm.is_open(), "nothing changed: the editor closes at once");
    let change = |s: &mut State| s.engine_call(falcon_engine::core::Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [1_000_000, 2_000_000] }) });
    for (reply, closes, kept) in [(Reply::Cancel, false, true), (Reply::No, true, false)] {
        let mut s = open();
        change(&mut s);
        assert!(s.engine.as_ref().is_some_and(crate::shell::plot::unsaved));
        s.run(Action::QuitEditor);
        assert!(s.confirm.is_open() && !s.manager.shown, "the dialog asks first");
        answer(&mut s, reply);
        assert_eq!(s.manager.shown, closes, "{reply:?}");
        assert_eq!(s.engine.as_ref().is_some_and(crate::shell::plot::unsaved), kept, "{reply:?}: the changes are kept only when the editor stays open");
    }
    let mut s = open();
    s.set_view(View::Board3d);
    s.run(Action::QuitEditor);
    assert_eq!(s.ui.view, View::Board, "the 3D viewer closes back to the board");
}

fn rows() -> Vec<Vec<String>> {
    ["core 0.5", "prepreg 1080", "FR4 1.6", "Core 0.2"].iter().map(|name| vec![name.to_string(), "FR4".to_string()]).collect()
}

fn ask_rows(s: &mut State, preselect: &str, sort: bool) -> Rc<RefCell<Option<Option<usize>>>> {
    let got = Rc::new(RefCell::new(None));
    let sink = got.clone();
    ask_list(s, "Add Dielectric Layer", &["Layer", "Material"], rows(), preselect, sort, move |_, choice| *sink.borrow_mut() = Some(choice));
    got
}

fn visible(s: &State) -> Vec<usize> {
    s.confirm.open.as_ref().unwrap().list.as_ref().unwrap().visible()
}

#[test]
fn the_list_sorts_by_the_first_column_ignoring_case_and_filters_it_with_wildcards() {
    let mut s = State::blank();
    ask_rows(&mut s, "", true);
    assert_eq!(visible(&s), [3, 0, 2, 1], "Core 0.2 before core 0.5, then FR4 and prepreg");
    s.confirm.open.as_mut().unwrap().list.as_mut().unwrap().filter.text = "CORE".to_string();
    assert_eq!(visible(&s), [3, 0], "the filter ignores case and matches inside the name");
    s.confirm.open.as_mut().unwrap().list.as_mut().unwrap().filter.text = "p*8?".to_string();
    assert_eq!(visible(&s), [1], "the filter takes the wildcards * and ?");
    let mut s = State::blank();
    ask_rows(&mut s, "", false);
    assert_eq!(visible(&s), [0, 1, 2, 3], "an unsorted list keeps the order of the caller");
}

#[test]
fn a_second_confirmation_waits_for_the_first() {
    let mut s = State::blank();
    let (first_got, first_set) = answered::<Reply>();
    let (second_got, second_set) = answered::<Reply>();
    show(&mut s, Dialog::new("First", "Answer the first?", move |_, a| first_set(a.reply)));
    show(&mut s, Dialog::new("Second", "Answer the second?", move |_, a| second_set(a.reply)));
    assert_eq!(s.confirm.open.as_ref().unwrap().title, "First", "the second dialog waits behind the first");
    assert!(s.confirm.is_open());
    answer(&mut s, Reply::Ok);
    assert_eq!(first_got.get(), Some(Reply::Ok), "the first callback ran");
    assert_eq!(s.confirm.open.as_ref().unwrap().title, "Second", "the second dialog opens after the first answer");
    answer(&mut s, Reply::Cancel);
    assert_eq!(second_got.get(), Some(Reply::Cancel), "the second callback ran");
    assert!(!s.confirm.is_open());
}

#[test]
fn display_order_is_cancel_no_then_yes_or_ok() {
    use Reply::{Cancel, No, Ok, Yes};
    let cases: Vec<(&[Reply], &[Reply])> = vec![
        (&[Ok, Cancel], &[Cancel, Ok]),
        (&[Ok, Yes, Cancel], &[Cancel, Ok, Yes]),
        (&[Cancel, Yes], &[Cancel, Yes]),
        (&[Cancel, No], &[Cancel, No]),
        (&[Yes, No, Cancel], &[Cancel, No, Yes]),
        (&[No, Yes], &[No, Yes]),
        (&[Yes, No], &[No, Yes]),
        (&[Yes, No, Ok, Cancel], &[Cancel, No, Yes, Ok]),
        (&[Ok, No, Cancel], &[Cancel, No, Ok]),
        (&[Ok], &[Ok]),
    ];
    for (stored, expected) in cases {
        let buttons: Vec<(Reply, String)> = stored.iter().map(|reply| (*reply, "x".to_string())).collect();
        let replies: Vec<Reply> = display_order(&buttons, &[]).into_iter().map(|(reply, _)| reply).collect();
        assert_eq!(replies.as_slice(), expected, "stored {stored:?}");
    }
    let save_failed: Vec<(Reply, String)> = [Ok, Yes, Cancel].into_iter().map(|reply| (reply, "x".to_string())).collect();
    let replies: Vec<Reply> = display_order(&save_failed, &[Yes]).into_iter().map(|(reply, _)| reply).collect();
    assert_eq!(replies, [Cancel, Yes, Ok], "the destructive reply stands left of the safe one");
}

#[test]
fn a_destructive_default_has_no_enter_binding() {
    let mut s = State::blank();
    let (got, set) = answered::<Reply>();
    show(
        &mut s,
        Dialog::new("T", "M", move |_, a| set(a.reply))
            .buttons(&[(Reply::Ok, "Frobnicate"), (Reply::Cancel, "Stop")], Some(Reply::Ok))
            .destructive(Reply::Ok),
    );
    assert_eq!(s.confirm.open.as_ref().unwrap().enter_reply(), None, "the typed destructive default is not the Enter reply");
    press(&mut s, Key::Enter);
    assert!(s.confirm.is_open(), "Enter does not run the destructive default");
    assert_eq!(got.get(), None, "no answer was given");
    answer(&mut s, Reply::Cancel);
    assert_eq!(got.get(), Some(Reply::Cancel));

    let mut s = State::blank();
    let (got, set) = answered::<Reply>();
    show(
        &mut s,
        Dialog::new("T", "M", move |_, a| set(a.reply))
            .buttons(&[(Reply::Ok, "Frobnicate"), (Reply::Cancel, "Stop")], Some(Reply::Ok)),
    );
    press(&mut s, Key::Enter);
    assert_eq!(got.get(), Some(Reply::Ok), "a safe default still answers on Enter");
    assert!(!s.confirm.is_open());

    let mut s = State::blank();
    let (got, set) = answered::<Reply>();
    show(
        &mut s,
        Dialog::new("T", "M", move |_, a| set(a.reply))
            .buttons(&[(Reply::Yes, "Save"), (Reply::No, "Discard Changes"), (Reply::Cancel, "Cancel")], Some(Reply::Yes))
            .destructive(Reply::No),
    );
    press(&mut s, Key::Enter);
    assert_eq!(got.get(), Some(Reply::Yes), "a destructive reply that is not the default keeps the safe default on Enter");
}






