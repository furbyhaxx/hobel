use super::*;
use crate::platform::android::machine::dispatch_back_escape;
use crate::{BackEdge, Cx, El, Env, Key, KeyEvent, Runtime, Tx, col, el};

#[test]
fn cancelling_a_drag_updates_live_progress_springs_back_and_does_not_dispatch_escape() {
    let mut state = State::default();
    assert!(step(
        &mut state,
        Event::Start {
            progress: 0.0,
            edge: BackEdge::Left
        }
    )
    .into_iter()
    .eq([Effect::UpdateGesture {
        progress: 0.0,
        edge: BackEdge::Left
    }]));
    assert!(step(
        &mut state,
        Event::Progress {
            progress: 0.6,
            edge: BackEdge::Left
        }
    )
    .into_iter()
    .eq([Effect::UpdateGesture {
        progress: 0.6,
        edge: BackEdge::Left
    }]));
    assert_eq!(
        state,
        State::Tracking {
            progress: 0.6,
            edge: BackEdge::Left
        }
    );
    assert!(step(&mut state, Event::Cancel)
        .into_iter()
        .eq([Effect::EndGesture { committed: false }]));
    assert!(step(
        &mut state,
        Event::Progress {
            progress: 0.9,
            edge: BackEdge::Left
        }
    )
    .is_empty());
    assert!(step(&mut state, Event::Cancel).is_empty());
    assert_eq!(state, State::Idle);
}

#[test]
fn a_swipe_or_discrete_back_dispatches_only_on_commit() {
    let mut state = State::default();
    assert!(step(
        &mut state,
        Event::Start {
            progress: 0.05,
            edge: BackEdge::Right
        }
    )
    .into_iter()
    .eq([Effect::UpdateGesture {
        progress: 0.05,
        edge: BackEdge::Right
    }]));
    assert!(step(
        &mut state,
        Event::Progress {
            progress: 1.1,
            edge: BackEdge::Right
        }
    )
    .into_iter()
    .eq([Effect::UpdateGesture {
        progress: 1.0,
        edge: BackEdge::Right
    }]));
    assert!(step(
        &mut state,
        Event::Progress {
            progress: f32::NAN,
            edge: BackEdge::Right
        }
    )
    .is_empty());
    assert_eq!(
        state,
        State::Tracking {
            progress: 1.0,
            edge: BackEdge::Right
        }
    );
    assert!(step(&mut state, Event::Commit)
        .into_iter()
        .eq([Effect::EndGesture { committed: true }, Effect::DispatchBack]));
    assert_eq!(state, State::Idle);
    // Second commit (discrete button/keyboard Back with no Start) emits DispatchBack only.
    assert!(step(&mut state, Event::Commit)
        .into_iter()
        .eq([Effect::DispatchBack]));
    assert_eq!(state, State::Idle);
}

#[test]
fn back_stays_the_apps_where_escape_belongs_to_a_terminal() {
    struct Terminal {
        panel: bool,
        sent: Vec<Key>,
    }
    fn view(s: &Terminal, _: &mut Cx<Terminal>) -> El {
        let panel = s.panel.then(|| {
            el().key("panel")
                .size(300.0, 200.0)
                .on_escape(|s: &mut Terminal, _| s.panel = false)
        });
        col().size(360.0, 800.0).children(panel)
    }
    fn capture(s: &mut Terminal, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if tx.key_from_back() {
            return false;
        }
        s.sent.push(ev.key.clone());
        true
    }
    let mut rt = Runtime::new(
        Terminal { panel: true, sent: Vec::new() },
        view,
        (360.0, 800.0),
        Env::new(true, 3.0),
    );
    rt.hooks.on_key_capture = Some(capture);
    rt.frame(0.0);
    let escape = |rt: &mut Runtime<Terminal>| {
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(1.0 / 60.0);
    };

    escape(&mut rt);
    assert_eq!(rt.state.sent, [Key::Escape]);
    assert!(rt.state.panel, "a keyboard's Escape goes to the terminal, not the panel");

    assert!(dispatch_back_escape(&mut rt), "the panel takes Back");
    assert!(!rt.state.panel);
    assert!(!dispatch_back_escape(&mut rt), "with nothing left to close, Back leaves the app");
    assert_eq!(rt.state.sent, [Key::Escape], "the terminal never hears Back");

    escape(&mut rt);
    assert_eq!(rt.state.sent, [Key::Escape, Key::Escape], "the next Escape is a key again");
}
