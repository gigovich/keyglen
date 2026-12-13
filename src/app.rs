use crate::{
    board,
    editor::Editor,
    indicators, smartset,
    storage::{self, Profile, Session},
    theme::*,
};
use eframe::egui::*;
use std::{collections::VecDeque, path::PathBuf};

enum Next {
    Open(PathBuf, u8),
    Quit,
}
enum Dialog {
    Confirm(Next),
    Folder {
        import: bool,
        path: String,
        number: u8,
    },
    Files,
    Message(String, String),
}

pub struct App {
    local: PathBuf,
    session: Session,
    profile: Profile,
    undo: VecDeque<Profile>,
    redo: Vec<Profile>,
    layer: usize,
    map: board::Map,
    editor: Editor,
    lighting: bool,
    indicator: u8,
    dialog: Option<Dialog>,
    status: String,
    closing: bool,
}

impl App {
    pub fn new(folder: Option<PathBuf>) -> Result<Self, String> {
        let local = storage::local()?;
        let mut dialog = None;
        let session = match folder.or_else(storage::discover) {
            Some(root) => match Session::open(&root, 1) {
                Ok(s) => s,
                Err(e) => {
                    dialog = Some(Dialog::Message("Opened offline workspace".into(), e));
                    Session::open(&local, 1)?
                }
            },
            None => Session::open(&local, 1)?,
        };
        let profile = session.saved.clone();
        let map = smartset::bindings(&profile.layout, 0);
        let editor = Editor::new("hk1", 0, map.get("hk1").map_or(&[], Vec::as_slice));
        Ok(Self {
            local,
            session,
            profile,
            undo: VecDeque::new(),
            redo: Vec::new(),
            layer: 0,
            map,
            editor,
            lighting: false,
            indicator: 1,
            dialog,
            status: String::new(),
            closing: false,
        })
    }

