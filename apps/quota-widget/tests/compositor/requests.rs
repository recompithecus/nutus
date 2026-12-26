//! What the provider asks for.

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::{Arc, Mutex};

use wayland_protocols::wp::fractional_scale::v1::server::wp_fractional_scale_manager_v1::{
    self, WpFractionalScaleManagerV1,
};
use wayland_protocols::wp::fractional_scale::v1::server::wp_fractional_scale_v1::{
    self, WpFractionalScaleV1,
};
use wayland_protocols::wp::viewporter::server::wp_viewport::{self, WpViewport};
use wayland_protocols::wp::viewporter::server::wp_viewporter::{self, WpViewporter};
use wayland_protocols::xdg::activation::v1::server::xdg_activation_token_v1::{
    self, XdgActivationTokenV1,
};
use wayland_protocols::xdg::activation::v1::server::xdg_activation_v1::{self, XdgActivationV1};
use wayland_server::backend::ClientId;
use wayland_server::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_compositor::{self, WlCompositor},
    wl_region::{self, WlRegion},
    wl_seat::{self, WlSeat},
    wl_shm::{self, WlShm},
    wl_shm_pool::{self, WlShmPool},
    wl_surface::{self, WlSurface},
    wl_touch::{self, WlTouch},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, WEnum,
};

use super::protocol::denial_widget_manager_v1::{self, DenialWidgetManagerV1};
use super::protocol::denial_widget_source_v1::{self, DenialWidgetSourceV1};
use super::protocol::denial_widget_v1::{self, DenialWidgetV1};
use super::{Picture, SCALE_120, Shell};

/// A global that says nothing when it is bound.
macro_rules! silent_global {
    ($($interface:ty),*) => {$(
        impl GlobalDispatch<$interface, ()> for Shell {
            fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, new: New<$interface>, (): &(),
                init: &mut DataInit<'_, Self>) {
                init.init(new, ());
            }
        }
    )*};
}
silent_global!(
    WlCompositor,
    WpViewporter,
    WpFractionalScaleManagerV1,
    XdgActivationV1,
    DenialWidgetManagerV1
);

/// `Dispatch` with only the parts a request here needs.
macro_rules! on_request {
    ($interface:ty, $data:ty, |$shell:ident, $resource:ident, $request:ident, $held:ident, $init:ident| $body:block) => {
        impl Dispatch<$interface, $data> for Shell {
            #[allow(unused_variables)]
            fn request(
                $shell: &mut Self,
                _: &Client,
                $resource: &$interface,
                $request: <$interface as Resource>::Request,
                $held: &$data,
                _: &DisplayHandle,
                $init: &mut DataInit<'_, Self>,
            ) $body
        }
    };
}

/// Where a buffer's pixels are.
struct Pixels {
    file: Arc<File>,
    offset: u64,
    size: (u32, u32),
    stride: u32,
}

impl Pixels {
    fn coloured(&self) -> usize {
        let mut bytes = vec![0; (self.stride * self.size.1) as usize];
        self.file.read_exact_at(&mut bytes, self.offset).unwrap();
        bytes
            .chunks_exact(4)
            .filter(|pixel| {
                let channels = &pixel[..3];
                channels.iter().max().unwrap() - channels.iter().min().unwrap() > 60
            })
            .count()
    }
}

on_request!(WlCompositor, (), |shell,
                               compositor,
                               request,
                               held,
                               init| {
    match request {
        wl_compositor::Request::CreateSurface { id } => {
            init.init(id, Mutex::new(None::<WlBuffer>));
        }
        wl_compositor::Request::CreateRegion { id } => {
            init.init(id, ());
        }
        _ => {}
    }
});
on_request!(WlRegion, (), |shell, region, request, held, init| {
    let _: wl_region::Request = request;
});

on_request!(
    WlSurface,
    Mutex<Option<WlBuffer>>,
    |shell, surface, request, attached, init| {
        match request {
            wl_surface::Request::Attach { buffer, .. } => *attached.lock().unwrap() = buffer,
            wl_surface::Request::Commit => {
                let Some(buffer) = attached.lock().unwrap().take() else {
                    return;
                };
                let pixels = buffer.data::<Pixels>().unwrap();
                let logical = shell.logical[&surface.id()];
                let (name, placed) = shell.placed_on(surface).expect("a tile's surface");
                let picture = Picture {
                    pixels: pixels.size,
                    logical,
                    acknowledged: placed.acknowledged == placed.serial,
                    coloured: pixels.coloured(),
                };
                let name = name.clone();
                shell.pictures.push((name, picture));
                buffer.release();
            }
            _ => {}
        }
    }
);

