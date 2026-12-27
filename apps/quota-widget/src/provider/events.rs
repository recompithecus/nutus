//! What the compositor says.

use wayland_client::backend::ObjectId;
use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface,
    wl_touch,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};
use wayland_protocols::xdg::activation::v1::client::{
    xdg_activation_token_v1::{self, XdgActivationTokenV1},
    xdg_activation_v1::XdgActivationV1,
};

use super::protocol::denial_widget_source_v1::{self, RejectReason};
use super::protocol::denial_widget_v1::{self, State};
use super::protocol::{DenialWidgetManagerV1, DenialWidgetSourceV1, DenialWidgetV1};
use super::tile::Tile;
use super::{End, Provider, previews};
use crate::settings;

/// The left button, from Linux's input codes, and the id its press has among
/// the touches, whose own ids are never negative.
const LEFT_BUTTON: u32 = 0x110;
const POINTER: i32 = -1;

delegate_noop!(Provider: DenialWidgetManagerV1);
delegate_noop!(Provider: wl_compositor::WlCompositor);
delegate_noop!(Provider: wl_shm_pool::WlShmPool);
delegate_noop!(Provider: WpViewporter);
delegate_noop!(Provider: WpViewport);
delegate_noop!(Provider: WpFractionalScaleManagerV1);
delegate_noop!(Provider: XdgActivationV1);
delegate_noop!(Provider: ignore wl_shm::WlShm);
delegate_noop!(Provider: ignore wl_surface::WlSurface);

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Provider {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<DenialWidgetSourceV1, ()> for Provider {
    fn event(
        provider: &mut Self,
        source: &DenialWidgetSourceV1,
        event: denial_widget_source_v1::Event,
        (): &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        use denial_widget_source_v1::Event;
        match event {
            Event::Rejected { reason } => {
                source.destroy();
                provider.end = Some(End::NotWanted(match reason {
                    WEnum::Value(RejectReason::ProviderExists) => "another one runs already",
                    _ => "provider.json names another program",
                }));
            }
            Event::Instance {
                id, instance_id, ..
            } => {
                // The same place again takes over from its old object.
                provider.tiles.retain(|tile| tile.instance != instance_id);
                let tile = Tile::new(instance_id, id, &provider.globals, queue);
                provider.tiles.push(tile);
            }
            Event::RequestPreview {
                serial,
                kind,
                width,
                height,
                scale_120,
            } => {
                let drawn = provider.options.cache.as_deref().map(|cache| {
                    previews::write(
                        cache,
                        &kind,
                        (width, height),
                        scale_120 as f32 / 120.0,
                        &mut provider.fonts,
                        &provider.style,
                    )
                });
                match drawn {
                    Some(Ok(())) => source.preview_ready(serial, kind),
                    other => {
                        if let Some(Err(error)) = other {
                            eprintln!("quota widget: preview of {kind}: {error}");
                        }
                        source.preview_failed(serial, kind);
                    }
                }
            }
            // Nothing is kept for a place, and the catalog never changes.
            Event::InstancesDone { .. } | Event::RefreshCatalog => {}
        }
    }

    wayland_client::event_created_child!(Provider, DenialWidgetSourceV1, [
        denial_widget_source_v1::EVT_INSTANCE_OPCODE => (DenialWidgetV1, ()),
    ]);
}

impl Dispatch<DenialWidgetV1, ()> for Provider {
    fn event(
        provider: &mut Self,
        widget: &DenialWidgetV1,
        event: denial_widget_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use denial_widget_v1::Event;
        let Some(index) = provider
            .tiles
            .iter()
            .position(|tile| tile.widget == *widget)
        else {
            return;
        };
        let tile = &mut provider.tiles[index];
        match event {
            Event::Configure {
                serial,
                width,
                height,
                ..
            } => {
                tile.configured(serial, width, height);
                provider.draw(index);
            }
            Event::State { state } => {
                tile.live = matches!(state, WEnum::Value(State::Live));
                // The countdowns went on while it was frozen.
                provider.draw(index);
                provider.plan();
            }
            Event::CancelTouch => {
                let surface = tile.surface().id();
                provider.taps.cancel(&surface);
            }
            Event::Removed => {
                let tile = provider.tiles.remove(index);
                provider.taps.cancel(&tile.surface().id());
                provider.plan();
            }
            // One layout fits every size, on its own ground, and there is
            // nothing to set up.
            Event::Sizes { .. } | Event::Appearance { .. } | Event::Reconfigure { .. } => {}
        }
    }
}

impl Dispatch<WpFractionalScaleV1, ObjectId> for Provider {
    fn event(
        provider: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        surface: &ObjectId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let wp_fractional_scale_v1::Event::PreferredScale { scale } = event else {
            return;
        };
        if let Some(index) = provider.tiles.iter().position(|tile| tile.is(surface)) {
            provider.tiles[index].scaled(scale);
            provider.draw(index);
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Provider {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, wl_buffer::Event::Release) {
            buffer.destroy();
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Provider {
    fn event(
        provider: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(has),
        } = event
        else {
            return;
        };
        if !has.contains(wl_seat::Capability::Touch) {
            provider.touch = None;
        } else if provider.touch.is_none() {
            provider.touch = Some(seat.get_touch(queue, ()));
        }
        if !has.contains(wl_seat::Capability::Pointer) {
            provider.mouse = None;
        } else if provider.mouse.is_none() {
            provider.mouse = Some(seat.get_pointer(queue, ()));
        }
    }
}

impl Dispatch<wl_touch::WlTouch, ()> for Provider {
    fn event(
        provider: &mut Self,
        _: &wl_touch::WlTouch,
        event: wl_touch::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_touch::Event::Down {
                serial,
                time,
                surface,
                id,
                x,
                y,
            } => provider.taps.press(id, surface.id(), (x, y), time, serial),
            wl_touch::Event::Motion { id, x, y, .. } => provider.taps.moved(id, (x, y)),
            wl_touch::Event::Up { time, id, .. } => {
                if let Some((surface, serial)) = provider.taps.release(id, time) {
                    provider.tapped(&surface, serial);
                }
            }
            wl_touch::Event::Cancel => provider.taps.cancel_all(),
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Provider {
    fn event(
        provider: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use wl_pointer::{ButtonState, Event};
        match event {
            Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => provider.pointer = Some((surface.id(), (surface_x, surface_y))),
            Event::Leave { .. } => provider.pointer = None,
            Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if let Some((_, at)) = &mut provider.pointer {
                    *at = (surface_x, surface_y);
                    provider.taps.moved(POINTER, *at);
                }
            }
            Event::Button {
                serial,
                time,
                button: LEFT_BUTTON,
                state: WEnum::Value(state),
            } => match (state, provider.pointer.clone()) {
                (ButtonState::Pressed, Some((surface, at))) => {
                    provider.taps.press(POINTER, surface, at, time, serial);
                }
                (ButtonState::Released, _) => {
                    if let Some((surface, serial)) = provider.taps.release(POINTER, time) {
                        provider.tapped(&surface, serial);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

impl Dispatch<XdgActivationTokenV1, ()> for Provider {
    fn event(
        provider: &mut Self,
        token: &XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token: name } = event {
            token.destroy();
            settings::open(&provider.options.settings, Some(name));
        }
    }
}
