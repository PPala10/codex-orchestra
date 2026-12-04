//! `/orchestra` panel: role-model screen, arrow navigation, Enter selection, Esc cancel and inline requests.

use super::*;
use crate::chatwidget::orchestra_panel::ORCHESTRA_PANEL_VIEW_ID;
use crate::chatwidget::orchestra_panel::OrchestraPanelAction;
use crate::chatwidget::orchestra_panel::OrchestraPanelEvent;
use pretty_assertions::assert_eq;

const REQUEST: &str = "Bir plan hazırla";

fn orchestra_events(
    events: &mut tokio::sync::mpsc::UnboundedReceiver<AppEvent>,
) -> Vec<OrchestraPanelEvent> {
    std::iter::from_fn(|| events.try_recv().ok())
        .filter_map(|event| match event {
            AppEvent::OrchestraPanel(event) => Some(event),
            _ => None,
        })
        .collect()
}

fn submitted_texts(operations: &mut tokio::sync::mpsc::UnboundedReceiver<Op>) -> Vec<String> {
    std::iter::from_fn(|| operations.try_recv().ok())
        .filter_map(|operation| match operation {
            Op::UserTurn { items, .. } => Some(
                items
                    .into_iter()
                    .filter_map(|item| match item {
                        UserInput::Text { text, .. } => Some(text),
                        _ => None,
                    })
                    .collect::<String>(),
            ),
            _ => None,
        })
        .collect()
}

const ROLES: [&str; 4] = ["Reasoning", "Execution", "Debugging", "Testing"];

fn panel_is_open(chat: &ChatWidget) -> bool {
    let popup = render_bottom_popup(chat, /*width*/ 100);
    chat.active_view_is(ORCHESTRA_PANEL_VIEW_ID) && ROLES.iter().all(|role| popup.contains(role))
}

fn press_down(chat: &mut ChatWidget, times: usize) {
    for _ in 0..times {
        chat.handle_key_event(KeyEvent::from(KeyCode::Down));
    }
}

/// Item positions on the role screen: four roles, Kaydet, then Draft, Preview, Run.
const DRAFT_DOWNS: usize = 5;
const PREVIEW_DOWNS: usize = 6;
const RUN_DOWNS: usize = 7;

/// Type a command in the composer and press Enter once like a user.
fn submit_composer_command(chat: &mut ChatWidget, text: &str) {
    chat.restore_user_message_to_composer(text.into());
    chat.handle_key_event(KeyEvent::from(KeyCode::Enter));
}

async fn chat_with_thread() -> (
    ChatWidget,
    tokio::sync::mpsc::UnboundedReceiver<AppEvent>,
    tokio::sync::mpsc::UnboundedReceiver<Op>,
) {
    let (mut chat, events, operations) = make_chatwidget_manual(/*model_override*/ None).await;
    chat.thread_id = Some(ThreadId::new());
    (chat, events, operations)
}

#[tokio::test]
async fn bare_orchestra_opens_role_screen_with_all_flows() {
    let (mut chat, mut events, mut operations) = chat_with_thread().await;
    submit_composer_command(&mut chat, "/orchestra");

    let popup = render_bottom_popup(&chat, /*width*/ 100);
    assert!(panel_is_open(&chat), "{popup}");
    assert!(popup.contains("Rol modelleri"), "{popup}");
    assert!(popup.contains("› 1. Reasoning"), "{popup}");
    assert!(popup.contains("Atanmadı"), "{popup}");
    assert!(popup.contains("Kaydet"), "{popup}");
    for action in OrchestraPanelAction::ALL {
        assert!(popup.contains(action.title()), "{popup}");
        assert!(popup.contains(action.description()), "{popup}");
    }
    assert_eq!(chat.bottom_pane.composer_text(), "");
    assert!(orchestra_events(&mut events).is_empty());
    assert!(submitted_texts(&mut operations).is_empty());
}

