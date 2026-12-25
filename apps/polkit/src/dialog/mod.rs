//! The dialogs, drawn with GPUI: the authentication prompt (`prompt`),
//! denial-portal's Access request (`access`), its app chooser (`chooser`),
//! its file chooser (`files`) and the Denial Files file chooser
//! (`file_chooser`), which denial-portal's second backend,
//! `org.freedesktop.impl.portal.desktop.denial-files`, starts, and the
//! screen-share picker (`share`).
//!
//! Each is named `dev.denial.Polkit`, `dev.denial.Access`,
//! `dev.denial.AppChooser`, `dev.denial.FileChooser` or
//! `dev.denial.ScreenShare` and takes the keyboard only when clicked or
//! tapped: typing meant for another window never lands in it. Its window opens once the other end's first message
//! is in, so it never shows empty, and takes the card's height.
//!
//! On the desktop it is an app window, as Settings is: Denial frames,
//! rounds and frosts it, and opens it pinned above every window, centered
//! and without the keyboard (its `own_dialogs`). On a phone
//! (`DENIAL_SHELL_PROFILE=mobile`) it is a layer-shell overlay the
//! screen's whole width: the shell sets it on the screen's bottom edge, or
//! on the keyboard while it is up, dims the rest and draws the phone's
//! window glass under all of it. Denial leaves a layer surface at the
//! shell's scale, so there the dialog takes the apps scale itself. There
//! the card is a sheet of the mobile materials, as Settings' dialogs are.

mod access;
mod choice;
mod chooser;
mod file_chooser;
mod files;
mod keyring;
mod link;
mod prompt;
pub mod share;

#[cfg(test)]
mod lengths_tests;

use std::time::Duration;

use denial_look::{APP_ZOOM, Appearance, Look, floating, mobile, motion};
use denial_look_gpui::input::TextInput;
use denial_look_gpui::parts::{self, mark_ink};
use denial_look_gpui::{
    Ground, Grounded, color, control, control_radius, hover_fill, pressed_fill, selected_fill,
    solid,
};
use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{
    App, AsyncApp, BoxShadow, Div, ElementId, Font, FontWeight, Hsla, KeyBinding, Pixels, SharedString,
    Stateful, Styled, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions, actions, canvas, div, point, prelude::*, px, size,
};
use gpui_platform::application;
use serde_json::Value;

actions!(polkit_dialog, [Cancel, Confirm]);

/// The desktop window's width (the file chooser's is its own), and its
/// height until the card is laid out.
const DESKTOP_SIZE: (f32, f32) = (520.0, 320.0);
/// The height of the desktop's buttons.
const DESKTOP_BUTTON: f32 = 44.0;
/// A window whose first message does not come within this long opens
/// anyway.
const REVEAL_DEADLINE: Duration = Duration::from_millis(900);
/// Families for the command line, the first installed one wins.
const MONOSPACE: &[&str] = &[
    "JetBrains Mono",
    "JetBrainsMono Nerd Font",
    "DejaVu Sans Mono",
    "Adwaita Mono",
    "Noto Sans Mono",
    "Liberation Mono",
];

#[derive(Clone, Copy)]
pub enum Kind {
    /// The authentication prompt; the agent started it.
    Prompt,
    /// An Access request; denial-portal started it.
    Access,
    /// Which app opens a link or file; denial-portal started it.
    AppChooser,
    /// Which files an app opens or saves; denial-portal started it.
    FileChooser,
    /// Which files an app opens or saves, in the Denial Files picker;
    /// denial-portal's denial-files backend started it.
    DenialFiles,
    /// The keyring's password; the agent's keyring prompter started it.
    Keyring,
}

