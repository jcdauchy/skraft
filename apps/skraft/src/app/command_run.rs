//! The commands: their state in the menus, and running them (docs/ui/commands.md).

use super::*;

impl SkraftApp {
    /// The menus are the native ones (macOS desktop).
    fn native_menus(&self) -> bool {
        #[cfg(all(target_os = "macos", not(target_arch = "wasm32")))]
        return self.native_menu.is_some();
        #[cfg(not(all(target_os = "macos", not(target_arch = "wasm32"))))]
        false
    }

    /// A command chosen in the native menu bar. AppKit takes its ⌘ shortcut before egui sees
    /// the key, so it goes back to egui as that key while a shortcut is being captured.
    #[cfg_attr(not(all(target_os = "macos", not(target_arch = "wasm32"))), allow(dead_code))]
    pub(super) fn native_command(&mut self, id: &'static str, actions: &mut Vec<Action>) {
        if let Some(s) = self.keymap.get(id)
            && self.capturing.is_some()
        {
            let modifiers = egui::Modifiers { alt: s.alt, shift: s.shift, mac_cmd: s.command, command: s.command, ctrl: false };
            for pressed in [true, false] {
                self.pending_keys.push(egui::Event::Key { key: s.key, physical_key: None, pressed, repeat: false, modifiers });
            }
            self.ctx.request_repaint();
        } else {
            actions.push(Action::Command(id));
        }
    }

    /// Changes the shown document's settings (an undoable step).
    pub(super) fn set_settings(&mut self, settings: Settings) {
        if let Some(d) = self.docs.active_mut()
            && &settings != d.editor.document().settings()
        {
            let _ = d.editor.apply(Operation::SetSettings(settings));
        }
    }

    /// Can `id` run now?
    pub(super) fn enabled(&self, id: &str) -> bool {
        // Without a document (the start page): only what opens one, and the app's own.
        let Some(d) = self.docs.active() else {
            return match id {
                "file.new"
                | "file.open"
                | "file.import"
                | "app.command_palette"
                | "app.preferences"
                | "app.about"
                | "app.guide"
                | "view.render_stats" => true,
                "app.journal" => true,
                "debug.kit_gallery" => self.debug_menu,
                "view.next_tab" | "view.previous_tab" => self.docs.len() > 0,
                "app.quit" | "app.remote_control" | "app.updates" => !cfg!(target_arch = "wasm32"),
                _ if let Some(k) = commands::recent_slot(id) => self.recent_openable(k),
                _ => PanelId::from_command(id).is_some(),
            };
        };
        let e = &d.editor;
        // While a view is framed, nothing else changes the document or the sheet.
        if d.workspace.stage == Stage::Sheet && d.sheet.framer.is_some() && ["drawing.", "edit.", "tool."].iter().any(|p| id.starts_with(p))
        {
            return false;
        }
        let section = e.document().settings().display.section.is_some();
        match id {
            "drawing.frame_view" => crate::workspaces::drawing::sheet::selected_view(e, &d.sheet).is_some(),
            "edit.undo" => e.can_undo(),
            "edit.redo" => e.history().can_redo(),
            // « Pièces » too (docs/tools/selection.md): its selection at any depth.
            // On a sheet, the view picked (docs/ui/drawing.md).
            "edit.erase" if d.workspace.stage == Stage::Sheet => !crate::workspaces::drawing::sheet::selection(e, &d.sheet).is_empty(),
            id if crate::workspaces::drawing::sheet::SheetTool::of(id).is_some() => d.sheet.shown(e.document().drawing()).is_some(),
            "edit.erase" | "edit.group" => e.anything_selected(),
            "edit.ungroup" => e.can_ungroup(),
            "edit.make_unique" => e.can_make_unique(),
            "edit.move_out" => e.can_move_out(),
            "edit.imprint" => e.can_imprint(),
            "file.export" => !e.is_exporting(),
            // On a sheet, what is picked there: the 3D selection is not what is seen.
            "edit.cut" | "edit.copy" if d.workspace.stage == Stage::Sheet => {
                !crate::workspaces::drawing::sheet::selection(e, &d.sheet).is_empty()
            }
            "edit.paste" | "edit.paste_in_place" if d.workspace.stage == Stage::Sheet => {
                d.sheet.shown(e.document().drawing()).is_some()
                    && self.clipboard.as_ref().is_some_and(|c| matches!(c.content, Copied::Sheet { .. }))
            }
            "edit.select_all" if d.workspace.stage == Stage::Sheet => d.sheet.shown(e.document().drawing()).is_some(),
            "edit.cut" | "edit.copy" => e.can_copy(),
            "edit.paste" | "edit.paste_in_place" => {
                self.clipboard.as_ref().is_some_and(|c| matches!(&c.content, Copied::Model(clip) if e.can_paste(clip)))
            }
            "view.section" | "view.section_clear" => section,
            "view.show_all" => e.has_hidden(),
            // The 3D selection; a sheet has its own (docs/ui/navigation-styles.md#zoom-selection).
            "view.zoom_selection" => d.workspace.stage != Stage::Sheet && e.anything_selected(),
            "edit.delete_guides" => e.document().component(e.guide_component()).is_ok_and(|c| !c.guides.is_empty()),
            "components.purge" => !e.library_disabled() && !e.unused_components().is_empty(),
            "drawing.add_view" | "drawing.export_pdf" | "drawing.print" => d.sheet.shown(e.document().drawing()).is_some(),
            "drawing.project_view" => crate::workspaces::drawing::sheet::can_project(e, &d.sheet),
            "drawing.group" => !crate::workspaces::drawing::sheet::selection(e, &d.sheet).is_empty(),
            "drawing.ungroup" | "drawing.make_unique" | "drawing.edit_composition" => {
                !crate::workspaces::drawing::sheet::selected_occurrences(e, &d.sheet).is_empty()
            }
            id if crate::workspaces::drawing::sheet::style_of(id).is_some() => {
                !crate::workspaces::drawing::sheet::selected_views(e, &d.sheet).is_empty()
            }
            "debug.crash_kernel" | "debug.kit_gallery" => self.debug_menu,
            "view.next_tab" | "view.previous_tab" => self.docs.len() > 1,
            "view.home" => true,
            // A tool consuming whole parts: none in a part open, whose bodies tools take there
            // (docs/model/generators.md).
            id if crate::app::tool_of(id).is_some_and(|k| k.whole_parts()) => e.open_part().is_none(),
            // Listed by this build (an unfinished one in debug builds only).
            id if let Some(w) = commands::workspace_of(id) => crate::workspaces::listed().any(|l| l.id == w),
            "app.quit" | "app.remote_control" | "app.updates" => !cfg!(target_arch = "wasm32"),
            _ if let Some(k) = commands::recent_slot(id) => self.recent_openable(k),
            _ => commands::find(id).is_some(),
        }
    }

