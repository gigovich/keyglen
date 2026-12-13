use crate::{
    actions::{self, ACTIONS, GROUPS, MODIFIERS, default_action, name},
    board,
    smartset::Binding,
    theme::*,
};
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Remap,
    Tap,
    Macro,
}

pub struct Editor {
    pub pos: &'static str,
    mode: Mode,
    search: String,
    group: Option<&'static str>,
    tap: String,
    hold: String,
    ms: u16,
    sequence: String,
    text: String,
    insert: String,
    modifiers: Vec<String>,
    speed: u8,
    repeat: u8,
    delay: u16,
    old_macro: Option<Binding>,
}

pub struct Edit {
    pub old: Option<Binding>,
    pub new: Option<Binding>,
}

fn action_picker(ui: &mut Ui, label: &str, token: &mut String) {
    ComboBox::from_id_salt(label)
        .width(ui.available_width())
        .selected_text(name(token))
        .show_ui(ui, |ui| {
            for group in GROUPS {
                caption(ui, &group.to_uppercase());
                for a in ACTIONS.iter().filter(|a| a.group == group) {
                    if ui
                        .selectable_label(token == a.token, name(a.token))
                        .clicked()
                    {
                        *token = a.token.into();
                    }
                }
            }
        });
}

fn prefix(token: &str, kind: char) -> Option<u8> {
    token
        .strip_prefix(kind)?
        .parse::<u8>()
        .ok()
        .filter(|n| (1..=9).contains(n))
}

impl Editor {
    pub fn new(pos: &'static str, layer: usize, bindings: &[Binding]) -> Self {
        let mut editor = Self {
            pos,
            mode: Mode::Remap,
            search: String::new(),
            group: None,
            tap: default_action(pos, layer).into(),
            hold: "lctr".into(),
            ms: 250,
            sequence: String::new(),
            text: String::new(),
            insert: "ent".into(),
            modifiers: Vec::new(),
            speed: 0,
            repeat: 1,
            delay: 100,
            old_macro: None,
        };
        if let Some(b) = bindings.iter().find(|b| matches!(b, Binding::Macro { .. })) {
            editor.load_macro(Some(b));
            editor.mode = Mode::Macro;
        }
        for b in bindings {
            match b {
                Binding::Remap(a) => {
                    editor.tap = a.clone();
                    editor.mode = Mode::Remap;
                }
                Binding::TapHold(t, ms, h) => {
                    editor.tap = t.clone();
                    editor.ms = *ms;
                    editor.hold = h.clone();
                    editor.mode = Mode::Tap;
                }
                _ => (),
            }
        }
        editor
    }

