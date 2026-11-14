//! REDÓ Stardom data editor: browse and edit the `data/` RON files with
//! forms, checked against the game's own types, and run the same content
//! validation as `cargo test`.
//!
//! Run from the repo root: `cargo run -p stardom-editor`

mod convert;

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use serde_json::Value;
use stardom_core::validate::{self, DataKind};

use convert::Document;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_title("REDÓ Stardom 資料編輯器"),
        ..Default::default()
    };
    eframe::run_native(
        "stardom-editor",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(Editor::new(
                std::env::current_dir().unwrap_or_default(),
            )))
        }),
    )
}

/// Add CJK fallback fonts: every system font found (each covers different
/// symbols, e.g. STHeiti lacks the ・ in 尾聲・…), then the game's pixel font.
fn install_fonts(ctx: &egui::Context) {
    let candidates = [
        "/System/Library/Fonts/STHeiti Medium.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/CJKSymbolsFallback.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "C:/Windows/Fonts/msjh.ttc",
        "assets/fonts/fusion-pixel-12px-zh_hant.otf",
    ];
    let found: Vec<(String, Vec<u8>)> = candidates
        .iter()
        .filter_map(|p| std::fs::read(p).ok().map(|b| (p.to_string(), b)))
        .collect();
    if found.is_empty() {
        eprintln!("no CJK font found; Chinese text will not render");
        return;
    }
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in found {
        fonts
            .font_data
            .insert(name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push(name.clone());
        }
    }
    ctx.set_fonts(fonts);
}

/// The file being edited.
struct Open {
    rel: String,
    path: PathBuf,
    kind: DataKind,
    doc: Document,
    dirty: bool,
    /// Why the current contents cannot be saved (type check failed).
    error: Option<String>,
    selected: usize,
    /// Raw JSON of the selected entry while in JSON mode.
    json: Option<String>,
}

struct Editor {
    root: PathBuf,
    files: Vec<(String, PathBuf)>,
    open: Option<Open>,
    filter: String,
    report: Option<Vec<String>>,
    status: String,
    /// Screenshot tour (`STARDOM_EDITOR_SHOTS=<dir>`), for checking the UI.
    tour: Option<Tour>,
}

/// Open a few files, save a screenshot of each, then quit.
struct Tour {
    dir: PathBuf,
    frame: u32,
    step: usize,
}

/// Files the screenshot tour opens, and the shot name for each.
const TOUR: [(&str, &str); 3] = [
    ("gigs/default_gigs.ron", "editor-gigs"),
    ("scripts/story_su_zhiqing.ron", "editor-script"),
    ("jobs/default_jobs.ron", "editor-jobs"),
];

/// Write an egui screenshot as a binary PPM (convert with `magick`).
fn write_ppm(path: &std::path::Path, image: &egui::ColorImage) -> std::io::Result<()> {
    let [w, h] = image.size;
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for px in &image.pixels {
        out.extend_from_slice(&[px.r(), px.g(), px.b()]);
    }
    std::fs::write(path, out)
}

impl Editor {
    fn new(root: PathBuf) -> Self {
        let files = validate::data_files(&root.join("data"));
        let status = if files.is_empty() {
            format!("在 {} 找不到 data/，請在 repo 根目錄執行", root.display())
        } else {
            format!("{} 個資料檔", files.len())
        };
        Self {
            root,
            files,
            open: None,
            filter: String::new(),
            report: None,
            status,
            tour: std::env::var_os("STARDOM_EDITOR_SHOTS").map(|dir| Tour {
                dir: dir.into(),
                frame: 0,
                step: 0,
            }),
        }
    }

    /// Advance the screenshot tour: open a file, wait for it to draw, shoot.
    fn run_tour(&mut self, ctx: &egui::Context) {
        let Some(tour) = &mut self.tour else { return };
        ctx.request_repaint();
        let shot = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = shot {
            let name = TOUR[tour.step].1;
            if let Err(e) = write_ppm(&tour.dir.join(format!("{name}.ppm")), &image) {
                eprintln!("{name}: {e}");
            }
            tour.step += 1;
            tour.frame = 0;
        }
        let Some(tour) = &mut self.tour else { return };
        if tour.step >= TOUR.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        tour.frame += 1;
        let (rel, _) = TOUR[tour.step];
        if tour.frame == 1 {
            let path = self.root.join("data").join(rel);
            self.open_file(rel, &path);
        } else if tour.frame == 20 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
    }