    /// Can the recent file `k` be opened: in the list, and not known to be missing (its menu
    /// entry greyed, docs/ui/file-tabs.md#start-page)?
    fn recent_openable(&self, k: usize) -> bool {
        self.prefs.recent_files.get(k).is_some_and(|p| !self.start.missing(p))
    }

    /// Is `id` a tool waiting under the active one (the tool stack, docs/tools/interaction.md#tool-stack)?
    pub(super) fn waiting(&self, id: &str) -> bool {
        let Some(kind) = tool_of(id) else { return false };
        self.docs.active().is_some_and(|d| d.editor.suspended_tools().contains(&kind))
    }

    /// A toggle's state, or which tool is on.
    pub(super) fn checked(&self, id: &str) -> Option<bool> {
        match id {
            id if let Some(p) = PanelId::from_command(id) => return Some(self.prefs.layout(self.workspace().id).is_shown(p)),
            "view.render_stats" => return Some(self.prefs.show_render_stats),
            id if let Some(style) = crate::workspaces::drawing::sheet::style_of(id) => {
                let d = self.docs.active()?;
                let views = crate::workspaces::drawing::sheet::selected_views(&d.editor, &d.sheet);
                return Some(!views.is_empty() && views.iter().all(|(_, v)| v.style == style));
            }
            // On the sheet, Select is the sheet's tool.
            "tool.select" if self.docs.active().is_some_and(|d| d.workspace.stage == Stage::Sheet) => {
                return Some(self.docs.active()?.sheet.tool == crate::workspaces::drawing::sheet::SheetTool::Select);
            }
            "drawing.project_view" => {
                let d = self.docs.active()?;
                return Some(matches!(d.sheet.tool, crate::workspaces::drawing::sheet::SheetTool::Project { .. }));
            }
            id if let Some(tool) = crate::workspaces::drawing::sheet::SheetTool::of(id) => {
                return Some(self.docs.active()?.sheet.tool == tool);
            }
            id if let Some(w) = commands::workspace_of(id) => return Some(self.docs.active()?.workspace.id == w),
            "app.journal" => return Some(self.journal_window.is_some()),
            "debug.kit_gallery" => return Some(self.kit_gallery.is_some()),
            #[cfg(not(target_arch = "wasm32"))]
            "app.remote_control" => return Some(self.remote.is_on()),
            _ => {}
        }
        let editor = &self.docs.active()?.editor;
        let d = &editor.document().settings().display;
        match id {
            "view.parallel" => Some(editor.camera.is_parallel()),
            "view.grid" => Some(d.grid),
            "view.axes" => Some(d.axes),
            "view.guides" => Some(d.guides),
            "view.silhouettes" => Some(d.silhouettes),
            "view.xray" => Some(editor.xray()),
            "view.hide_rest_of_model" => Some(d.hide_rest_of_model),
            "view.hide_rest_of_part" => Some(d.hide_rest_of_part),
            "view.show_hidden" => Some(d.show_hidden),
            "view.section" => Some(d.section_active),
            // A tool, though started as a command of its own (the selection its sources).
            "edit.imprint" => Some(editor.tool_kind() == skraft_tools::ToolKind::Imprint),
            _ => tool_of(id).map(|k| editor.tool_kind() == k),
        }
    }

