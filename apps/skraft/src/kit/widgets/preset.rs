//! An action's box and its presets' menu (docs/ui/presets.md, decision 0067).

use skraft_i18n::t;

use super::button::{Confirm, TextButton, confirm_buttons};
use super::field::{FieldLook, live_field};
use super::menu::MenuEntry;
use super::modal::{FORM_WIDTH, ModalBox};
use crate::kit::icons;
use crate::kit::style::Tip;
use crate::presets::{PresetEvent, Source, name_refusal};

/// The « Préréglages » menu of a box, and what it asks before doing it: a name (a new preset, a
/// renamed one), a confirmation (replacing, deleting). Kept by the box that shows it.
#[derive(Clone, Debug, Default)]
pub(crate) struct PresetMenu {
    prompt: Option<Prompt>,
}

/// What the menu asks, in a box of its own over the action's.
#[derive(Clone, Debug)]
enum Prompt {
    New { text: String },
    Rename { from: String, text: String },
    Replace(Option<String>),
    Delete(String),
}

impl PresetMenu {
    /// The menu's button in `ui` (handle `<id>:presets`), its menu, then the box asking what it
    /// needs: what was decided, once named or confirmed. `names`: the named presets.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, id: &str, names: &[String]) -> Option<PresetEvent> {
        let button = TextButton::new(t!("preset.label")).icon(icons::PRESETS).menu().small().show(ui).tip(t!("preset.tip"));
        crate::kit::handles::publish(|| format!("{id}:presets"), button.rect);
        let mut event = None;
        let mut prompt = None;
        egui::Popup::menu(&button).id(ui.make_persistent_id((id, "presets"))).style(crate::kit::style::menu).show(|ui| {
            let entry = |ui: &mut egui::Ui, label: String, handle: String| MenuEntry::new(label).handle(handle).show(ui);
            ui.label(crate::kit::style::caption(t!("preset.restore")));
            if entry(ui, t!("preset.origin"), format!("{id}:preset:origin")) {
                event = Some(PresetEvent::Restore(Source::Origin));
            }
            if entry(ui, t!("preset.mine"), format!("{id}:preset:mine")) {
                event = Some(PresetEvent::Restore(Source::Mine));
            }
            for (k, name) in names.iter().enumerate() {
                if entry(ui, name.clone(), format!("{id}:preset:named:{k}")) {
                    event = Some(PresetEvent::Restore(Source::Named(name.clone())));
                }
            }
            ui.separator();
            ui.label(crate::kit::style::caption(t!("preset.save_to")));
            if entry(ui, t!("preset.mine"), format!("{id}:preset:save_mine")) {
                prompt = Some(Prompt::Replace(None));
            }
            for (k, name) in names.iter().enumerate() {
                if entry(ui, name.clone(), format!("{id}:preset:save:{k}")) {
                    prompt = Some(Prompt::Replace(Some(name.clone())));
                }
            }
            if entry(ui, format!("{}…", t!("preset.new")), format!("{id}:preset:new")) {
                prompt = Some(Prompt::New { text: String::new() });
            }
            if !names.is_empty() {
                ui.separator();
                ui.menu_button(t!("preset.rename"), |ui| {
                    for (k, name) in names.iter().enumerate() {
                        if entry(ui, format!("{name}…"), format!("{id}:preset:rename:{k}")) {
                            prompt = Some(Prompt::Rename { from: name.clone(), text: name.clone() });
                        }
                    }
                });
                ui.menu_button(t!("preset.delete"), |ui| {
                    for (k, name) in names.iter().enumerate() {
                        if entry(ui, format!("{name}…"), format!("{id}:preset:delete:{k}")) {
                            prompt = Some(Prompt::Delete(name.clone()));
                        }
                    }
                });
            }
        });
        if prompt.is_some() {
            self.prompt = prompt;
        }
        event.or_else(|| self.prompt(ui.ctx(), id, names))
    }

    /// The box asking a name or a confirmation, while one is asked.
    fn prompt(&mut self, ctx: &egui::Context, id: &str, names: &[String]) -> Option<PresetEvent> {
        let prompt = self.prompt.as_mut()?;
        let (title, ok) = match prompt {
            Prompt::New { .. } => (t!("preset.new"), t!("preset.create")),
            Prompt::Rename { from, .. } => (t!("preset.rename_title", name = from.clone()), t!("preset.rename")),
            Prompt::Replace(_) => (t!("preset.replace_title"), t!("preset.replace")),
            Prompt::Delete(_) => (t!("preset.delete_title"), t!("preset.delete")),
        };
        let why = match prompt {
            Prompt::New { text } => name_refusal(names, text, None),
            Prompt::Rename { from, text } => name_refusal(names, text, Some(from)),
            _ => None,
        };
        let mut answer = None;
        let box_id = egui::Id::unique("preset_prompt").with(id);
        let modal = match prompt {
            Prompt::New { .. } | Prompt::Rename { .. } => ModalBox::form(box_id, 340.0, title),
            Prompt::Replace(_) | Prompt::Delete(_) => ModalBox::question(box_id, 340.0, title),
        };
        let modal = modal.show(ctx, |m| {
            m.body(|ui| match prompt {
                Prompt::New { text } | Prompt::Rename { text, .. } => {
                    let field_id = egui::Id::unique("preset_name").with(id);
                    let hint = t!("preset.name_hint");
                    let look = FieldLook {
                        hint: Some(&hint),
                        tip: None,
                        width: ui.available_width(),
                        align: egui::Align2::LEFT_CENTER,
                        lit: false,
                        bad: why.is_some() && !text.is_empty(),
                        addon: None,
                        unit: "",
                        handle: Some(format!("{id}:preset_name")),
                        reset: None,
                    };
                    let field = live_field(ui, field_id, text, look);
                    if !ui.memory(|m| m.has_focus(field_id)) && ui.memory(|m| m.focused().is_none()) {
                        field.request_focus();
                    }
                }
                Prompt::Replace(name) => {
                    let name = name.clone().unwrap_or_else(|| t!("preset.mine"));
                    ui.label(t!("preset.replace_question", name = name));
                }
                Prompt::Delete(name) => {
                    ui.label(t!("preset.delete_question", name = name.clone()));
                }
            });
            if let Prompt::New { text } | Prompt::Rename { text, .. } = prompt {
                m.message(why.as_deref().filter(|_| !text.is_empty()));
            }
            m.foot(|ui| match confirm_buttons(ui, &format!("{id}:preset_prompt"), ok, why.is_none(), t!("preset.cancel")) {
                Some(Confirm::Ok) => answer = Some(true),
                Some(Confirm::Cancel) => answer = Some(false),
                None => {}
            });
        });
        if answer.is_none() && why.is_none() && modal.entered() {
            answer = Some(true);
        }
        if answer.is_none() && modal.cancelled() {
            answer = Some(false);
        }
        let done = answer?;
        let prompt = self.prompt.take()?;
        if !done {
            return None;
        }
        Some(match prompt {
            Prompt::New { text } => PresetEvent::New(text.trim().to_owned()),
            Prompt::Rename { from, text } => PresetEvent::Rename { from, to: text.trim().to_owned() },
            Prompt::Replace(None) => PresetEvent::SaveMine,
            Prompt::Replace(Some(name)) => PresetEvent::Replace(name),
            Prompt::Delete(name) => PresetEvent::Delete(name),
        })
    }
}

