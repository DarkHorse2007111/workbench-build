//! AppearancePage, ChatBackgroundCard, workspace themes and AccentColorPicker.
use crate::i18n::{t, tf};
use crate::popover::{Align, Anchor, Side, popover};
use crate::settings::{
    SettingsEvent, SettingsView, SliderKind, preferences::UI_SCALE_PERCENTS,
    widgets::secondary_button,
};
use crate::theme::*;
use gpui::{
    AnyElement, Context, Focusable, Role, SharedString, Window, div, linear_color_stop,
    linear_gradient, prelude::*, px, rgb,
};

/// ACCENT_COLOR_PRESETS, after the Default swatch.
pub(crate) const ACCENTS: [(u32, &str); 6] = [
    (0x4da3f5, "Blue"),
    (0x8b5cf6, "Violet"),
    (0xec4899, "Pink"),
    (0xef4444, "Red"),
    (0xf59e0b, "Orange"),
    (0x10b981, "Green"),
];

fn preset_label(label: &'static str) -> &'static str {
    match label {
        "Blue" => t("settings.appearance.preset_blue"),
        "Violet" => t("settings.appearance.preset_violet"),
        "Pink" => t("settings.appearance.preset_pink"),
        "Red" => t("settings.appearance.preset_red"),
        "Orange" => t("settings.appearance.preset_orange"),
        "Green" => t("settings.appearance.preset_green"),
        "Harbor" => t("settings.appearance.preset_harbor"),
        "Moss" => t("settings.appearance.preset_moss"),
        "Ember" => t("settings.appearance.preset_ember"),
        "Orchid" => t("settings.appearance.preset_orchid"),
        "Tidepool" => t("settings.appearance.preset_tidepool"),
        "Dune" => t("settings.appearance.preset_dune"),
        "Rosewood" => t("settings.appearance.preset_rosewood"),
        "Glacier" => t("settings.appearance.preset_glacier"),
        "Arcade" => t("settings.appearance.preset_arcade"),
        "Ink" => t("settings.appearance.preset_ink"),
        "Default" => t("settings.appearance.default"),
        other => other,
    }
}

const EFFECTS: [(&str, &str); 6] = [
    ("none", "settings.appearance.effect_none"),
    ("dither", "settings.appearance.effect_dither"),
    ("ascii", "settings.appearance.effect_ascii"),
    ("halftone", "settings.appearance.effect_halftone"),
    ("scanlines", "settings.appearance.effect_scanlines"),
    ("gradient-blur", "settings.appearance.effect_haze"),
];
fn effect_description(effect: &str) -> &'static str {
    match effect {
        "dither" => t("settings.appearance.effect_dither_desc"),
        "ascii" => t("settings.appearance.effect_ascii_desc"),
        "halftone" => t("settings.appearance.effect_halftone_desc"),
        "scanlines" => t("settings.appearance.effect_scanlines_desc"),
        "gradient-blur" => t("settings.appearance.effect_haze_desc"),
        _ => t("settings.appearance.effect_none_desc"),
    }
}

pub(crate) fn parse_hex(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    (hex.len() == 6)
        .then(|| u32::from_str_radix(hex, 16).ok())
        .flatten()
}

/// Preview the palette's neutral tones and accent at a menu icon's 16px.
pub(crate) fn swatch(surface: u32, panel: u32, solid: u32, accent: u32) -> AnyElement {
    div()
        .relative()
        .size_4()
        .overflow_hidden()
        .rounded(px(4.))
        .border_1()
        .border_color(content(0.15))
        .bg(rgb(surface))
        .child(
            div()
                .absolute()
                .top(px(2.))
                .bottom(px(2.))
                .left(px(4.))
                .right(px(-1.))
                .rounded_l(px(2.))
                .border_1()
                .border_color(rgb(solid))
                .bg(rgb(panel)),
        )
        .child(
            div()
                .absolute()
                .top(px(5.))
                .left(px(7.))
                .size(px(5.))
                .rounded_full()
                .bg(rgb(accent)),
        )
        .into_any_element()
}