    /// Its label now (« Annuler Déplacer »).
    pub(super) fn label(&self, c: &commands::Command) -> String {
        let h = self.docs.active().map(|d| d.editor.history());
        let h = h.as_ref();
        // The generator open's changes pending undone first: no step named.
        let pending = self.docs.active().is_some_and(|d| d.editor.generator_pending());
        match c.id {
            "edit.undo" if pending => (c.label)(),
            "edit.undo" => h.and_then(|h| h.undo_op()).map_or_else(|| (c.label)(), |o| t!("menu.edit.undo_op", op = o.label())),
            "edit.redo" => h.and_then(|h| h.redo_op()).map_or_else(|| (c.label)(), |o| t!("menu.edit.redo_op", op = o.label())),
            id if let Some(f) = commands::recent_slot(id).and_then(|k| self.prefs.recent_files.get(k)) => file_name(f).to_owned(),
            // In the macOS app menu: « Quitter Skraft ».
            "app.quit" if self.native_menus() => t!("menu.app.quit", app = "Skraft"),
            _ => (c.label)(),
        }
    }

    pub(super) fn mac(&self) -> bool {
        self.ctx.os() == egui::os::OperatingSystem::Mac
    }

    /// Every command as the menus, the tool bar and the palette show it now: those available
    /// in the workspace shown, with their shortcuts unless they are hidden.
    pub(super) fn command_views(&self) -> Vec<CommandView> {
        let mac = self.mac();
        let w = self.workspace();
        COMMANDS
            .iter()
            .filter(|c| w.has(c.id))
            // An empty recent file slot is not shown; nor Quit on the web (the page is closed).
            .filter(|c| commands::recent_slot(c.id).is_none_or(|k| k < self.prefs.recent_files.len()))
            .filter(|c| c.id != "app.quit" || !cfg!(target_arch = "wasm32"))
            .map(|c| CommandView {
                id: c.id,
                label: self.label(c),
                menu: c.menu,
                group: c.group,
                enabled: self.enabled(c.id),
                checked: self.checked(c.id),
                waiting: self.waiting(c.id),
                // Not under a finger: the one place that decides it (docs/ui/touch.md#keyboard-shortcuts).
                shortcut: self.probe.shows_shortcuts().then(|| self.keymap.get(c.id)).flatten().map(|s| s.display(mac)),
            })
            .collect()
    }

    /// Runs the command `id`.
    pub(super) fn run(&mut self, id: &str) -> Result<(), Note> {
        if commands::find(id).is_none() {
            return Err(Note::info(t!("toast.command_unknown", id = id)));
        }
        if !self.workspace().has(id) || !self.enabled(id) {
            return Err(Note::info(t!("toast.command_unavailable", id = id)));
        }
        if let Some(k) = commands::recent_slot(id) {
            return self.open_recent(k);
        }
        if self.app_command(id) {
            return Ok(());
        }
        if let Some(w) = commands::workspace_of(id) {
            // Never without a document: not enabled then.
            if let Err(e) = self.set_workspace(w) {
                log::warn!("{e}");
            }
            return Ok(());
        }
        self.document_command(id)
    }