    fn open_file(&mut self, rel: &str, path: &PathBuf) {
        let Some(kind) = DataKind::of(rel) else {
            self.status = format!("{rel}：不認得的資料檔");
            return;
        };
        let result = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| convert::load(kind, &text));
        match result {
            Ok(doc) => {
                self.open = Some(Open {
                    rel: rel.to_string(),
                    path: path.clone(),
                    kind,
                    doc,
                    dirty: false,
                    error: None,
                    selected: 0,
                    json: None,
                });
                self.filter.clear();
                self.status = format!("開啟 {rel}");
            }
            Err(e) => self.status = format!("{rel} 讀取失敗：{e}"),
        }
    }

    fn save(&mut self) {
        let Some(open) = &mut self.open else { return };
        match convert::render(open.kind, &open.doc) {
            Ok(text) => match std::fs::write(&open.path, text) {
                Ok(()) => {
                    open.dirty = false;
                    self.status = format!("已儲存 {}", open.rel);
                    self.report = Some(validate::validate(&self.root));
                }
                Err(e) => self.status = format!("寫入失敗：{e}"),
            },
            Err(e) => self.status = format!("不能儲存：{e}"),
        }
    }
}

impl eframe::App for Editor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.run_tour(ctx);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.save();
        }

        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("資料編輯器");
                ui.separator();
                let can_save = self
                    .open
                    .as_ref()
                    .is_some_and(|o| o.dirty && o.error.is_none());
                if ui
                    .add_enabled(can_save, egui::Button::new("儲存（⌘S）"))
                    .clicked()
                {
                    self.save();
                }
                let dirty = self.open.as_ref().is_some_and(|o| o.dirty);
                if ui.add_enabled(dirty, egui::Button::new("還原")).clicked()
                    && let Some(o) = &self.open
                {
                    let (rel, path) = (o.rel.clone(), o.path.clone());
                    self.open_file(&rel, &path);
                }
                if ui.button("驗證全部資料").clicked() {
                    self.report = Some(validate::validate(&self.root));
                }
                ui.separator();
                ui.label(&self.status);
            });
        });

        if let Some(report) = &self.report {
            let mut close = false;
            egui::TopBottomPanel::bottom("report")
                .resizable(true)
                .default_height(120.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if report.is_empty() {
                            ui.colored_label(egui::Color32::LIGHT_GREEN, "✔ 驗證通過");
                        } else {
                            ui.colored_label(
                                egui::Color32::LIGHT_RED,
                                format!("✘ {} 個問題", report.len()),
                            );
                        }
                        if ui.small_button("關閉").clicked() {
                            close = true;
                        }
                    });
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for line in report {
                            ui.label(line);
                        }
                    });
                });
            if close {
                self.report = None;
            }
        }

        // Files
        let mut to_open = None;
        egui::SidePanel::left("files")
            .resizable(true)
            .default_width(210.0)
            .show(ctx, |ui| {
                ui.strong("資料檔");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (rel, path) in &self.files {
                        let current = self.open.as_ref().is_some_and(|o| &o.rel == rel);
                        let dirty = current && self.open.as_ref().is_some_and(|o| o.dirty);
                        let label = if dirty {
                            format!("● {rel}")
                        } else {
                            rel.clone()
                        };
                        if ui.selectable_label(current, label).clicked() && !current {
                            to_open = Some((rel.clone(), path.clone()));
                        }
                    }
                });
            });
        if let Some((rel, path)) = to_open {
            if self.open.as_ref().is_some_and(|o| o.dirty) {
                self.status = "目前的檔案還沒儲存（先儲存或還原）".into();
            } else {
                self.open_file(&rel, &path);
            }
        }

        let Some(open) = &mut self.open else {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.label("← 從左邊選一個資料檔");
            });
            return;
        };

        // Entries
        egui::SidePanel::left("entries")
            .resizable(true)
            .default_width(260.0)
            .show(ctx, |ui| entry_list(ui, open, &mut self.filter));

        egui::CentralPanel::default().show(ctx, |ui| entry_form(ui, open));
    }
}

