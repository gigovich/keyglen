use crate::{
    actions::{cap, default_action, name},
    smartset::Binding,
    theme::*,
};
use eframe::egui::*;
use std::collections::HashMap;

pub type Map = HashMap<String, Vec<Binding>>;
const LEFT: [&str; 5] = [
    "eql 1 2 3 4 5 kp",
    "tab q w e r t hk1",
    "esc a s d f g hk2",
    "lshf z x c v b",
    "lfn grav caps left rght",
];
const RIGHT: [&str; 5] = [
    "ss 6 7 8 9 0 hyph",
    "hk3 y u i o p bsls",
    "hk4 h j k l scol apos",
    "n m comm perd fsls rshf",
    "up down obrk cbrk rfn",
];
const STAGGER: [f32; 7] = [0.26, 0.22, 0.08, 0., 0.08, 0.18, 0.25];
const THUMBS: [(&str, f32, f32, f32); 12] = [
    ("lctr", 5., 5.18, 1.),
    ("lalt", 6., 5.4, 1.),
    ("rwin", 8., 5.4, 1.),
    ("rctr", 9., 5.18, 1.),
    ("bspc", 4., 6., 2.),
    ("del", 5., 6.18, 2.),
    ("home", 6., 6.4, 1.),
    ("end", 6., 7.4, 1.),
    ("pgup", 8., 6.4, 1.),
    ("pgdn", 8., 7.4, 1.),
    ("ent", 9., 6.18, 2.),
    ("spc", 10., 6., 2.),
];

pub fn position(pos: &str) -> String {
    match pos {
        "hk1" | "hk2" | "hk3" | "hk4" => format!("Hotkey {}", &pos[2..]),
        "lfn" => "Left Fn".into(),
        "rfn" => "Right Fn".into(),
        "kp" => "Keypad".into(),
        "pedl" => "Foot pedal".into(),
        _ => name(pos),
    }
}

pub fn binding_color(b: &Binding) -> Color32 {
    match b {
        Binding::Remap(_) => BLUE,
        Binding::TapHold(..) => AMBER,
        Binding::Macro { .. } => LILAC,
    }
}

pub fn summary(b: &Binding) -> String {
    match b {
        Binding::Remap(a) => name(a),
        Binding::TapHold(a, ms, h) => format!("{} / {} after {ms} ms", name(a), name(h)),
        Binding::Macro { modifiers, actions } => {
            let mut prefix = modifiers
                .iter()
                .map(|s| {
                    let side = if s.starts_with('l') { "L" } else { "R" };
                    format!("{side}{}", cap(s))
                })
                .collect::<Vec<_>>();
            let unit = if actions.len() == 1 { "step" } else { "steps" };
            prefix.push(format!("Macro · {} {unit}", actions.len()));
            prefix.join(" + ")
        }
    }
}

fn keycap(
    p: &Painter,
    rect: Rect,
    text: &str,
    selected: bool,
    hover: bool,
    tint: Option<Color32>,
    special: bool,
) {
    let color = if selected { WELL } else { tint.unwrap_or(TEXT) };
    let top = if selected {
        MINT
    } else if hover {
        HOVER
    } else if tint.is_some() {
        Color32::from_rgb(49, 55, 73)
    } else if special {
        FILL
    } else {
        Color32::from_rgb(49, 56, 69)
    };
    let depth = (rect.width() * 0.105).clamp(3., 6.);
    let face = Rect::from_min_max(rect.min, rect.max - vec2(0., depth));
    p.rect_filled(
        rect.translate(vec2(0., 2.)),
        7.,
        Color32::from_black_alpha(120),
    );
    p.rect_filled(
        rect,
        7.,
        if selected {
            Color32::from_rgb(51, 143, 123)
        } else {
            Color32::from_rgb(30, 35, 44)
        },
    );
    p.rect_filled(face, 7., top);
    p.rect_stroke(
        face,
        7.,
        Stroke::new(
            1.0_f32,
            if hover {
                MINT
            } else {
                Color32::from_white_alpha(23)
            },
        ),
        StrokeKind::Inside,
    );
    let n = text.chars().count() as f32;
    let size = (rect.width() * 0.36)
        .min(19.)
        .min((rect.width() - 5.) / (n * 0.56))
        .max(9.);
    p.text(
        face.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(size),
        color,
    );
    if let Some(c) = tint {
        p.circle_filled(
            face.right_top() + vec2(-6., 6.),
            2.3,
            if selected { PINE } else { c },
        );
    }
}