    fn load_macro(&mut self, binding: Option<&Binding>) {
        self.old_macro = binding.cloned();
        self.sequence.clear();
        self.text.clear();
        self.modifiers.clear();
        self.speed = 0;
        self.repeat = 1;
        if let Some(Binding::Macro { modifiers, actions }) = binding {
            self.modifiers.clone_from(modifiers);
            let mut rest = actions.as_slice();
            while let Some(first) = rest.first() {
                if let Some(s) = prefix(first, 's') {
                    self.speed = s;
                } else if let Some(x) = prefix(first, 'x') {
                    self.repeat = x;
                } else {
                    break;
                }
                rest = &rest[1..];
            }
            self.sequence = rest.join(" ");
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        layer: usize,
        bindings: &[Binding],
    ) -> Result<Option<Edit>, String> {
        let direct = bindings
            .iter()
            .find(|b| !matches!(b, Binding::Macro { .. }));
        ui.horizontal(|ui| {
            board::preview(ui, self.pos);
            ui.add_space(4.);
            ui.vertical(|ui| {
                ui.heading(board::position(self.pos));
                let default = default_action(self.pos, layer);
                note(
                    ui,
                    if default == "null" {
                        "Unassigned by default".into()
                    } else {
                        format!("Default: {}", name(default))
                    },
                );
            });
        });
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for (m, label, w) in [
                (Mode::Remap, "Remap", 83.),
                (Mode::Tap, "Tap & hold", 109.),
                (Mode::Macro, "Macro", 82.),
            ] {
                if tab(ui, label, self.mode == m, w) {
                    self.mode = m;
                }
            }
        });
        ui.separator();
        let current = match self.mode {
            Mode::Macro => self.old_macro.as_ref(),
            _ => direct,
        };
        if let Some(b) = current {
            let mut reset = false;
            ui.horizontal(|ui| {
                let summary = board::summary(b);
                ui.add_sized(
                    [ui.available_width() - 78., 21.],
                    Label::new(RichText::new(&summary).color(board::binding_color(b))).truncate(),
                )
                .on_hover_text(summary);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    reset = ui
                        .small_button(if self.mode == Mode::Macro {
                            "Delete"
                        } else {
                            "Reset"
                        })
                        .clicked();
                });
            });
            if reset {
                return Ok(Some(Edit {
                    old: Some(b.clone()),
                    new: None,
                }));
            }
        }
        match self.mode {
            Mode::Remap => Ok(self.remap(ui).map(|a| Edit {
                old: direct.cloned(),
                new: Some(Binding::Remap(a)),
            })),
            Mode::Tap => Ok(self.tap_hold(ui).map(|b| Edit {
                old: direct.cloned(),
                new: Some(b),
            })),
            Mode::Macro => Ok(self.macro_panel(ui, bindings)?.map(|b| Edit {
                old: self.old_macro.clone(),
                new: Some(b),
            })),
        }
    }

    fn remap(&mut self, ui: &mut Ui) -> Option<String> {
        caption(ui, "ASSIGN AN ACTION");
        ui.add_sized(
            [ui.available_width(), 34.],
            TextEdit::singleline(&mut self.search)
                .hint_text("Search actions or tokens…")
                .margin(Margin::symmetric(10, 7)),
        );
        let q = self.search.trim().to_ascii_lowercase();
        if q.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(5., 5.);
                ui.spacing_mut().button_padding = vec2(8., 4.);
                ui.spacing_mut().interact_size.y = 26.;
                ui.selectable_value(&mut self.group, None, RichText::new("All").size(13.));
                for g in GROUPS {
                    ui.selectable_value(&mut self.group, Some(g), RichText::new(g).size(13.));
                }
            });
        }
        let mut picked = None;
        ScrollArea::vertical()
            .id_salt("palette")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut any = false;
                for g in GROUPS {
                    if q.is_empty() && self.group.is_some_and(|x| x != g) {
                        continue;
                    }
                    let mut items = ACTIONS
                        .iter()
                        .filter(|a| {
                            a.group == g
                                && (q.is_empty()
                                    || a.token.contains(&q)
                                    || a.label.to_ascii_lowercase().contains(&q))
                        })
                        .peekable();
                    if items.peek().is_none() {
                        continue;
                    }
                    any = true;
                    ui.add_space(2.);
                    caption(ui, &g.to_uppercase());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6., 6.);
                        ui.spacing_mut().button_padding = vec2(3., 5.);
                        let width = (ui.available_width() - 7.) / 2.;
                        for a in items {
                            let res = ui
                                .add_sized(
                                    [width, 34.],
                                    Button::new(RichText::new(name(a.token)).size(14.)),
                                )
                                .on_hover_text(format!("[{}]", a.token));
                            if res.clicked() {
                                picked = Some(a.token.to_owned());
                            }
                        }
                    });
                }
                if !any {
                    note(ui, "No matching actions");
                }
            });
        picked
    }

    fn tap_hold(&mut self, ui: &mut Ui) -> Option<Binding> {
        caption(ui, "ON TAP");
        action_picker(ui, "tap", &mut self.tap);
        caption(ui, "ON HOLD");
        action_picker(ui, "hold", &mut self.hold);
        caption(ui, "HOLD THRESHOLD");
        ui.add(Slider::new(&mut self.ms, 1..=999).suffix(" ms"));
        note(
            ui,
            "A hold starts after this delay. Try 250 ms first, especially on a thumb key.",
        );
        ui.add_space(4.);
        ui.add_sized([ui.available_width(), 36.], primary("Apply tap & hold"))
            .clicked()
            .then(|| Binding::TapHold(self.tap.clone(), self.ms, self.hold.clone()))
    }

    fn append(&mut self, s: &str) {
        if !self.sequence.is_empty() {
            self.sequence.push(' ');
        }
        self.sequence.push_str(s);
    }

    fn macro_panel(
        &mut self,
        ui: &mut Ui,
        bindings: &[Binding],
    ) -> Result<Option<Binding>, String> {
        if MODIFIERS.contains(&self.pos) {
            note(
                ui,
                "Choose a non-modifier key as the trigger. Add Ctrl, Alt, Shift or Super as a co-trigger.",
            );
            return Ok(None);
        }
        ScrollArea::vertical().id_salt("macro").auto_shrink([false,false]).show(ui,|ui| {
            if bindings.iter().any(|b| matches!(b,Binding::Macro{..})) {
                let selected=self.old_macro.as_ref().map_or_else(||"New macro".into(),board::summary);
                ComboBox::from_id_salt("trigger").width(ui.available_width()).selected_text(selected).show_ui(ui,|ui| {
                    for b in bindings.iter().filter(|b| matches!(b,Binding::Macro{..})) {
                        if ui.selectable_label(Some(b)==self.old_macro.as_ref(),board::summary(b)).clicked() { self.load_macro(Some(b)); }
                    }
                    if ui.button("+  New macro").clicked() { self.load_macro(None); }
                });
            }
            caption(ui,"CO-TRIGGERS");
            for set in MODIFIERS.chunks(4) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x=4.;
                    ui.spacing_mut().button_padding.x=5.;
                    for &m in set {
                        let on=self.modifiers.iter().any(|s| s==m);
                        let side=if m.starts_with('l') {"L"} else {"R"};
                        if ui.selectable_label(on,RichText::new(format!("{side} {}",actions::cap(m))).size(13.)).clicked() {
                            if on { self.modifiers.retain(|s|s!=m); }
                            else if self.modifiers.len()<4 { self.modifiers.push(m.into()); }
                            else { return Err("Use at most four co-triggers."); }
                        }
                    }
                    Ok(())
                }).inner?;
            }
            caption(ui,"SEQUENCE");
            ui.add(TextEdit::multiline(&mut self.sequence).font(TextStyle::Monospace).desired_width(f32::INFINITY).desired_rows(3).hint_text("-lctr c +lctr"));
            note(ui,"Space-separated tokens. Use − for down, + for up, e.g. -lctr c +lctr.");
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut self.text).hint_text("Type text to append").desired_width(ui.available_width()-74.));
                if ui.button("Add").clicked() {
                    self.append(&actions::text_tokens(&self.text)?.join(" ")); self.text.clear();
                }
                Ok::<_,String>(())
            }).inner?;
            action_picker(ui,"insert",&mut self.insert);
            ui.horizontal(|ui| {
                for (label,prefix) in [("+ Tap",""),("+ Down","-"),("+ Up","+")] {
                    if ui.button(label).clicked() { self.append(&format!("{prefix}{}",self.insert)); }
                }
            });
            ui.horizontal(|ui| {
                ui.add(DragValue::new(&mut self.delay).range(1..=999).suffix(" ms"));
                if ui.button("+ Delay").clicked() { self.append(&format!("d{:03}",self.delay)); }
                if ui.button("+ Random").clicked() { self.append("dran"); }
            });
            ui.horizontal(|ui| {
                ui.label("Speed"); ui.add(DragValue::new(&mut self.speed).range(0..=9)).on_hover_text("0 = keyboard default");
                ui.label("Repeat"); ui.add(DragValue::new(&mut self.repeat).range(1..=9));
            });
            if ui.add_sized([ui.available_width(),36.],primary("Apply macro")).clicked() {
                let next=self.build_macro()?;
                if self.old_macro.is_none() && bindings.iter().any(|b| matches!(b,Binding::Macro{modifiers,..} if modifiers.len()==self.modifiers.len() && modifiers.iter().all(|m|self.modifiers.contains(m)))) {
                    return Err("That trigger already exists. Choose its macro above to edit it.".into());
                }
                return Ok(Some(next));
            }
            Ok(None)
        }).inner
    }

    fn build_macro(&self) -> Result<Binding, String> {
        if self.sequence.trim().is_empty() {
            return Err("Add an action first.".into());
        }
        if matches!(self.pos, "lfn" | "rfn" | "kp") && self.modifiers.is_empty() {
            return Err("Layer keys need a co-trigger.".into());
        }
        let mut actions = Vec::new();
        if self.speed > 0 {
            actions.push(format!("s{}", self.speed));
        }
        if self.repeat > 1 {
            actions.push(format!("x{}", self.repeat));
        }
        let mut pressed = Vec::new();
        for s in self.sequence.split_whitespace() {
            let t = s.to_ascii_lowercase();
            let key = t.strip_prefix(['-', '+']).unwrap_or(&t);
            let delay = t == "dran"
                || (t.len() == 4
                    && t.strip_prefix('d')
                        .is_some_and(|v| v.bytes().all(|c| c.is_ascii_digit()) && v != "000"));
            if !delay && !ACTIONS.iter().any(|a| a.token == key) {
                return Err(format!("Unknown macro token: {s}"));
            }
            if t.starts_with('-') {
                pressed.push(key.to_owned());
            }
            if t.starts_with('+') {
                let i = pressed
                    .iter()
                    .position(|p| p == key)
                    .ok_or_else(|| format!("{key} needs a downstroke before release."))?;
                pressed.remove(i);
            }
            actions.push(t);
        }
        if let Some(s) = pressed.last() {
            return Err(format!("Add +{s} to release the key."));
        }
        Ok(Binding::Macro {
            modifiers: self.modifiers.clone(),
            actions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn macro_reopens_with_prefixes_and_rejects_stuck_keys() {
        let b = Binding::Macro {
            modifiers: vec!["lalt".into()],
            actions: ["s8", "x3", "-lctr", "v", "+lctr", "d025", "dran"]
                .map(String::from)
                .into(),
        };
        let mut ed = Editor::new("hk1", 0, std::slice::from_ref(&b));
        assert_eq!(ed.build_macro().unwrap(), b);
        for bad in ["+lctr", "-lctr a", "d000", "d-20", "a}{b"] {
            ed.sequence = bad.into();
            assert!(ed.build_macro().is_err());
        }
    }
}