/// `#12 地方演唱會` for an entry, from its `id` and `name` fields.
fn entry_label(v: &Value, index: usize) -> String {
    let id = match v
        .get("id")
        .or_else(|| v.get("definition").and_then(|d| d.get("id")))
    {
        Some(Value::Number(n)) => format!("#{n} "),
        _ => format!("[{index}] "),
    };
    let name = v
        .get("name")
        .or_else(|| v.get("definition").and_then(|d| d.get("name")))
        .and_then(Value::as_str)
        .unwrap_or("");
    format!("{id}{name}")
}

fn entry_list(ui: &mut egui::Ui, open: &mut Open, filter: &mut String) {
    let mut structure_changed = false;
    entry_list_inner(ui, open, filter, &mut structure_changed);
    if structure_changed {
        open.error = convert::render(open.kind, &open.doc).err();
    }
}

fn entry_list_inner(
    ui: &mut egui::Ui,
    open: &mut Open,
    filter: &mut String,
    structure_changed: &mut bool,
) {
    let Value::Array(items) = &mut open.doc.value else {
        ui.label("（單一資料）");
        return;
    };
    ui.horizontal(|ui| {
        ui.label("搜尋");
        ui.text_edit_singleline(filter);
    });
    ui.horizontal(|ui| {
        if ui.button("複製新增").clicked() && !items.is_empty() {
            let mut copy = items[open.selected.min(items.len() - 1)].clone();
            // next free numeric id
            let next = items
                .iter()
                .filter_map(|v| v.get("id").and_then(Value::as_i64))
                .max()
                .map(|m| m + 1);
            if let (Some(next), Some(id)) = (next, copy.get_mut("id"))
                && id.is_number()
            {
                *id = Value::from(next);
            }
            items.push(copy);
            open.selected = items.len() - 1;
            open.json = None;
            open.dirty = true;
            *structure_changed = true;
        }
        if ui.button("刪除").clicked() && !items.is_empty() {
            items.remove(open.selected.min(items.len() - 1));
            open.selected = open.selected.saturating_sub(1);
            open.json = None;
            open.dirty = true;
            *structure_changed = true;
        }
    });
    ui.separator();
    let needle = filter.to_lowercase();
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (i, item) in items.iter().enumerate() {
            let label = entry_label(item, i);
            if !needle.is_empty() && !label.to_lowercase().contains(&needle) {
                continue;
            }
            if ui.selectable_label(open.selected == i, label).clicked() {
                open.selected = i;
                open.json = None;
            }
        }
    });
}

fn entry_form(ui: &mut egui::Ui, open: &mut Open) {
    ui.horizontal(|ui| {
        ui.strong(&open.rel);
        let mut json_mode = open.json.is_some();
        if ui.checkbox(&mut json_mode, "JSON 模式").changed() {
            open.json = if json_mode {
                selected_mut(open).map(|v| serde_json::to_string_pretty(v).unwrap_or_default())
            } else {
                None
            };
        }
    });
    if let Some(err) = &open.error {
        ui.colored_label(egui::Color32::LIGHT_RED, format!("不能儲存：{err}"));
    }
    ui.small("小提示：選項類的值（例如 Music、Pure）要打正確的英文名稱，打錯時上面會列出可以用的值。「None」可以按「填入」改成文字，其他型別請切到 JSON 模式。");
    ui.separator();

    let mut changed = false;
    if let Some(mut text) = open.json.take() {
        let mut edited = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            edited = ui
                .add(
                    egui::TextEdit::multiline(&mut text)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(30),
                )
                .changed();
        });
        if edited {
            match serde_json::from_str::<Value>(&text) {
                Ok(v) => {
                    if let Some(slot) = selected_mut(open) {
                        *slot = v;
                        changed = true;
                    }
                }
                Err(e) => open.error = Some(format!("JSON 格式錯誤：{e}")),
            }
        }
        open.json = Some(text);
    } else if let Some(entry) = selected_mut(open) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            changed = edit_value(ui, entry, egui::Id::new("entry"));
        });
    }
    if changed {
        open.dirty = true;
        open.error = convert::render(open.kind, &open.doc).err();
    }
}

fn selected_mut(open: &mut Open) -> Option<&mut Value> {
    match &mut open.doc.value {
        Value::Array(items) => items.get_mut(open.selected),
        other => Some(other),
    }
}

