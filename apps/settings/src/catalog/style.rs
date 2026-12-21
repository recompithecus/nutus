//! The Wallpaper and style page's settings, beside the catalog to keep
//! its file small.

use super::*;

pub static STYLE: &[Section] = &[
    lead(&[
        item("style.wallpaper", "Wallpaper", Kind::Opens)
            .icon(Icon::Photos)
            .from(Source::Own),
        item("style.pauseWallpaper", "Pause live wallpaper under apps", Kind::Toggle(false))
            .detail("A moving wallpaper stops while an app is open, even a translucent one")
            .denial("appearance.pauseLiveWallpaperUnderApps"),
        item(
            "style.accent",
            "Accent colour",
            Kind::Choice(
                &[
                    "From wallpaper",
                    "Lavender",
                    "Mist",
                    "Sage",
                    "Sand",
                    "Clay",
                    "Rose",
                    "Lavender, bright",
                    "Blue",
                    "Teal",
                    "Green",
                    "Amber",
                    "Rose, bright",
                    "Custom",
                ],
                0,
            ),
        )
        .detail("Switches that are on, Shift, Undo and the focused window's border")
        .icon(Icon::Palette)
        .from(Source::Own),
    ]),
    section(
        "Application appearance",
        &[
            item(
                "style.appTheming",
                "Theme supported applications",
                Kind::Toggle(true),
            ).denial("appearance.applicationThemingEnabled"),
            item("style.font", "Font family", Kind::Opens).from(Source::Own),
            item("style.reapplyTheme", "Reapply application theming", Kind::Action(""))
                .from(Source::Own).only("style.appTheming", &[1]),
        ],
    ).under("Application appearance"),
    section(
        "Material",
        &[
            item(
                "style.material",
                "Surfaces",
                Kind::Segmented(&["Glass", "Blur", "Solid"], 0),
            )
            .from(Source::Words(
                "appearance.transparencyMode",
                &["glass", "blur", "off"],
            )),
            item("style.windowCorners", "Window roundness", Kind::Slider(0.25))
                .from(Source::Range(
                    "appearance.windowCornerRadiusScale",
                    0.0,
                    2.0,
                )),
            item("style.corners", "Interface roundness", Kind::Slider(0.6)).from(
                Source::Range("appearance.interfaceCornerRadiusScale", 0.0, 2.0),
            ),
        ],
    ),
    section(
        "Surface opacity and blur",
        &[
            item("style.islands", "Glass opacity", Kind::Slider(0.46))
                .detail("The shell's panels and cards")
                .from(Source::Range("appearance.glass.opacity", 0.0, 1.0))
                .only("style.material", &[0]),
            item("style.windows", "Window opacity", Kind::Slider(0.5))
                .detail("Behind apps")
                .from(Source::Range("appearance.glass.windowOpacity", 0.0, 1.0))
                .only("style.material", &[0, 1]),
            measured(
                "style.frost", "Frost", "appearance.glass.blurSigma",
                15.9, 0.0, 30.0, SliderUnit::Pixels,
            )
                .detail("How much glass blurs")
                .only("style.material", &[0]),
            measured(
                "style.appPanelOpacity",
                "Glass app-panel opacity",
                "appearance.glass.appPanelOpacity",
                0.4,
                0.0,
                1.0,
                SliderUnit::Percent,
            ).only("style.material", &[0]),
            measured(
                "style.blurThreshold",
                "Blur opacity threshold",
                "appearance.backdropBlurOpacityThreshold",
                0.19,
                0.0,
                1.0,
                SliderUnit::Percent,
            ).only("style.material", &[0, 1]),
            item("style.appsGlass", "Show real glass/blur under apps", Kind::Toggle(true))
                .detail("Translucent apps, in front and in recents, show the live wallpaper through them, a moving one too")
                .denial("appearance.appsRealGlass")
                .only("style.material", &[0, 1]),
            item(
                "style.quality",
                "Blur quality",
                Kind::Segmented(&["Low", "Medium", "High", "Best"], 2),
            )
            .from(Source::Words(
                "appearance.backdropBlurLevel",
                &["shitty", "fast", "good", "best"],
            ))
            .only("style.material", &[1]),
            item("style.panels", "Panel opacity", Kind::Slider(0.47))
                .from(Source::Range("appearance.panelOpacity", 0.05, 1.0))
                .only("style.material", &[1]),
            item("style.cards", "Card opacity", Kind::Slider(0.44))
                .detail("Notifications and tiles")
                .from(Source::Range("appearance.cardOpacity", 0.0, 1.0))
                .only("style.material", &[1]),
        ],
    ).under("Material effects"),
    section(
        "Glass colour",
        &[
            measured(
                "style.glassSaturation", "Glass saturation", "appearance.glass.saturation",
                1.0, 0.5, 2.0, SliderUnit::Percent,
            ).only("style.material", &[0]),
            measured(
                "style.glassTint", "Glass accent tint", "appearance.glass.tintStrength",
                0.0, 0.0, 0.4, SliderUnit::Percent,
            ).only("style.material", &[0]),
            measured(
                "style.glassBrightness", "Glass brightness", "appearance.glass.brightness",
                0.0, -0.2, 0.2, SliderUnit::Percent,
            ).only("style.material", &[0]),
        ],
    ).under("Material effects"),
    section(
        "Glass optics",
        &[
            measured(
                "style.glassThickness", "Glass thickness", "appearance.glass.thickness",
                30.0, 4.0, 48.0, SliderUnit::Pixels,
            ).only("style.material", &[0]),
            measured(
                "style.glassRefraction", "Glass refraction", "appearance.glass.refraction",
                0.4, 0.0, 1.0, SliderUnit::Percent,
            ).only("style.material", &[0]),
            measured(
                "style.glassDispersion", "Glass dispersion", "appearance.glass.dispersion",
                0.0, 0.0, 1.0, SliderUnit::Percent,
            ).only("style.material", &[0]),
            measured(
                "style.glassBevel", "Glass bevel width", "appearance.glass.bevelWidthScale",
                1.0, 0.25, 3.0, SliderUnit::Percent,
            ).only("style.material", &[0]),
            measured(
                "style.glassDepth", "Glass refraction depth", "appearance.glass.refractionDepthScale",
                1.1, 0.25, 3.0, SliderUnit::Percent,
            ).only("style.material", &[0]),
        ],
    ).under("Material effects"),
    section(
        "Glass lighting",
        &[
            measured(
                "style.glassLightAngle", "Glass lighting angle", "appearance.glass.lightAngle",
                50.0, 0.0, 360.0, SliderUnit::Degrees,
            ).only("style.material", &[0]),
            measured(
                "style.glassLightIntensity", "Glass light intensity", "appearance.glass.lightIntensity",
                1.0, 0.0, 1.5, SliderUnit::Percent,
            ).only("style.material", &[0]),
            measured(
                "style.glassEdge", "Glass edge strength", "appearance.glass.edgeStrength",
                1.0, 0.0, 1.5, SliderUnit::Percent,
            ).only("style.material", &[0]),
            measured(
                "style.glassRimWidth", "Glass rim width", "appearance.glass.rimWidth",
                1.0, 0.5, 6.0, SliderUnit::Pixels,
            ).only("style.material", &[0]),
            measured(
                "style.glassRimFalloff", "Glass rim falloff", "appearance.glass.rimFalloff",
                1.1, 0.1, 3.0, SliderUnit::Decimal,
            ).only("style.material", &[0]),
            measured(
                "style.glassOppositeLight", "Glass opposite light", "appearance.glass.oppositeLightStrength",
                0.8, 0.0, 1.5, SliderUnit::Percent,
            ).only("style.material", &[0]),
        ],
    ).under("Material effects"),
    section(
        "Glass rendering",
        &[
            measured(
                "style.glassQuality", "Glass rendering quality", "appearance.glass.quality",
                1.0, 0.25, 1.0, SliderUnit::Percent,
            ).only("style.material", &[0]),
            item("style.resetGlass", "Reset glass effects", Kind::Action(""))
                .from(Source::Own)
                .only("style.material", &[0]),
        ],
    ).under("Material effects"),
    section(
        "Window appearance",
        &[
            item(
                "style.focusBorder",
                "Focused-window border",
                Kind::Toggle(true),
            )
            .denial("appearance.focusedWindowBorderEnabled"),
            measured(
                "style.focusBorderWidth", "Focused-window border width",
                "appearance.focusedWindowBorderWidth",
                1.0, 1.0, 8.0, SliderUnit::WholePixels,
            )
            .detail("Drawn outside the window, so it never covers what is in it")
            .only("style.focusBorder", &[1]),
            item("style.allowTransparency", "Allow transparent windows", Kind::Action(""))
                .from(Source::Own),
            measured(
                "style.focusOpacity", "Focused-window opacity",
                "appearance.focusedWindowOpacity",
                1.0, 0.35, 1.0, SliderUnit::Percent,
            ),
            measured(
                "style.unfocusedOpacity", "Unfocused-window opacity",
                "appearance.unfocusedWindowOpacity",
                1.0, 0.2, 1.0, SliderUnit::Percent,
            ),
        ],
    ).under("Windows and pointer"),
    section(
        "Pointer",
        &[
            item("style.cursorTheme", "Cursor theme", Kind::Opens).from(Source::Own),
            item("style.cursorImport", "Import cursor theme ZIP", Kind::Action("")).from(Source::Own),
            measured(
                "style.cursorSize", "Cursor size", "appearance.cursorSize",
                32.0, 16.0, 64.0, SliderUnit::Pixels,
            ),
            item(
                "style.clientCursor",
                "Allow application cursors",
                Kind::Toggle(true),
            )
            .denial("appearance.allowClientCursorSurfaces"),
        ],
    ).under("Windows and pointer"),
    section(
        "Motion",
        &[
            item("style.animationSpeed", "Animation speed", Kind::Slider(0.5))
                .from(Source::Speed("animations.durationScale", 0.5, 2.0)),
            measured(
                "style.panelTravel", "Desktop panel travel", "animations.panelTravel",
                32.0, 0.0, 96.0, SliderUnit::Pixels,
            ),
            item("style.liquid", "Liquid animations", Kind::Toggle(true))
                .detail("Sliders, tiles and the home pill move like water")
                .denial("appearance.liquidAnimations"),
            item("style.closeEffect", "Window close effect", Kind::Choice(&["None", "Fade", "Implode", "Explosion"], 2))
                .from(Source::Words("animations.windowCloseEffect", &["none", "fade", "implode", "explosion"])),
            item("style.shade", "Phone shade", Kind::Choice(&["Fade in", "Glass sheet"], 1))
                .detail("How notifications and quick settings come down on a phone")
                .from(Source::Words("animations.shadeStyle", &["fade", "sheet"])),
            item("style.resetMotion", "Reset animations", Kind::Action("")).from(Source::Own),
        ],
    ).under("Motion"),
    section(
        "Lock screen",
        &[
            item("style.lockLayout", "Customize tablet lock screen", Kind::Opens)
                .detail("Clock place and size, PIN pad side")
                .from(Source::Own),
            item(
                "style.clockStyle",
                "Clock style",
                Kind::Choice(
                    &["Classic", "Editorial", "Stacked", "Compact", "Monospace"],
                    0,
                ),
            )
            .from(Source::Words(
                "lockScreen.clockStyle",
                &["classic", "editorial", "stacked", "compact", "mono"],
            )),
            item(
                "style.systemStatus",
                "Show system status",
                Kind::Toggle(true),
            )
            .denial("lockScreen.showSystemStatus"),
            item(
                "style.lockAnimation",
                "Animate lock screen",
                Kind::Toggle(true),
            )
            .denial("animations.animateLockScreen"),
            item("style.clock", "Clock size", Kind::Slider(0.5))
                .from(Source::Range("lockScreen.clockScale", 0.65, 1.4)),
            item("style.dim", "Dim the wallpaper", Kind::Slider(0.0))
                .from(Source::Range("lockScreen.dimAmount", 0.0, 0.85)),
            item("style.blur", "Blur the wallpaper", Kind::Slider(0.0))
                .from(Source::Range("lockScreen.blurRadius", 0.0, 32.0)),
            item("style.resetLock", "Reset lock screen preferences", Kind::Action("")).from(Source::Own),
        ],
    ).under("Lock screen"),
    lead(&[item("style.resetAppearance", "Reset appearance", Kind::Action("")).from(Source::Own)]),
];
