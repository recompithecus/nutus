//! Pieces every screen is built from: the placing of groups, presses and
//! buttons, glyphs, rows, section names and the bar's contents. Every size,
//! space, colour and weight comes from the look's theme (`kit`).

use denial_look::{decelerate, lerp_rgb, on, palette};
use denial_look_gpui::{veiled, pressed_fill, hover_fill, veil_fill, panel_fill, Icon, color, Grounded, control, control_radius, icon, say, solid};
use gpui::{
    AnimationExt, AnyElement, ClickEvent, Context, Div, ElementId, Entity, SharedString,
    SpringAnimation, SpringConfig, Stateful, Window, div, prelude::*, px, relative,
};

use super::kit::ROW;
use super::{Back, Layer, Motion, Settings};
use denial_look_gpui::input::{TextInput, press_anywhere};

/// What a button looks like.
#[derive(Clone, Copy)]
pub(super) enum Fill {
    /// The control fill inside a group.
    Control,
    /// The control fill, for an action that destroys something: it reads in
    /// the error colour.
    Danger,
    Accent,
    /// The confirm button for something that cannot be undone.
    Destructive,
}

/// What an icon button does, shown under the pointer.
struct Hint {
    said: &'static str,
    background: gpui::Hsla,
    text: gpui::Hsla,
    size: f32,
    pad: f32,
}

impl gpui::Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(2.0 * self.pad))
            .py(px(self.pad))
            .rounded(px(self.pad))
            .bg(self.background)
            .text_color(self.text)
            .text_size(px(self.size))
            .child(say(self.said))
    }
}

/// Places a group as `motion` says. It scrolls under the bar, the gesture
/// zone and the keyboard as it is, never faded.
pub(super) fn place(element: impl IntoElement, motion: Motion) -> Div {
    div()
        .relative()
        .top(px(motion.offset))
        .opacity(motion.opacity)
        .child(element)
}

impl Settings {
    /// Padding from a row's content to its group's sides.
    pub(super) fn row_pad(&self) -> f32 {
        self.m(self.theme().space.inset)
    }

    /// Between a row's glyph or value and its words.
    pub(super) fn row_gap(&self) -> f32 {
        self.m(self.theme().space.gap_glyph)
    }

    /// Between two groups, and from the page's sides on a phone.
    pub(super) fn gap(&self) -> f32 {
        self.m(self.theme().space.group_gap)
    }

    /// A row's glyph: on its plate where the theme has one, else bare.
    pub(super) fn tile_size(&self) -> f32 {
        let sizes = &self.theme().sizes;
        match self.m(sizes.plate) {
            plate if plate > 0.0 => plate,
            _ => self.m(sizes.glyph),
        }
    }

    /// A glyph in a button or the bar.
    pub(super) fn icon_size(&self) -> f32 {
        self.m(self.theme().sizes.glyph)
    }