#[tokio::test]
async fn arrow_keys_move_the_highlight_between_roles_and_flows() {
    let (mut chat, _events, _operations) = chat_with_thread().await;
    chat.open_orchestra_panel(/*request*/ None);

    press_down(&mut chat, 1);
    let popup = render_bottom_popup(&chat, /*width*/ 100);
    assert!(popup.contains("› 2. Execution"), "{popup}");

    press_down(&mut chat, DRAFT_DOWNS - 1);
    let popup = render_bottom_popup(&chat, /*width*/ 100);
    assert!(popup.contains("› 6. Plan oluştur"), "{popup}");

    press_down(&mut chat, 2);
    let popup = render_bottom_popup(&chat, /*width*/ 100);
    assert!(popup.contains("› 8. Planı çalıştır"), "{popup}");

    chat.handle_key_event(KeyEvent::from(KeyCode::Up));
    let popup = render_bottom_popup(&chat, /*width*/ 100);
    assert!(popup.contains("› 7. Planı önizle"), "{popup}");
    assert!(!popup.contains("› 8. Planı çalıştır"), "{popup}");
}

#[tokio::test]
async fn enter_selects_the_highlighted_flow_and_submits_it() {
    let (mut chat, mut events, mut operations) = chat_with_thread().await;
    chat.open_orchestra_panel(/*request*/ None);
    press_down(&mut chat, PREVIEW_DOWNS);
    chat.handle_key_event(KeyEvent::from(KeyCode::Enter));

    let selected = orchestra_events(&mut events);
    assert!(
        matches!(
            selected.as_slice(),
            [OrchestraPanelEvent::Flow(OrchestraPanelAction::Preview, _)]
        ),
        "{selected:?}"
    );
    assert!(chat.no_modal_or_popup_active());

    for event in selected {
        chat.handle_orchestra_panel_event(event);
    }
    assert_eq!(
        submitted_texts(&mut operations),
        vec![
            "$orchestra Mevcut Orkestra planını önizle (orkestra run PLAN --dry-run).".to_string()
        ]
    );
}

#[tokio::test]
async fn enter_on_a_flow_that_needs_a_goal_prefills_the_composer() {
    let (mut chat, mut events, mut operations) = chat_with_thread().await;
    chat.open_orchestra_panel(/*request*/ None);
    press_down(&mut chat, DRAFT_DOWNS);
    chat.handle_key_event(KeyEvent::from(KeyCode::Enter));

    for event in orchestra_events(&mut events) {
        chat.handle_orchestra_panel_event(event);
    }
    assert!(chat.no_modal_or_popup_active());
    assert_eq!(
        chat.bottom_pane.composer_text(),
        "$orchestra Yeni bir Orkestra planı oluştur. Hedef: "
    );
    assert!(submitted_texts(&mut operations).is_empty());
}

#[tokio::test]
async fn esc_closes_the_panel_and_returns_to_the_composer() {
    let (mut chat, mut events, mut operations) = chat_with_thread().await;
    submit_composer_command(&mut chat, "/orchestra");
    assert!(panel_is_open(&chat));

    chat.handle_key_event(KeyEvent::from(KeyCode::Esc));

    let cancelled = orchestra_events(&mut events);
    assert_eq!(
        cancelled,
        vec![OrchestraPanelEvent::Cancel { request: None }]
    );
    for event in cancelled {
        chat.handle_orchestra_panel_event(event);
    }
    assert!(chat.no_modal_or_popup_active());
    assert!(!panel_is_open(&chat));
    assert_eq!(chat.bottom_pane.composer_text(), "");
    assert!(submitted_texts(&mut operations).is_empty());
}

#[tokio::test]
async fn inline_request_opens_the_panel_and_is_used_by_the_selection() {
    let (mut chat, mut events, mut operations) = chat_with_thread().await;
    submit_composer_command(&mut chat, &format!("/orchestra {REQUEST}"));

    let popup = render_bottom_popup(&chat, /*width*/ 100);
    assert!(panel_is_open(&chat), "{popup}");
    assert!(popup.contains(&format!("İstek: {REQUEST}")), "{popup}");
    assert!(submitted_texts(&mut operations).is_empty());

    press_down(&mut chat, DRAFT_DOWNS);
    chat.handle_key_event(KeyEvent::from(KeyCode::Enter));
    let selected = orchestra_events(&mut events);
    assert!(
        matches!(
            selected.as_slice(),
            [OrchestraPanelEvent::Flow(OrchestraPanelAction::Draft, _)]
        ),
        "{selected:?}"
    );
    for event in selected {
        chat.handle_orchestra_panel_event(event);
    }
    assert_eq!(
        submitted_texts(&mut operations),
        vec![format!(
            "$orchestra Yeni bir Orkestra planı oluştur. Hedef: {REQUEST}"
        )]
    );
    assert_eq!(chat.bottom_pane.composer_text(), "");
}

