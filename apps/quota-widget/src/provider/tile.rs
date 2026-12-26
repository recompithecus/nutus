//! One placed tile: its surface, what the compositor asked of it and what it
//! shows.

use wayland_client::backend::ObjectId;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Proxy, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;

use super::protocol::denial_widget_v1::{DenialWidgetV1, Status, StatusFlag};
use super::{Globals, Provider, picture};
use crate::board::Face;
use crate::canvas::Fonts;
use crate::lanes;
use crate::style::Style;

/// The fractional scale protocol counts in 120ths.
const SCALE_UNIT: f32 = 120.0;

pub struct Tile {
    /// The shell's name for the place, the same after a restart.
    pub instance: String,
    pub widget: DenialWidgetV1,
    surface: WlSurface,
    viewport: WpViewport,
    fractional: Option<WpFractionalScaleV1>,
    pub live: bool,
    scale_120: u32,
    /// The size asked for last; `None` before the first configure.
    size: Option<(u32, u32)>,
    /// The configure to acknowledge with the next picture.
    configure: Option<u32>,
    shown: Option<(Face, lanes::Tile)>,
}

impl Tile {
    pub fn new(
        instance: String,
        widget: DenialWidgetV1,
        globals: &Globals,
        queue: &QueueHandle<Provider>,
    ) -> Self {
        let surface = globals.compositor.create_surface(queue, ());
        let viewport = globals.viewporter.get_viewport(&surface, queue, ());
        let fractional = globals
            .scales
            .as_ref()
            .map(|scales| scales.get_fractional_scale(&surface, queue, surface.id()));
        let tile = Self {
            instance,
            widget,
            surface,
            viewport,
            fractional,
            live: false,
            scale_120: SCALE_UNIT as u32,
            size: None,
            configure: None,
            shown: None,
        };
        tile.report(Status::Loading);
        tile.widget.attach_surface(&tile.surface);
        tile
    }

    /// The figures are counted down to a reset, so the shell must not keep a
    /// picture of them for a later start.
    fn report(&self, status: Status) {
        self.widget
            .set_status(status, u32::from(StatusFlag::TimeSensitive));
    }

    pub fn is(&self, surface: &ObjectId) -> bool {
        self.surface.id() == *surface
    }

    pub fn surface(&self) -> &WlSurface {
        &self.surface
    }

    pub fn configured(&mut self, serial: u32, width: u32, height: u32) {
        self.configure = Some(serial);
        self.size = Some((width, height));
    }

    pub fn scaled(&mut self, scale_120: u32) {
        self.scale_120 = scale_120.max(1);
    }

    pub fn forget_shown(&mut self) {
        self.shown = None;
    }

    pub fn show(
        &mut self,
        face: Face,
        fonts: &mut Fonts,
        style: &Style,
        globals: &Globals,
        queue: &QueueHandle<Provider>,
    ) {
        let Some((width, height)) = self.size.filter(|(w, h)| *w > 0 && *h > 0) else {
            return;
        };
        let size = lanes::Tile {
            width,
            height,
            scale: self.scale_120 as f32 / SCALE_UNIT,
        };
        let next = (face, size);
        let same = self.shown.as_ref() == Some(&next);
        if same && self.configure.is_none() {
            return;
        }
        if !same {
            let buffer = lanes::draw(fonts, style, &next.0, size)
                .ok_or_else(|| std::io::Error::other("the tile is too large"))
                .and_then(|pixels| picture::buffer(&pixels, &globals.shm, queue));
            let buffer = match buffer {
                Ok(buffer) => buffer,
                Err(error) => {
                    eprintln!("quota widget: no picture: {error}");
                    return;
                }
            };
            self.surface.attach(Some(&buffer), 0, 0);
            self.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
            self.viewport.set_destination(width as i32, height as i32);
        }
        if let Some(serial) = self.configure.take() {
            self.widget.ack_configure(serial);
        }
        self.surface.commit();
        if self.shown.is_none() {
            self.report(Status::Ready);
        }
        self.shown = Some(next);
    }
}

impl Drop for Tile {
    fn drop(&mut self) {
        self.widget.destroy();
        if let Some(fractional) = &self.fractional {
            fractional.destroy();
        }
        self.viewport.destroy();
        self.surface.destroy();
    }
}