impl GlobalDispatch<WlShm, ()> for Shell {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<WlShm>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(new, ()).format(wl_shm::Format::Argb8888);
    }
}
on_request!(WlShm, (), |shell, shm, request, held, init| {
    if let wl_shm::Request::CreatePool { id, fd, .. } = request {
        init.init(id, Arc::new(File::from(fd)));
    }
});
on_request!(WlShmPool, Arc<File>, |shell, pool, request, file, init| {
    if let wl_shm_pool::Request::CreateBuffer {
        id,
        offset,
        width,
        height,
        stride,
        format,
    } = request
    {
        assert_eq!(format, WEnum::Value(wl_shm::Format::Argb8888));
        let pixels = Pixels {
            file: file.clone(),
            offset: offset as u64,
            size: (width as u32, height as u32),
            stride: stride as u32,
        };
        init.init(id, pixels);
    }
});
on_request!(WlBuffer, Pixels, |shell, buffer, request, held, init| {
    let _: wl_buffer::Request = request;
});

on_request!(WpViewporter, (), |shell,
                               viewporter,
                               request,
                               held,
                               init| {
    if let wp_viewporter::Request::GetViewport { id, surface } = request {
        init.init(id, surface);
    }
});
on_request!(
    WpViewport,
    WlSurface,
    |shell, viewport, request, surface, init| {
        if let wp_viewport::Request::SetDestination { width, height } = request {
            shell.logical.insert(surface.id(), (width, height));
        }
    }
);
on_request!(
    WpFractionalScaleManagerV1,
    (),
    |shell, manager, request, held, init| {
        if let wp_fractional_scale_manager_v1::Request::GetFractionalScale { id, .. } = request {
            init.init(id, ()).preferred_scale(SCALE_120);
        }
    }
);
on_request!(
    WpFractionalScaleV1,
    (),
    |shell, scale, request, held, init| {
        let _: wp_fractional_scale_v1::Request = request;
    }
);

impl GlobalDispatch<WlSeat, ()> for Shell {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<WlSeat>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(new, ()).capabilities(wl_seat::Capability::Touch);
    }
}
on_request!(WlSeat, (), |shell, seat, request, held, init| {
    if let wl_seat::Request::GetTouch { id } = request {
        assert!(shell.touch.is_none(), "one touch object");
        shell.touch = Some(init.init(id, ()));
    }
});
on_request!(WlTouch, (), |shell, touch, request, held, init| {
    let _: wl_touch::Request = request;
});

/// What a token is asked for with, until its commit.
type Wish = Mutex<(u32, String)>;
on_request!(
    XdgActivationV1,
    (),
    |shell, activation, request, held, init| {
        if let xdg_activation_v1::Request::GetActivationToken { id } = request {
            init.init(id, Wish::default());
        }
    }
);
on_request!(
    XdgActivationTokenV1,
    Wish,
    |shell, token, request, wish, init| {
        use xdg_activation_token_v1::Request;
        match request {
            Request::SetSerial { serial, .. } => wish.lock().unwrap().0 = serial,
            Request::SetAppId { app_id } => wish.lock().unwrap().1 = app_id,
            Request::Commit => {
                shell.tokens.push(wish.lock().unwrap().clone());
                token.done("token".to_owned());
            }
            _ => {}
        }
    }
);

on_request!(
    DenialWidgetManagerV1,
    (),
    |shell, manager, request, held, init| {
        if let denial_widget_manager_v1::Request::RegisterSource { id, provider_id } = request {
            shell.registered = Some((init.init(id, ()), provider_id));
        }
    }
);
on_request!(
    DenialWidgetSourceV1,
    (),
    |shell, source, request, held, init| {
        let _: denial_widget_source_v1::Request = request;
    }
);

impl Dispatch<DenialWidgetV1, String> for Shell {
    fn request(
        shell: &mut Self,
        _: &Client,
        widget: &DenialWidgetV1,
        request: denial_widget_v1::Request,
        instance: &String,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use denial_widget_v1::Request;
        let current = shell.placed.get_mut(instance);
        let Some(placed) = current.filter(|placed| placed.widget == *widget) else {
            return;
        };
        match request {
            Request::AttachSurface { surface } => {
                assert!(placed.surface.is_none(), "one surface for a widget");
                placed.surface = Some(surface);
                placed.serial += 1;
                widget.configure(placed.serial, placed.size.0, placed.size.1, 0);
            }
            Request::AckConfigure { serial } => {
                assert!((1..=placed.serial).contains(&serial), "a serial never sent");
                placed.acknowledged = serial;
            }
            Request::SetStatus { status, flags } => {
                let WEnum::Value(status) = status else {
                    panic!("{status:?}");
                };
                placed.status = Some((status as u32, flags));
            }
            _ => {}
        }
    }

    fn destroyed(shell: &mut Self, _: ClientId, _: &DenialWidgetV1, _: &String) {
        shell.alive -= 1;
    }
}