impl SettingsView {
    pub(super) fn appearance_page(
        &mut self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let p = self.prefs.clone();
        let inset = !self.ctx.classic;
        let light = p.theme == "light"
            || (p.theme == "system"
                && matches!(
                    cx.window_appearance(),
                    gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight
                ));
        let mut theme = vec![self.row(
            Some("theme"),
            true,
            t("settings.appearance.theme"),
            Some(t("settings.appearance.theme_desc").into()),
            vec![self.segmented(
                "theme",
                t("settings.appearance.theme"),
                &p.theme,
                &[
                    ("system", t("settings.appearance.system")),
                    ("dark", t("settings.appearance.dark")),
                    ("light", t("settings.appearance.light")),
                ],
                cx,
                |this, v, cx| this.update(cx, |p| p.theme = v.into()),
            )],
        )];
        let options = crate::settings::palettes::PALETTES
            .iter()
            .map(|&(id, label, dark, pale)| {
                let palette = if light { pale } else { dark };
                (
                    id.to_owned(),
                    SharedString::from(preset_label(label)),
                    Some(swatch(
                        palette.surface,
                        palette.panel,
                        palette.solid,
                        palette.accent,
                    )),
                )
            })
            .collect();
        theme.push(self.row(
            Some("workspace-theme"),
            false,
            t("settings.appearance.workspace_theme"),
            Some(t("settings.appearance.preset_desc").into()),
            vec![self.select(
                "workspace-theme",
                t("settings.appearance.workspace_theme"),
                &p.workspace_theme,
                options,
                Some(192.),
                cx,
                |this, v, cx| this.update(cx, |p| p.apply_workspace_theme(v)),
            )],
        ));
        #[cfg(target_os = "linux")]
        if cx.compositor_name() == "Wayland" {
            theme.push(self.row(
                Some("wayland-window-decorations"),
                false,
                t("settings.appearance.wayland"),
                Some(t("settings.appearance.wayland_desc").into()),
                vec![self.toggle(
                    "wayland-window-decorations",
                    t("settings.appearance.wayland"),
                    p.wayland_window_decorations,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.wayland_window_decorations = on),
                )],
            ));
        }
        let accent_picker = self.accent_picker(cx);
        theme.push(self.row(
            Some("accent-color"),
            false,
            t("settings.appearance.accent"),
            Some(t("settings.appearance.accent_desc").into()),
            vec![accent_picker],
        ));
        theme.push(self.row(
            Some("diff-colors"),
            false,
            t("settings.appearance.diff"),
            Some(t("settings.appearance.diff_desc").into()),
            vec![self.segmented(
                "diff-colors",
                t("settings.appearance.diff"),
                &p.diff_palette,
                &[
                    ("default", t("settings.appearance.default")),
                    ("colorblind", t("settings.appearance.colorblind")),
                    ("high-contrast", t("settings.appearance.contrast")),
                ],
                cx,
                |this, v, cx| this.update(cx, |p| p.diff_palette = v.into()),
            )],
        ));
        let mut page = vec![self.group(
            None,
            true,
            t("settings.appearance.theme"),
            None,
            None,
            theme,
        )];
        let color = vec![
            self.row(
                Some("hue"),
                true,
                t("settings.appearance.hue"),
                Some(t("settings.appearance.hue_desc").into()),
                vec![self.slider(SliderKind::Hue, format!("{}°", p.theme_hue), false, cx)],
            ),
            self.row(
                Some("saturation"),
                false,
                t("settings.appearance.saturation"),
                Some(t("settings.appearance.saturation_desc").into()),
                vec![self.slider(
                    SliderKind::Saturation,
                    format!("{}%", p.theme_saturation),
                    false,
                    cx,
                )],
            ),
            self.row(
                Some("dark-lightness"),
                false,
                t("settings.appearance.dark_lightness"),
                Some(if light {
                    t("settings.appearance.dark_only").into()
                } else {
                    t("settings.appearance.dark_lightness_desc").into()
                }),
                vec![self.slider(
                    SliderKind::DarkLightness,
                    format!("{}%", p.theme_dark_lightness),
                    light,
                    cx,
                )],
            ),
        ];
        page.push(self.group(
            None,
            false,
            t("settings.appearance.color"),
            None,
            None,
            color,
        ));
        let translucency = vec![
            self.row(
                Some("sidebar-opacity"),
                true,
                t("settings.appearance.sidebar_opacity"),
                Some(t("settings.appearance.sidebar_opacity_desc").into()),
                vec![self.slider(
                    SliderKind::SidebarOpacity,
                    format!("{}%", p.sidebar_opacity),
                    light,
                    cx,
                )],
            ),
            self.row(
                Some("main-pane-glass"),
                false,
                t("settings.appearance.main_glass"),
                Some(t("settings.appearance.main_glass_desc").into()),
                vec![self.toggle(
                    "main-pane-glass",
                    t("settings.appearance.main_glass"),
                    p.body_glass,
                    light,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.body_glass = on),
                )],
            ),
        ];
        page.push(self.group(
            None,
            false,
            t("settings.appearance.translucency"),
            Some(if light {
                t("settings.appearance.translucency_dark").into()
            } else {
                t("settings.appearance.translucency_desc").into()
            }),
            None,
            translucency,
        ));
        page.push(self.chat_background_card(cx));
        let scale_options = UI_SCALE_PERCENTS
            .iter()
            .map(|percent| {
                (
                    percent.to_string(),
                    SharedString::from(format!("{percent}%")),
                    None,
                )
            })
            .collect();
        let mut layout = vec![
            self.row(
                Some("inset-layout"),
                true,
                t("settings.appearance.layout"),
                Some(t("settings.appearance.layout_desc").into()),
                vec![self.segmented(
                    "inset-layout",
                    t("settings.appearance.layout"),
                    if inset { "focused" } else { "classic" },
                    &[
                        ("classic", t("settings.appearance.classic")),
                        ("focused", t("settings.appearance.focused")),
                    ],
                    cx,
                    |_, value, cx| cx.emit(SettingsEvent::NewLayout(value == "focused")),
                )],
            ),
            self.row(
                Some("interface-scale"),
                false,
                t("settings.appearance.scale"),
                Some(t("settings.appearance.scale_desc").into()),
                vec![self.select(
                    "interface-scale",
                    t("settings.appearance.scale"),
                    &p.ui_scale.to_string(),
                    scale_options,
                    None,
                    cx,
                    |this, v, cx| {
                        if let Ok(v) = v.parse() {
                            this.update(cx, |p| p.ui_scale = v)
                        }
                    },
                )],
            ),
            self.row(
                Some("show-excluded-files"),
                false,
                t("settings.appearance.excluded"),
                Some(t("settings.appearance.excluded_desc").into()),
                vec![self.toggle(
                    "show-excluded-files",
                    t("settings.appearance.excluded"),
                    p.show_excluded_files,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.show_excluded_files = on),
                )],
            ),
        ];
        if inset {
            layout.insert(
                1,
                self.row(
                    Some("new-layout-style"),
                    false,
                    t("settings.appearance.style"),
                    Some(if cfg!(target_os = "macos") {
                        t("settings.appearance.style_mac").into()
                    } else {
                        t("settings.appearance.style_other").into()
                    }),
                    vec![self.segmented(
                        "new-layout-style",
                        t("settings.appearance.style"),
                        if self.ctx.new_layout_boxy {
                            "boxy"
                        } else {
                            "rounded"
                        },
                        &[
                            ("rounded", t("settings.appearance.rounded")),
                            ("boxy", t("settings.appearance.boxy")),
                        ],
                        cx,
                        |_, value, cx| cx.emit(SettingsEvent::NewLayoutBoxy(value == "boxy")),
                    )],
                ),
            );
        }
        page.push(self.group(
            None,
            false,
            t("settings.appearance.layout"),
            None,
            None,
            layout,
        ));
        page
    }

    /// AccentColorPicker: Default plus six presets and a custom color.
    fn accent_picker(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let value = self.prefs.accent_color.clone();
        let preset = match &value {
            None => Some(0),
            Some(hex) => ACCENTS
                .iter()
                .position(|(c, _)| Some(*c) == parse_hex(hex))
                .map(|ix| ix + 1),
        };
        let custom = preset
            .is_none()
            .then(|| value.as_deref().and_then(parse_hex))
            .flatten();
        let weak = cx.weak_entity();
        let dot = |selected: bool, color: gpui::Hsla| {
            div()
                .size(px(14.))
                .rounded_full()
                .bg(color)
                .when(selected, |d| d.border_2().border_color(content(0.8)))
        };
        let colors: Vec<(gpui::Hsla, &'static str, Option<String>)> =
            std::iter::once((content(1.), t("settings.appearance.default"), None))
                .chain(ACCENTS.iter().map(|&(c, label)| {
                    (
                        rgb(c).into(),
                        preset_label(label),
                        Some(format!("#{c:06x}")),
                    )
                }))
                .collect();
        div()
            .w(px(192.))
            .relative()
            .child(self.accent_anchor.probe())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .px(px(2.))
                    .children(
                        colors
                            .into_iter()
                            .enumerate()
                            .map(|(ix, (color, label, hex))| {
                                div()
                                    .id(("accent-color", ix))
                                    .debug_selector(move || format!("accent-color-{ix}"))
                                    .role(Role::Button)
                                    .aria_label(label)
                                    .aria_selected(preset == Some(ix))
                                    .size(px(20.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .child(dot(preset == Some(ix), color))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.accent_custom_open = false;
                                        let hex = hex.clone();
                                        this.update(cx, |p| p.accent_color = hex);
                                    }))
                            }),
                    )
                    .child(
                        div()
                            .id("accent-custom")
                            .role(Role::Button)
                            .aria_label(t("settings.appearance.custom_color"))
                            .aria_expanded(self.accent_custom_open)
                            .size(px(20.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .child(
                                div()
                                    .size(px(14.))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .when(custom.is_some() || self.accent_custom_open, |d| {
                                        d.border_2().border_color(content(0.8))
                                    })
                                    .map(|d| match custom {
                                        Some(c) => d.bg(rgb(c)),
                                        None => d.bg(linear_gradient(
                                            135.,
                                            linear_color_stop(rgb(0xff4d4d), 0.),
                                            linear_color_stop(rgb(0x4d6bff), 1.),
                                        )),
                                    }),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.accent_custom_open = !this.accent_custom_open;
                                if this.accent_custom_open {
                                    let text = this
                                        .prefs
                                        .accent_color
                                        .clone()
                                        .unwrap_or_else(|| "#4da3f5".into());
                                    this.accent_custom.update(cx, |i, cx| {
                                        i.set_text(text, cx);
                                        i.select_range(0..i.content.len(), cx);
                                    });
                                    window.focus(&this.accent_custom.focus_handle(cx), cx);
                                }
                                cx.notify();
                            })),
                    ),
            )
            .when(self.accent_custom_open, |d| {
                d.child(
                    popover(
                        "accent-custom-popover",
                        Anchor::Slot(self.accent_anchor.clone()),
                    )
                    .side(Side::Bottom)
                    .align(Align::End)
                    .width(248.)
                    .padding(8.)
                    .on_dismiss(move |_, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.accent_custom_open = false;
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .h(px(30.))
                            .px_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .rounded_md()
                            .border_1()
                            .border_color(content(0.1))
                            .child(
                                div()
                                    .size(px(14.))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(rgb(custom.unwrap_or(0x4da3f5))),
                            )
                            .child(div().flex_1().min_w_0().child(self.accent_custom.clone())),
                    ),
                )
            })
            .into_any_element()
    }

    /// ChatBackgroundCard: the global image behind every chat pane.
    fn chat_background_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.prefs.clone();
        let image = p
            .chat_background
            .clone()
            .filter(|path| std::path::Path::new(path).is_file());
        let empty = p.chat_background_empty;
        let session = p.chat_background_session;
        let preview = div()
            .p_4()
            .child(
                div()
                    .overflow_hidden()
                    .rounded_lg()
                    .border_1()
                    .border_color(content(0.1))
                    .map(|d| match &image {
                        Some(path) => d.child(
                            div()
                                .relative()
                                .h(px(144.))
                                .child(
                                    crate::image_memory::preview(std::path::PathBuf::from(path))
                                        .size_full()
                                        .object_fit(gpui::ObjectFit::Cover)
                                        .opacity(empty as f32 / 100.),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .bottom_2()
                                        .left_2()
                                        .text_size(px(11.))
                                        .text_color(content(0.4))
                                        .child(tf(
                                            "settings.appearance.empty_preview",
                                            &[("empty", &empty.to_string())],
                                        )),
                                ),
                        ),
                        None => d.child(
                            div()
                                .id("choose-chat-background")
                                .role(Role::Button)
                                .aria_label(t("settings.appearance.choose_image"))
                                .h(px(144.))
                                .w_full()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .text_color(content(0.4))
                                .cursor_pointer()
                                .hover(|s| s.bg(content(0.05)).text_color(content(0.7)))
                                .child(icon("image-add", 20.).text_color(content(0.4)))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .child(t("settings.appearance.choose_image")),
                                )
                                .on_click(cx.listener(|_, _, _, cx| {
                                    cx.emit(SettingsEvent::ChooseBackground)
                                })),
                        ),
                    }),
            )
            .when(image.is_some(), |d| {
                d.child(
                    div()
                        .mt_3()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            secondary_button(
                                "change-chat-background",
                                t("settings.appearance.change"),
                                false,
                                false,
                            )
                            .child(t("settings.appearance.change"))
                            .on_click(
                                cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::ChooseBackground)),
                            ),
                        )
                        .child(
                            secondary_button(
                                "remove-chat-background",
                                t("settings.appearance.remove"),
                                true,
                                false,
                            )
                            .child(t("settings.appearance.remove"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.update(cx, |p| p.chat_background = None)
                            })),
                        ),
                )
            })
            .into_any_element();
        let mut rows = vec![preview];
        if image.is_some() {
            rows.push(self.row(
                None,
                false,
                t("settings.appearance.effect"),
                Some(effect_description(&p.chat_background_effect).into()),
                vec![self.segmented(
                    "background-effect",
                    t("settings.appearance.effect"),
                    &p.chat_background_effect,
                    &EFFECTS.map(|(id, label)| (id, t(label))),
                    cx,
                    |this, v, cx| this.update(cx, |p| p.chat_background_effect = v.into()),
                )],
            ));
            rows.push(self.row(
                None,
                false,
                t("settings.appearance.scope"),
                Some(t("settings.appearance.scope_desc").into()),
                vec![self.segmented(
                    "background-scope",
                    t("settings.appearance.scope_label"),
                    &p.chat_background_scope,
                    &[
                        ("empty", t("settings.appearance.empty_only")),
                        ("all", t("settings.appearance.all_sessions")),
                    ],
                    cx,
                    |this, v, cx| this.update(cx, |p| p.chat_background_scope = v.into()),
                )],
            ));
            rows.push(self.row(
                None,
                false,
                t("settings.appearance.empty_visibility"),
                Some(t("settings.appearance.empty_visibility_desc").into()),
                vec![self.slider(SliderKind::BackgroundEmpty, format!("{empty}%"), false, cx)],
            ));
            rows.push(self.row(
                None,
                false,
                t("settings.appearance.session_visibility"),
                Some(t("settings.appearance.session_visibility_desc").into()),
                vec![self.slider(
                    SliderKind::BackgroundSession,
                    format!("{session}%"),
                    false,
                    cx,
                )],
            ));
        }
        self.group(
            Some("chat-background"),
            false,
            t("settings.appearance.background"),
            Some(t("settings.appearance.background_desc").into()),
            None,
            rows,
        )
    }
}