    fn dirty(&self) -> bool {
        self.profile != self.session.saved
    }
    fn offline(&self) -> bool {
        self.session.root == self.local
    }
    fn error(&mut self, e: String) {
        self.dialog = Some(Dialog::Message("Could not complete action".into(), e));
    }
    fn select(&mut self, pos: &'static str) {
        self.editor = Editor::new(
            pos,
            self.layer,
            self.map.get(pos).map_or(&[], Vec::as_slice),
        );
    }
    fn refresh(&mut self) {
        self.map = smartset::bindings(&self.profile.layout, self.layer);
        self.select(self.editor.pos);
        self.status.clear();
    }
    fn change(&mut self, next: Profile) {
        if next == self.profile {
            return;
        }
        if self.undo.len() == 64 {
            self.undo.pop_front();
        }
        self.undo
            .push_back(std::mem::replace(&mut self.profile, next));
        self.redo.clear();
        self.refresh();
    }
    fn undo(&mut self) {
        if let Some(prev) = self.undo.pop_back() {
            self.redo.push(std::mem::replace(&mut self.profile, prev));
            self.refresh();
        }
    }
    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo
                .push_back(std::mem::replace(&mut self.profile, next));
            self.refresh();
        }
    }
    fn save(&mut self) -> bool {
        if !self.dirty() {
            return true;
        }
        if let Err(e) = self.session.save(&self.profile) {
            self.error(e);
            return false;
        }
        self.status = if self.offline() {
            "Saved locally"
        } else {
            "Saved · Eject before closing the v-Drive"
        }
        .into();
        true
    }
    fn request(&mut self, ctx: &Context, next: Next) {
        if self.dirty() {
            self.dialog = Some(Dialog::Confirm(next));
        } else {
            self.proceed(ctx, next);
        }
    }
    fn proceed(&mut self, ctx: &Context, next: Next) {
        match next {
            Next::Quit => {
                self.closing = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Next::Open(root, n) => match Session::open(&root, n) {
                Err(e) => self.error(e),
                Ok(s) => {
                    self.profile = s.saved.clone();
                    self.session = s;
                    self.undo.clear();
                    self.redo.clear();
                    self.layer = 0;
                    self.lighting = false;
                    self.refresh();
                }
            },
        }
    }
    fn folder(&mut self, import: bool) {
        let root = if import {
            Some(self.local.clone())
        } else {
            storage::discover()
        };
        self.dialog = Some(Dialog::Folder {
            import,
            path: root.map_or_else(String::new, |p| p.display().to_string()),
            number: self.session.number,
        });
    }
    fn export(&mut self) {
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("Export profile into a new subfolder")
            .pick_folder()
        {
            match storage::export(&dir, self.session.number, &self.profile) {
                Ok(()) => {
                    self.dialog = Some(Dialog::Message(
                        "Export complete".into(),
                        format!("{}/profile-{}", dir.display(), self.session.number),
                    ))
                }
                Err(e) => self.error(e),
            }
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            brand(ui);
            ui.add_space(12.);
            ui.separator();
            ui.add_space(12.);
            let mut n = self.session.number;
            ComboBox::from_id_salt("profile")
                .width(116.)
                .selected_text(format!("Profile {n}"))
                .show_ui(ui, |ui| {
                    for i in 1..=9 {
                        ui.selectable_value(&mut n, i, format!("Profile {i}"));
                    }
                });
            if n != self.session.number {
                self.request(ui.ctx(), Next::Open(self.session.root.clone(), n));
            }
            ui.add_space(4.);
            if tab(ui, "Keymap", !self.lighting, 88.) {
                self.lighting = false;
            }
            if tab(ui, "Indicators", self.lighting, 100.) {
                self.lighting = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(self.dirty(), primary("Save profile"))
                    .on_hover_text("Ctrl+S")
                    .clicked()
                {
                    self.save();
                }
                ui.menu_button("Profile tools", |ui| {
                    ui.set_min_width(190.);
                    if ui.button("View SmartSet files").clicked() {
                        self.dialog = Some(Dialog::Files);
                        ui.close_menu();
                    }
                    if ui.button("Import profile…").clicked() {
                        self.folder(true);
                        ui.close_menu();
                    }
                    if ui.button("Export profile…").clicked() {
                        self.export();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Reload from disk").clicked() {
                        self.request(
                            ui.ctx(),
                            Next::Open(self.session.root.clone(), self.session.number),
                        );
                        ui.close_menu();
                    }
                    if ui.button("Offline workspace").clicked() {
                        self.request(
                            ui.ctx(),
                            Next::Open(self.local.clone(), self.session.number),
                        );
                        ui.close_menu();
                    }
                });
                if ui.button("Open v-Drive").clicked() {
                    self.folder(false);
                }
            });
        });
    }

    fn inspector(&mut self, ui: &mut Ui) {
        if self.lighting {
            if let Some(text) = &self.profile.lighting {
                let new = ScrollArea::vertical()
                    .id_salt("led")
                    .show(ui, |ui| {
                        indicators::panel(ui, text, &mut self.indicator, self.layer)
                    })
                    .inner;
                if let Some(lighting) = new {
                    self.change(Profile {
                        layout: self.profile.layout.clone(),
                        lighting: Some(lighting),
                    });
                }
            } else {
                ui.heading("No lighting file");
                note(
                    ui,
                    "This profile only has a layout. Open a folder containing the matching file in lighting/ to edit indicators.",
                );
            }
            return;
        }
        let pos = self.editor.pos;
        let entries = self.map.get(pos).map_or(&[][..], Vec::as_slice);
        match self.editor.show(ui, self.layer, entries) {
            Ok(Some(edit)) => {
                match smartset::edit(
                    &self.profile.layout,
                    self.layer,
                    pos,
                    edit.old.as_ref(),
                    edit.new.as_ref(),
                ) {
                    Ok(layout) => self.change(Profile {
                        layout,
                        lighting: self.profile.lighting.clone(),
                    }),
                    Err(e) => self.error(e),
                }
            }
            Err(e) => self.error(e),
            _ => (),
        }
    }
    fn workspace(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            caption(ui, "LAYER");
            ui.add_space(4.);
            ui.spacing_mut().item_spacing.x = 4.;
            for (i, label) in LAYER_NAMES.iter().enumerate() {
                if tab(ui, label, self.layer == i, if i == 1 { 80. } else { 60. })
                    && i != self.layer
                {
                    self.layer = i;
                    self.refresh();
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(!self.redo.is_empty(), Button::new("Redo"))
                    .on_hover_text("Ctrl+Shift+Z")
                    .clicked()
                {
                    self.redo();
                }
                if ui
                    .add_enabled(!self.undo.is_empty(), Button::new("Undo"))
                    .on_hover_text("Ctrl+Z")
                    .clicked()
                {
                    self.undo();
                }
            });
        });
        ui.add_space(5.);
        let colors = indicators::colors(
            self.profile.lighting.as_deref().unwrap_or_default(),
            self.layer,
        );
        let size = vec2(ui.available_width(), ui.available_height() - 50.);
        let selected = (!self.lighting).then_some(self.editor.pos);
        let click = ui
            .allocate_ui(size, |ui| {
                board::keyboard(ui, &self.map, self.layer, selected, colors)
            })
            .inner;
        if let Some(pos) = click {
            self.select(pos);
        }
        if self.lighting {
            note(
                ui,
                "Layer preview   /   Change layers above to preview the two indicator banks.",
            );
        } else {
            board::legend(ui, &self.map);
        }
    }
    fn footer(&self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(10.), Sense::hover());
            ui.painter()
                .circle_filled(r.center(), 4., if self.offline() { MUTED } else { MINT });
            ui.strong(if self.offline() {
                "Offline workspace"
            } else {
                "Profile folder"
            });
            ui.separator();
            let path = self.session.root.display().to_string();
            ui.add_sized(
                [ui.available_width() - 330., 22.],
                Label::new(RichText::new(&path).color(MUTED).size(13.)).truncate(),
            )
            .on_hover_text(path);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.dirty() {
                    ui.colored_label(AMBER, "Unsaved changes");
                } else if self.status.is_empty() {
                    note(ui, "No unsaved changes");
                } else {
                    ui.colored_label(MINT, &self.status);
                }
            });
        });
    }
    fn modal(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut dismiss = false;
        let response=Modal::new(Id::new("dialog")).show(ctx,|ui| {
            ui.set_width(470.);
            match &mut dialog {
                Dialog::Confirm(next)=>{
                    ui.heading("Save changes first?");
                    note(ui,format!("Profile {} has unsaved changes. Discarding will lose those edits.",self.session.number));
                    ui.horizontal(|ui| {
                        let save=ui.add(primary("Save")).clicked();
                        let discard=ui.button("Discard").clicked();
                        dismiss=ui.button("Cancel").clicked() || save || discard;
                        if discard || (save && self.save()) { self.proceed(ctx,std::mem::replace(next,Next::Quit)); }
                    });
                }
                Dialog::Folder{import,path,number}=>{
                    ui.heading(if *import {"Import profile"} else {"Open v-Drive"});
                    if *import {
                        note(ui,"Choose a saved profile folder or the offline workspace. This replaces the current layout and matching lights in the editor. Review before saving.");
                    } else {
                        note(ui,"On a wired Advantage360, press SmartSet + Hotkey 3. Choose the mounted ADV360 folder containing layouts and lighting.");
                        note(ui,"After saving, eject in Files, then press SmartSet + Hotkey 3 again. Select the profile with SmartSet + 1–9.");
                    }
                    ui.horizontal(|ui| {
                        ui.add(TextEdit::singleline(path).desired_width(350.).hint_text("/media/user/ADV360"));
                        if ui.button("Browse…").clicked() && let Some(dir)=rfd::FileDialog::new().pick_folder(){ *path=dir.display().to_string(); }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Profile");
                        for i in 1..=9 { ui.selectable_value(number,i,i.to_string()); }
                    });
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!path.is_empty(),primary(if *import {"Import"}else{"Open"})).clicked(){
                            dismiss=true;
                            let root=PathBuf::from(&*path);
                            if *import {
                                match Session::open(&root,*number) {
                                    Ok(s)=>{
                                        let lighting=match (&self.profile.lighting,s.saved.lighting) { (Some(_),Some(l))=>Some(l),_=>self.profile.lighting.clone() };
                                        self.change(Profile{layout:s.saved.layout,lighting});
                                    },
                                    Err(e)=>self.error(e),
                                }
                            } else {self.request(ctx,Next::Open(root,*number));}
                        }
                        if ui.button("Cancel").clicked(){dismiss=true;}
                    });
                }
                Dialog::Files=>{
                    ui.heading("SmartSet preview");
                    ScrollArea::vertical().max_height(420.).show(ui,|ui| {
                        caption(ui,"LAYOUT"); ui.monospace(&self.profile.layout);
                        if let Some(text)=&self.profile.lighting {ui.separator();caption(ui,"LIGHTING");ui.monospace(text);}
                    });
                    dismiss=ui.button("Close").clicked();
                }
                Dialog::Message(title,body)=>{ ui.heading(&*title);ui.label(&*body);dismiss=ui.button("OK").clicked(); }
            }
        });
        if !dismiss && !response.should_close() {
            self.dialog = Some(dialog);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if !self.closing && ctx.input(|i| i.viewport().close_requested()) && self.dirty() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.dialog = Some(Dialog::Confirm(Next::Quit));
        }
        if self.dialog.is_none() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
                self.save();
            }
            if !ctx.wants_keyboard_input() {
                if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)) {
                    self.redo();
                } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                    self.undo();
                }
            }
        }
        let frame = Frame::NONE
            .fill(PANEL)
            .inner_margin(Margin::symmetric(22, 0))
            .stroke(Stroke::new(1.0_f32, EDGE));
        TopBottomPanel::top("header")
            .exact_height(72.)
            .frame(frame)
            .show(ctx, |ui| self.header(ui));
        TopBottomPanel::bottom("footer")
            .exact_height(43.)
            .frame(frame)
            .show(ctx, |ui| self.footer(ui));
        SidePanel::right("inspector")
            .exact_width(340.)
            .resizable(false)
            .frame(frame.inner_margin(Margin::same(22)))
            .show(ctx, |ui| self.inspector(ui));
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG).inner_margin(Margin::symmetric(25, 21)))
            .show(ctx, |ui| self.workspace(ui));
        self.modal(ctx);
    }
}
