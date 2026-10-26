use client::ClientId;
use niri_config::Config;
use smithay::reexports::wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_popup_surface_v2::ZwpInputPopupSurfaceV2;
use wayland_client::protocol::wl_surface::WlSurface;

use super::*;
use crate::niri::PointerVisibility;

/// Sets up a focused window, which input method popups get as their parent.
fn set_up(config: &str) -> (Fixture, ClientId) {
    let mut f = Fixture::with_config(Config::parse_mem(config).unwrap());
    f.add_output(1, (1920, 1080));
    let id = f.add_client();

    let window = f.client(id).create_window();
    let surface = window.surface.clone();
    window.commit();
    f.roundtrip(id);

    let window = f.client(id).window(&surface);
    window.attach_new_buffer();
    window.set_size(400, 400);
    window.ack_last_and_commit();
    f.double_roundtrip(id);

    (f, id)
}

fn set_up_enabled() -> (Fixture, ClientId) {
    set_up("cursor { hide-during-input-method-popup; }")
}

/// Creates an unmapped input method popup.
fn create_popup(f: &mut Fixture, id: ClientId) -> (WlSurface, ZwpInputPopupSurfaceV2) {
    let client = f.client(id);
    let seat = client.state.seats.keys().next().unwrap().clone();
    let manager = client.state.input_method_manager.as_ref().unwrap();
    let input_method = manager.get_input_method(&seat, &client.qh, ());
    let surface = client.state.create_surface();
    let popup = input_method.get_input_popup_surface(&surface, &client.qh, ());
    f.roundtrip(id);
    (surface, popup)
}

fn map(f: &mut Fixture, id: ClientId, surface: &WlSurface) {
    let client = f.client(id);
    let spbm = client.state.spbm.as_ref().unwrap();
    let buffer = spbm.create_u32_rgba_buffer(0, 0, 0, 0, &client.qh, ());
    surface.attach(Some(&buffer), 0, 0);
    surface.commit();
    f.roundtrip(id);
}

fn unmap(f: &mut Fixture, id: ClientId, surface: &WlSurface) {
    surface.attach(None, 0, 0);
    surface.commit();
    f.roundtrip(id);
}

fn visible(f: &mut Fixture) -> bool {
    f.niri().pointer_visibility.is_visible()
}

#[test]
fn hides_while_popup_is_shown() {
    let (mut f, id) = set_up_enabled();
    let (surface, _popup) = create_popup(&mut f, id);
    assert!(visible(&mut f));

    map(&mut f, id, &surface);
    assert!(!visible(&mut f));

    // Updating the shown popup, e.g. with new candidates, keeps the cursor hidden.
    map(&mut f, id, &surface);
    assert!(!visible(&mut f));

    unmap(&mut f, id, &surface);
    assert!(visible(&mut f));

    // Showing the popup again hides the cursor again.
    map(&mut f, id, &surface);
    assert!(!visible(&mut f));
}

#[test]
fn destroying_shown_popup_shows_cursor() {
    let (mut f, id) = set_up_enabled();
    let (surface, popup) = create_popup(&mut f, id);
    map(&mut f, id, &surface);
    assert!(!visible(&mut f));

    popup.destroy();
    f.roundtrip(id);
    assert!(visible(&mut f));
}

#[test]
fn destroying_shown_popup_surface_shows_cursor() {
    let (mut f, id) = set_up_enabled();
    let (surface, popup) = create_popup(&mut f, id);
    map(&mut f, id, &surface);
    assert!(!visible(&mut f));

    popup.destroy();
    surface.destroy();
    f.roundtrip(id);
    assert!(visible(&mut f));
}

#[test]
fn focus_leaving_shown_popup_parent_shows_cursor() {
    let (mut f, id) = set_up_enabled();
    let (surface, _popup) = create_popup(&mut f, id);
    map(&mut f, id, &surface);
    assert!(!visible(&mut f));

    // A new window takes the focus, which dismisses the popup.
    let window = f.client(id).create_window();
    let new = window.surface.clone();
    window.commit();
    f.roundtrip(id);
    let window = f.client(id).window(&new);
    window.attach_new_buffer();
    window.set_size(400, 400);
    window.ack_last_and_commit();
    f.double_roundtrip(id);

    assert!(visible(&mut f));
}

#[test]
fn cursor_shown_while_popup_is_shown_stays_visible() {
    let (mut f, id) = set_up_enabled();
    let (surface, _popup) = create_popup(&mut f, id);
    map(&mut f, id, &surface);
    assert!(!visible(&mut f));

    // As if the user moved the mouse, e.g. to click a candidate.
    f.niri().pointer_visibility = PointerVisibility::Visible;

    // Hovering a candidate redraws the popup, which must not hide the cursor again.
    map(&mut f, id, &surface);
    assert!(visible(&mut f));

    unmap(&mut f, id, &surface);
    assert!(visible(&mut f));
}

#[test]
fn cursor_hidden_by_something_else_stays_hidden() {
    let (mut f, id) = set_up_enabled();
    let (surface, _popup) = create_popup(&mut f, id);

    // As if hidden by hide-when-typing.
    f.niri().pointer_visibility = PointerVisibility::Hidden;

    map(&mut f, id, &surface);
    unmap(&mut f, id, &surface);
    assert!(!visible(&mut f));
}

#[test]
fn disabled_by_default() {
    let (mut f, id) = set_up("");
    let (surface, _popup) = create_popup(&mut f, id);
    map(&mut f, id, &surface);
    assert!(visible(&mut f));
}
