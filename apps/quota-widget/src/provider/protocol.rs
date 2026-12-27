//! `protocol/denial-widget-v1.xml`, a copy of Denial's
//! `compositor/protocol/denial-widget-v1.xml`.

#![allow(
    dead_code,
    non_camel_case_types,
    non_upper_case_globals,
    non_snake_case,
    unused_imports,
    unused_unsafe,
    unused_variables,
    clippy::all
)]

use wayland_client;
use wayland_client::protocol::*;

pub mod __interfaces {
    use wayland_client::backend as wayland_backend;
    use wayland_client::protocol::__interfaces::*;
    wayland_scanner::generate_interfaces!("protocol/denial-widget-v1.xml");
}
use self::__interfaces::*;
wayland_scanner::generate_client_code!("protocol/denial-widget-v1.xml");

pub use denial_widget_manager_v1::DenialWidgetManagerV1;
pub use denial_widget_source_v1::DenialWidgetSourceV1;
pub use denial_widget_v1::DenialWidgetV1;
