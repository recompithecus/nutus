//! The compositor's side of `protocol/denial-widget-v1.xml`.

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

use wayland_server;
use wayland_server::protocol::*;

pub mod __interfaces {
    use wayland_server::backend as wayland_backend;
    use wayland_server::protocol::__interfaces::*;
    wayland_scanner::generate_interfaces!("protocol/denial-widget-v1.xml");
}
use self::__interfaces::*;
wayland_scanner::generate_server_code!("protocol/denial-widget-v1.xml");
