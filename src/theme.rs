use eframe::egui::{self, *};

pub const BG: Color32 = Color32::from_rgb(17, 20, 26);
pub const PANEL: Color32 = Color32::from_rgb(25, 29, 37);
pub const WELL: Color32 = Color32::from_rgb(13, 16, 22);
pub const EDGE: Color32 = Color32::from_rgb(49, 56, 68);
pub const FILL: Color32 = Color32::from_rgb(38, 44, 55);
pub const HOVER: Color32 = Color32::from_rgb(57, 66, 81);
pub const TEXT: Color32 = Color32::from_rgb(237, 241, 248);
pub const MUTED: Color32 = Color32::from_rgb(162, 173, 192);
pub const MINT: Color32 = Color32::from_rgb(107, 233, 201);
pub const PINE: Color32 = Color32::from_rgb(31, 67, 64);
pub const AMBER: Color32 = Color32::from_rgb(255, 192, 113);
pub const LILAC: Color32 = Color32::from_rgb(185, 159, 255);
pub const BLUE: Color32 = Color32::from_rgb(129, 185, 255);
pub const LAYER_NAMES: [&str; 5] = ["Base", "Keypad", "Fn 1", "Fn 2", "Fn 3"];

pub fn configure(ctx: &Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("/usr/share/fonts/truetype/lato/Lato-Medium.ttf") {
        fonts
            .font_data
            .insert("lato".into(), FontData::from_owned(bytes).into());
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "lato".into());
        ctx.set_fonts(fonts);
    }
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8., 9.);
        s.spacing.button_padding = vec2(12., 7.);
        s.spacing.interact_size.y = 32.;
        s.spacing.combo_height = 320.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(22.));
        let v = &mut s.visuals;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0_f32, EDGE);
        v.extreme_bg_color = WELL;
        v.faint_bg_color = FILL;
        v.selection = egui::style::Selection {
            bg_fill: PINE,
            stroke: Stroke::new(1.0_f32, MINT),
        };
        v.hyperlink_color = MINT;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, EDGE);
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        for (widget, fill) in [
            (&mut v.widgets.inactive, FILL),
            (&mut v.widgets.hovered, HOVER),
            (&mut v.widgets.active, PINE),
            (&mut v.widgets.open, PINE),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::NONE;
            widget.fg_stroke.color = TEXT;
            widget.corner_radius = CornerRadius::same(7);
            widget.expansion = 0.;
        }
    });
}

pub fn caption(ui: &mut Ui, label: &str) {
    ui.label(
        RichText::new(label)
            .size(12.)
            .extra_letter_spacing(1.1)
            .color(MUTED)
            .strong(),
    );
}

pub fn note(ui: &mut Ui, label: impl Into<String>) {
    ui.label(RichText::new(label).size(14.).color(MUTED));
}

pub fn primary(label: &str) -> Button<'_> {
    Button::new(RichText::new(label).strong().color(WELL))
        .fill(MINT)
        .min_size(vec2(100., 35.))
}

pub fn tab(ui: &mut Ui, label: &str, active: bool, width: f32) -> bool {
    let text = RichText::new(label)
        .color(if active { MINT } else { MUTED })
        .strong();
    ui.add_sized(
        [width, 33.],
        Button::new(text)
            .frame(active)
            .fill(if active { PINE } else { Color32::TRANSPARENT }),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .clicked()
}

const BARS: [(usize, usize, usize); 6] = [
    (8, 22, 22),
    (16, 14, 31),
    (24, 19, 32),
    (34, 19, 32),
    (42, 14, 31),
    (50, 22, 22),
];

pub fn brand(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.), Sense::hover());
    for (x, y, h) in BARS {
        let pos = rect.min + vec2(x as f32, y as f32) * 0.625;
        ui.painter().rect_filled(
            Rect::from_min_size(pos, vec2(3.75, h as f32 * 0.625)),
            2.,
            MINT,
        );
    }
    ui.label(RichText::new("Keyglen").size(22.).strong());
}

pub fn icon() -> IconData {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            let on = BARS
                .iter()
                .any(|&(l, t, h)| (l..l + 6).contains(&x) && (t..t + h).contains(&y));
            rgba.extend_from_slice(&if on { MINT } else { BG }.to_array());
        }
    }
    IconData {
        rgba,
        width: 64,
        height: 64,
    }
}