#[tokio::test]
async fn inline_request_reaches_every_flow() {
    let (mut chat, mut events, mut operations) = chat_with_thread().await;
    chat.dispatch_command_with_args(SlashCommand::Orchestra, REQUEST.to_string(), Vec::new());
    press_down(&mut chat, RUN_DOWNS);
    chat.handle_key_event(KeyEvent::from(KeyCode::Enter));
    for event in orchestra_events(&mut events) {
        chat.handle_orchestra_panel_event(event);
    }
    assert_eq!(
        submitted_texts(&mut operations),
        vec![format!(
            "$orchestra Orkestra planını önizle ve çalıştır (orkestra run PLAN). İstek: {REQUEST}"
        )]
    );
}

#[tokio::test]
async fn esc_with_an_inline_request_restores_it_to_the_composer() {
    let (mut chat, mut events, mut operations) = chat_with_thread().await;
    chat.dispatch_command_with_args(SlashCommand::Orchestra, REQUEST.to_string(), Vec::new());
    assert!(panel_is_open(&chat));

    chat.handle_key_event(KeyEvent::from(KeyCode::Esc));
    let cancelled = orchestra_events(&mut events);
    assert_eq!(
        cancelled,
        vec![OrchestraPanelEvent::Cancel {
            request: Some(REQUEST.to_string()),
        }]
    );
    for event in cancelled {
        chat.handle_orchestra_panel_event(event);
    }
    assert!(chat.no_modal_or_popup_active());
    assert_eq!(
        chat.bottom_pane.composer_text(),
        format!("/orchestra {REQUEST}")
    );
    assert!(submitted_texts(&mut operations).is_empty());
}

#[tokio::test]
async fn slash_popup_and_inline_composer_input_open_panel_on_first_enter() {
    let (mut chat, mut events, mut operations) = chat_with_thread().await;

    chat.insert_str("/orchestra");
    assert!(!chat.no_modal_or_popup_active());
    assert!(!panel_is_open(&chat));

    chat.handle_key_event(KeyEvent::from(KeyCode::Enter));
    assert!(panel_is_open(&chat));

    chat.handle_key_event(KeyEvent::from(KeyCode::Esc));
    for event in orchestra_events(&mut events) {
        chat.handle_orchestra_panel_event(event);
    }
    assert!(!panel_is_open(&chat));
    assert!(chat.no_modal_or_popup_active());
    assert_eq!(chat.bottom_pane.composer_text(), "");

    chat.insert_str(&format!("/orchestra {REQUEST}"));
    chat.handle_key_event(KeyEvent::from(KeyCode::Enter));

    let popup = render_bottom_popup(&chat, /*width*/ 100);
    assert!(panel_is_open(&chat), "{popup}");
    assert!(popup.contains(&format!("İstek: {REQUEST}")), "{popup}");
    assert!(submitted_texts(&mut operations).is_empty());
}