    /// Runs the command `id` if it needs no document: done?
    fn app_command(&mut self, id: &str) -> bool {
        match id {
            "file.new" => {
                self.new_document();
                true
            }
            "file.open" => {
                file::open(&self.inbox, &self.ctx);
                true
            }
            "file.import" => {
                file::import(&self.inbox, &self.ctx);
                true
            }
            "file.export" => {
                self.open_export();
                true
            }
            "file.save" | "file.save_as" => {
                self.save(id == "file.save_as");
                true
            }
            "file.close" => {
                let shown = self.docs.active().map(|d| d.id);
                self.close_documents(shown.into_iter().collect());
                true
            }
            "app.quit" => {
                self.request_quit();
                true
            }
            "view.next_tab" | "view.previous_tab" => {
                self.docs.cycle(id == "view.next_tab");
                true
            }
            "view.home" => {
                self.docs.home();
                true
            }
            "app.command_palette" => {
                self.palette = Some(Palette::default());
                true
            }
            "app.journal" => {
                self.journal_window = match self.journal_window {
                    Some(_) => None,
                    None => Some(Default::default()),
                };
                true
            }
            "debug.kit_gallery" => {
                self.kit_gallery = match self.kit_gallery {
                    Some(_) => None,
                    None => Some(Default::default()),
                };
                true
            }
            "app.about" => {
                self.about_open = true;
                true
            }
            "app.guide" => {
                crate::app::open_url(&self.ctx, guide_url(&skraft_i18n::locale()));
                true
            }
            #[cfg(not(target_arch = "wasm32"))]
            "app.updates" => {
                self.updates.open(&self.prefs.updates);
                true
            }
            "app.preferences" => {
                let first = if self.docs.active().is_some() { PrefsTab::Model } else { PrefsTab::General };
                self.prefs_window = Some(self.prefs_window.unwrap_or(first));
                true
            }
            id if let Some(p) = PanelId::from_command(id) => {
                self.prefs.layout_mut(self.workspace().id).toggle(p);
                true
            }
            "view.render_stats" => {
                self.prefs.show_render_stats = !self.prefs.show_render_stats;
                true
            }
            #[cfg(not(target_arch = "wasm32"))]
            "app.remote_control" => {
                self.set_remote(!self.remote.is_on());
                true
            }
            "edit.cut" | "edit.copy" => {
                self.copy(id == "edit.cut");
                true
            }
            "edit.paste" | "edit.paste_in_place" => {
                self.paste(id == "edit.paste_in_place");
                true
            }
            "edit.imprint" => {
                self.start_imprint();
                true
            }
            _ => false,
        }
    }

    /// Runs the command `id` on the shown document: its tools and views, then the drawing's
    /// commands, then the model's.
    fn document_command(&mut self, id: &str) -> Result<(), Note> {
        let Some(doc) = self.docs.active_mut() else {
            return Err(Note::info(t!("toast.command_unavailable", id = id)));
        };
        // On a sheet, Select (Space) is the sheet's tool (docs/ui/drawing.md#placing-views).
        if id == "tool.select" && doc.workspace.stage == Stage::Sheet {
            doc.sheet.set_tool(crate::workspaces::drawing::sheet::SheetTool::Select);
            return Ok(());
        }
        if let Some(k) = tool_of(id) {
            doc.vcb.clear();
            doc.editor.set_tool(k);
            return Ok(());
        }
        if let Some(v) = view_of(id) {
            doc.editor.standard_view(v);
            return Ok(());
        }
        // The drawing as a PDF, saved or printed, at the next frame (the GPU draws the views'
        // pictures).
        if id == "drawing.export_pdf" || id == "drawing.print" {
            if doc.sheet.shown(doc.editor.document().drawing()).is_none() {
                return Err(Note::info(t!("drawing.no_sheet")));
            }
            let print = id == "drawing.print";
            self.pdf_asked = Some(super::PdfAsked { doc: doc.id, since: self.ctx.input(|i| i.time), print });
            return Ok(());
        }
        self.drawing_command(id)
    }

