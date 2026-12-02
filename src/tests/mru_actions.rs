use client::ClientId;
use insta::assert_snapshot;
use niri_config::{Action, Config, MruDirection};
use wayland_client::protocol::wl_surface::WlSurface;

use super::*;
use crate::utils::with_toplevel_role;
use smithay::backend::input::InputTime;

fn set_up() -> (Fixture, ClientId) {
    let mut f = Fixture::with_config(Config::default());
    f.add_output(1, (1920, 1080));
    let id = f.add_client();
    (f, id)
}

fn map_window(f: &mut Fixture, id: ClientId, title: &str, app_id: Option<&str>) -> WlSurface {
    let window = f.client(id).create_window();
    let surface = window.surface.clone();
    window.set_title(title);
    if let Some(app_id) = app_id {
        window.set_app_id(app_id);
    }
    window.commit();
    f.roundtrip(id);

    let window = f.client(id).window(&surface);
    window.attach_new_buffer();
    window.set_size(100, 100);
    window.ack_last_and_commit();
    f.double_roundtrip(id);

    surface
}

fn window_id(f: &mut Fixture, title: &str) -> u64 {
    let mut windows = f.niri().layout.windows();
    let (_, mapped) = windows
        .find(|(_, mapped)| {
            with_toplevel_role(mapped.toplevel(), |role| {
                role.title.as_deref() == Some(title)
            })
        })
        .unwrap();
    mapped.id().get()
}

fn action(f: &mut Fixture, id: ClientId, action: Action) {
    f.niri_state().do_action(action, false, InputTime::now());
    f.double_roundtrip(id);
}

fn closed(f: &mut Fixture, id: ClientId, surfaces: &[(&str, &WlSurface)]) -> String {
    let closed: Vec<_> = surfaces
        .iter()
        .filter(|(_, surface)| f.client(id).window(surface).close_requested)
        .map(|(title, _)| *title)
        .collect();
    format!("closed: {closed:?}")
}

#[test]
fn opened_bind_acts_on_selected_window() {
    let (mut f, id) = set_up();
    let a = map_window(&mut f, id, "a", Some("x"));
    let b = map_window(&mut f, id, "b", Some("y"));

    // b is focused, so opening the switcher selects a.
    action(
        &mut f,
        id,
        Action::MruAdvance {
            direction: MruDirection::Forward,
            scope: None,
            filter: None,
        },
    );
    action(
        &mut f,
        id,
        Action::MruOnCurrentWindow(Box::new(Action::CloseWindow)),
    );
    assert_snapshot!(closed(&mut f, id, &[("a", &a), ("b", &b)]), @r#"closed: ["a"]"#);
}

#[test]
fn opened_bind_without_open_switcher_does_nothing() {
    let (mut f, id) = set_up();
    let a = map_window(&mut f, id, "a", Some("x"));

    action(
        &mut f,
        id,
        Action::MruOnCurrentWindow(Box::new(Action::CloseWindow)),
    );
    assert_snapshot!(closed(&mut f, id, &[("a", &a)]), @"closed: []");
}

#[test]
fn close_app_closes_windows_with_same_app_id() {
    let (mut f, id) = set_up();
    let a = map_window(&mut f, id, "a", Some("x"));
    let b = map_window(&mut f, id, "b", Some("y"));
    let c = map_window(&mut f, id, "c", Some("x"));

    let window = window_id(&mut f, "a");
    action(&mut f, id, Action::CloseAppById(window));
    assert_snapshot!(
        closed(&mut f, id, &[("a", &a), ("b", &b), ("c", &c)]),
        @r#"closed: ["a", "c"]"#
    );
}

#[test]
fn close_app_without_app_id_closes_only_that_window() {
    let (mut f, id) = set_up();
    let a = map_window(&mut f, id, "a", None);
    let b = map_window(&mut f, id, "b", None);

    // Without a window id, acts on the focused window.
    action(&mut f, id, Action::CloseApp);
    assert_snapshot!(closed(&mut f, id, &[("a", &a), ("b", &b)]), @r#"closed: ["b"]"#);
}

#[test]
fn kill_app_refuses_to_kill_niri() {
    let (mut f, id) = set_up();
    // Test clients run inside the niri process.
    let a = map_window(&mut f, id, "a", Some("x"));

    action(&mut f, id, Action::KillApp);
    assert_snapshot!(closed(&mut f, id, &[("a", &a)]), @"closed: []");
}