    /// Runs `action` on a tap, noting where it was, so a menu opens there.
    /// For a dialog's own controls, which are there only while it is up:
    /// they act. A control on the page goes through `tap` instead.
    pub(super) fn press(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        element.cursor_pointer().on_click(cx.listener(
            move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.last_tap = event.position();
                action(this, window, cx)
            },
        ))
    }

    /// `press` for a control on the page: while a dialog is up, a tap on
    /// the page under it only closes the dialog.
    fn tap(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.press(element, cx, move |this, window, cx| {
            if this.dialog.is_open() {
                return this.dismiss(window, cx);
            }
            action(this, window, cx)
        })
    }

    /// Shows the press on `element` and runs `action` on a tap. While a
    /// dialog is up, a tap on the page under it only closes the dialog.
    pub(super) fn tappable(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.tappable_as(element, pressed_fill(&self.look), cx, action)
    }

    /// As [`Self::tappable`], on a control's fill.
    pub(super) fn tappable_control(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let lit = control(&self.look).lit(pressed_fill(&self.look));
        self.tappable_as(element, lit, cx, action)
    }

    pub(super) fn tappable_as(
        &self,
        element: Stateful<Div>,
        pressed: gpui::Hsla,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.tap(element, cx, action).active(move |s| s.bg(pressed))
    }

    /// Shows the press on `element` and runs `action` on a tap: for the
    /// dialog's own controls.
    pub(super) fn pressable(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.pressable_as(element, pressed_fill(&self.look), cx, action)
    }

    /// As [`Self::pressable`], with `pressed` as its press.
    pub(super) fn pressable_as(
        &self,
        element: Stateful<Div>,
        pressed: gpui::Hsla,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.press(element, cx, action)
            .active(move |s| s.bg(pressed))
    }

    /// `element`, a row, lit by its highlight under the pointer.
    pub(super) fn hovered(&self, element: Stateful<Div>) -> Stateful<Div> {
        element.group(ROW)
    }

    /// The spring a control moves on, from the theme, on Denial's duration
    /// scale. None with reduced motion.
    fn spring(&self) -> Option<SpringConfig> {
        let scale = self.look.duration_scale;
        let params = self.theme().timing.control;
        (scale > 0.0).then(|| {
            SpringConfig::new(
                params.stiffness / (scale * scale),
                params.damping / scale,
                1.,
            )
        })
    }

    /// What `draw` makes of 1 when `on` and of 0 when not, moving between
    /// the two when `on` changes. Where it first shows it is already there.
    /// `id` names it among what its row holds.
    pub(super) fn eased(
        &self,
        id: impl Into<ElementId>,
        on: bool,
        draw: impl FnOnce(f32) -> Div + 'static,
    ) -> AnyElement {
        self.sprung(id, if on { 1.0 } else { 0.0 }, move |at| {
            draw(at.clamp(0.0, 1.0))
        })
    }

    /// What `draw` makes of `target`, moving there on the spring when
    /// `target` changes. Where it first shows it is already there.
    pub(super) fn sprung(
        &self,
        id: impl Into<ElementId>,
        target: f32,
        draw: impl FnOnce(f32) -> Div + 'static,
    ) -> AnyElement {
        match self.spring() {
            None => draw(target).into_any_element(),
            Some(spring) => div()
                .with_spring(
                    id,
                    SpringAnimation::new(spring).to(target),
                    move |_, at: f32| draw(at),
                )
                .into_any_element(),
        }
    }

    /// `element` fading in where it first shows: what a row opens. The
    /// fade starts when Settings first builds it, not when it is first
    /// drawn, so a scroll view that leaves it out a while does not replay it.
    pub(super) fn appearing(&self, id: impl Into<ElementId>, element: Div) -> AnyElement {
        let seconds = self.theme().timing.fade as f32 * self.look.duration_scale / 1000.0;
        let mut appeared = self.appeared.borrow_mut();
        let age = appeared.age(id.into(), std::time::Instant::now());
        let shown = if seconds <= 0.0 {
            1.0
        } else {
            (age.as_secs_f32() / seconds).min(1.0)
        };
        if shown >= 1.0 {
            return element.into_any_element();
        }
        appeared.fading = true;
        element.opacity(decelerate(shown)).into_any_element()
    }

    /// A clear icon button: its glyph, and a round hit area as large as the
    /// theme's target.
    pub(super) fn icon_button(
        &self,
        id: &'static str,
        glyph: Icon,
        live: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let hover = hover_fill(&self.look);
        let veil = veil_fill(&self.look);
        let pointer = !self.touch();
        let button = div()
            .id(id)
            .debug_selector(move || format!("icon-{id}"))
            .flex_none()
            .size(px(self.m(self.theme().sizes.target)))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .child(icon(glyph, px(self.icon_size()), self.ink()));
        if live {
            self.tap(button, cx, action)
                .when(pointer, |button| button.hover(move |s| s.bg(hover)))
                .active(move |s| s.bg(veil))
        } else {
            button
        }
    }

    pub(super) fn back_button(&self, layer: Layer, cx: &mut Context<Self>) -> Stateful<Div> {
        self.icon_button("back", Icon::Back, layer.live(), cx, |this, window, cx| {
            this.back(&Back, window, cx)
        })
    }

    /// The row of a screen's bar: Back and its name. Back's glyph, not its
    /// hit area, sits on the page's edge.
    pub(super) fn top_row(&self) -> Div {
        let sizes = &self.theme().sizes;
        let hit = self.m(sizes.target);
        let glyph = self.icon_size();
        div()
            .size_full()
            .flex()
            .items_center()
            .pl(px((self.plan.edge - (hit - glyph) / 2.0).max(0.0)))
            .pr(px(self.plan.edge))
    }

    /// A screen's name in its bar.
    pub(super) fn title(&self, title: impl Into<SharedString>) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(self.m(self.theme().type_scale.heading)))
            .font_weight(self.medium())
            .child(say(title))
    }

    /// A text field, `lead` before it: a pill in the control tier, as a
    /// key you type on is.
    pub(super) fn field(&self, lead: impl IntoElement, input: &Entity<TextInput>) -> Div {
        let height = self.m(self.theme().sizes.field);
        let ground = control(&self.look);
        press_anywhere(div(), input)
            .flex_1()
            .min_w_0()
            .min_h(px(height))
            .flex()
            .items_center()
            .gap(px(self.m(self.theme().space.gap_control)))
            .px(px(self.m(self.theme().space.gap_glyph)))
            .rounded(px(height / 2.0))
            .grounded(control(&self.look))
            .text_color(solid(ground.reads(self.look.palette.tertiary)))
            .child(div().flex_none().child(lead))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(ground.ink())
                    .child(input.clone()),
            )
    }

    /// The name of the group under it, over it in the gutter, nearer its
    /// group than the group above.
    pub(super) fn chip_row(&self, label: impl Into<SharedString>) -> Div {
        let space = &self.theme().space;
        // The page's column puts a group's gap on each side of it.
        self.caption(label)
            .pt(px((self.m(space.label_above) - self.gap()).max(0.0)))
            .mb(px(self.m(space.label_below) - self.gap()))
            .px(px(self.row_pad()))
    }

    /// A section's name with what is done to the whole section at the
    /// line's end: small icon buttons, made by `action`.
    pub(super) fn heading_row(
        &self,
        label: impl Into<SharedString>,
        actions: impl IntoIterator<Item = AnyElement>,
    ) -> Div {
        div()
            .flex()
            .items_end()
            .gap(px(self.m(self.theme().space.gap_control)))
            .child(self.chip_row(label).flex_1().min_w_0())
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(px(self.m(self.theme().space.highlight)))
                    .children(actions),
            )
    }

    /// An icon button for a section's own action, at its heading's end.
    /// `hint` shows under the pointer and names it to a screen reader. One
    /// that is not `live` shows faint and does nothing. The accent marks only
    /// what is on, so `accent` no longer fills it.
    #[expect(clippy::too_many_arguments)]
    pub(super) fn action(
        &self,
        id: &'static str,
        glyph: Icon,
        hint: &'static str,
        _accent: bool,
        live: bool,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let size = self.m(self.theme().sizes.target);
        let button = div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(say(hint))
            .flex_none()
            .size(px(size))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .child(icon(glyph, px(self.icon_size()), self.ink2()));
        if !live {
            return button
                .opacity(self.theme().states.disabled)
                .into_any_element();
        }
        let (background, text) = (solid(self.look.palette.panel), self.ink());
        let (size, pad) = (self.body_size(), self.m(self.theme().space.highlight));
        self.tappable(button, cx, act)
            .tooltip(move |_, cx| {
                cx.new(|_| Hint {
                    said: hint,
                    background,
                    text,
                    size,
                    pad,
                })
                .into()
            })
            .into_any_element()
    }

    /// A line that says how things stand: nothing found, still waiting.
    pub(super) fn notice_row(&self, label: impl Into<SharedString>) -> Div {
        self.body_text(label, self.ink3())
            .pt(px(self.m(self.theme().space.page_top)))
            .px(px(self.row_pad()))
    }

    /// A group of rows with its name inside, over them.
    pub(super) fn labelled(&self, label: impl Into<SharedString>) -> Div {
        self.group().child(
            self.caption(label)
                .px(px(self.row_pad()))
                .pt(px(self.row_pad())),
        )
    }

    /// A section's name: quiet, in sentence case.
    pub(super) fn caption(&self, label: impl Into<SharedString>) -> Div {
        self.body_text(label, self.ink3())
    }

    /// A panel of rows inside an opened card, set in from the card's sides.
    pub(super) fn panel(&self) -> Div {
        div()
            .rounded(px(self.nested_corner()))
            .bg(panel_fill(&self.look))
    }

    /// The corner of a row's highlight where it meets its group's.
    pub(super) fn row_radius(&self) -> gpui::Pixels {
        px(self.nested_corner())
    }

    /// The hairline between two rows, from `indent` in; nothing where the
    /// theme leaves rows of one kind undivided.
    pub(super) fn separator(&self, indent: f32) -> Div {
        if !self.theme().elevation.row_dividers {
            return div();
        }
        div()
            .h(px(self.theme().elevation.hairline))
            .ml(px(indent))
            .bg(self.hairline())
    }

    /// A glyph `size` large: on a plate in the control fill where the theme
    /// has plates, bare in the secondary ink where it does not.
    pub(super) fn tile(&self, glyph: Icon, size: f32) -> Div {
        let plated = self.m(self.theme().sizes.plate) > 0.0;
        let tile = div()
            .flex_none()
            .size(px(size))
            .flex()
            .items_center()
            .justify_center();
        if plated {
            tile.rounded(control_radius(&self.look))
                .grounded(control(&self.look))
                .child(icon(glyph, px(size * 0.58), control(&self.look).ink()))
        } else {
            let drawn = if size > self.icon_size() * 1.5 {
                size * 0.58
            } else {
                size
            };
            tile.child(icon(glyph, px(drawn), self.ink2()))
        }
    }

    /// A title over the line that says more.
    pub(super) fn text_column(
        &self,
        title: impl Into<SharedString>,
        detail: Option<SharedString>,
    ) -> Div {
        self.text_lines(title, detail, false)
    }

    /// A row's title and the line under it; each cut to one line with an
    /// ellipsis when `one_line`, else wrapped.
    fn text_lines(
        &self,
        title: impl Into<SharedString>,
        detail: Option<SharedString>,
        one_line: bool,
    ) -> Div {
        let title = self
            .title_text(title)
            .when(one_line, |line| line.truncate());
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(self.m(self.theme().space.gap_line)))
            .child(title)
            .children(detail.map(|detail| {
                self.body_text(detail, self.ink3())
                    .when(one_line, |line| line.truncate())
            }))
    }

    /// A row that leads to a page: its glyph, its title and, with `detail`,
    /// what it holds now at its end; its highlight shown when `selected`.
    pub(super) fn nav_row_lit(
        &self,
        id: impl Into<gpui::ElementId>,
        glyph: Icon,
        title: impl Into<SharedString>,
        detail: Option<SharedString>,
        selected: bool,
    ) -> Stateful<Div> {
        self.frame_lit(id, selected)
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .child(self.tile(glyph, self.tile_size()))
            .child(self.title_text(title).flex_1().min_w_0().truncate())
            .children(detail.map(|detail| self.value(detail)))
    }

    /// A row's frame: the highlight under it and its content `inset` from
    /// every side, at least the theme's row high.
    pub(super) fn frame_lit(&self, id: impl Into<ElementId>, selected: bool) -> Stateful<Div> {
        let pad = self.row_pad();
        let pad_y = self.m(self.theme().space.inset_y);
        let id: ElementId = id.into();
        div()
            .id(id.clone())
            // Found by tests as `row-<id>`; nothing in a release build.
            .debug_selector(move || format!("row-{id}"))
            .relative()
            .min_h(px(self.m(self.theme().space.row_floor)))
            .px(px(pad))
            .py(px(pad_y))
            .child(self.highlight("highlight", selected))
    }

    /// The opaque colour of `fill`; none for a control, which takes the
    /// control fill.
    fn fill(&self, fill: Fill) -> Option<u32> {
        match fill {
            Fill::Control | Fill::Danger => None,
            Fill::Accent => Some(self.look.accent),
            Fill::Destructive => Some(palette::DESTRUCTIVE),
        }
    }

    /// A labelled button inside a group, taking `rest` of a row's width
    /// when it shares one. A button that is not `live` shows faint and does
    /// nothing. Its words are the ink at medium weight; only a destructive
    /// one is filled, and Accent is the control tier: the accent marks what
    /// is on, never an action.
    pub(super) fn button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        fill: Fill,
        live: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let foreground = self.look.palette.foreground;
        let ground = control(&self.look);
        let fill = match fill {
            Fill::Accent => Fill::Control,
            other => other,
        };
        let ink = match (self.fill(fill), fill) {
            (Some(fill), _) => on(fill),
            (None, Fill::Danger) => ground.reads(self.look.palette.error),
            (None, _) => ground.reads(foreground),
        };
        let height = self.m(self.theme().sizes.target);
        let id: ElementId = id.into();
        let button = div()
            .id(id.clone())
            // Found by tests as `button-<id>`; nothing in a release build.
            .debug_selector(move || format!("button-{id}"))
            .flex_1()
            // Never narrower than its words: the row wraps before it cuts one.
            .max_w_full()
            .min_h(px(height))
            .px(px(self.row_pad()))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(height / 2.0))
            .whitespace_nowrap()
            .text_size(px(self.title_size()))
            .font_weight(self.medium())
            .text_color(solid(ink))
            .child(say(label));
        let button = match self.fill(fill) {
            Some(fill) => button.bg(solid(fill)),
            None => button.bg(ground.bare()),
        };
        if !live {
            return button.opacity(self.theme().states.disabled);
        }
        let (pressed, under) = match self.fill(fill) {
            Some(fill) => (
                solid(lerp_rgb(fill, foreground, 0.16)),
                solid(lerp_rgb(fill, foreground, 0.08)),
            ),
            None => {
                let base = self.look.palette.control;
                let ground = match fill {
                    Fill::Danger => ground.inked(ink),
                    _ => ground,
                };
                (
                    ground.lit(veiled(&self.look, base, 1.0)),
                    ground.lit(veiled(&self.look, base, 0.5)),
                )
            }
        };
        let pointer = !self.touch();
        // A dialog's answers are buttons, so a button acts while a dialog is
        // up; on the page, the scrim takes the taps around the dialog.
        self.press(button, cx, action)
            .when(pointer, |button| button.hover(move |s| s.bg(under)))
            .active(move |s| s.bg(pressed))
    }

    /// Buttons side by side, as wide as their row.
    pub(super) fn buttons(&self, buttons: impl IntoIterator<Item = Stateful<Div>>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap(px(self.m(self.theme().space.gap_control)))
            .children(buttons)
    }

    /// A row of a group: its glyph when there is `glyph`, the title and the
    /// line under it, and what the caller adds at its end.
    pub(super) fn row(
        &self,
        id: impl Into<gpui::ElementId>,
        glyph: Option<Icon>,
        title: impl Into<SharedString>,
        detail: Option<SharedString>,
        _ends: (bool, bool),
    ) -> Stateful<Div> {
        self.frame_lit(id, false)
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .children(glyph.map(|glyph| self.tile(glyph, self.tile_size())))
            .child(self.text_column(title, detail))
    }

    /// `rows` in a group, a hairline between each two from `indent` in where
    /// the theme divides rows. Each row is told whether it is first and last.
    pub(super) fn rows_island<T>(
        &self,
        items: impl ExactSizeIterator<Item = T>,
        indent: f32,
        mut row: impl FnMut(T, (bool, bool)) -> Stateful<Div>,
    ) -> Div {
        let count = items.len();
        items.enumerate().fold(self.group(), |island, (ix, item)| {
            island
                .when(ix > 0, |island| island.child(self.separator(indent)))
                .child(row(item, (ix == 0, ix + 1 == count)))
        })
    }

    /// A value at a row's end, in the secondary ink; it gives way before the
    /// title does.
    pub(super) fn value(&self, value: impl Into<SharedString>) -> Div {
        self.body_text(value, self.ink2())
            .flex_none()
            .max_w(relative(self.plan.value_share))
            .truncate()
    }

    /// The chevron at the end of a row that opens another screen.
    pub(super) fn chevron(&self) -> gpui::Svg {
        icon(
            Icon::Chevron,
            px(self.m(self.theme().sizes.chevron)),
            self.ink3(),
        )
    }

    /// An on or off switch: the whole track in the accent while on, the
    /// knob in the colour drawn on the accent.
    pub(super) fn toggle(&self, on: bool) -> Div {
        let sizes = &self.theme().sizes;
        let (width, height, knob) = (
            self.m(sizes.switch_width),
            self.m(sizes.switch_height),
            self.m(sizes.knob),
        );
        let pad = (height - knob) / 2.0;
        let rest = control(&self.look).bare();
        let (on_track, on_knob) = denial_look_gpui::parts::switch_on(&self.look);
        let accent = solid(on_track);
        let off_knob = control(&self.look).reads(self.look.palette.secondary);
        // The knob slides and the accent fades in over the resting track.
        let toggle = self.eased("toggle", on, move |at| {
            div()
                .relative()
                .w(px(width))
                .h(px(height))
                .rounded_full()
                .bg(rest)
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .rounded_full()
                        .bg(accent)
                        .opacity(at),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(pad))
                        .left(px(pad + (width - knob - 2. * pad) * at))
                        .size(px(knob))
                        .rounded_full()
                        .bg(solid(lerp_rgb(off_knob, on_knob, at))),
                )
        });
        div().flex_none().child(toggle)
    }

    /// `element`, a row, with its press and `action`, on the shown screen.
    pub(super) fn live(
        &self,
        element: Stateful<Div>,
        live: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        if live {
            self.tap(element.group(ROW), cx, action)
        } else {
            element
        }
    }
}

/// A colour's dot, as beside an accent's name.
pub(super) fn dot(rgb: u32, size: f32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .bg(color(rgb, 1.0))
}