    /// Runs the command `id` if it is the drawing's (docs/ui/drawing.md), else the model's.
    fn drawing_command(&mut self, id: &str) -> Result<(), Note> {
        let Some(doc) = self.docs.active_mut() else {
            return Err(Note::info(t!("toast.command_unavailable", id = id)));
        };
        // The presentation shown as a template in the library (docs/ui/drawing.md#templates).
        if id == "drawing.save_template" {
            let d = doc.editor.document();
            let Some(p) = doc.sheet.presentation(d.drawing()).filter(|p| !p.sheets.is_empty()) else {
                return Err(Note::info(t!("drawing.no_sheet")));
            };
            let name = p.name.clone();
            let bytes = d.template_file(p.id).map_err(|e| Note::error(t!("toast.template_failed"), e))?;
            #[cfg(not(target_arch = "wasm32"))]
            {
                let path = crate::workspaces::drawing::templates::install(&name, &bytes)
                    .map_err(|e| Note::error(t!("toast.template_failed"), e))?;
                self.toasts.push(Note::success(t!("toast.template_saved", file = path.display().to_string())));
                return Ok(());
            }
            #[cfg(target_arch = "wasm32")]
            {
                let _ = (name, bytes);
                return Err(Note::info(t!("toast.template_failed")));
            }
        }
        // The drawing's (docs/ui/drawing.md); zoom extents on a sheet frames the whole board.
        match id {
            "drawing.new_sheet" => {
                crate::workspaces::drawing::sheet::new_sheet(&mut doc.editor, &mut doc.sheet);
                return Ok(());
            }
            "edit.select_all" if doc.workspace.stage == Stage::Sheet => {
                crate::workspaces::drawing::sheet::select_all(&doc.editor, &mut doc.sheet);
                return Ok(());
            }
            "drawing.new_presentation" => {
                crate::workspaces::drawing::sheet::new_presentation(&mut doc.editor, &mut doc.sheet);
                return Ok(());
            }
            "drawing.add_view" => return crate::workspaces::drawing::sheet::add_view(&mut doc.editor, &mut doc.sheet).map_err(Note::info),
            "drawing.project_view" => {
                return crate::workspaces::drawing::sheet::project_view(&doc.editor, &mut doc.sheet).map_err(Note::info);
            }
            "drawing.frame_view" => return crate::workspaces::drawing::sheet::frame_view(&doc.editor, &mut doc.sheet).map_err(Note::info),
            "drawing.group" => {
                return crate::workspaces::drawing::sheet::compose_selected(&mut doc.editor, &mut doc.sheet).map_err(Note::info);
            }
            "drawing.ungroup" => {
                return crate::workspaces::drawing::sheet::ungroup_selected(&mut doc.editor, &mut doc.sheet).map_err(Note::info);
            }
            "drawing.make_unique" => {
                return crate::workspaces::drawing::sheet::unique_selected(&mut doc.editor, &doc.sheet).map_err(Note::info);
            }
            "drawing.edit_composition" => {
                return crate::workspaces::drawing::sheet::edit_selected(&doc.editor, &mut doc.sheet).map_err(Note::info);
            }
            "edit.erase" if doc.workspace.stage == Stage::Sheet => {
                return crate::workspaces::drawing::sheet::delete_selected(&mut doc.editor, &mut doc.sheet).map_err(Note::info);
            }
            id if let Some(tool) = crate::workspaces::drawing::sheet::SheetTool::of(id) => {
                doc.sheet.set_tool(tool);
                return Ok(());
            }
            id if let Some(style) = crate::workspaces::drawing::sheet::style_of(id) => {
                return crate::workspaces::drawing::sheet::set_style(&mut doc.editor, &doc.sheet, style).map_err(Note::info);
            }
            "view.zoom_extents" if doc.workspace.stage == Stage::Sheet => {
                doc.sheet.refit();
                return Ok(());
            }
            _ => {}
        }
        self.model_command(id)
    }

    /// Runs the command `id` on the model.
    fn model_command(&mut self, id: &str) -> Result<(), Note> {
        let Some(doc) = self.docs.active_mut() else {
            return Err(Note::info(t!("toast.command_unavailable", id = id)));
        };
        let mut s = doc.editor.document().settings().clone();
        let e = &mut doc.editor;
        match id {
            "edit.undo" => e.undo(),
            "edit.redo" => e.redo(),
            "edit.select_all" => e.select_all(),
            "edit.erase" => e.delete_selection(),
            "edit.group" => e.group(),
            "edit.ungroup" => e.ungroup(),
            "edit.make_unique" => e.make_unique(),
            "edit.move_out" => e.move_out(),
            "edit.delete_guides" => e.delete_guides(),
            "components.purge" => e.purge_unused(),
            "view.parallel" => {
                let p = !e.camera.is_parallel();
                e.set_parallel(p);
            }
            "view.xray" => e.set_xray(!e.xray()),
            "view.grid"
            | "view.axes"
            | "view.guides"
            | "view.silhouettes"
            | "view.hide_rest_of_model"
            | "view.hide_rest_of_part"
            | "view.show_hidden"
            | "view.section"
            | "view.section_clear" => {
                let d = &mut s.display;
                match id {
                    "view.grid" => d.grid = !d.grid,
                    "view.guides" => d.guides = !d.guides,
                    "view.axes" => d.axes = !d.axes,
                    "view.silhouettes" => d.silhouettes = !d.silhouettes,
                    "view.hide_rest_of_model" => d.hide_rest_of_model = !d.hide_rest_of_model,
                    "view.hide_rest_of_part" => d.hide_rest_of_part = !d.hide_rest_of_part,
                    "view.show_hidden" => d.show_hidden = !d.show_hidden,
                    "view.section" => d.section_active = !d.section_active,
                    _ => {
                        d.section = None;
                        d.section_active = false;
                    }
                }
                self.set_settings(s);
            }
            "view.zoom_extents" => e.zoom_extents(),
            "view.zoom_selection" => e.zoom_selection(),
            "view.show_all" => e.show_all(),
            "debug.crash_kernel" => e.crash_kernel(),
            _ => return Err(Note::info(t!("toast.command_unknown", id = id))),
        }
        Ok(())
    }

