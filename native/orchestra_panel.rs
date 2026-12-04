//! Orkestra panel opened by `/orchestra`.
//!
//! `/orchestra` opens the role-model screen directly: Reasoning, Execution, Debugging and Testing
//! each get a provider, model and effort, and **Kaydet** persists them for every later task.
//! The plan, preview and run flows sit below the roles on the same screen. The panel reuses the
//! shared list-selection view, so Up/Down, Enter and Esc behave like the other Codex pickers.
//! Planning, preview, and execution are submitted to the `orchestra` skill.

use super::*;
use crate::bottom_pane::popup_consts::standard_popup_hint_line;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

pub(crate) const ORCHESTRA_SKILL_PREFIX: &str = "$orchestra ";
pub(crate) const ORCHESTRA_PANEL_VIEW_ID: &str = "orchestra-panel";
pub(crate) const ORCHESTRA_PANEL_TITLE: &str = "Orkestra";
const ORCHESTRA_PANEL_SUBTITLE: &str =
    "Rollere model ve efor ata, Kaydet ile sakla; kayıtlı seçimler sonraki işlerde geçerlidir.";

/// One Orkestra workflow offered by the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OrchestraPanelAction {
    /// `orkestra plan`: split a goal into tasks and write a new plan.
    Draft,
    /// `orkestra run PLAN --dry-run`: show task IDs, models and dependencies.
    Preview,
    /// `orkestra run PLAN`: preview, then execute the plan.
    Run,
}

impl OrchestraPanelAction {
    pub(crate) const ALL: [Self; 3] = [Self::Draft, Self::Preview, Self::Run];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Draft => "Plan oluştur",
            Self::Preview => "Planı önizle",
            Self::Run => "Planı çalıştır",
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Draft => "Hedefi alt görevlere böl, yeni plan dosyası yaz",
            Self::Preview => "Görevleri, modelleri ve bağımlılıkları göster (--dry-run)",
            Self::Run => "Planı önizle, ardından orkestra run ile yürüt",
        }
    }

    fn instruction(self) -> &'static str {
        match self {
            Self::Draft => "Yeni bir Orkestra planı oluştur.",
            Self::Preview => "Mevcut Orkestra planını önizle (orkestra run PLAN --dry-run).",
            Self::Run => "Orkestra planını önizle ve çalıştır (orkestra run PLAN).",
        }
    }

    fn request_label(self) -> &'static str {
        match self {
            Self::Draft => "Hedef:",
            Self::Preview | Self::Run => "İstek:",
        }
    }

    /// Whether the flow cannot start without user text (a goal or assignments).
    pub(crate) fn needs_request(self) -> bool {
        matches!(self, Self::Draft)
    }

    /// The `$orchestra` message for this flow.
    ///
    /// Without a request, flows that need one end with their label and a trailing space so the
    /// user can keep typing in the composer.
    pub(crate) fn message(self, request: Option<&str>) -> String {
        let instruction = self.instruction();
        let label = self.request_label();
        match request.map(str::trim).filter(|request| !request.is_empty()) {
            Some(request) => format!("{ORCHESTRA_SKILL_PREFIX}{instruction} {label} {request}"),
            None if self.needs_request() => {
                format!("{ORCHESTRA_SKILL_PREFIX}{instruction} {label} ")
            }
            None => format!("{ORCHESTRA_SKILL_PREFIX}{instruction}"),
        }
    }
}