pub fn run(kind: Kind) {
    let (socket, token, namespace, title) = match kind {
        Kind::Prompt => (
            "DENIAL_POLKIT_SOCKET",
            "DENIAL_POLKIT_TOKEN",
            "dev.denial.Polkit",
            "Authentication",
        ),
        Kind::Access => (
            "DENIAL_ACCESS_SOCKET",
            "DENIAL_ACCESS_TOKEN",
            "dev.denial.Access",
            "Permission",
        ),
        Kind::AppChooser => (
            "DENIAL_ACCESS_SOCKET",
            "DENIAL_ACCESS_TOKEN",
            "dev.denial.AppChooser",
            "Open with",
        ),
        Kind::FileChooser | Kind::DenialFiles => (
            "DENIAL_ACCESS_SOCKET",
            "DENIAL_ACCESS_TOKEN",
            "dev.denial.FileChooser",
            "Files",
        ),
        Kind::Keyring => (
            "DENIAL_KEYRING_SOCKET",
            "DENIAL_KEYRING_TOKEN",
            // The shell knows the password card by this name: it sets it on
            // the keyboard and a stray tap around it does not dismiss it.
            "dev.denial.Polkit",
            "Keyring",
        ),
    };
    let (link, incoming) = match link::Link::connect(socket, token) {
        Ok(connected) => connected,
        Err(error) => {
            eprintln!("denial-polkit-agent: {error}");
            std::process::exit(1);
        }
    };
    let width = match kind {
        Kind::FileChooser => files::DESKTOP_WIDTH,
        _ => DESKTOP_SIZE.0,
    };
    if matches!(kind, Kind::DenialFiles) && !on_phone() {
        // The picker is laid out from the theme's sizes, which are an app's.
        denial_look_gpui::zoom_app(denial_look::Surface::Window);
    }
    start(namespace, title, width, move |frame, options, cx| {
        // The window never asks to be activated: it waits to be clicked.
        match kind {
            Kind::Prompt => open(
                options,
                |window, cx| prompt::Prompt::new(frame, link, window, cx),
                incoming,
                cx,
            ),
            Kind::Access => open(
                options,
                |window, cx| access::Access::new(frame, link, window, cx),
                incoming,
                cx,
            ),
            Kind::AppChooser => open(
                options,
                |window, cx| chooser::Chooser::new(frame, link, window, cx),
                incoming,
                cx,
            ),
            Kind::FileChooser => {
                files::bind_keys(cx);
                open(
                    options,
                    |window, cx| files::Files::new(frame, link, window, cx),
                    incoming,
                    cx,
                )
            }
            Kind::DenialFiles => {
                file_chooser::bind_keys(cx);
                open(
                    file_chooser::window_options(frame.phone),
                    |window, cx| file_chooser::FileChooser::new(frame, link, window, cx),
                    incoming,
                    cx,
                )
            }
            Kind::Keyring => open(
                taking_the_keyboard(options),
                |window, cx| keyring::Keyring::new(frame, link, window, cx),
                incoming,
                cx,
            ),
        }
    });
}

/// `options` of a window that takes the keyboard as it opens: the keyring
/// card, so that the on-screen keyboard comes up for its field (denial#482).
fn taking_the_keyboard(mut options: WindowOptions) -> WindowOptions {
    options.focus = true;
    if let WindowKind::LayerShell(layer) = &mut options.kind {
        layer.keyboard_interactivity = KeyboardInteractivity::Exclusive;
    }
    options
}

fn on_phone() -> bool {
    std::env::var("DENIAL_SHELL_PROFILE").is_ok_and(|profile| profile == "mobile")
}

/// Starts GPUI with the dialogs' look, fonts and keys, and has `open` open
/// the window named `namespace`. `width` is the desktop window's.
fn start(
    namespace: &'static str,
    title: &'static str,
    width: f32,
    open: impl FnOnce(Frame, WindowOptions, &mut App) + 'static,
) {
    denial_look::words::register_chinese(crate::words::CHINESE);
    let look = Look::load();
    let phone = on_phone();
    // A phone's card is a layer surface, which Denial leaves at the shell's
    // scale: it takes the apps scale itself, as large as an app's dialog.
    if phone {
        denial_look_gpui::zoom_app(denial_look::Surface::Layer);
    }
    let material = Material::new(&look, phone);
    application()
        .with_assets(file_chooser::Assets)
        .run(move |cx: &mut App| {
            // Drawn at the Flutter dialog's sizes, without the apps' zoom.
            denial_look_gpui::input::bind_keys(cx);
            // Denial's Back gesture arrives as KEY_BACK, which GPUI names `back`.
            cx.bind_keys([
                KeyBinding::new("escape", Cancel, None),
                KeyBinding::new("back", Cancel, None),
                KeyBinding::new("enter", Confirm, Some("Dialog")),
            ]);
            let names = cx.text_system().all_font_names();
            // A person proves who they are here, allows something or writes over a
            // file: no font from a theme's package, in any of the dialogs.
            let faces = denial_look_gpui::Faces::Installed;
            let font = denial_look_gpui::ui_font(&look, faces, cx);
            let mono = MONOSPACE
                .iter()
                .find(|family| names.iter().any(|name| name == *family))
                .map(|family| SharedString::from(*family));
            let frame = Frame {
                look,
                material,
                phone,
                font,
                mono,
            };
            let options = frame.window_options(namespace, title, width);
            open(frame, options, cx);
        });
}