/// What an action box's `body` draws: the setting commanding the others, in its band (a cutting
/// diagram's type, [`ActionBox::command`]),
/// or the settings of a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BoxPart {
    Command,
    Tab(usize),
}

/// What the user did in an action's box this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BoxAnswer {
    Open,
    Cancel,
    /// Its action's button, or Enter.
    Run,
    /// Its side button (the kit's gallery has one).
    Side,
}

/// The box of an action with settings (decision 0067): its title and subject, the « Préréglages »
/// menu and the guide's page in its header, its settings (in tabs when it has some), then a side
/// button if any, « Annuler » and the action's. Enter runs it, typed in a field too, Esc
/// cancels.
pub(crate) struct ActionBox<'a> {
    id: &'a str,
    title: String,
    subject: Option<String>,
    width: f32,
    run: String,
    run_enabled: bool,
    side: Option<String>,
    /// The side button acts at once: no « … » after its label.
    side_acts: bool,
    guide: Option<&'a str>,
    tabs: Vec<String>,
    /// Which of its tabs hold what cannot be read.
    wrong: Vec<bool>,
    command: bool,
    /// What is wrong, if anything; None: nothing can be.
    message: Option<Option<String>>,
}

impl<'a> ActionBox<'a> {
    /// The box under `id` (its handles' prefix), its action's button labelled `run`.
    pub(crate) fn new(id: &'a str, title: impl Into<String>, run: impl Into<String>) -> Self {
        ActionBox {
            id,
            title: title.into(),
            subject: None,
            width: FORM_WIDTH,
            run: run.into(),
            run_enabled: true,
            side: None,
            side_acts: false,
            guide: None,
            tabs: Vec::new(),
            wrong: Vec::new(),
            command: false,
            message: None,
        }
    }

    /// What it acts on, after its title (« CP Bouleau / 18 »).
    pub(crate) fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Whether its action can run (its settings read).
    pub(crate) fn run_enabled(mut self, enabled: bool) -> Self {
        self.run_enabled = enabled;
        self
    }