    /// Copies the shown document's selection (and erases it, for `cut`) into the app's
    /// clipboard; the system clipboard gets its token.
    pub(super) fn copy(&mut self, cut: bool) {
        let Some(d) = self.docs.active_mut() else { return };
        // The state copied from: the one before the erase, for a cut.
        let revision = d.editor.history().revision();
        let content = if d.workspace.stage == Stage::Sheet {
            let Some((fragment, bounds)) = crate::workspaces::drawing::sheet::copy_selected(&d.editor, &d.sheet) else { return };
            if cut {
                let _ = crate::workspaces::drawing::sheet::delete_selected(&mut d.editor, &mut d.sheet);
            }
            Copied::Sheet { fragment, bounds }
        } else {
            let Some(clip) = (if cut { d.editor.cut() } else { d.editor.copy() }) else { return };
            Copied::Model(clip)
        };
        self.copies += 1;
        let c = Clipboard::new(content, d.id, revision, self.copies);
        self.ctx.copy_text(c.token.clone());
        self.clipboard = Some(c);
    }

    /// Pastes the app's clipboard into the shown document: at the cursor, or `in_place`
    /// (where it was copied from).
    pub(super) fn paste(&mut self, in_place: bool) {
        let (Some(c), Some(d)) = (&self.clipboard, self.docs.active_mut()) else { return };
        let reuse = c.reuse(d.id, |r| d.editor.history().holds(r));
        d.vcb.clear();
        match &c.content {
            // At the sheet's next frame, where the pointer is known in the level open.
            Copied::Sheet { fragment, bounds } if d.workspace.stage == Stage::Sheet => {
                d.sheet.asked = Some(crate::workspaces::drawing::sheet::SheetAsk::Paste {
                    fragment: fragment.clone(),
                    bounds: *bounds,
                    in_place,
                    linked: reuse,
                });
            }
            Copied::Model(clip) if d.workspace.stage != Stage::Sheet => {
                if in_place {
                    d.editor.paste_in_place(clip, reuse);
                } else {
                    d.editor.paste(clip, reuse);
                }
            }
            _ => {}
        }
    }