/// What a dialog does with a message from the other end.
trait Receive: 'static {
    fn receive(&mut self, message: Value, window: &mut Window, cx: &mut gpui::Context<Self>)
    where
        Self: Sized;
}

/// Opens the dialog's window once the other end's first message is in, or
/// after `REVEAL_DEADLINE`, then hands the dialog every message. The other
/// end ends the dialog by closing the socket.
fn open<V: Receive + Render>(
    options: WindowOptions,
    build: impl FnOnce(&mut Window, &mut gpui::Context<V>) -> V + 'static,
    incoming: async_channel::Receiver<Value>,
    cx: &mut App,
) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        let deadline = cx.background_executor().timer(REVEAL_DEADLINE);
        let first =
            futures_lite::future::or(async { incoming.recv().await.ok().map(Some) }, async {
                deadline.await;
                Some(None)
            })
            .await;
        // Closed before saying anything.
        let Some(first) = first else {
            std::process::exit(0);
        };
        let window = cx
            .open_window(options, |window, cx| cx.new(|cx| build(window, cx)))
            .await
            .expect("the dialog's window");
        let mut next = first;
        loop {
            let message = match next.take() {
                Some(message) => message,
                None => match incoming.recv().await {
                    Ok(message) => message,
                    Err(_) => break,
                },
            };
            let delivered = window.update(cx, |view, window, cx| view.receive(message, window, cx));
            if delivered.is_err() {
                break;
            }
        }
        std::process::exit(0);
    })
    .detach();
}

/// The card's fill.
#[derive(Clone, Copy)]
struct Material {
    fill: u32,
    alpha: f32,
    /// Alpha of the toolbar material under the field and the buttons: a
    /// glass group's.
    toolbar: f32,
}

impl Material {
    /// As Settings' window and dialogs have it. On the desktop the card is
    /// the window: its backing at the window opacity, which Denial frosts,
    /// with glass groups on it. On a phone the shell draws only the frosted
    /// wallpaper under the card, so the card brings all that an app's sheet
    /// has under it: the window's backing, the dim and the island.
    fn new(look: &Look, phone: bool) -> Self {
        let (fill, alpha) = if phone {
            let dimmed = over((0x000000, motion::DIM_ALPHA), look.backing());
            over(look.island_fill(), dimmed)
        } else {
            look.backing()
        };
        Self {
            fill,
            alpha,
            toolbar: look.group_alpha(),
        }
    }
}

/// One fill, color and alpha, that looks like `top` painted over `under`.
fn over(top: (u32, f32), under: (u32, f32)) -> (u32, f32) {
    let alpha = top.1 + under.1 * (1.0 - top.1);
    if alpha <= 0.0 {
        return (top.0, 0.0);
    }
    let channel = |shift: u32| {
        let of = |rgb: u32| ((rgb >> shift) & 0xFF) as f32;
        let mixed = (of(top.0) * top.1 + of(under.0) * under.1 * (1.0 - top.1)) / alpha;
        (mixed.round() as u32) << shift
    };
    (channel(16) | channel(8) | channel(0), alpha)
}

/// What both dialogs share: the look, the card and its controls.
pub struct Frame {
    pub look: Look,
    material: Material,
    /// The overlay is the card, on a phone.
    pub phone: bool,
    pub font: Font,
    /// The command line's family, when one of `MONOSPACE` is installed.
    pub mono: Option<SharedString>,
}

impl Frame {
    /// For a test: in GPUI's own font.
    #[cfg(test)]
    pub fn plain(look: Look, phone: bool) -> Self {
        Self {
            material: Material::new(&look, phone),
            look,
            phone,
            font: gpui::font("Noto Sans"),
            mono: None,
        }
    }

