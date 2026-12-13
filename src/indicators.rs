use crate::{
    smartset::{self, Led},
    theme::*,
};
use eframe::egui::*;

const FUNCTIONS: [(&str, &str); 6] = [
    ("caps", "Caps Lock"),
    ("nmlk", "Num Lock"),
    ("sclk", "Scroll Lock"),
    ("prof", "Active profile"),
    ("layer", "Active layer"),
    ("null", "Off"),
];
const LAYERS: [&str; 5] = ["layd", "layk", "lay1", "lay2", "lay3"];
const DEFAULTS: [[u8; 3]; 5] = [
    [0, 0, 0],
    [0, 0, 255],
    [255, 255, 255],
    [0, 255, 0],
    [255, 0, 0],
];

pub fn colors(text: &str, layer: usize) -> [Color32; 6] {
    std::array::from_fn(|i| {
        let leds = smartset::lights(text, i as u8 + 1);
        let rgb = leds
            .iter()
            .rev()
            .find(|led| led.function == LAYERS[layer] || !led.function.starts_with("lay"))
            .filter(|led| led.function != "null")
            .map_or([0; 3], |led| led.color);
        Color32::from_rgb(rgb[0], rgb[1], rgb[2])
    })
}

pub fn panel(ui: &mut Ui, text: &str, selected: &mut u8, layer: usize) -> Option<String> {
    ui.heading("Indicator lights");
    note(
        ui,
        "Choose a light on either half. The preview shows lock indicators in their on state.",
    );
    let preview = colors(text, layer);
    ui.columns(2, |cols| {
        for (i, ui) in cols.iter_mut().enumerate() {
            caption(ui, if i == 0 { "LEFT" } else { "RIGHT" });
            ui.horizontal(|ui| {
                for j in 0..3 {
                    let index = i * 3 + j;
                    let number = index as u8 + 1;
                    let (r, res) = ui.allocate_exact_size(vec2(38., 46.), Sense::click());
                    if res.clicked() {
                        *selected = number;
                    }
                    let on = *selected == number;
                    ui.painter().rect_filled(
                        r,
                        7.,
                        if on {
                            PINE
                        } else if res.hovered() {
                            HOVER
                        } else {
                            FILL
                        },
                    );
                    let center = r.center_top() + vec2(0., 14.);
                    ui.painter().circle_filled(center, 7., WELL);
                    ui.painter().circle_filled(center, 5.5, preview[index]);
                    ui.painter().text(
                        r.center_bottom() - vec2(0., 5.),
                        Align2::CENTER_BOTTOM,
                        number.to_string(),
                        FontId::monospace(12.),
                        if on { MINT } else { MUTED },
                    );
                }
            });
        }
    });
    ui.separator();
    let original = smartset::lights(text, *selected);
    let mut function = original.first().map_or("null", |l| {
        if l.function.starts_with("lay") {
            "layer"
        } else {
            &l.function
        }
    });
    caption(ui, &format!("INDICATOR {}", selected));
    ComboBox::from_id_salt("function")
        .width(ui.available_width())
        .selected_text(
            FUNCTIONS
                .iter()
                .find(|f| f.0 == function)
                .map_or(function, |f| f.1),
        )
        .show_ui(ui, |ui| {
            for (token, label) in FUNCTIONS {
                ui.selectable_value(&mut function, token, label);
            }
        });
    let mut changed = false;
    let mut lights = Vec::new();
    if function == "layer" {
        for (i, token) in LAYERS.into_iter().enumerate() {
            let mut color = original
                .iter()
                .find(|led| led.function == token)
                .map_or(DEFAULTS[i], |led| led.color);
            changed |= color_row(ui, LAYER_NAMES[i], &mut color);
            lights.push(Led {
                function: token.into(),
                color,
            });
        }
    } else {
        let mut color = original
            .first()
            .filter(|l| l.function != "null" && !l.function.starts_with("lay"))
            .map_or([255; 3], |l| l.color);
        if function != "null" {
            changed |= color_row(ui, "Color", &mut color);
        } else {
            color = [0; 3];
        }
        lights.push(Led {
            function: function.into(),
            color,
        });
    }
    if function != "null" {
        note(
            ui,
            "Select a swatch to edit RGB values. Black turns the light off.",
        );
    }
    let previous = original.first().map_or("null", |l| {
        if l.function.starts_with("lay") {
            "layer"
        } else {
            &l.function
        }
    });
    (changed || previous != function).then(|| smartset::set_lights(text, *selected, &lights))
}

fn color_row(ui: &mut Ui, label: &str, color: &mut [u8; 3]) -> bool {
    ui.horizontal(|ui| {
        ui.add_sized([78., 32.], Label::new(label));
        let changed = ui.color_edit_button_srgb(color).changed();
        ui.monospace(format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2]));
        changed
    })
    .inner
}