    pub(super) fn act(&mut self, a: Action) {
        match a {
            Action::Command(id) => {
                if let Err(m) = self.run(id) {
                    self.toasts.push(m);
                }
                return;
            }
            Action::Tab(t) => return self.tab_action(t),
            #[cfg(not(target_arch = "wasm32"))]
            Action::RemoteRetry => return self.set_remote(true),
            #[cfg(target_arch = "wasm32")]
            Action::RemoteRetry => return,
            Action::Copy { text, note } => {
                self.ctx.copy_text(text);
                return self.toasts.push(Note::success(note));
            }
            Action::Ribbon(change) => {
                let w = self.workspace();
                return self.prefs.ribbon.apply(change, w);
            }
            Action::Workspace(id) => {
                if let Err(e) = self.set_workspace(id) {
                    log::warn!("{e}");
                }
                return;
            }
            Action::QuickPin(id) => return crate::workspaces::modelling::quick::toggle(&mut self.prefs.quick_tools, id),
            Action::ViewPin(id) => return crate::workspaces::common::viewport::view_bar::toggle(&mut self.prefs.view_bar, id),
            Action::ViewBarSide(side) => return self.prefs.view_bar_side = side,
            Action::CardList(card, list) => {
                let pref = match card {
                    crate::workspaces::common::cards::catalog::Card::Components => &mut self.prefs.components_list,
                    crate::workspaces::common::cards::catalog::Card::Compositions => &mut self.prefs.compositions_list,
                    crate::workspaces::common::cards::catalog::Card::Materials => &mut self.prefs.materials_list,
                };
                return *pref = list;
            }
            Action::NavigatorByName(on) => return self.prefs.navigator_by_name = on,
            Action::ForgetRecent(k) => {
                if k < self.prefs.recent_files.len() {
                    self.prefs.recent_files.remove(k);
                }
                return;
            }
            Action::ViewMove(id, before) => {
                return crate::workspaces::common::viewport::view_bar::move_to(&mut self.prefs.view_bar, id, before);
            }
            Action::QuickMove(id, before) => return crate::workspaces::modelling::quick::move_to(&mut self.prefs.quick_tools, id, before),
            Action::QuickTool(id) => {
                if let (Some(k), Some(d)) = (tool_of(id), self.docs.active_mut()) {
                    d.vcb.clear();
                    d.editor.start_quick_tool(k);
                }
                return;
            }
            Action::OpenCutting(material, dim) => return self.open_cutting(material, dim),
            Action::PrintCutting(output) => return self.open_print(output, false),
            Action::PrintList(output) => return self.open_print(output, true),
            Action::PartsOptions => return self.open_parts_options(),
            Action::EditMaterial(m) => return self.open_material(m),
            Action::EditComponent(c) => return self.open_component(c),
            Action::NewMaterial(family) => return self.new_material(family),
            _ => {}
        }
        let Some(doc) = self.docs.active_mut() else { return };
        let e = &mut doc.editor;
        match a {
            Action::Command(_)
            | Action::Tab(_)
            | Action::Ribbon(_)
            | Action::Workspace(_)
            | Action::QuickPin(_)
            | Action::ViewPin(_)
            | Action::ViewMove(..)
            | Action::ViewBarSide(_)
            | Action::CardList(..)
            | Action::NavigatorByName(_)
            | Action::OpenCutting(..)
            | Action::PrintCutting(_)
            | Action::PrintList(_)
            | Action::PartsOptions
            | Action::EditMaterial(_)
            | Action::EditComponent(_)
            | Action::NewMaterial(_)
            | Action::ForgetRecent(_)
            | Action::QuickMove(..)
            | Action::QuickTool(_)
            | Action::RemoteRetry
            | Action::Copy { .. } => {}
            // A body chosen in the navigator: its part opened.
            Action::SelectBody(path, body, toggle) => e.toggle_body(&path, body, toggle),
            Action::SelectBodyRange(path, bodies, add) => e.select_body_range(&path, &bodies, add),
            Action::EditBlend(node) => e.edit_blend(node),
            Action::SelectPath(p, false) => e.select_path(&p),
            Action::SelectPath(p, true) => e.toggle_path(&p),
            Action::SelectPathRange(paths, add) => e.select_path_range(&paths, add),
            Action::SelectModel => e.select_model(),
            Action::ChooseComponent(c) => e.choose_component(c),
            Action::ChooseMaterial(m) => e.choose_material(m),
            Action::PaintFamily(f) => e.set_paint_family(f),
            Action::DeleteMaterial(m) => match e.document().sequences_with(m).len() {
                0 => {
                    let _ = e.apply(skraft_model::Operation::DeleteMaterial { material: m });
                }
                n => self.deleting_coat = Some((doc.id, m, n)),
            },
            Action::PlaceComponent(c) => {
                doc.vcb.clear();
                if e.place_component(c) {
                    self.viewport.dragged_in = true;
                }
            }
            Action::SelectOccurrences(c) => e.select_occurrences_of(c),
            Action::ReplaceSelection(c) => e.replace_selection(c),
            Action::DeleteComponent(c) => e.delete_component(c),
            Action::EditProfile(p, body) => e.edit_body_profile(&p, body),
            Action::SetHidden(paths, hidden) => e.set_hidden_all(&paths, hidden),
            Action::CloseObjectMenu => e.close_object_menu(),
            Action::Apply(op) => {
                let _ = e.apply(op);
            }
            Action::ToolKey(key) => e.input(skraft_tools::ToolInput::Key { key, mods: Default::default() }),
            Action::LatchShift => self.viewport.latched.toggle_shift(e),
            Action::ToolOption(key, value) => e.set_tool_option(key, value),
            Action::ToolLength(key, text) => e.type_tool_length(key, &text),
            Action::PartScope(s) => e.set_part_scope(s),
            Action::TreeHover(row) => e.hover_tree_row(row),
            Action::TreePick(row) => e.pick_tree_row(row),
            Action::NodeMenu(Some(edit)) => e.pick_node_menu(edit),
            Action::NodeMenu(None) => e.close_node_menu(),
            Action::EditNode(path, node, edit) => e.edit_node_at(&path, node, edit),
            Action::EditGenerator(path) => e.edit_generator_at(&path),
            Action::BodySign(s) => e.set_body_sign(s),
            Action::HoverMachining(m) => e.set_listed_hover(m),
            // The view is drawn before the panels: again, for the hover to show this frame.
            Action::HoverNavigator(p) => {
                if e.set_navigator_hover(p) {
                    self.ctx.request_repaint();
                }
            }
            Action::HoverNavigatorBody(b) => {
                if e.set_navigator_body_hover(b) {
                    self.ctx.request_repaint();
                }
            }
            Action::HoverParts(paths) => {
                if e.set_parts_hover(paths) {
                    self.ctx.request_repaint();
                }
            }
            Action::PickTexture(m) => file::pick_texture(doc.id, m, &self.inbox, &self.ctx),
            Action::SetMaterialKind(m, kind) => {
                let _ = e.apply(material_kind_op(&self.prefs, e.document(), m, kind));
            }
            Action::MaterialPreset(m, event) => {
                if let Some(op) = material_preset_op(&mut self.prefs, &mut self.toasts, e.document(), m, event) {
                    let _ = e.apply(op);
                }
            }
            Action::ImportMaterials => file::import_materials(&self.inbox, &self.ctx),
            Action::ExportMaterials(one) => {
                let document = doc.editor.document();
                // One: its name; all: the model's.
                let name = match one.and_then(|id| document.material(id).ok()) {
                    Some(m) => m.name.clone(),
                    None => {
                        let name = doc.name();
                        let stem = std::path::Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        t!("panel.materials.export_name", model = stem)
                    }
                };
                let ids: Vec<skraft_model::Id> = one.into_iter().collect();
                match document.materials_file(&ids) {
                    Ok(bytes) => file::export_materials(bytes, &name, &self.inbox, &self.ctx),
                    Err(err) => self.toasts.push(Note::error(t!("toast.export_failed"), err)),
                }
            }
            Action::PaintWith(m) => {
                e.choose_material(m);
                if e.tool_kind() != ToolKind::Paint {
                    doc.vcb.clear();
                    e.set_tool(ToolKind::Paint);
                }
            }
        }
    }
}