    /// A button at the foot's left (handle `<id>:side`).
    pub(crate) fn side(mut self, label: impl Into<String>) -> Self {
        self.side = Some(label.into());
        self
    }

    /// The side button does what it says at once, with no box after it: no « … ».
    pub(crate) fn side_acts(mut self) -> Self {
        self.side_acts = true;
        self
    }

    /// Its page of the user guide (`parts`): « Aide » opens it.
    pub(crate) fn guide(mut self, page: &'a str) -> Self {
        self.guide = Some(page);
        self
    }

    /// Its tabs: the one shown comes back when the box opens again (handles `<id>:tab:<k>`).
    pub(crate) fn tabs(mut self, tabs: Vec<String>) -> Self {
        self.tabs = tabs;
        self
    }

    /// Which of its tabs hold what cannot be read: marked with the warning sign.
    pub(crate) fn wrong(mut self, wrong: Vec<bool>) -> Self {
        self.wrong = wrong;
        self
    }

    /// A setting commands the others: drawn in the band ([`BoxPart::Command`]).
    pub(crate) fn command(mut self) -> Self {
        self.command = true;
        self
    }

    /// What is wrong in its settings, if anything, its place kept ([`ModalParts::message`](super::ModalParts::message)).
    pub(crate) fn message(mut self, text: Option<String>) -> Self {
        self.message = Some(text);
        self
    }

    /// Draws the box: `body` its commanding setting if any, then its settings, given the tab shown. What the user did, and what its
    /// presets' menu decided when it has one (`presets`: the menu and the named presets).
    pub(crate) fn show(
        self,
        ctx: &egui::Context,
        presets: Option<(&mut PresetMenu, &[String])>,
        mut body: impl FnMut(&mut egui::Ui, BoxPart),
    ) -> (BoxAnswer, Option<PresetEvent>) {
        let id = self.id;
        let mut answer = BoxAnswer::Open;
        let mut event = None;
        let tab_id = egui::Id::unique("action_box_tab").with(id);
        let mut tab = ctx.data_mut(|d| d.get_persisted::<usize>(tab_id)).unwrap_or(0).min(self.tabs.len().saturating_sub(1));
        let title = match &self.subject {
            Some(s) => egui::RichText::new(format!("{} · {s}", self.title)),
            None => egui::RichText::new(self.title.clone()),
        };
        let modal = ModalBox::form(egui::Id::unique("action_box").with(id), self.width, title).show(ctx, |m| {
            let tools = |ui: &mut egui::Ui| {
                if let Some(page) = self.guide {
                    let help = TextButton::new(t!("action_box.help")).icon(icons::HELP).small().show(ui).tip(t!("action_box.help_tip"));
                    crate::kit::handles::publish(|| format!("{id}:help"), help.rect);
                    if help.clicked() {
                        crate::app::open_url(ui.ctx(), crate::app::guide_page_url(&skraft_i18n::locale(), page));
                    }
                }
                if let Some((menu, names)) = presets {
                    event = menu.show(ui, id, names);
                }
            };
            m.head(tools);
            if self.command {
                m.command(|ui| body(ui, BoxPart::Command));
            }
            if !self.tabs.is_empty()
                && let Some(k) = m.tabs(&self.tabs, tab, &self.wrong, |k| format!("{id}:tab:{k}"))
            {
                tab = k;
                ctx.data_mut(|d| d.insert_persisted(tab_id, k));
            }
            m.body(|ui| body(ui, BoxPart::Tab(tab)));
            if let Some(text) = &self.message {
                m.message(text.as_deref());
            }
            m.foot(|ui| {
                if let Some(side) = &self.side {
                    let label = if self.side_acts { side.clone() } else { format!("{side}…") };
                    let r = TextButton::new(label).show(ui);
                    crate::kit::handles::publish(|| format!("{id}:side"), r.rect);
                    if r.clicked() {
                        answer = BoxAnswer::Side;
                    }
                }
                // Against the right edge, as every box's.
                match confirm_buttons(ui, id, self.run.clone(), self.run_enabled, t!("action_box.cancel")) {
                    Some(Confirm::Ok) => answer = BoxAnswer::Run,
                    Some(Confirm::Cancel) => answer = BoxAnswer::Cancel,
                    None => {}
                }
            });
        });
        if answer == BoxAnswer::Open && self.run_enabled && event.is_none() && modal.entered() {
            answer = BoxAnswer::Run;
        }
        if answer == BoxAnswer::Open && event.is_none() && modal.cancelled() {
            answer = BoxAnswer::Cancel;
        }
        (answer, event)
    }
}