    /// `width` is the desktop window's.
    /// `grab`: the window takes the keyboard as it opens, for a card that
    /// must be answered before anything else.
    fn window_options(&self, namespace: &str, title: &str, width: f32) -> WindowOptions {
        // Both take the card's height once it is laid out.
        let (bounds, kind) = if self.phone {
            // A sheet across the whole screen.
            (
                size(px(0.), px(360.)),
                WindowKind::LayerShell(LayerShellOptions {
                    namespace: namespace.to_owned(),
                    layer: Layer::Overlay,
                    anchor: Anchor::LEFT | Anchor::RIGHT,
                    exclusive_zone: None,
                    exclusive_edge: None,
                    margin: None,
                    // On top, but never a keyboard grab: an exclusive layer
                    // takes every key, wherever the user is typing.
                    keyboard_interactivity: KeyboardInteractivity::OnDemand,
                }),
            )
        } else {
            (size(px(width), px(DESKTOP_SIZE.1)), WindowKind::Normal)
        };
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(gpui::Bounds {
                origin: point(px(0.), px(0.)),
                size: bounds,
            })),
            window_background: WindowBackgroundAppearance::Transparent,
            titlebar: Some(TitlebarOptions {
                title: Some(denial_look_gpui::say(title.to_owned())),
                ..Default::default()
            }),
            app_id: Some(namespace.to_owned()),
            kind,
            focus: false,
            show: true,
            is_movable: true,
            is_resizable: false,
            is_minimizable: false,
            ..Default::default()
        }
    }

    /// The shell's panel radius, which the phone's glass under the card
    /// takes too, on its top corners.
    fn card_radius(&self) -> f32 {
        let roundness = self.look.window_radius / 20.0;
        (28.0 * roundness).clamp(8.0, 44.0)
    }

    /// The window radius less the toolbar's 8 lp inset, at least 4.
    fn toolbar_radius(&self) -> Pixels {
        px((self.look.window_radius - 8.0).max(4.0))
    }

    /// Whether the theme gives the parts their tiers: the controls are then
    /// the apps' own on the desktop too, and nothing here is the accent.
    fn tiers(&self) -> bool {
        self.look.theme.parts.roles
    }

    /// The opacity of a button that cannot be used now.
    fn faint(&self) -> f32 {
        match self.tiers() {
            true => self.look.theme.states.disabled,
            false => 0.45,
        }
    }

    /// Whether another theme than Denial's own is in use. What is picked is
    /// then always the shared choice, which is never drawn as what is not; a
    /// tint of the accent may be the colour of what it lies on.
    fn themed(&self) -> bool {
        self.look.theme.id != denial_look::theme::DENIAL.id
    }

    /// Fields and buttons stand on a control's fill, not on glass.
    fn on_controls(&self) -> bool {
        self.phone || self.tiers()
    }

    /// What the toolbar material is, with the inks that read on it.
    fn ground(&self) -> Ground {
        let look = &self.look;
        match self.on_controls() {
            true => control(look),
            false => Ground::tinted(look, look.palette.glass, self.material.toolbar),
        }
    }

    /// `input` with the colours of a field on the toolbar material.
    fn field(&self, input: TextInput) -> TextInput {
        match self.on_controls() {
            true => input,
            false => input.on_island(&self.look),
        }
    }

    /// What a list of rows is in: the toolbar material, or a group in a theme
    /// with tiers, so that the picked row's own tier shows on it.
    fn listed<E: Styled>(&self, element: E) -> E {
        let look = &self.look;
        match self.themed() {
            true => element
                .rounded(px(look.group_radius()))
                .bg(denial_look_gpui::island_fill(look)),
            false => self.toolbar(element),
        }
    }

    /// How a row of a list shows that it is picked, pointed at or pressed.
    fn row(&self, row: Stateful<Div>, picked: bool) -> Stateful<Div> {
        let look = &self.look;
        let foreground = look.palette.foreground;
        let (on, hover, pressed) = match self.themed() {
            true if picked => (
                selected_fill(look),
                hover_fill(look),
                denial_look_gpui::selected_pressed_fill(look),
            ),
            true => (selected_fill(look), hover_fill(look), pressed_fill(look)),
            false => (
                color(look.accent, 0.18),
                color(foreground, Self::HOVERED),
                color(foreground, Self::PRESSED),
            ),
        };
        let corner = control_radius(look);
        row.when(self.themed(), |row| row.rounded(corner))
            .when(picked, |row| row.bg(on))
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed))
    }

    /// The ink and the weight of a row's name. A picked one is told apart by
    /// its weight and its tick in a theme with tiers.
    fn row_name(&self, picked: bool, own: FontWeight) -> (Hsla, FontWeight) {
        let look = &self.look;
        let weight = match (self.tiers(), picked) {
            (false, _) => own,
            (true, true) => FontWeight(look.theme.weights.medium),
            (true, false) => FontWeight(look.theme.weights.regular),
        };
        let ink = match picked {
            true => look.ink(look.theme.parts.mark),
            false => look.palette.foreground,
        };
        (solid(ink), weight)
    }

    /// The card, as it is drawn where nothing shows through it.
    fn card(&self) -> u32 {
        let material = self.material;
        denial_look::lerp_rgb(self.look.palette.canvas, material.fill, material.alpha)
    }

    /// The floating toolbar material the reply field and the buttons sit
    /// on, as application search fields and toolbar actions have it. On a
    /// phone's sheet, a control's fill, as in the apps' own sheets.
    fn toolbar<E: Styled>(&self, element: E) -> E {
        let look = &self.look;
        if self.on_controls() {
            return element.rounded(control_radius(look)).grounded(control(look));
        }
        let dark = look.appearance == Appearance::Dark;
        element
            .rounded(self.toolbar_radius())
            .bg(color(look.palette.glass, self.material.toolbar))
            .border(px(0.75))
            .border_color(color(
                look.palette.foreground,
                if dark { 0.12 } else { 0.10 },
            ))
            .shadow(vec![BoxShadow {
                color: color(0x000000, if dark { 0.18 } else { 0.08 }),
                offset: point(px(0.), px(6.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
                inset: false,
            }])
    }

    /// Foreground at this alpha over the toolbar material while pressed or
    /// hovered.
    const PRESSED: f32 = 0.1;
    const HOVERED: f32 = 0.06;

    /// The card, holding `content`: the whole window, which takes its
    /// height. A phone's card is a sheet on the screen's bottom edge, its
    /// top corners rounded with the panel radius as the shell's glass under
    /// it, and what it shows clear of the gesture zone; Denial frames,
    /// rounds and frosts the desktop window itself. `shake` moves the content sideways within the card.
    fn canvas(&self, shake: f32, content: Div, window: &mut Window) -> Div {
        let look = &self.look;
        let material = self.material;
        let viewport = window.viewport_size();
        // A phone's sheet leaves its width to Denial, always: until Denial
        // first answers the window is one pixel wide, and GPUI keeps a
        // width the app asked for.
        let width = if self.phone { px(0.) } else { viewport.width };
        // Fit the window to the card, once the card is laid out.
        let fit = canvas(
            move |bounds, window, _| {
                let height = bounds.size.height.ceil();
                if (height - viewport.height).abs() > px(0.5) && height > px(0.) {
                    window.resize(size(width, height));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let mut card = div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .p(px(22.))
            .pb(px(20.))
            .font(self.font.clone())
            .text_size(px(15.))
            .text_color(solid(look.palette.foreground))
            .bg(color(material.fill, material.alpha))
            .child(content.relative().left(px(shake)))
            .child(fit);
        if self.phone {
            // The shell's own measures, whatever the apps scale is: the
            // radius of its glass under the card, and its gesture zone.
            let shell = |length: f32| px(length / window.zoom());
            card = card
                .rounded_t(shell(self.card_radius()))
                .px(px(18.))
                .pt(px(20.))
                .pb(px(14.) + shell(mobile::GESTURE_INSET * APP_ZOOM));
            if material.alpha < 1.0 || look.appearance == Appearance::Light {
                card = card
                    .border_t(px(floating::EDGE_WIDTH))
                    .border_color(color(look.palette.foreground, look.palette.edge_alpha));
            }
        }
        div().w_full().flex().flex_col().child(card)
    }

    /// A button on the toolbar material, 44 high. The one that goes ahead
    /// is told apart by an accent tint alone. `live` false shows its label
    /// faint; the caller adds what a click does. On a phone it is a touch
    /// high, and the one that goes ahead is the theme's action beside its
    /// secondary: Denial's accent, or a tier and a heavier name, as it is on
    /// the desktop too in a theme with tiers.
    fn button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        primary: bool,
        live: bool,
    ) -> Stateful<Div> {
        if self.on_controls() {
            return self.flat_button(id, label, primary, live);
        }
        let look = &self.look;
        let foreground = look.palette.foreground;
        let radius = self.toolbar_radius();
        // The tint, and what is drawn on it under a pointer.
        let tint = (look.accent, if primary { 0.28 } else { 0.0 });
        let ink = self.ground().reads_through(
            foreground,
            &[
                &[tint],
                &[tint, (foreground, Self::HOVERED)],
                &[tint, (foreground, Self::PRESSED)],
            ],
        );
        let face = div()
            .id("face")
            .size_full()
            .px(px(16.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius)
            .whitespace_nowrap()
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color(ink, if live { 1.0 } else { 0.45 }))
            .child(denial_look_gpui::say(label));
        let face = if live {
            face.hover(move |s| s.bg(color(foreground, Self::HOVERED)))
                .active(move |s| s.bg(color(foreground, Self::PRESSED)))
        } else {
            face
        };
        let id = id.into();
        let named = id.to_string();
        let tint = div()
            .size_full()
            .rounded(radius)
            .when(primary, |tint| tint.bg(color(look.accent, 0.28)))
            .child(face);
        self.toolbar(div().id(id))
            .debug_selector(move || named)
            .h(px(DESKTOP_BUTTON))
            .min_w(px(84.))
            .flex_none()
            .when(live, |button| button.cursor_pointer())
            .child(tint)
    }

    /// [`Frame::button`] on a control's fill.
    fn flat_button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        primary: bool,
        live: bool,
    ) -> Stateful<Div> {
        let look = &self.look;
        let (fill, ink, pressed, weight) = if primary {
            let fill = parts::action(look);
            let pressed = denial_look_gpui::pressed_on(look, fill);
            let ink = parts::ink_on(look, fill);
            (solid(fill), ink, pressed, FontWeight::SEMIBOLD)
        } else {
            let (fill, ink) = parts::secondary(look);
            let pressed = parts::secondary_ground(look).lit(pressed_fill(look));
            let weight = match self.tiers() {
                true => FontWeight::NORMAL,
                false => FontWeight::SEMIBOLD,
            };
            (fill, ink, pressed, weight)
        };
        let id = id.into();
        let named = id.to_string();
        div()
            .id(id)
            .debug_selector(move || named)
            .min_h(px(match self.phone {
                true => denial_look::touch_size(),
                false => DESKTOP_BUTTON,
            }))
            .min_w(px(84.))
            .max_w_full()
            .px(px(16.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(control_radius(look))
            .whitespace_nowrap()
            .text_size(px(if self.phone { 15. } else { 14. }))
            .font_weight(parts::weight(look, weight))
            .text_color(solid(ink))
            .bg(fill)
            .when(live, |button| {
                button.cursor_pointer().active(move |s| s.bg(pressed))
            })
            .when(!live, |button| button.opacity(self.faint()))
            .child(denial_look_gpui::say(label))
    }

    /// One of a set of options, `picked` or not: a button in Denial's own
    /// look, and in any other the shared choice, whose picked one always shows.
    fn option(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        picked: bool,
    ) -> Stateful<Div> {
        if !self.themed() {
            return self.button(id, label, picked, true);
        }
        let look = &self.look;
        let choice = parts::Choice::of(look);
        let t = f32::from(u8::from(picked));
        let pressed = choice.lit(picked, pressed_fill(look));
        self.flat_button(id, label, picked, true)
            .bg(choice.fill(t))
            .text_color(choice.ink(t))
            .active(move |s| s.bg(pressed))
    }

    /// A row of buttons at the end; on a phone they share its width.
    fn buttons(&self, buttons: impl IntoIterator<Item = Stateful<Div>>) -> Div {
        let row = div().flex().flex_wrap().gap(px(10.)).pt(px(8.));
        row.justify_end().children(
            buttons
                .into_iter()
                .map(|button| button.when(self.phone, |button| button.flex_1())),
        )
    }
}

/// A monogram in a circle, for an account or app without a picture.
fn monogram(name: &str, diameter: f32) -> Div {
    let fill = denial_look::palette::avatar(name);
    let letter: String = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "?".to_owned());
    div()
        .size(px(diameter))
        .flex_none()
        .rounded_full()
        .bg(solid(fill))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(diameter * 0.42))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(solid(denial_look::on(fill)))
        .child(letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_stack_into_one() {
        assert_eq!(over((0x123456, 1.0), (0xFFFFFF, 0.5)), (0x123456, 1.0));
        assert_eq!(over((0x000000, 0.0), (0x204060, 0.5)), (0x204060, 0.5));
        assert_eq!(over((0xFFFFFF, 0.5), (0x000000, 1.0)), (0x808080, 1.0));
    }

    /// Nothing but the wallpaper is under a phone's sheet: it stays as deep
    /// as an app's window, so its text reads on any wallpaper.
    #[test]
    fn a_phones_sheet_is_as_deep_as_a_window() {
        let look = Look::from_settings(&serde_json::json!({
            "appearance": {
                "transparencyMode": "glass",
                "glass": { "appearance": "dark", "windowOpacity": 0.2 }
            }
        }));
        assert!(Material::new(&look, true).alpha >= look.backing().1);
    }
}
