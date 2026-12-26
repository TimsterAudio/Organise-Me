//! The look: Isobar's chart paper, slate ink and violet pen, with Barlow.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Theme,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// The sidebar and the widget's edge.
    pub paper: Color32,
    /// The list.
    pub sheet: Color32,
    pub grid: Color32,
    pub faint: Color32,
    pub ink: Color32,
    pub ink2: Color32,
    pub trace: Color32,
    pub heat: Color32,
    pub cold: Color32,
    pub warn: Color32,
    pub ok: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

const LIGHT: Palette = Palette {
    dark: false,
    paper: hex(0xe9eee8),
    sheet: hex(0xfbfcfa),
    grid: hex(0xcdd8cb),
    faint: hex(0xdfe6dd),
    ink: hex(0x1c2633),
    ink2: hex(0x5a6570),
    trace: hex(0x5b3a9e),
    heat: hex(0xb3362b),
    cold: hex(0x2a6896),
    warn: hex(0xa8700c),
    ok: hex(0x2f7a3e),
};

const DARK: Palette = Palette {
    dark: true,
    paper: hex(0x131a20),
    sheet: hex(0x19222a),
    grid: hex(0x2f3d48),
    faint: hex(0x25313b),
    ink: hex(0xe6ebee),
    ink2: hex(0x9aa7b2),
    trace: hex(0xb49cf0),
    heat: hex(0xf0806c),
    cold: hex(0x7fb6e4),
    warn: hex(0xe2b04e),
    ok: hex(0x7fcf8b),
};

pub fn pal(ctx: &egui::Context) -> Palette {
    match ctx.theme() {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

fn named(name: &str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(name.into()))
}

pub fn body(size: f32) -> FontId {
    named("regular", size)
}
pub fn medium(size: f32) -> FontId {
    named("medium", size)
}
pub fn semi(size: f32) -> FontId {
    named("semi", size)
}
pub fn display(size: f32) -> FontId {
    named("display", size)
}

fn fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let faces: [(&str, &'static [u8]); 4] = [
        (
            "regular",
            include_bytes!("../assets/fonts/Barlow-Regular.ttf"),
        ),
        (
            "medium",
            include_bytes!("../assets/fonts/Barlow-Medium.ttf"),
        ),
        (
            "semi",
            include_bytes!("../assets/fonts/Barlow-SemiBold.ttf"),
        ),
        (
            "display",
            include_bytes!("../assets/fonts/BarlowCondensed-SemiBold.ttf"),
        ),
    ];
    let fallback = defs.families[&FontFamily::Proportional].clone();
    for (name, bytes) in faces {
        defs.font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        let mut chain = vec![name.to_owned()];
        chain.extend(fallback.iter().cloned());
        defs.families.insert(FontFamily::Name(name.into()), chain);
    }
    if let Some(f) = defs.families.get_mut(&FontFamily::Proportional) {
        f.insert(0, "regular".to_owned());
    }
    ctx.set_fonts(defs);
}

fn style(p: &Palette) -> egui::Style {
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let r = CornerRadius::same(6);
    v.override_text_color = Some(p.ink);
    v.panel_fill = p.sheet;
    v.window_fill = p.sheet;
    v.window_stroke = Stroke::new(1.0, p.grid);
    v.window_corner_radius = r;
    v.menu_corner_radius = r;
    v.extreme_bg_color = p.sheet;
    v.hyperlink_color = p.trace;
    v.selection.bg_fill = p.trace.gamma_multiply(0.25);
    v.selection.stroke = Stroke::new(1.0, p.trace);
    v.text_cursor.stroke = Stroke::new(2.0, p.trace);
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.grid);
    for (state, fill, border) in [
        (&mut w.inactive, p.sheet, p.grid),
        (&mut w.hovered, p.faint, p.ink2),
        (&mut w.active, p.faint, p.trace),
        (&mut w.open, p.faint, p.ink2),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, border);
        state.fg_stroke = Stroke::new(1.5, p.ink);
        state.corner_radius = r;
        state.expansion = 0.0;
    }
    let mut s = egui::Style {
        visuals: v,
        ..Default::default()
    };
    s.text_styles = [
        (TextStyle::Small, body(13.0)),
        (TextStyle::Body, body(15.0)),
        (TextStyle::Button, medium(14.0)),
        (TextStyle::Heading, display(30.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();
    s.spacing.item_spacing = egui::vec2(8.0, 6.0);
    s.spacing.button_padding = egui::vec2(10.0, 5.0);
    s.spacing.interact_size.y = 28.0;
    s.interaction.selectable_labels = false;
    s.url_in_tooltip = false;
    s
}

pub fn install(ctx: &egui::Context, choice: &str) {
    fonts(ctx);
    ctx.set_style_of(Theme::Light, style(&LIGHT));
    ctx.set_style_of(Theme::Dark, style(&DARK));
    set_theme(ctx, choice);
}

pub fn set_theme(ctx: &egui::Context, choice: &str) {
    ctx.set_theme(match choice {
        "light" => egui::ThemePreference::Light,
        "dark" => egui::ThemePreference::Dark,
        _ => egui::ThemePreference::System,
    });
}