fn is_leaf(v: &Value) -> bool {
    !matches!(v, Value::Array(_) | Value::Object(_))
}

/// Generic form for a JSON value. Returns whether anything changed.
fn edit_value(ui: &mut egui::Ui, v: &mut Value, id: egui::Id) -> bool {
    match v {
        Value::Null => {
            ui.weak("None");
            // Most optional fields are text (scene, cg, subject name…); the
            // save-time type check rejects it otherwise.
            if ui.small_button("填入").clicked() {
                *v = Value::String(String::new());
                return true;
            }
            false
        }
        Value::Bool(b) => ui.checkbox(b, "").changed(),
        Value::Number(n) => {
            if let Some(mut x) = n.as_i64() {
                let changed = ui.add(egui::DragValue::new(&mut x)).changed();
                if changed {
                    *v = Value::from(x);
                }
                changed
            } else {
                let mut x = n.as_f64().unwrap_or(0.0);
                let changed = ui
                    .add(egui::DragValue::new(&mut x).speed(0.01).max_decimals(3))
                    .changed();
                if changed {
                    *v = serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number);
                }
                changed
            }
        }
        Value::String(s) => {
            if s.chars().count() > 20 || s.contains('\n') {
                ui.add(
                    egui::TextEdit::multiline(s)
                        .desired_width(f32::INFINITY)
                        .desired_rows(2),
                )
                .changed()
            } else {
                ui.text_edit_singleline(s).changed()
            }
        }
        Value::Array(items) => edit_array(ui, items, id),
        Value::Object(map) => {
            let mut changed = false;
            for (key, value) in map.iter_mut() {
                let child = id.with(key.as_str());
                if is_leaf(value) || is_short_tuple(value) {
                    ui.horizontal(|ui| {
                        ui.label(format!("{key}："));
                        changed |= edit_value(ui, value, child);
                    });
                } else {
                    egui::CollapsingHeader::new(key.as_str())
                        .id_salt(child)
                        .default_open(true)
                        .show(ui, |ui| changed |= edit_value(ui, value, child));
                }
            }
            changed
        }
    }
}

/// A small tuple such as `(Vocal, 0.6)`, edited on one line.
fn is_short_tuple(v: &Value) -> bool {
    matches!(v, Value::Array(a) if !a.is_empty() && a.len() <= 3 && a.iter().all(is_leaf))
}

fn edit_array(ui: &mut egui::Ui, items: &mut Vec<Value>, id: egui::Id) -> bool {
    let mut changed = false;
    let mut action: Option<(usize, i32)> = None; // (index, -1 up / 1 down / 0 delete / 2 copy)
    let inline = is_short_tuple(&Value::Array(items.clone()));
    if inline {
        ui.horizontal(|ui| {
            for (i, item) in items.iter_mut().enumerate() {
                changed |= edit_value(ui, item, id.with(i));
            }
        });
        return changed;
    }
    for (i, item) in items.iter_mut().enumerate() {
        let child = id.with(i);
        ui.horizontal(|ui| {
            if ui.small_button("↑").clicked() {
                action = Some((i, -1));
            }
            if ui.small_button("↓").clicked() {
                action = Some((i, 1));
            }
            if ui.small_button("複製").clicked() {
                action = Some((i, 2));
            }
            if ui.small_button("刪除").clicked() {
                action = Some((i, 0));
            }
            if is_leaf(item) || is_short_tuple(item) {
                changed |= edit_value(ui, item, child);
            } else {
                ui.label(entry_label(item, i));
            }
        });
        if !(is_leaf(item) || is_short_tuple(item)) {
            ui.indent(child, |ui| changed |= edit_value(ui, item, child));
        }
    }
    if let Some((i, op)) = action {
        match op {
            -1 if i > 0 => items.swap(i, i - 1),
            1 if i + 1 < items.len() => items.swap(i, i + 1),
            0 => drop(items.remove(i)),
            2 => {
                let copy = items[i].clone();
                items.insert(i + 1, copy);
            }
            _ => {}
        }
        changed = true;
    }
    if ui.small_button("＋ 新增（複製最後一個）").clicked()
        && let Some(last) = items.last().cloned()
    {
        items.push(last);
        changed = true;
    }
    changed
}