pub fn preview(ui: &mut Ui, pos: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(62., 61.), Sense::hover());
    keycap(ui.painter(), r, &cap(pos), true, false, None, false);
}

pub fn keyboard(
    ui: &mut Ui,
    map: &Map,
    layer: usize,
    selected: Option<&str>,
    leds: [Color32; 6],
) -> Option<&'static str> {
    let mut clicked = None;
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 14., WELL);
    p.rect_stroke(rect, 14., Stroke::new(1.0_f32, EDGE), StrokeKind::Inside);
    for x in 1..(rect.width() / 20.) as i32 {
        for y in 1..(rect.height() / 20.) as i32 {
            p.circle_filled(
                rect.min + vec2(x as f32, y as f32) * 20.,
                0.85,
                Color32::from_white_alpha(16),
            );
        }
    }
    let unit = ((rect.width() - 30.) / 15.).min((rect.height() - 28.) / 8.4);
    let origin = rect.center() - vec2(7.5, 4.2) * unit;
    let mut key = |pos: &'static str, x: f32, y: f32, h: f32| {
        let r = Rect::from_min_size(origin + vec2(x, y) * unit, vec2(1., h) * unit)
            .shrink(unit * 0.048);
        let editable = selected.is_some() && pos != "ss";
        let res = ui.interact(
            r,
            Id::new(("key", pos)),
            if editable {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        if res.clicked() && editable {
            clicked = Some(pos);
        }
        let bindings = map.get(pos).map(Vec::as_slice).unwrap_or_default();
        let primary = bindings
            .iter()
            .find(|b| !matches!(b, Binding::Macro { .. }))
            .or(bindings.first());
        let factory = default_action(pos, layer);
        let label = match primary {
            Some(Binding::Remap(a) | Binding::TapHold(a, ..)) => cap(a),
            Some(Binding::Macro { .. }) => "Macro".into(),
            None => cap(if factory == "null" { pos } else { factory }),
        };
        let tint = primary.map(binding_color);
        keycap(
            &p,
            r,
            &label,
            selected == Some(pos),
            editable && res.hovered(),
            tint,
            pos.len() > 1,
        );
        if res.hovered() {
            if editable {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            res.on_hover_ui(|ui| {
                ui.strong(position(pos));
                if pos == "ss" {
                    note(ui, "Reserved by the keyboard");
                } else if bindings.is_empty() {
                    note(
                        ui,
                        format!(
                            "Default: {}",
                            if factory == "null" {
                                "Unassigned".into()
                            } else {
                                name(factory)
                            }
                        ),
                    );
                }
                for b in bindings {
                    ui.colored_label(binding_color(b), summary(b));
                }
            });
        }
    };
    for row in 0..5 {
        for (i, pos) in LEFT[row].split_whitespace().enumerate() {
            key(pos, i as f32, row as f32 + STAGGER[i], 1.);
        }
        for (i, pos) in RIGHT[row].split_whitespace().rev().enumerate() {
            key(pos, (14 - i) as f32, row as f32 + STAGGER[i], 1.);
        }
    }
    for (pos, x, y, h) in THUMBS {
        key(pos, x, y, h);
    }
    key("pedl", 13.3, 6.55, 1.);
    p.text(
        origin + vec2(13.8, 7.75) * unit,
        Align2::CENTER_CENTER,
        "FS360",
        FontId::monospace(11.),
        MUTED,
    );
    for (i, c) in leds.into_iter().enumerate() {
        let at = origin + vec2([5.55, 6.10, 6.65, 8.35, 8.90, 9.45][i], 4.66) * unit;
        p.circle_filled(at, unit * 0.155, EDGE);
        p.circle_filled(at, unit * 0.10, c);
        if c != Color32::BLACK {
            p.circle_filled(at, unit * 0.215, c.gamma_multiply(0.1));
        }
    }
    clicked
}

pub fn legend(ui: &mut Ui, map: &Map) {
    ui.horizontal(|ui| {
        for (c, category) in [(BLUE, "Remap"), (AMBER, "Tap & hold"), (LILAC, "Macro")] {
            let (r, _) = ui.allocate_exact_size(vec2(9., 9.), Sense::hover());
            ui.painter().circle_filled(r.center(), 4., c);
            note(ui, category);
            ui.add_space(9.);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            note(
                ui,
                match map.len() {
                    0 => "Default layer".into(),
                    1 => "1 custom key".into(),
                    n => format!("{n} custom keys"),
                },
            );
        });
    });
}
