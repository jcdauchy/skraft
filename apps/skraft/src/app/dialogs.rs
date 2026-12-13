//! The modal dialogs and the command palette.

use super::*;
use crate::kit::widgets::ModalBox;

impl SkraftApp {
    /// The dialog choosing what a view shows (decision 0051), on the shown document.
    pub(super) fn view_picker_dialog(&mut self, ctx: &egui::Context) {
        let Some(d) = self.docs.active_mut() else { return };
        let Some(mut picker) = d.sheet.picker.take() else { return };
        let doc = d.id;
        match picker.show(ctx, &d.editor, &mut self.viewport.thumbnails, doc) {
            crate::workspaces::drawing::dialogs::view_picker::Answer::Open => d.sheet.picker = Some(picker),
            crate::workspaces::drawing::dialogs::view_picker::Answer::Cancel => {}
            crate::workspaces::drawing::dialogs::view_picker::Answer::Done(subject) => {
                if let Err(e) = crate::workspaces::drawing::sheet::picked(&mut d.editor, &mut d.sheet, picker.purpose, subject) {
                    self.toasts.push(Note::error(t!("notice.op_failed", op = t!("operation.set_element")), e));
                }
            }
        }
    }

    /// The dialog naming what was just made (docs/tools/quick-tools.md): opened by an editor (its tool's
    /// « Nommage des pièces ») or by a toast's « Renommer »; gone with its document or what it names.
    pub(super) fn naming_dialog(&mut self, ctx: &egui::Context) {
        for d in self.docs.iter_mut() {
            if let Some(n) = d.editor.take_naming()
                && self.naming.is_none()
            {
                self.naming = Some(crate::workspaces::common::dialogs::naming::Dialog::new(d.id, n));
            }
        }
        let Some(dialog) = &mut self.naming else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc).filter(|d| d.editor.naming_of(dialog.naming.target).is_some()) else {
            self.naming = None;
            return;
        };
        let editor = &mut d.editor;
        let naming = dialog.naming.clone();
        match dialog.show(ctx, |name| editor.name_refusal(&naming, name)) {
            crate::workspaces::common::dialogs::naming::Answer::Open => {}
            crate::workspaces::common::dialogs::naming::Answer::Cancel => self.naming = None,
            crate::workspaces::common::dialogs::naming::Answer::Name(name) => {
                if let Err(e) = editor.give_name(&naming, &name) {
                    self.toasts.push(Note::error(t!("notice.op_failed", op = t!("operation.rename")), e));
                }
                self.naming = None;
            }
        }
    }

    /// Opens the export box on the shown document (docs/io/export.md), on the last choice, the
    /// parts of the whole model and of the selection counted (the same in every format).
    pub(super) fn open_export(&mut self) {
        let Some(d) = self.docs.active() else { return };
        let model = model_stem(&d.name());
        let count = |selection| d.editor.export_plan(selection, &model, skraft_model::ExportFormat::Step).map(|p| p.parts);
        // The last run's choice, else the user's defaults (decision 0067).
        let choice = self.prefs.presets.last::<crate::workspaces::common::dialogs::export::Choice>(&d.editor.document().settings().units);
        self.export = Some(crate::workspaces::common::dialogs::export::Dialog::new(d.id, choice, count(false), count(true)));
    }

    /// The export box: « Exporter » has the kernel write the file, then asks where to save it.
    pub(super) fn export_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.export else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc) else {
            self.export = None;
            return;
        };
        use crate::workspaces::common::dialogs::export::{Answer, Choice};
        let names = self.prefs.presets.names::<Choice>();
        match dialog.show(ctx, &names) {
            Answer::Open => {}
            Answer::Cancel => self.export = None,
            Answer::Export { selection, choice } => {
                let model = model_stem(&d.name());
                d.editor.export(selection, &model, choice.format());
                self.prefs.presets.set_last(&choice);
                self.export = None;
            }
            Answer::Preset(event, choice) => {
                let units = d.editor.document().settings().units.clone();
                match self.prefs.presets.handle(event, &choice, &units) {
                    crate::presets::Handled::Fill(choice) => dialog.choice = choice,
                    crate::presets::Handled::Changed(said) => self.toasts.push(Note::success(said)),
                    crate::presets::Handled::Refused(why) => self.toasts.push(Note::info(why)),
                }
            }
        }
    }

    /// Opens the box before the cutting diagram shown, or the parts list if `list`, is printed
    /// or written as a PDF (docs/io/printing.md), on its last choice.
    pub(super) fn open_print(&mut self, output: crate::workspaces::parts::dialogs::print::Output, list: bool) {
        use crate::workspaces::parts::dialogs::print::{Choice, Dialog, ListChoice, Printed};
        let Some(d) = self.docs.active_mut() else { return };
        let units = d.editor.document().settings().units.clone();
        let (printed, subject) = if list {
            (Printed::List(self.prefs.presets.last::<ListChoice>(&units)), t!("parts_list.title"))
        } else {
            (Printed::Diagram(self.prefs.presets.last::<Choice>(&units)), d.parts_list.diagram_title(&d.editor))
        };
        self.print_cutting = Some(Dialog::new(d.id, output, printed, subject));
    }

    /// The print box of the cutting diagram or the parts list: its PDF made at once from what is
    /// shown (the diagram's solution cached), then printed or saved.
    pub(super) fn print_cutting_dialog(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        use crate::presets::Handled;
        use crate::workspaces::parts::dialogs::print::{Answer, Choice, ListChoice, Output, Printed};
        let Some(dialog) = &mut self.print_cutting else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc) else {
            self.print_cutting = None;
            return;
        };
        let names = match dialog.printed {
            Printed::Diagram(_) => self.prefs.presets.names::<Choice>(),
            Printed::List(_) => self.prefs.presets.names::<ListChoice>(),
        };
        let output = dialog.output;
        let units = d.editor.document().settings().units.clone();
        match dialog.show(ctx, &names) {
            Answer::Open => {}
            Answer::Cancel => self.print_cutting = None,
            Answer::Run(printed) => {
                self.print_cutting = None;
                let document = d.name();
                let stem =
                    std::path::Path::new(&document).file_stem().map_or_else(|| document.clone(), |s| s.to_string_lossy().into_owned());
                let page = printed.page();
                let (bytes, title) = match printed {
                    Printed::Diagram(choice) => {
                        self.prefs.presets.set_last(&choice);
                        let defaults = self.prefs.presets.mine::<skraft_model::cutting::CuttingSettings>(&units);
                        let title = d.parts_list.diagram_title(&d.editor);
                        (d.parts_list.diagram_pdf(ctx, &d.editor, &defaults, &document, page, choice.colours), title)
                    }
                    Printed::List(choice) => {
                        self.prefs.presets.set_last(&choice);
                        let pdf = d.parts_list.list_pdf(ctx, &d.editor, &document, page, choice.colours, choice.per_group);
                        (pdf, t!("parts_list.title"))
                    }
                };
                match bytes {
                    Ok(bytes) => {
                        let name = format!("{stem} - {}.pdf", title.replace(['/', '\\', ':'], "-"));
                        self.deliver_pdf(bytes, &name, output == Output::Print, frame);
                    }
                    Err(e) => self.toasts.push(Note::error(t!("toast.pdf_failed"), e)),
                }
            }
            Answer::Preset(event, printed) => {
                let handled = match printed {
                    Printed::Diagram(c) => match self.prefs.presets.handle(event, &c, &units) {
                        Handled::Fill(c) => Handled::Fill(Printed::Diagram(c)),
                        Handled::Changed(said) => Handled::Changed(said),
                        Handled::Refused(why) => Handled::Refused(why),
                    },
                    Printed::List(c) => match self.prefs.presets.handle(event, &c, &units) {
                        Handled::Fill(c) => Handled::Fill(Printed::List(c)),
                        Handled::Changed(said) => Handled::Changed(said),
                        Handled::Refused(why) => Handled::Refused(why),
                    },
                };
                match handled {
                    Handled::Fill(printed) => dialog.printed = printed,
                    Handled::Changed(said) => self.toasts.push(Note::success(said)),
                    Handled::Refused(why) => self.toasts.push(Note::info(why)),
                }
            }
        }
    }

    /// Opens the cutting diagram's box of a group (decision 0067): on its settings, else the user's
    /// defaults.
    pub(super) fn open_cutting(&mut self, material: skraft_model::Id, dim: skraft_model::StdDim) {
        use skraft_model::cutting::CuttingSettings;
        let Some(d) = self.docs.active() else { return };
        let doc = d.editor.document();
        let units = doc.settings().units.clone();
        let settings = doc.cutting(material, dim).cloned().unwrap_or_else(|| self.prefs.presets.mine::<CuttingSettings>(&units));
        let name = doc.material(material).map(|m| m.name.clone()).unwrap_or_default();
        let subject = match crate::workspaces::parts::table::dim_text(dim, &units) {
            Some(dim) => format!("{name} / {dim}"),
            None => name,
        };
        self.cutting = crate::workspaces::parts::dialogs::cutting::Dialog::new(d.id, doc, material, dim, subject, settings);
    }

    /// The cutting diagram's box: « Calepinage » keeps its settings as the group's and shows its
    /// diagram; its presets kept in the preferences.
    pub(super) fn cutting_dialog(&mut self, ctx: &egui::Context) {
        use crate::presets::Handled;
        use crate::workspaces::parts::dialogs::cutting::Answer;
        let Some(dialog) = &mut self.cutting else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc) else {
            self.cutting = None;
            return;
        };
        let units = d.editor.document().settings().units.clone();
        let names = self.prefs.presets.names::<skraft_model::cutting::CuttingSettings>();
        let (material, dim) = (dialog.material, dialog.dim);
        match dialog.show(ctx, &units, &names) {
            Answer::Open => {}
            Answer::Cancel => self.cutting = None,
            Answer::EditMaterial => {
                d.editor.choose_material(Some(material));
                self.cutting = None;
                self.open_material(material);
            }
            Answer::Run(settings) => {
                if d.editor.document().cutting(material, dim) != Some(&settings) {
                    let op = skraft_model::Operation::SetCutting { material, dim, settings: Some(settings) };
                    if let Err(e) = d.editor.apply(op) {
                        self.toasts.push(Note::error(t!("notice.op_failed", op = t!("operation.set_cutting")), e));
                    }
                }
                d.parts_list.show_diagram(material, dim);
                self.cutting = None;
            }
            Answer::Preset(event, current) => match self.prefs.presets.handle(event, &current, &units) {
                Handled::Fill(settings) => dialog.fill(settings, &units),
                Handled::Changed(said) => self.toasts.push(Note::success(said)),
                Handled::Refused(why) => self.toasts.push(Note::info(why)),
            },
        }
    }

    /// Opens the box of the item `material` of the shown document
    /// (docs/decisions/0069-resource-editors-in-modal-boxes.md).
    pub(super) fn open_material(&mut self, material: skraft_model::Id) {
        let Some(d) = self.docs.active() else { return };
        self.material_box = crate::workspaces::common::dialogs::material::Dialog::edit(d.id, d.editor.document(), material);
    }

    /// Opens the box of a new item of `family`, made once validated.
    pub(super) fn new_material(&mut self, family: skraft_model::Family) {
        let Some(d) = self.docs.active() else { return };
        self.material_box = crate::workspaces::common::dialogs::material::Dialog::new_item(d.id, d.editor.document(), family);
    }

    /// A material's box: what its rows ask applied to its draft; « Valider » applies the draft's
    /// operations to the document in one step, the item chosen.
    pub(super) fn material_dialog(&mut self, ctx: &egui::Context) {
        use crate::commands::Action;
        use crate::workspaces::common::dialogs::material::Answer;
        let Some(dialog) = &mut self.material_box else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc) else {
            self.material_box = None;
            return;
        };
        let (answer, actions) = dialog.show(ctx, &self.prefs.presets);
        // Its rows first: a field typed then Enter is kept before the box closes.
        for action in actions {
            let op = match action {
                Action::Apply(op) => Some(op),
                Action::SetMaterialKind(m, kind) => Some(super::command_run::material_kind_op(&self.prefs, dialog.draft(), m, kind)),
                Action::MaterialPreset(m, event) => {
                    super::command_run::material_preset_op(&mut self.prefs, &mut self.toasts, dialog.draft(), m, event)
                }
                Action::PickTexture(m) => {
                    crate::system::file::pick_texture(dialog.doc, m, &self.inbox, ctx);
                    None
                }
                _ => None,
            };
            if let Some(op) = op {
                dialog.apply(op);
            }
        }
        match answer {
            Answer::Open => {}
            Answer::Cancel => self.material_box = None,
            Answer::Validate => {
                let material = dialog.material;
                if let Some(op) = dialog.operation() {
                    let label = op.label();
                    if let Err(e) = d.editor.apply(op) {
                        self.toasts.push(Note::error(t!("notice.op_failed", op = label), e));
                    }
                }
                if d.editor.document().material(material).is_ok() {
                    d.editor.choose_material(Some(material));
                }
                self.material_box = None;
            }
        }
    }

    /// Opens the box of the part or module `component` of the shown document
    /// (docs/decisions/0069-resource-editors-in-modal-boxes.md).
    pub(super) fn open_component(&mut self, component: skraft_model::Id) {
        let Some(d) = self.docs.active() else { return };
        self.component_box = crate::workspaces::common::dialogs::component::Dialog::edit(d.id, d.editor.document(), component);
    }

    /// A component's box: what its rows ask applied to its draft; « Valider » applies the
    /// draft's operations to the document in one step.
    pub(super) fn component_dialog(&mut self, ctx: &egui::Context) {
        use crate::commands::Action;
        use crate::workspaces::common::dialogs::component::Answer;
        let Some(dialog) = &mut self.component_box else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc) else {
            self.component_box = None;
            return;
        };
        let (answer, actions) = dialog.show(ctx, &mut self.viewport.thumbnails, &d.editor, &self.prefs.navigation);
        // Its rows first: a field typed then Enter is kept before the box closes.
        for action in actions {
            if let Action::Apply(op) = action {
                dialog.apply(op);
            }
        }
        match answer {
            Answer::Open => {}
            Answer::Cancel => self.component_box = None,
            Answer::Validate => {
                if let Some(op) = dialog.operation() {
                    let label = op.label();
                    if let Err(e) = d.editor.apply(op) {
                        self.toasts.push(Note::error(t!("notice.op_failed", op = label), e));
                    }
                }
                self.component_box = None;
            }
        }
    }

    /// « Empreindre »: the selection imprinted at once, else the tool; the kernel's answer opens
    /// the confirmation (`imprint_dialog`).
    pub(super) fn start_imprint(&mut self) {
        if let Some(d) = self.docs.active_mut() {
            d.editor.start_imprint();
        }
    }

    pub(super) fn imprint_dialog(&mut self, ctx: &egui::Context) {
        for d in self.docs.iter_mut() {
            let Some(plan) = d.editor.take_imprint_plan() else { continue };
            if plan.link_count() == 0 {
                d.editor.end_imprint();
                self.toasts.push(Note::info(t!("error.model.nothing_to_imprint")));
            } else if self.imprint.is_none() {
                self.imprint = Some(crate::workspaces::modelling::dialogs::imprint::Dialog::new(d.id, d.editor.document(), plan));
            }
        }
        let Some(dialog) = &mut self.imprint else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc) else {
            self.imprint = None;
            return;
        };
        let units = d.editor.document().settings().units.clone();
        match dialog.show(ctx, &units) {
            crate::workspaces::modelling::dialogs::imprint::Answer::Open => {}
            crate::workspaces::modelling::dialogs::imprint::Answer::Cancel => {
                d.editor.end_imprint();
                self.imprint = None;
            }
            crate::workspaces::modelling::dialogs::imprint::Answer::Imprint(around, deep) => {
                d.editor.imprint(&dialog.plan, around, deep);
                self.imprint = None;
            }
        }
    }

    /// « Tenon et mortaise »: the box for what its tool picked, on the joint there or on the
    /// last settings; in a burst, the joint made with those at once
    /// (docs/tools/tenon-mortise.md).
    pub(super) fn tenon_dialog(&mut self, ctx: &egui::Context) {
        use crate::presets::Handled;
        use crate::workspaces::modelling::dialogs::tenon::{Answer, Dialog};
        for d in self.docs.iter_mut() {
            let Some((target, burst)) = d.editor.take_tenon_request() else { continue };
            let units = d.editor.document().settings().units.clone();
            match d.editor.document().tenon_joint(&target) {
                Ok(joint) => {
                    let last = self.prefs.presets.last::<skraft_model::TenonSpec>(&units);
                    // A burst makes a new joint with the last settings, if they fit; else the box.
                    let fits = joint.frame(last.direction).and_then(|f| f.rectangles(&last, joint.role)).is_ok();
                    if burst && joint.current.is_none() && fits {
                        d.editor.end_tenon();
                        let op = skraft_model::Operation::TenonMortise { target, spec: last };
                        let label = op.label();
                        if let Err(e) = d.editor.apply(op) {
                            self.toasts.push(Note::error(t!("notice.op_failed", op = label), e));
                        }
                    } else if self.tenon.is_none() {
                        self.tenon = Some(Dialog::new(d.id, d.editor.document(), joint, last));
                    } else {
                        d.editor.end_tenon();
                    }
                }
                Err(e) => {
                    d.editor.end_tenon();
                    self.toasts.push(Note::info(e.to_string()));
                }
            }
        }
        let Some(dialog) = &mut self.tenon else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc) else {
            self.tenon = None;
            return;
        };
        let units = d.editor.document().settings().units.clone();
        let names = self.prefs.presets.names::<skraft_model::TenonSpec>();
        let op = match dialog.show(ctx, &units, &names) {
            Answer::Open => return,
            Answer::Cancel => None,
            Answer::Join(spec) => {
                self.prefs.presets.set_last(&spec);
                Some(skraft_model::Operation::TenonMortise { target: dialog.target.clone(), spec })
            }
            Answer::Remove => Some(skraft_model::Operation::RemoveTenon { target: dialog.target.clone() }),
            Answer::Preset(event, spec) => {
                match self.prefs.presets.handle(event, &spec, &units) {
                    Handled::Fill(spec) => dialog.fill(spec, &units),
                    Handled::Changed(said) => self.toasts.push(Note::success(said)),
                    Handled::Refused(why) => self.toasts.push(Note::info(why)),
                }
                return;
            }
        };
        d.editor.end_tenon();
        self.tenon = None;
        if let Some(op) = op {
            let label = op.label();
            if let Err(e) = d.editor.apply(op) {
                self.toasts.push(Note::error(t!("notice.op_failed", op = label), e));
            }
        }
    }

    /// « Cheviller »: the box for the point or the peg its tool picked (docs/tools/peg.md).
    pub(super) fn peg_dialog(&mut self, ctx: &egui::Context) {
        use crate::presets::Handled;
        use crate::workspaces::modelling::dialogs::peg::{Answer, Dialog};
        use skraft_tools::tools::peg::PegTarget;
        for d in self.docs.iter_mut() {
            let Some(target) = d.editor.take_peg_request() else { continue };
            if self.peg.is_some() {
                continue;
            }
            let units = d.editor.document().settings().units.clone();
            let last = self.prefs.presets.last::<skraft_model::PegSpec>(&units);
            let found = match target {
                PegTarget::At { at, into } => Some((at, into, None, last)),
                PegTarget::Peg { path } => d.editor.document().peg_place(&path).map(|(at, into, spec)| (at, into, Some(path), spec)),
            };
            if let Some((at, into, peg, spec)) = found {
                self.peg = Some(Dialog::new(d.id, &units, at, into, peg, spec));
            }
        }
        let Some(dialog) = &mut self.peg else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc) else {
            self.peg = None;
            return;
        };
        let units = d.editor.document().settings().units.clone();
        let names = self.prefs.presets.names::<skraft_model::PegSpec>();
        let op = match dialog.show(ctx, &units, &names) {
            Answer::Open => return,
            Answer::Cancel => None,
            Answer::Apply(op, spec) => {
                self.prefs.presets.set_last(&spec);
                Some(op)
            }
            Answer::Remove(op) => Some(op),
            Answer::Preset(event, spec) => {
                match self.prefs.presets.handle(event, &spec, &units) {
                    Handled::Fill(spec) => dialog.fill(spec, &units),
                    Handled::Changed(said) => self.toasts.push(Note::success(said)),
                    Handled::Refused(why) => self.toasts.push(Note::info(why)),
                }
                return;
            }
        };
        self.peg = None;
        if let Some(op) = op {
            let label = op.label();
            if let Err(e) = d.editor.apply(op) {
                self.toasts.push(Note::error(t!("notice.op_failed", op = label), e));
            }
        }
    }

    /// « Faux tenons »: the box for the two parts its tool picked, on the joint there or on the
    /// last settings (docs/tools/loose-tenons.md).
    pub(super) fn loose_dialog(&mut self, ctx: &egui::Context) {
        use crate::presets::Handled;
        use crate::workspaces::modelling::dialogs::loose::{Answer, Dialog};
        for d in self.docs.iter_mut() {
            let Some((first, second)) = d.editor.take_loose_request() else { continue };
            let units = d.editor.document().settings().units.clone();
            match d.editor.document().loose_joint(&first, &second) {
                Ok(joint) if self.loose.is_none() => {
                    let last = self.prefs.presets.last::<skraft_model::LooseSpec>(&units);
                    self.loose = Some(Dialog::new(d.id, d.editor.document(), joint, last));
                }
                Ok(_) => d.editor.end_tenon(),
                Err(e) => {
                    d.editor.end_tenon();
                    self.toasts.push(Note::info(e.to_string()));
                }
            }
        }
        let Some(dialog) = &mut self.loose else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc) else {
            self.loose = None;
            return;
        };
        let units = d.editor.document().settings().units.clone();
        let names = self.prefs.presets.names::<skraft_model::LooseSpec>();
        let (first, second) = (dialog.first.clone(), dialog.second.clone());
        let op = match dialog.show(ctx, &units, &names) {
            Answer::Open => return,
            Answer::Cancel => None,
            Answer::Join(spec) => {
                self.prefs.presets.set_last(&spec);
                Some(skraft_model::Operation::Loose { first, second, spec })
            }
            Answer::Remove => Some(skraft_model::Operation::RemoveLoose { first, second }),
            Answer::Preset(event, spec) => {
                match self.prefs.presets.handle(event, &spec, &units) {
                    Handled::Fill(spec) => dialog.fill(spec, &units),
                    Handled::Changed(said) => self.toasts.push(Note::success(said)),
                    Handled::Refused(why) => self.toasts.push(Note::info(why)),
                }
                return;
            }
        };
        d.editor.end_tenon();
        self.loose = None;
        if let Some(op) = op {
            let label = op.label();
            if let Err(e) = d.editor.apply(op) {
                self.toasts.push(Note::error(t!("notice.op_failed", op = label), e));
            }
        }
    }

    /// « Rainure et languette »: the box for the two parts its tool picked, on the joint there
    /// or on the last settings (docs/tools/tongue-groove.md).
    pub(super) fn groove_dialog(&mut self, ctx: &egui::Context) {
        use crate::presets::Handled;
        use crate::workspaces::modelling::dialogs::groove::{Answer, Dialog};
        for d in self.docs.iter_mut() {
            let Some((groove, tongue)) = d.editor.take_groove_request() else { continue };
            let units = d.editor.document().settings().units.clone();
            match d.editor.document().groove_joint(&groove, &tongue) {
                Ok(joint) if self.groove.is_none() => {
                    let last = self.prefs.presets.last::<skraft_model::GrooveSpec>(&units);
                    self.groove = Some(Dialog::new(d.id, d.editor.document(), joint, last));
                }
                Ok(_) => d.editor.end_tenon(),
                Err(e) => {
                    d.editor.end_tenon();
                    self.toasts.push(Note::info(e.to_string()));
                }
            }
        }
        let Some(dialog) = &mut self.groove else { return };
        let Some(d) = self.docs.by_id_mut(dialog.doc) else {
            self.groove = None;
            return;
        };
        let units = d.editor.document().settings().units.clone();
        let names = self.prefs.presets.names::<skraft_model::GrooveSpec>();
        let (groove, tongue) = (dialog.groove.clone(), dialog.tongue.clone());
        let op = match dialog.show(ctx, &units, &names) {
            Answer::Open => return,
            Answer::Cancel => None,
            Answer::Join(spec) => {
                self.prefs.presets.set_last(&spec);
                Some(skraft_model::Operation::Groove { groove, tongue, spec })
            }
            Answer::Remove => Some(skraft_model::Operation::RemoveGroove { groove, tongue }),
            Answer::Preset(event, spec) => {
                match self.prefs.presets.handle(event, &spec, &units) {
                    Handled::Fill(spec) => dialog.fill(spec, &units),
                    Handled::Changed(said) => self.toasts.push(Note::success(said)),
                    Handled::Refused(why) => self.toasts.push(Note::info(why)),
                }
                return;
            }
        };
        d.editor.end_tenon();
        self.groove = None;
        if let Some(op) = op {
            let label = op.label();
            if let Err(e) = d.editor.apply(op) {
                self.toasts.push(Note::error(t!("notice.op_failed", op = label), e));
            }
        }
    }

    /// Deleting a coat that sequences lay: it leaves them, once confirmed (decision 0057).
    pub(super) fn delete_coat_prompt(&mut self, ctx: &egui::Context) {
        let Some((doc, coat, count)) = self.deleting_coat else { return };
        let Some(name) = self.docs.by_id_mut(doc).and_then(|d| d.editor.document().material(coat).ok().map(|m| m.name.clone())) else {
            self.deleting_coat = None;
            return;
        };
        let mut chosen = None;
        let modal = ModalBox::question(egui::Id::unique("delete_coat"), 360.0, t!("delete_coat.title")).show(ctx, |m| {
            m.body(|ui| ui.label(skraft_i18n::tp!("delete_coat.question", count, name = name)));
            m.foot(|ui| {
                match crate::kit::widgets::confirm_buttons(ui, "delete_coat", t!("delete_coat.delete"), true, t!("delete_coat.cancel")) {
                    Some(crate::kit::widgets::Confirm::Ok) => chosen = Some(true),
                    Some(crate::kit::widgets::Confirm::Cancel) => chosen = Some(false),
                    None => {}
                }
            });
        });
        if ui_key(ctx, egui::Key::Enter) {
            chosen = chosen.or(Some(true));
        }
        if modal.cancelled() {
            chosen = chosen.or(Some(false));
        }
        if let Some(delete) = chosen {
            self.deleting_coat = None;
            if delete && let Some(d) = self.docs.by_id_mut(doc) {
                let _ = d.editor.apply(skraft_model::Operation::DeleteMaterial { material: coat });
            }
        }
    }

    /// « Enregistrer les modifications de « X » ? », while a modified document is closing.
    pub(super) fn save_prompt(&mut self, ctx: &egui::Context) {
        let Some(id) = self.closing.as_ref().and_then(|c| c.asking) else { return };
        let Some(name) = self.docs.index_of(id).and_then(|i| self.docs.get(i)).map(|d| d.name()) else {
            self.closing = None;
            return;
        };
        let mut chosen = None;
        let modal = ModalBox::question(egui::Id::unique("save_prompt"), 360.0, t!("save_prompt.title")).show(ctx, |m| {
            m.body(|ui| {
                ui.label(t!("save_prompt.question", name = name));
                ui.weak(t!("save_prompt.note"));
            });
            m.foot(|ui| {
                if crate::kit::widgets::TextButton::new(t!("save_prompt.dont_save")).show(ui).clicked() {
                    chosen = Some(Answer::DontSave);
                }
                match crate::kit::widgets::confirm_buttons(ui, "save_prompt", t!("save_prompt.save"), true, t!("save_prompt.cancel")) {
                    Some(crate::kit::widgets::Confirm::Ok) => chosen = Some(Answer::Save),
                    Some(crate::kit::widgets::Confirm::Cancel) => chosen = Some(Answer::Cancel),
                    None => {}
                }
            });
        });
        if ui_key(ctx, egui::Key::Enter) {
            chosen = chosen.or(Some(Answer::Save));
        }
        if modal.cancelled() {
            chosen = chosen.or(Some(Answer::Cancel));
        }
        if let Some(a) = chosen {
            self.answer(a);
        }
    }

    /// The window over a document being loaded (docs/ui/loading.md): the file
    /// read, its preview meshes, its final meshes, each with how far it is, until the last final
    /// mesh; « Annuler » (or Esc) stops it all. Shown once a load has lasted [`LOAD_WINDOW_AFTER`]
    /// (a small file would only flash it).
    pub(super) fn loading_window(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let loading: Vec<(DocId, LoadKind)> = self.docs.iter().filter_map(|d| d.editor.loading().map(|l| (d.id, l.kind.clone()))).collect();
        // The shown document's textures, prepared whatever draws it: a load waits for them too.
        let shown = self.docs.active().map(|d| d.id);
        let textures = match self.docs.active() {
            Some(d) => self.viewport.textures_progress(ctx, d.editor.document()),
            None => (0, 0),
        };
        let waiting = textures.0 < textures.1;
        self.loads_seen.retain(|id, _| loading.iter().any(|(l, _)| l == id) || (waiting && shown == Some(*id)));
        for (id, kind) in loading {
            self.loads_seen.entry(id).or_insert((now, kind));
        }
        let Some(d) = self.docs.active() else { return };
        let Some((since, kind)) = self.loads_seen.get(&d.id).cloned() else { return };
        // None once the meshes are all there, the textures still coming.
        let load = d.editor.loading().cloned();
        if now - since < LOAD_WINDOW_AFTER {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(LOAD_WINDOW_AFTER - (now - since)));
            return;
        }
        let title = match &kind {
            LoadKind::Open => t!("loading.open", name = d.name()),
            LoadKind::Import { name } => t!("loading.import", name = name),
        };
        let row = |ui: &mut egui::Ui, label: String, done: usize, total: usize, current: bool| {
            ui.label(label);
            let fraction = if total == 0 { 0.0 } else { done as f32 / total as f32 };
            let bar = egui::ProgressBar::new(fraction).text(format!("{done} / {total}")).animate(current && done < total);
            ui.add(bar);
            ui.end_row();
        };
        let mut cancel = false;
        let modal = ModalBox::question(egui::Id::unique("loading"), 380.0, title).show(ctx, |m| {
            m.body(|ui| {
                egui::Grid::new("loading_stages").num_columns(2).spacing([12.0, 8.0]).min_col_width(90.0).show(ui, |ui| {
                    if let Some(load) = &load {
                        match load.reading {
                            Some(Progress::Bodies { done, total }) => row(ui, t!("loading.bodies"), done as usize, total as usize, true),
                            Some(Progress::Reading) => {
                                ui.label(t!("loading.reading"));
                                ui.add(egui::Spinner::new());
                                ui.end_row();
                            }
                            None => {}
                        }
                        let (pd, pt) = load.previews;
                        let (fd, ft) = load.finals;
                        if load.reading.is_none() || pt > 0 {
                            row(ui, t!("loading.previews"), pd, pt, pd < pt);
                            row(ui, t!("loading.finals"), fd, ft, pd >= pt);
                        }
                    }
                    if textures.1 > 0 {
                        row(ui, t!("loading.textures"), textures.0, textures.1, waiting);
                    }
                })
            });
            m.foot(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Only textures left: the model is there, usable without them.
                    let label = if load.is_some() { t!("loading.cancel") } else { t!("loading.skip") };
                    if crate::kit::widgets::TextButton::new(label).show(ui).clicked() {
                        cancel = true;
                    }
                })
            });
        });
        if modal.cancelled() || ui_key(ctx, egui::Key::Escape) {
            cancel = true;
        }
        if cancel && let Some(d) = self.docs.active_mut() {
            d.editor.cancel_loading();
            let id = d.id;
            self.loads_seen.remove(&id);
        }
    }

    /// The command palette (Cmd/Ctrl+K): type to filter, ↑↓ to pick, Entrée to run.
    pub(super) fn palette_window(&mut self, ctx: &egui::Context, views: &[CommandView], actions: &mut Vec<Action>) {
        let mac = self.mac();
        let Some(p) = &mut self.palette else { return };
        // The commands whose shortcut is typed first (« b », « ⌘Z »), then those found by words.
        let shown: Vec<(&CommandView, &commands::Command)> = views
            .iter()
            .filter(|v| v.enabled && (v.menu != Menu::Debug || self.debug_menu))
            .filter_map(|v| Some((v, commands::find(v.id)?)))
            .collect();
        let found: Vec<(commands::Found, &CommandView)> =
            commands::search(&p.query, mac, &self.keymap, shown, |&(_, c)| c).into_iter().map(|(f, (v, _))| (f, v)).collect();
        // ↑↓ taken before the query field sees them: they pick a row, never move its cursor.
        let (up, down, enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if down {
            p.picked = (p.picked + 1).min(found.len().saturating_sub(1));
        }
        if up {
            p.picked = p.picked.saturating_sub(1);
        }
        p.picked = p.picked.min(found.len().saturating_sub(1));
        let mut run = None;
        let mut open = !escape;
        let top = self.ribbon_bottom.map_or(80.0, |b| (b - ctx.content_rect().top() + 8.0).max(80.0));
        // A fixed id: the title changes with the language. A window: furniture kept over the
        // cards and the steps bar (docs/ui/interface.md#depths).
        let id = egui::Id::unique("command_palette");
        crate::kit::depth::keep_on_top(ctx, crate::kit::depth::FURNITURE, id);
        let shown = egui::Window::new(t!("palette.title"))
            .id(id)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .fixed_size([crate::kit::style::window_width(ctx, 600.0), 0.0])
            // Below the ribbon when a document is shown, never over it.
            .anchor(egui::Align2::CENTER_TOP, [0.0, top])
            .show(ctx, |ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut p.query)
                        .hint_text(ellipsis(t!("palette.hint")))
                        .margin(egui::vec2(8.0, 6.0))
                        .desired_width(f32::INFINITY),
                );
                // Only when lost: asked every frame, it would reset the field's key filter (the
                // arrows would then move the focus to a row for a frame) and break dead keys.
                if !r.has_focus() {
                    r.request_focus();
                }
                if r.changed() {
                    p.picked = 0;
                    p.at_top = false;
                }
                ui.separator();
                let mut list = egui::ScrollArea::vertical().max_height(480.0).min_scrolled_height(480.0);
                if !std::mem::replace(&mut p.at_top, true) {
                    list = list.vertical_scroll_offset(0.0);
                }
                list.scroll_source(crate::kit::touch::scroll(ui.ctx())).show(ui, |ui| {
                    // In menu order, each menu's commands under its name.
                    let mut header = None;
                    for (k, &(section, v)) in found.iter().enumerate() {
                        let first = k == 0 || found[k - 1].0 != section;
                        if first {
                            if k > 0 {
                                ui.add_space(6.0);
                            }
                            header = Some(palette_header(ui, &section.title(mac)));
                        }
                        let row = palette_row(ui, v, k == p.picked).tip(v.id);
                        if k == p.picked && (up || down) {
                            // A section's first row brings its name along.
                            let rect = match header {
                                Some(h) if first => h.union(row.rect),
                                _ => row.rect,
                            };
                            ui.scroll_to_rect(rect, None);
                        }
                        if row.clicked() {
                            run = Some(v.id);
                        }
                    }
                    if found.is_empty() {
                        ui.weak(t!("palette.none"));
                    }
                });
            });
        if let Some(shown) = shown {
            crate::kit::handles::publish(|| "palette".into(), shown.response.rect);
        }
        if enter {
            run = run.or_else(|| found.get(p.picked).map(|(_, v)| v.id));
        }
        if let Some(id) = run {
            open = false;
            actions.push(Action::Command(id));
        }
        if !open {
            self.palette = None;
        }
    }
}

/// A document's name without its extension: the model's, an export's top product.
fn model_stem(name: &str) -> String {
    std::path::Path::new(name).file_stem().map_or_else(|| name.to_owned(), |s| s.to_string_lossy().into_owned())
}