#[tokio::test]
async fn role_selection_persists_effort_until_changed_or_cleared() {
    use crate::chatwidget::orchestra_panel::{CatalogModel, OrchestraPanelEvent as E, Provider};
    let (mut chat, mut events, mut operations) = chat_with_thread().await;
    let mut press = |chat: &mut ChatWidget, key| {
        chat.handle_key_event(KeyEvent::from(KeyCode::Char(key)));
        orchestra_events(&mut events).pop().expect("picker event")
    };
    chat.open_orchestra_panel(None);
    let E::Providers(draft, role) = press(&mut chat, '1') else {
        panic!("expected role")
    };
    let models: Vec<CatalogModel> =
        serde_json::from_str(r#"[{"model":"example","efforts":["medium","high"]}]"#).unwrap();
    chat.handle_orchestra_panel_event(E::Models(draft, role, Provider::Codex, models.into()));
    for key in ['1', '3', '5'] {
        let next = press(&mut chat, key);
        chat.handle_orchestra_panel_event(next);
    }
    assert_eq!(
        chat.orchestra_roles_json().as_deref(),
        Some(r#"{"reasoning":{"provider":"codex","model":"example","effort":"high"}}"#)
    );
    chat.open_orchestra_panel(None);
    assert!(render_bottom_popup(&chat, 100).contains("example"));
    for key in ['1', '3', '5'] {
        let next = press(&mut chat, key);
        chat.handle_orchestra_panel_event(next);
    }
    assert_eq!(chat.orchestra_roles_json(), None);
    assert!(submitted_texts(&mut operations).is_empty());
}

#[tokio::test]
async fn choosing_a_flow_saves_unsaved_role_edits_first() {
    use crate::chatwidget::orchestra_panel::{CatalogModel, OrchestraPanelEvent as E, Provider};
    let (mut chat, mut events, mut operations) = chat_with_thread().await;
    let mut press = |chat: &mut ChatWidget, key| {
        chat.handle_key_event(KeyEvent::from(KeyCode::Char(key)));
        orchestra_events(&mut events).pop().expect("picker event")
    };
    chat.open_orchestra_panel(None);
    let E::Providers(draft, role) = press(&mut chat, '1') else {
        panic!("expected role")
    };
    let models: Vec<CatalogModel> =
        serde_json::from_str(r#"[{"model":"example","efforts":["medium","high"]}]"#).unwrap();
    chat.handle_orchestra_panel_event(E::Models(draft, role, Provider::Codex, models.into()));
    for key in ['1', '3'] {
        let next = press(&mut chat, key);
        chat.handle_orchestra_panel_event(next);
    }
    assert_eq!(chat.orchestra_roles_json(), None);
    let flow = press(&mut chat, '6');
    chat.handle_orchestra_panel_event(flow);
    assert_eq!(
        chat.orchestra_roles_json().as_deref(),
        Some(r#"{"reasoning":{"provider":"codex","model":"example","effort":"high"}}"#)
    );
    assert_eq!(
        chat.bottom_pane.composer_text(),
        "$orchestra Yeni bir Orkestra planı oluştur. Hedef: "
    );
    assert!(submitted_texts(&mut operations).is_empty());
}

#[tokio::test]
async fn ordinary_prompt_includes_saved_profile_after_original_text() {
    let (mut chat, _events, mut operations) = chat_with_thread().await;
    let json = r#"{"testing":{"provider":"codex","model":"test-model","effort":"medium"}}"#;
    std::fs::write(
        chat.config.codex_home.join("orchestra-role-models.json"),
        json,
    )
    .unwrap();
    submit_composer_command(&mut chat, "Testleri çalıştır");
    let items = std::iter::from_fn(|| operations.try_recv().ok())
        .find_map(|op| match op {
            Op::UserTurn { items, .. } => Some(items),
            _ => None,
        })
        .unwrap();
    let texts: Vec<_> = items
        .iter()
        .filter_map(|i| match i {
            UserInput::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 2);
    assert_eq!(texts[0], "Testleri çalıştır");
    assert!(texts[1].contains("Orkestra otomatik iş akışı"));
    assert!(texts[1].contains(json));
    assert!(!texts[1].contains("--antigravity-fallback"));
}

#[tokio::test]
async fn fallback_requires_fresh_five_hour_usage_above_75_percent() {
    let (mut chat, _events, _operations) = chat_with_thread().await;
    super::status_surface_previews::cache_rate_limit_snapshot(&mut chat);
    let mut snapshot = chat
        .rate_limit_snapshots_by_limit_id
        .remove("codex")
        .unwrap();
    let now = chrono::Local::now();
    for (usage, minutes, age, reset, expected) in [
        (75.0, 300, 0, 600, false),
        (75.1, 300, 0, 600, true),
        (99.0, 10080, 0, 600, false),
        (99.0, 300, 16, 600, false),
        (99.0, 300, 0, -1, false),
    ] {
        snapshot.captured_at = now - chrono::Duration::minutes(age);
        snapshot.primary = None;
        let window = snapshot.secondary.as_mut().unwrap();
        window.used_percent = usage;
        window.window_minutes = Some(minutes);
        window.resets_at_unix = Some(now.timestamp() + reset);
        chat.rate_limit_snapshots_by_limit_id
            .insert("codex".into(), snapshot.clone());
        assert_eq!(chat.orchestra_prefers_antigravity(), expected);
    }
}