/// The operation giving the item `m` of `doc` the type `kind`, from the user's defaults for it
/// (docs/decisions/0064-material-standards-and-parts-list-groups.md).
pub(super) fn material_kind_op(
    prefs: &Preferences,
    doc: &skraft_model::Document,
    m: skraft_model::Id,
    kind: skraft_model::MaterialKind,
) -> skraft_model::Operation {
    // A finish's types hold nothing to default.
    let defaults = (kind.family() != skraft_model::Family::Finish).then(|| prefs.material_defaults(kind, &doc.settings().units));
    skraft_model::Operation::SetMaterialKind { material: m, kind, defaults }
}

/// What the presets' menu of the item `m` of `doc` decided (decision 0067): the operation filling
/// its values, if any; what was kept or refused said in a toast.
pub(super) fn material_preset_op(
    prefs: &mut Preferences,
    toasts: &mut crate::window::toasts::Toasts,
    doc: &skraft_model::Document,
    m: skraft_model::Id,
    event: crate::presets::PresetEvent,
) -> Option<skraft_model::Operation> {
    use crate::presets::Handled;
    let spec = doc.material(m).ok()?.spec.type_spec().clone();
    let units = doc.settings().units.clone();
    let dict = crate::prefs::material_dictionary(spec.kind());
    let origin = crate::presets::Dict { name: &dict, origin: Preferences::material_origin(spec.kind(), &units), project_keys: &[] };
    match prefs.presets.handle_in(origin, event, &spec) {
        Handled::Fill(spec) => return Some(skraft_model::Operation::SetMaterialSpec { material: m, spec }),
        Handled::Changed(said) => toasts.push(Note::success(said)),
        Handled::Refused(why) => toasts.push(Note::info(why)),
    }
    None
}

/// The user guide on the web (docs/guide.md#on-the-web), in the interface's language if the
/// guide has it (French, English), else English: published with the web app, the latest
/// version's.
fn guide_url(locale: &str) -> String {
    let language = if locale.starts_with("fr") { "fr" } else { "en" };
    format!("https://try.skraft.app/guide/{language}/")
}

/// A page of the user guide on the web (`parts`: `guide/fr/parts.html`), in that language.
pub(crate) fn guide_page_url(locale: &str, page: &str) -> String {
    format!("{}{page}.html", guide_url(locale))
}

#[cfg(test)]
mod guide_tests {
    #[test]
    fn the_guide_opens_in_the_interfaces_language() {
        assert_eq!(super::guide_url("fr"), "https://try.skraft.app/guide/fr/");
        assert_eq!(super::guide_url("en"), "https://try.skraft.app/guide/en/");
        // A language the guide does not have: English.
        assert_eq!(super::guide_url("de"), "https://try.skraft.app/guide/en/");
        assert_eq!(super::guide_page_url("fr-FR", "parts"), "https://try.skraft.app/guide/fr/parts.html");
    }
}