/// Outcome of the Orkestra panel, routed back to the chat widget through the app event loop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OrchestraPanelEvent {
    Select {
        action: OrchestraPanelAction,
        request: Option<String>,
    },
    Cancel {
        request: Option<String>,
    },
    Roles(RoleDraft),
    /// A flow chosen from the role screen. Unsaved role edits are persisted first.
    Flow(OrchestraPanelAction, RoleDraft),
    Providers(RoleDraft, Role),
    Load(RoleDraft, Role, Provider),
    Loaded(
        RoleDraft,
        Role,
        Provider,
        LoadingView,
        Result<Vec<CatalogModel>, String>,
    ),
    Models(RoleDraft, Role, Provider, Arc<[CatalogModel]>),
    Efforts(RoleDraft, Role, Provider, Arc<[CatalogModel]>, usize),
    Save(RoleDraft),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Role {
    Reasoning,
    Execution,
    Debugging,
    Testing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Provider {
    Codex,
    Antigravity,
}

impl Provider {
    fn slug(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Codex => "Codex CLI",
            Self::Antigravity => "Antigravity CLI",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    provider: Provider,
    model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    effort: Option<String>,
}

type Assignments = BTreeMap<Role, Assignment>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RoleDraft {
    request: Option<String>,
    roles: Assignments,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct CatalogModel {
    model: String,
    efforts: Vec<String>,
}

// Only the loading popup retains a strong reference. A late result cannot replace a
// newer popup, even if the user opened the same provider and role again.
#[derive(Clone, Debug)]
pub(crate) struct LoadingView(Weak<()>);
impl PartialEq for LoadingView {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}
impl Eq for LoadingView {}

const LOADING_VIEW_ID: &str = "orchestra-loading";
const PROFILE: &str = "orchestra-role-models.json";

fn model_catalog(provider: Provider) -> Result<Vec<CatalogModel>, String> {
    let exe = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .map_err(|e| e.to_string())?;
    let root = exe
        .ancestors()
        .nth(3)
        .filter(|_| exe.ends_with(".orkestra/native/codex"))
        .ok_or_else(|| "Orkestra kurulum dizini bulunamadı.".to_string())?;
    let output = std::process::Command::new(root.join("orkestra"))
        .args(["models", provider.slug(), "--json"])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let models: Vec<CatalogModel> =
        serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    if models.is_empty() {
        return Err("Katalogda model yok.".into());
    }
    Ok(models)
}

fn event_row(
    name: impl Into<String>,
    description: Option<String>,
    event: OrchestraPanelEvent,
) -> SelectionItem {
    SelectionItem {
        name: name.into(),
        description,
        actions: vec![Box::new(move |tx| {
            tx.send(AppEvent::OrchestraPanel(event.clone()))
        })],
        dismiss_on_select: true,
        ..Default::default()
    }
}

fn picker(
    title: String,
    subtitle: String,
    items: Vec<SelectionItem>,
    back: OrchestraPanelEvent,
) -> SelectionViewParams {
    SelectionViewParams {
        title: Some(title),
        subtitle: Some(subtitle),
        items,
        on_cancel: Some(Box::new(move |tx| {
            tx.send(AppEvent::OrchestraPanel(back.clone()))
        })),
        ..SelectionViewParams::picker()
    }
}

fn normalized_request(request: Option<String>) -> Option<String> {
    request
        .map(|request| request.trim().to_string())
        .filter(|request| !request.is_empty())
}

impl ChatWidget {
    fn read_orchestra_roles(&self) -> Result<Assignments, String> {
        let bytes = match std::fs::read(self.config.codex_home.join(PROFILE)) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Assignments::new()),
            Err(err) => return Err(err.to_string()),
        };
        let roles: Assignments = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if roles.values().any(|a| {
            a.model.trim().is_empty()
                || a.model.chars().any(char::is_control)
                || a.effort
                    .as_ref()
                    .is_some_and(|e| e.trim().is_empty() || e.chars().any(char::is_control))
        }) {
            return Err("Rol ataması geçersiz.".into());
        }
        Ok(roles)
    }

    pub(super) fn orchestra_roles_json(&self) -> Option<String> {
        let roles = self.read_orchestra_roles().ok()?;
        if roles.is_empty() {
            return None;
        }
        serde_json::to_string(&roles).ok()
    }

    pub(super) fn orchestra_prefers_antigravity(&self) -> bool {
        let Some(sample) = self.rate_limit_snapshots_by_limit_id.get("codex") else {
            return false;
        };
        let now = chrono::Local::now();
        let age = now - sample.captured_at;
        (chrono::Duration::zero()..=chrono::Duration::minutes(15)).contains(&age)
            && sample
                .primary
                .iter()
                .chain(sample.secondary.iter())
                .any(|window| {
                    window.window_minutes == Some(300)
                        && window.used_percent > 75.0
                        && window
                            .resets_at_unix
                            .is_none_or(|reset| reset > now.timestamp())
                })
    }

    pub(super) fn append_orchestra_profile(&self, text: &str, items: &mut Vec<UserInput>) {
        let text = text.trim_start();
        if text.is_empty()
            || text.starts_with(['!', '/'])
            || text.split_whitespace().any(|word| word == "$orchestra")
            || items
                .iter()
                .any(|item| matches!(item, UserInput::Skill { name, .. } if name == "orchestra"))
        {
            return;
        }
        let Some(roles) = self.orchestra_roles_json() else {
            return;
        };
        let flag = if self.orchestra_prefers_antigravity() {
            "\n--antigravity-fallback"
        } else {
            ""
        };
        items.push(UserInput::Text {
            text: format!("Orkestra otomatik iş akışı\n$orchestra becerisini kullan. Önceki kullanıcı isteğini bu rol atamalarıyla yürüt.\nRol atamaları: {roles}{flag}"),
            text_elements: Vec::new(),
        });
        if let Some(skill) = self
            .bottom_pane
            .skills()
            .and_then(|skills| skills.iter().find(|s| s.name == "orchestra"))
        {
            items.push(UserInput::Skill {
                name: skill.name.clone(),
                path: std::path::PathBuf::from(skill.path.as_str()),
            });
        }
    }

    fn save_orchestra_roles(&self, roles: &Assignments) -> std::io::Result<()> {
        let home = self.config.codex_home.as_path();
        let file = tempfile::NamedTempFile::new_in(home)?;
        serde_json::to_writer_pretty(file.as_file(), roles)?;
        file.as_file().sync_all()?;
        file.persist(home.join(PROFILE))?;
        Ok(())
    }

    fn role_picker(&mut self, draft: RoleDraft, notice: Option<String>) {
        use OrchestraPanelEvent as E;
        let mut items = Vec::new();
        for role in [
            Role::Reasoning,
            Role::Execution,
            Role::Debugging,
            Role::Testing,
        ] {
            let description = draft
                .roles
                .get(&role)
                .map(|a| {
                    let effort = a.effort.as_deref().unwrap_or("varsayılan");
                    format!("{} · {} · {effort}", a.provider.label(), a.model)
                })
                .unwrap_or_else(|| "Atanmadı".into());
            items.push(event_row(
                format!("{role:?}"),
                Some(description),
                E::Providers(draft.clone(), role),
            ));
        }
        items.push(event_row(
            "Kaydet",
            Some("Seçimleri kaydet; sonraki tüm işlerde kullanılır".into()),
            E::Save(draft.clone()),
        ));
        for action in OrchestraPanelAction::ALL {
            items.push(event_row(
                action.title(),
                Some(action.description().into()),
                E::Flow(action, draft.clone()),
            ));
        }
        let subtitle = notice.unwrap_or_else(|| match &draft.request {
            Some(request) => format!("İstek: {request}"),
            None => ORCHESTRA_PANEL_SUBTITLE.to_string(),
        });
        let back = E::Cancel {
            request: draft.request,
        };
        let mut params = picker("Orkestra · Rol modelleri".into(), subtitle, items, back);
        params.view_id = Some(ORCHESTRA_PANEL_VIEW_ID);
        params.footer_hint = Some(standard_popup_hint_line());
        self.bottom_pane.show_selection_view(params);
    }

    fn catalog_picker(
        draft: RoleDraft,
        role: Role,
        provider: Provider,
        models: Arc<[CatalogModel]>,
    ) -> SelectionViewParams {
        use OrchestraPanelEvent as E;
        let items = models
            .iter()
            .enumerate()
            .map(|(idx, model)| {
                event_row(
                    &model.model,
                    None,
                    E::Efforts(draft.clone(), role, provider, models.clone(), idx),
                )
            })
            .collect();
        picker(
            format!("{role:?} · {}", provider.label()),
            "Model seç.".into(),
            items,
            E::Providers(draft, role),
        )
    }

    /// Open the Orkestra panel, carrying any inline `/orchestra <istek>` text into the screen.
    pub(crate) fn open_orchestra_panel(&mut self, request: Option<String>) {
        let result = self.read_orchestra_roles();
        let notice = result
            .as_ref()
            .err()
            .map(|e| format!("Atamalar okunamadı: {e}"));
        self.role_picker(
            RoleDraft {
                request: normalized_request(request),
                roles: result.unwrap_or_default(),
            },
            notice,
        );
        self.request_redraw();
    }

    /// Apply the panel outcome: submit the flow, prefill the composer, or restore the request.
    pub(crate) fn handle_orchestra_panel_event(&mut self, event: OrchestraPanelEvent) {
        match event {
            OrchestraPanelEvent::Flow(action, draft) => {
                let saved = self.read_orchestra_roles().unwrap_or_default();
                if saved != draft.roles {
                    if let Err(e) = self.save_orchestra_roles(&draft.roles) {
                        self.role_picker(draft, Some(format!("Kaydedilemedi: {e}")));
                        self.request_redraw();
                        return;
                    }
                    self.add_info_message("Orkestra rol modelleri kaydedildi.".into(), None);
                }
                self.handle_orchestra_panel_event(OrchestraPanelEvent::Select {
                    action,
                    request: draft.request,
                });
            }
            OrchestraPanelEvent::Roles(draft) => self.role_picker(draft, None),
            OrchestraPanelEvent::Providers(draft, role) => {
                use OrchestraPanelEvent as E;
                let mut items = Vec::new();
                for provider in [Provider::Codex, Provider::Antigravity] {
                    let mut item = event_row(
                        provider.label(),
                        None,
                        E::Load(draft.clone(), role, provider),
                    );
                    if role == Role::Execution && provider == Provider::Antigravity {
                        item.disabled_reason =
                            Some("Dosya yazan görevler Codex CLI gerektirir.".into());
                    }
                    items.push(item);
                }
                if draft.roles.contains_key(&role) {
                    let mut cleared = draft.clone();
                    cleared.roles.remove(&role);
                    items.push(event_row("Atamayı kaldır", None, E::Roles(cleared)));
                }
                self.bottom_pane.show_selection_view(picker(
                    format!("{role:?}"),
                    "Sağlayıcı seç.".into(),
                    items,
                    E::Roles(draft),
                ));
            }
            OrchestraPanelEvent::Load(draft, role, provider) => {
                use OrchestraPanelEvent as E;
                let lifetime = Arc::new(());
                let view = LoadingView(Arc::downgrade(&lifetime));
                let back = E::Providers(draft.clone(), role);
                let mut params = picker(
                    format!("{role:?} · {}", provider.label()),
                    "Modeller yükleniyor…".into(),
                    vec![],
                    back.clone(),
                );
                params.view_id = Some(LOADING_VIEW_ID);
                params.on_cancel = Some(Box::new(move |tx| {
                    let _guard = &lifetime;
                    tx.send(AppEvent::OrchestraPanel(back.clone()));
                }));
                self.bottom_pane.show_selection_view(params);
                let tx = self.app_event_tx.clone();
                tokio::task::spawn_blocking(move || {
                    let models = model_catalog(provider);
                    tx.send(AppEvent::OrchestraPanel(E::Loaded(
                        draft, role, provider, view, models,
                    )));
                });
            }
            OrchestraPanelEvent::Loaded(draft, role, provider, view, result) => {
                if view.0.upgrade().is_none() {
                    return;
                }
                use OrchestraPanelEvent as E;
                let params = match result {
                    Ok(models) => Self::catalog_picker(draft, role, provider, models.into()),
                    Err(error) => picker(
                        format!("{} kataloğu açılamadı", provider.label()),
                        error,
                        vec![event_row(
                            "Tekrar dene",
                            None,
                            E::Load(draft.clone(), role, provider),
                        )],
                        E::Providers(draft, role),
                    ),
                };
                self.bottom_pane
                    .replace_selection_view_if_present(LOADING_VIEW_ID, params);
            }
            OrchestraPanelEvent::Models(draft, role, provider, models) => {
                self.bottom_pane
                    .show_selection_view(Self::catalog_picker(draft, role, provider, models));
            }
            OrchestraPanelEvent::Efforts(draft, role, provider, models, index) => {
                use OrchestraPanelEvent as E;
                let model = &models[index];
                let items = std::iter::once(None)
                    .chain(model.efforts.iter().map(Some))
                    .map(|effort| {
                        let mut next = draft.clone();
                        next.roles.insert(
                            role,
                            Assignment {
                                provider,
                                model: model.model.clone(),
                                effort: effort.cloned(),
                            },
                        );
                        event_row(
                            effort.map(String::as_str).unwrap_or("Varsayılan"),
                            None,
                            E::Roles(next),
                        )
                    })
                    .collect();
                self.bottom_pane.show_selection_view(picker(
                    format!("{role:?} · {}", model.model),
                    "Efor seç.".into(),
                    items,
                    E::Models(draft, role, provider, models),
                ));
            }
            OrchestraPanelEvent::Save(draft) => {
                if let Err(e) = self.save_orchestra_roles(&draft.roles) {
                    self.role_picker(draft, Some(format!("Kaydedilemedi: {e}")));
                } else {
                    let message = if draft.roles.is_empty() {
                        "Orkestra rol atamaları kapalı."
                    } else {
                        "Orkestra rol modelleri kaydedildi."
                    };
                    self.add_info_message(message.into(), None);
                    self.handle_orchestra_panel_event(OrchestraPanelEvent::Cancel {
                        request: draft.request,
                    });
                }
            }
            OrchestraPanelEvent::Select { action, request } => {
                let request = normalized_request(request);
                let text = action.message(request.as_deref());
                if request.is_none() && action.needs_request() {
                    self.insert_str(&text);
                } else {
                    self.submit_user_message_with_shell_escape_policy(
                        text.into(),
                        ShellEscapePolicy::Disallow,
                    );
                }
            }
            OrchestraPanelEvent::Cancel { request } => {
                if let Some(request) = normalized_request(request)
                    && self.bottom_pane.composer_text().is_empty()
                {
                    self.bottom_pane.set_composer_text(
                        format!("/orchestra {request}"),
                        Vec::new(),
                        Vec::new(),
                    );
                }
            }
        }
        self.request_redraw();
    }
}
