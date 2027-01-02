//! The floating debugger UI. It looks like the AI debugger built into SamuraiAI
//! (`apps/web/src/components/debug/SelfDebugger.tsx`).
//!
//! Texts and accessibility identifiers/labels match the Flutter package so the same Maestro flows
//! (`ai_debugger_open`, `ai_debugger_auth_*`, `デバッグ匿名ログイン実行`, …) work on Whisker apps.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use futures_channel::oneshot;
use masamune_whisker_file_picker::{PickedFile, pick_files};
use masamune_whisker_view_capture::ViewCapture;
use regex::Regex;
use whisker::css::{
    AlignItems, Border, BoxShadow, Color, Display, FlexDirection, FlexWrap, FontWeight,
    JustifyContent, Overflow, PositionKind, TextOverflow, WhiteSpace,
};
use whisker::event::{CustomEvent, TouchEvent};
use whisker::prelude::*;
use whisker::{
    Accessibility, AccessibilityRole, AccessibilityState, ElementRef, Owner, WhiskerValue,
};
use whisker_icons::{Icon, lucide};
use whisker_image::Image;
use whisker_input::{AutoCapitalize, Input, KeyboardType};
use whisker_keyboard::keyboard_height;
use whisker_safe_area::safe_area_insets;

use crate::config::AiDebugSpawner;
use crate::controller::{AiDebugController, LOG_TARGET, MAX_ATTACHMENTS};
use crate::providers::{provider_label, provider_mark};
use crate::settings::AiDebugSettings;
use crate::types::{
    AiDebugAccount, AiDebugAuthSnapshot, AiDebugAuthState, AiDebugCameraPicture, AiDebugFile,
    AiDebugModel, AiDebugPermissionMode, AiDebugPurchaseProduct,
};
use crate::visibility::{hide_for_launch, is_hidden_for_launch};

const TOGGLE_SIZE: f32 = 48.0;
/// First place of the button: from the right edge and from the top of the safe area.
const TOGGLE_RIGHT: f32 = 8.0;
const TOGGLE_TOP: f32 = 64.0;
/// Between the button, the panel and the edges of the screen.
const PANEL_GAP: f32 = 8.0;
const CONTROL_SIZE: f32 = 36.0;
const ICON_SIZE: &str = "16";
const PANEL_MAX_WIDTH: f32 = 384.0;
const PANEL_FALLBACK_WIDTH: f32 = 344.0;
/// Header, project and AI selectors, a five-line input and the bottom bar.
const PANEL_HEIGHT: f32 = 344.0;
/// How much the input gives up before the panel covers the button.
const PANEL_SHRINK: f32 = 40.0;
/// Top of the AI list: the header and both selectors.
const PROVIDER_LIST_TOP: f32 = 142.0;
const PROVIDER_LIST_MAX_HEIGHT: f32 = 190.0;
const TOOLS_HEIGHT: f32 = 45.0;
const ATTACHMENTS_HEIGHT: f32 = 72.0;
const ATTACHMENT_SIZE: f32 = 56.0;
/// The server's limit per file.
const MAX_FILE_BYTES: u64 = 100 * 1024 * 1024;

const BACKGROUND_COLOR: Color = Color::rgb(11, 12, 14);
const CARD_COLOR: Color = Color::rgb(21, 22, 25);
const LINE_COLOR: Color = Color::rgb(39, 44, 52);
/// Border of selectors, inputs and tool buttons.
const FRAME_COLOR: Color = Color::rgb(82, 82, 82);
const TOOL_COLOR: Color = Color::rgb(64, 64, 64);
const TEXT_COLOR: Color = Color::rgb(249, 250, 250);
const SUB_TEXT_COLOR: Color = Color::rgb(159, 165, 173);
const ERROR_COLOR: Color = Color::rgb(248, 113, 113);
const PRIMARY_COLOR: Color = Color::rgb(220, 38, 38);
/// The send button while there is nothing to send.
const DISABLED_COLOR: Color = Color::rgb(163, 163, 163);

pub(crate) const TEXT_HEX: &str = "#F9FAFA";
const SUB_TEXT_HEX: &str = "#9FA5AD";
const TOOL_HEX: &str = "#D4D4D4";
const PRIMARY_HEX: &str = "#DC2626";
const PLACEHOLDER_HEX: &str = "#737373";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PanelView {
    Prompt,
    Login,
    Purchase,
    Camera,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RequestType {
    BugFix,
    RequirementsEdit,
    WorkflowImprove,
}

impl RequestType {
    fn label(self) -> &'static str {
        match self {
            Self::BugFix => "不具合修正",
            Self::RequirementsEdit => "要件修正",
            Self::WorkflowImprove => "基準改善",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::BugFix => lucide::Bug,
            Self::RequirementsEdit => lucide::NotebookPen,
            Self::WorkflowImprove => lucide::Ruler,
        }
    }

    fn tone(self) -> Tone {
        match self {
            Self::BugFix => RED,
            Self::RequirementsEdit => TEAL,
            Self::WorkflowImprove => PURPLE,
        }
    }

    /// The next type of the selector cycle.
    fn next(self) -> Self {
        match self {
            Self::BugFix => Self::RequirementsEdit,
            Self::RequirementsEdit => Self::WorkflowImprove,
            Self::WorkflowImprove => Self::BugFix,
        }
    }
}

/// Border, background (drawn at 20 %) and icon color of a selector.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Tone {
    border: (u8, u8, u8),
    fill: (u8, u8, u8),
    icon: &'static str,
}

const RED: Tone = Tone {
    border: (231, 0, 11),
    fill: (130, 24, 26),
    icon: "#FFA2A2",
};
const TEAL: Tone = Tone {
    border: (0, 150, 137),
    fill: (11, 79, 74),
    icon: "#46ECD5",
};
const BLUE: Tone = Tone {
    border: (21, 93, 252),
    fill: (28, 57, 142),
    icon: "#8EC5FF",
};
const ORANGE: Tone = Tone {
    border: (245, 73, 0),
    fill: (126, 42, 12),
    icon: "#FFB86A",
};
const PURPLE: Tone = Tone {
    border: (152, 16, 250),
    fill: (89, 22, 139),
    icon: "#DAB2FF",
};
const EMERALD: Tone = Tone {
    border: (0, 153, 102),
    fill: (0, 79, 59),
    icon: "#5EE9B5",
};

fn mode_icon(mode: AiDebugPermissionMode) -> &'static str {
    match mode {
        AiDebugPermissionMode::Plan => lucide::ClipboardList,
        AiDebugPermissionMode::BypassPermissions => lucide::Zap,
    }
}

fn mode_tone(mode: AiDebugPermissionMode) -> Tone {
    match mode {
        AiDebugPermissionMode::Plan => BLUE,
        AiDebugPermissionMode::BypassPermissions => ORANGE,
    }
}

fn model_icon(model: AiDebugModel) -> &'static str {
    match model {
        AiDebugModel::Astra => lucide::Crown,
        AiDebugModel::Sol => lucide::Star,
        AiDebugModel::Terra => lucide::Zap,
        AiDebugModel::Luna => lucide::Wind,
    }
}

fn model_tone(model: AiDebugModel) -> Tone {
    match model {
        AiDebugModel::Astra => RED,
        AiDebugModel::Sol => PURPLE,
        AiDebugModel::Terra => ORANGE,
        AiDebugModel::Luna => EMERALD,
    }
}

/// A screenshot (a PNG under the app cache) or a picked file kept in the panel.
#[derive(Clone, PartialEq, Debug)]
struct Attachment {
    id: u64,
    path: String,
    /// `None` for screenshots.
    file: Option<PickedFile>,
}

impl Attachment {
    fn is_screenshot(&self) -> bool {
        self.file.is_none()
    }

    /// Deletes the copy the file picker made.
    fn discard(&self) {
        if let Some(file) = &self.file {
            let _ = file.delete();
        }
    }
}

/// The disabled project selector's text.
#[derive(Clone, PartialEq, Debug)]
enum Project {
    Loading,
    Unknown,
    Named(String),
}

impl Project {
    fn label(&self) -> &str {
        match self {
            Self::Loading => "読み込み中…",
            Self::Unknown => "プロジェクトを取得できません",
            Self::Named(name) => name,
        }
    }
}

/// UI state shared by the overlay's parts.
#[derive(Clone, Copy)]
struct Ui {
    expanded: RwSignal<bool>,
    /// Where the button was dragged to; `None` is the top right corner.
    position: RwSignal<Option<(f32, f32)>>,
    screen: RwSignal<(f32, f32)>,
    view: RwSignal<PanelView>,
    request_type: RwSignal<RequestType>,
    text: RwSignal<String>,
    email: RwSignal<String>,
    password: RwSignal<String>,
    attachments: RwSignal<Vec<Attachment>>,
    project: RwSignal<Project>,
    provider_list: RwSignal<bool>,
    /// The app configured login, purchase or camera tools.
    has_tools: bool,
    preview: RwSignal<Option<String>>,
    settings: RwSignal<AiDebugSettings>,
    settings_open: RwSignal<bool>,
    draft: RwSignal<AiDebugSettings>,
    model_timeout: RwSignal<String>,
    indicator_timeout: RwSignal<String>,
    settings_error: RwSignal<Option<String>>,
    sending: RwSignal<bool>,
    busy: RwSignal<bool>,
    status: RwSignal<Option<String>>,
    error: RwSignal<Option<String>>,
    notification: RwSignal<Option<String>>,
    notification_generation: RwSignal<u64>,
    refresh: RwSignal<u64>,
    selected_product: RwSignal<Option<String>>,
    selected_picture: RwSignal<Option<String>>,
    /// Hidden until the app restarts ([`hide_for_launch`]).
    hidden: RwSignal<bool>,
    #[cfg(feature = "voice")]
    voice_state: RwSignal<crate::voice::session::VoiceState>,
    /// Interim transcript of the voice input.
    #[cfg(feature = "voice")]
    voice_partial: RwSignal<String>,
}

/// Everything the overlay's parts need.
#[derive(Clone, Copy)]
struct Ctx {
    controller: StoredValue<AiDebugController>,
    ui: Ui,
    capture: StoredValue<Rc<Capturer>>,
}

impl Ctx {
    fn controller(&self) -> AiDebugController {
        self.controller.get()
    }

    fn capture(&self) -> Rc<Capturer> {
        self.capture.get()
    }
}

/// Wraps the app with the AI debugger.
///
/// Renders only `children` outside [`masamune_whisker_logger::Flavor::Dev`] and
/// [`masamune_whisker_logger::Flavor::Test`] debug builds, unless the configuration is hosted
/// ([`crate::AiDebuggerConfig::hosted`]). When enabled it adds the
/// floating button (tap: open or close, long press: screenshot and open, drag: move), the panel and the
/// `ai_debugger_auth_*` observation nodes, attaches the controller (breadcrumbs, incidents,
/// heartbeat) and captures `children` for screenshots (Android and iOS).
///
/// Put it at the root, outside `AppRoot` and the router, so it survives rebuilds:
///
/// ```ignore
/// render! {
///     AiDebugger(controller: debugger.clone()) {
///         AppRoot { Router(routes: routes()) {} }
///     }
/// }
/// ```
#[component]
pub fn ai_debugger(controller: AiDebugController, children: Children) -> Element {
    let children = children.clone();
    if !controller.enabled() {
        // A fragment cannot be a surface root, so keep the same container as the enabled tree.
        return render! {
            View(style: css!(
                flex_grow: 1.0,
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                position: PositionKind::Relative,
            )) {
                {children()}
            }
        };
    }
    let settings = controller.settings();
    let ui = Ui {
        expanded: signal(false),
        position: signal(None),
        screen: signal((0.0, 0.0)),
        view: signal(PanelView::Prompt),
        request_type: signal(RequestType::BugFix),
        text: signal(String::new()),
        email: signal(String::new()),
        password: signal(String::new()),
        attachments: signal(Vec::new()),
        project: signal(Project::Loading),
        provider_list: signal(false),
        has_tools: {
            let config = controller.config();
            config.auth.is_some() || config.purchase.is_some() || config.camera.is_some()
        },
        preview: signal(None),
        settings: signal(settings.clone()),
        settings_open: signal(false),
        draft: signal(settings),
        model_timeout: signal(String::new()),
        indicator_timeout: signal(String::new()),
        settings_error: signal(None),
        sending: signal(false),
        busy: signal(false),
        status: signal(None),
        error: signal(None),
        notification: signal(None),
        notification_generation: signal(0),
        refresh: signal(0),
        selected_product: signal(None),
        selected_picture: signal(None),
        hidden: signal(is_hidden_for_launch()),
        #[cfg(feature = "voice")]
        voice_state: signal(crate::voice::session::VoiceState::Idle),
        #[cfg(feature = "voice")]
        voice_partial: signal(String::new()),
    };
    let capture = Rc::new(Capturer::new());
    let ctx = Ctx {
        controller: StoredValue::new(controller.clone()),
        ui,
        capture: StoredValue::new(capture.clone()),
    };

    // Screen size for keeping the button inside the screen.
    if let Ok(info) = masamune_whisker_device_info::info() {
        ui.screen.set((info.width_dp as f32, info.height_dp as f32));
    }
    let metrics = masamune_whisker_device_info::on_metrics_changed(move |metrics| {
        ui.screen
            .set((metrics.width_dp as f32, metrics.height_dp as f32));
    });
    on_cleanup(move || drop(metrics));

    let owner = Owner::current();
    let spawner: AiDebugSpawner = Rc::new(move |future| {
        if let Some(owner) = owner.filter(|owner| owner.is_alive()) {
            owner.with(|| spawn_local(future));
        }
    });
    controller.attach(spawner);
    controller.set_capture({
        let capture = capture.clone();
        move || {
            let capture = capture.clone();
            async move {
                let path = capture.capture().await.ok()?;
                std::fs::read(path).ok()
            }
        }
    });
    controller.set_incident_listener(move |kind, _session| show_incident_notification(ui, kind));
    {
        let controller = controller.clone();
        on_mount(move || {
            spawn_local(async move {
                if let Err(error) = controller.resume().await {
                    ui.status.set(Some(error.to_string()));
                }
            });
        });
    }

    let capture_ref = capture.element;
    let on_captured = {
        let capture = capture.clone();
        move |event: CustomEvent| capture.captured(&event)
    };
    render! {
        View(style: css!(
            flex_grow: 1.0,
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            position: PositionKind::Relative,
        )) {
            ViewCapture(
                element_ref: capture_ref,
                on_captured: on_captured,
                style: css!(flex_grow: 1.0, display: Display::Flex, flex_direction: FlexDirection::Column),
            ) {
                {children()}
            }
            AuthObservation(ctx: ctx)
            Show(when: move || !ui.hidden.get()) {
                Show(when: move || ui.notification.with(Option::is_some)) {
                    IncidentNotification(ui: ui)
                }
                Floating(ctx: ctx)
                Show(when: move || ui.preview.with(Option::is_some)) {
                    Preview(ui: ui)
                }
                Show(when: move || ui.settings_open.get()) {
                    SettingsDialog(ctx: ctx)
                }
            }
        }
    }
}

// ---- Screenshots ------------------------------------------------------------------------------

/// Drives `masamune-whisker-view-capture` and waits for its `captured` event.
struct Capturer {
    element: ElementRef,
    pending: RefCell<Option<oneshot::Sender<Result<String, String>>>>,
}

impl Capturer {
    fn new() -> Self {
        Self {
            element: ElementRef::new(),
            pending: RefCell::new(None),
        }
    }

    /// Path of a PNG of the app (without the debugger).
    async fn capture(&self) -> Result<String, String> {
        let (sender, receiver) = oneshot::channel();
        *self.pending.borrow_mut() = Some(sender);
        let file_name = format!("ai_debugger_{}.png", chrono::Utc::now().timestamp_millis());
        let params = WhiskerValue::map([
            ("fileName", WhiskerValue::String(file_name)),
            ("composited", WhiskerValue::Bool(true)),
        ]);
        if let Err(error) = self.element.command("capture", params) {
            self.pending.borrow_mut().take();
            return Err(error.to_string());
        }
        tokio::select! {
            result = receiver => result.unwrap_or_else(|_| Err("capture cancelled".into())),
            _ = tokio::time::sleep(Duration::from_secs(10)) => {
                self.pending.borrow_mut().take();
                Err("capture timed out".into())
            }
        }
    }

    fn captured(&self, event: &CustomEvent) {
        let field = |name: &str| match &event.detail {
            WhiskerValue::Map(map) => match map.get(name) {
                Some(WhiskerValue::String(value)) => Some(value.clone()),
                _ => None,
            },
            _ => None,
        };
        let result =
            field("path").ok_or_else(|| field("error").unwrap_or_else(|| "capture failed".into()));
        if let Some(sender) = self.pending.borrow_mut().take() {
            let _ = sender.send(result);
        }
    }
}

fn next_attachment_id() -> u64 {
    thread_local! {
        static NEXT: Cell<u64> = const { Cell::new(1) };
    }
    NEXT.with(|next| next.replace(next.get() + 1))
}

/// Adds a screenshot, dropping the oldest screenshots beyond `max`. False when the panel is full.
fn add_screenshot(attachments: &mut Vec<Attachment>, path: String, max: usize) -> bool {
    while attachments.iter().filter(|a| a.is_screenshot()).count() >= max.max(1)
        && let Some(oldest) = attachments.iter().position(Attachment::is_screenshot)
    {
        attachments.remove(oldest);
    }
    if attachments.len() >= MAX_ATTACHMENTS {
        return false;
    }
    attachments.push(Attachment {
        id: next_attachment_id(),
        path,
        file: None,
    });
    true
}

fn attachment_limit_text() -> String {
    format!("添付は{MAX_ATTACHMENTS}件までです")
}

/// Captures the app and adds it to the panel, dropping the oldest beyond the limit.
fn capture_screenshot(ctx: &Ctx, open: bool) {
    let ctx = *ctx;
    spawn_local(async move {
        match ctx.capture().capture().await {
            Ok(path) => {
                let max = ctx.controller().config().max_screenshots;
                let mut added = true;
                ctx.ui
                    .attachments
                    .update(|attachments| added = add_screenshot(attachments, path, max));
                if !added {
                    ctx.ui.status.set(Some(attachment_limit_text()));
                }
                if open {
                    ctx.ui.expanded.set(true);
                }
            }
            Err(error) => ctx
                .ui
                .status
                .set(Some(format!("Screenshot failed: {error}"))),
        }
    });
}

/// Lets the user pick files with the system document picker.
fn attach_files(ctx: &Ctx) {
    let ui = ctx.ui;
    if ui.sending.get_untracked() {
        return;
    }
    if ui.attachments.with_untracked(Vec::len) >= MAX_ATTACHMENTS {
        ui.status.set(Some(attachment_limit_text()));
        return;
    }
    ui.status.set(None);
    spawn_local(async move {
        let picked = match pick_files(true, Some(MAX_FILE_BYTES)).await {
            Ok(picked) => picked,
            Err(error) => {
                ui.status
                    .set(Some(format!("ファイルを選択できませんでした: {error}")));
                return;
            }
        };
        let mut problems = Vec::new();
        if !picked.too_large.is_empty() {
            problems.push(format!(
                "100MBを超えるファイルは添付できません: {}",
                picked.too_large.join("、")
            ));
        }
        let (empty, files): (Vec<_>, Vec<_>) =
            picked.files.into_iter().partition(|file| file.size == 0);
        if !empty.is_empty() {
            problems.push("空のファイルは添付できません".to_owned());
        }
        let mut rejected = empty;
        ui.attachments.update(|attachments| {
            for file in files {
                if attachments.len() >= MAX_ATTACHMENTS {
                    rejected.push(file);
                    continue;
                }
                attachments.push(Attachment {
                    id: next_attachment_id(),
                    path: file.path.clone(),
                    file: Some(file),
                });
            }
        });
        if rejected.iter().any(|file| file.size > 0) {
            problems.push(attachment_limit_text());
        }
        for file in &rejected {
            let _ = file.delete();
        }
        if !problems.is_empty() {
            ui.status.set(Some(problems.join("\n")));
        }
    });
}

// ---- Notification -----------------------------------------------------------------------------

fn show_incident_notification(ui: Ui, kind: &str) {
    let text = if kind == "performance" {
        "処理時間のしきい値超過を検出し、AIセッションを作成しました"
    } else {
        "想定外エラーを検出し、AIセッションを作成しました"
    };
    ui.notification.set(Some(text.into()));
    ui.notification_generation.update(|g| *g += 1);
    let generation = ui.notification_generation.get_untracked();
    spawn_local(async move {
        tokio::time::sleep(Duration::from_secs(4)).await;
        if ui.notification_generation.get_untracked() == generation {
            ui.notification.set(None);
        }
    });
}

#[component]
fn incident_notification(ui: Ui) -> Element {
    let insets = safe_area_insets();
    let style = computed(move || {
        css!(
            position: PositionKind::Absolute,
            left: px(16),
            right: px(16),
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            z_index: 2000,
        )
        .top(px(insets.get().top as f32 + 12.0))
    });
    let text = computed(move || ui.notification.get().unwrap_or_default());
    let accessibility = computed(move || Accessibility::new().label(text.get()));
    render! {
        View(style: style) {
            View(
                accessibility: accessibility,
                style: css!(
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    gap: px(10),
                    max_width: px(480),
                    padding: (px(12), px(14)),
                    border_radius: px(12),
                    background_color: CARD_COLOR,
                ).border(line(LINE_COLOR)),
            ) {
                Icon(svg: lucide::Sparkles, color: PRIMARY_HEX, size: "18")
                Text(value: text, style: label(TEXT_COLOR, 13.0, true).flex_shrink(1.0))
            }
        }
    }
}

// ---- Auth observation -------------------------------------------------------------------------

fn boot_id() -> &'static str {
    static BOOT_ID: OnceLock<String> = OnceLock::new();
    BOOT_ID.get_or_init(|| {
        use std::hash::{BuildHasher, RandomState};
        let micros = chrono::Utc::now().timestamp_micros().max(0) as u64;
        let random = RandomState::new().hash_one(micros);
        format!("{}-{}", base36(micros), base36(random))
    })
}

fn base36(mut value: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    loop {
        out.push(DIGITS[(value % 36) as usize]);
        value /= 36;
        if value == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// 1×1 nodes `ai_debugger_auth_<name>` whose label is the value, present even while collapsed.
#[component]
fn auth_observation(ctx: Ctx) -> Element {
    let snapshot_fn = ctx.controller().config().auth_snapshot.clone();
    let refresh = ctx.ui.refresh;
    let values = computed(move || {
        refresh.get();
        let snapshot = match &snapshot_fn {
            Some(snapshot) => snapshot().unwrap_or_else(|error| {
                log::warn!(target: LOG_TARGET, "AI Debugger auth snapshot failed: {error}");
                AiDebugAuthSnapshot {
                    state: AiDebugAuthState::Error,
                    ..Default::default()
                }
            }),
            None => AiDebugAuthSnapshot::default(),
        };
        snapshot.observation(boot_id()).to_vec()
    });
    let insets = safe_area_insets();
    let style = computed(move || {
        css!(
            position: PositionKind::Absolute,
            right: px(0),
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
        )
        .top(px(insets.get().top as f32))
    });
    render! {
        View(style: style) {
            ForEach(
                each: move || values.get(),
                key: |(name, value): &(&'static str, String)| format!("{name}={value}"),
                children: move |entry: ReadSignal<(&'static str, String)>| {
                    let (name, value) = entry.get_untracked();
                    render! {
                        View(
                            accessibility: Accessibility::new()
                                .identifier(format!("ai_debugger_auth_{name}"))
                                .label(value),
                            style: css!(width: px(1), height: px(1)),
                        ) {}
                    }
                },
            )
        }
    }
}

// ---- Floating button / panel ------------------------------------------------------------------

fn panel_height(tools: bool, attachments: bool) -> f32 {
    let mut height = PANEL_HEIGHT;
    if tools {
        height += TOOLS_HEIGHT;
    }
    if attachments {
        height += ATTACHMENTS_HEIGHT;
    }
    height
}

/// Keeps the button at `position` inside the safe area of the screen (when its size is known).
fn clamp(position: (f32, f32), screen: (f32, f32), insets: (f32, f32, f32, f32)) -> (f32, f32) {
    let axis = |value: f32, start: f32, size: f32, end: f32| {
        if size <= 0.0 {
            return value.max(start);
        }
        value.clamp(start, (size - end - TOGGLE_SIZE).max(start))
    };
    let (left, top, right, bottom) = insets;
    (
        axis(position.0, left, screen.0, right),
        axis(position.1, top, screen.1, bottom),
    )
}

/// `(left, top, right, bottom)` of the safe area.
fn insets() -> (f32, f32, f32, f32) {
    let insets = safe_area_insets().get();
    (
        insets.leading as f32,
        insets.top as f32,
        insets.trailing as f32,
        insets.bottom as f32,
    )
}

/// Top left of the button for the dragged `position`, or the first place of the button.
fn button_position(
    position: Option<(f32, f32)>,
    screen: (f32, f32),
    insets: (f32, f32, f32, f32),
) -> (f32, f32) {
    let (left, top, right, _) = insets;
    let position = position.unwrap_or_else(|| {
        let x = if screen.0 > 0.0 {
            screen.0 - right - TOGGLE_RIGHT - TOGGLE_SIZE
        } else {
            left + TOGGLE_RIGHT
        };
        (x, top + TOGGLE_TOP)
    });
    clamp(position, screen, insets)
}

fn placed_button(ui: &Ui) -> (f32, f32) {
    button_position(ui.position.get(), ui.screen.get(), insets())
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Rect {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

/// The panel's place, as in SamuraiAI: right-aligned with the button, above it when the button is
/// in the lower half of the screen and below it otherwise. Where the room there is too small for
/// the `wanted` height, the panel shrinks a little and then covers the button. The on-screen
/// `keyboard` never covers the panel.
fn panel_rect(
    button: (f32, f32),
    screen: (f32, f32),
    insets: (f32, f32, f32, f32),
    keyboard: f32,
    wanted: f32,
) -> Rect {
    let (left, top, right, bottom) = insets;
    let below = button.1 + TOGGLE_SIZE + PANEL_GAP;
    // The screen size is unknown (0) until the first metrics arrive.
    if screen.0 <= 0.0 || screen.1 <= 0.0 {
        return Rect {
            left: left + PANEL_GAP,
            top: below,
            width: PANEL_FALLBACK_WIDTH,
            height: wanted,
        };
    }
    let width = (screen.0 - left - right - PANEL_GAP * 2.0).clamp(160.0, PANEL_MAX_WIDTH);
    let min_left = left + PANEL_GAP;
    let max_left = (screen.0 - right - PANEL_GAP - width).max(min_left);
    let min_top = top + PANEL_GAP;
    let end = screen.1 - bottom.max(keyboard) - PANEL_GAP;
    let above = button.1 > screen.1 / 2.0;
    let room = if above {
        button.1 - PANEL_GAP - min_top
    } else {
        end - below
    };
    let height = wanted
        .min(room.max(wanted - PANEL_SHRINK))
        .min((end - min_top).max(0.0));
    let wanted_top = if above {
        button.1 - PANEL_GAP - height
    } else {
        below
    };
    Rect {
        left: (button.0 + TOGGLE_SIZE - width).clamp(min_left, max_left),
        top: wanted_top.clamp(min_top, (end - height).max(min_top)),
        width,
        height,
    }
}

fn placed_panel(ui: &Ui) -> Rect {
    panel_rect(
        placed_button(ui),
        ui.screen.get(),
        insets(),
        keyboard_height().get() as f32,
        panel_height(ui.has_tools, ui.attachments.with(|a| !a.is_empty())),
    )
}

/// Touch position and button position when a drag started.
type DragStart = Option<(f64, f64, f32, f32)>;

/// Moves the button (and the panel next to it) with touch drags; `handled` suppresses the tap that
/// ends a drag or a long press.
#[derive(Clone, Default)]
struct Drag {
    start: Rc<Cell<DragStart>>,
    handled: Rc<Cell<bool>>,
}

impl Drag {
    fn start(&self, ui: Ui, event: &TouchEvent) {
        let (x, y) = placed_button(&ui);
        self.start.set(Some((event.detail.x, event.detail.y, x, y)));
        self.handled.set(false);
    }

    fn moved(&self, ui: Ui, event: &TouchEvent) {
        let Some((touch_x, touch_y, x, y)) = self.start.get() else {
            return;
        };
        let (dx, dy) = (event.detail.x - touch_x, event.detail.y - touch_y);
        if !self.handled.get() && dx.abs() < 6.0 && dy.abs() < 6.0 {
            return;
        }
        self.handled.set(true);
        ui.position.set(Some(clamp(
            (x + dx as f32, y + dy as f32),
            ui.screen.get(),
            insets(),
        )));
    }

    fn end(&self) {
        self.start.set(None);
    }
}

#[component]
fn floating(ctx: Ctx) -> Element {
    let ui = ctx.ui;
    let button_style = computed(move || {
        let (x, y) = placed_button(&ui);
        css!(
            position: PositionKind::Absolute,
            z_index: 1500,
            width: px(TOGGLE_SIZE),
            height: px(TOGGLE_SIZE),
            border_radius: px(TOGGLE_SIZE / 2.0),
            opacity: 0.7,
        )
        .left(px(x))
        .top(px(y))
        .box_shadows([shadow(4.0, 6.0, -1.0), shadow(2.0, 4.0, -2.0)])
    });
    let panel_style = computed(move || {
        let rect = placed_panel(&ui);
        css!(position: PositionKind::Absolute, z_index: 1501, border_radius: px(12))
            .left(px(rect.left))
            .top(px(rect.top))
            .width(px(rect.width))
            .height(px(rect.height))
            .box_shadows([shadow(20.0, 25.0, -5.0), shadow(8.0, 10.0, -6.0)])
    });
    render! {
        Fragment {
            View(style: button_style) {
                Toggle(ctx: ctx)
            }
            Show(when: move || ui.expanded.get()) {
                View(style: panel_style) {
                    Panel(ctx: ctx)
                }
            }
        }
    }
}

/// The button stays while the panel is open. `ai_debugger_open` is its identifier only while the
/// panel is closed, so automation never closes the panel with it.
#[component]
fn toggle(ctx: Ctx) -> Element {
    let ui = ctx.ui;
    let drag = Drag::default();
    let on_touchstart = {
        let drag = drag.clone();
        move |event: TouchEvent| drag.start(ui, &event)
    };
    let on_touchmove = {
        let drag = drag.clone();
        move |event: TouchEvent| drag.moved(ui, &event)
    };
    let on_touchend = {
        let drag = drag.clone();
        move |_: TouchEvent| drag.end()
    };
    let on_tap = {
        let drag = drag.clone();
        move |_: TouchEvent| {
            if drag.handled.get() {
                return;
            }
            if ui.expanded.get_untracked() {
                collapse(ui);
            } else {
                ui.expanded.set(true);
            }
        }
    };
    let on_longpress = {
        let drag = drag.clone();
        move |_: TouchEvent| {
            if !drag.handled.replace(true) && !ui.expanded.get_untracked() {
                capture_screenshot(&ctx, true);
            }
        }
    };
    let accessibility = computed(move || {
        let (identifier, label) = if ui.expanded.get() {
            ("ai_debugger_toggle", "AI Debuggerを折りたたむ")
        } else {
            ("ai_debugger_open", "AI Debuggerを開く")
        };
        Accessibility::new()
            .identifier(identifier)
            .label(label)
            .role(AccessibilityRole::Button)
    });
    render! {
        View(
            accessibility: accessibility,
            style: css!(
                width: px(TOGGLE_SIZE),
                height: px(TOGGLE_SIZE),
                border_radius: px(TOGGLE_SIZE / 2.0),
                display: Display::Flex,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                background_color: CARD_COLOR,
            ).border(line(LINE_COLOR)),
            on_touchstart_catch: on_touchstart,
            on_touchmove_catch: on_touchmove,
            on_touchend_catch: on_touchend,
            on_tap_catch: on_tap,
            on_longpress_catch: on_longpress,
        ) {
            Icon(svg: lucide::Sparkles, color: SUB_TEXT_HEX, size: "24")
        }
    }
}

/// Closes the panel; it opens with the prompt the next time. Unmounting the prompt panel cancels
/// the voice input.
fn collapse(ui: Ui) {
    ui.view.set(PanelView::Prompt);
    ui.expanded.set(false);
}

/// Reads the app's login state; `None` when there is no debug login.
fn login_state(ctx: &Ctx) -> Option<Result<bool, String>> {
    ctx.controller()
        .config()
        .auth
        .as_ref()
        .map(|auth| (auth.is_logged_in)())
}

#[component]
fn panel(ctx: Ctx) -> Element {
    let ui = ctx.ui;
    let auth_label = {
        computed(move || {
            ui.refresh.get();
            let state = login_state(&ctx)?;
            let value = match state {
                _ if ui.busy.get() => "unknown",
                Ok(true) => "authenticated",
                Ok(false) => "unauthenticated",
                Err(_) => "unknown",
            };
            Some(format!("AI Debugger auth {value}"))
        })
    };
    let accessibility = computed(move || match auth_label.get() {
        Some(label) => Accessibility::new().label(label),
        None => Accessibility::new(),
    });
    // The panel itself carries no label: on iOS a labeled view is an accessibility element whose
    // children (the close button, the login button, …) disappear from the hierarchy. The auth
    // state is a 1×1 node instead, like the observation nodes.
    render! {
        View(
            style: css!(
                width: percent(100),
                height: percent(100),
                position: PositionKind::Relative,
                border_radius: px(12),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                overflow: Overflow::Hidden,
                background_color: CARD_COLOR,
            ).border(line(LINE_COLOR)),
            on_tap_catch: |_| {},
        ) {
            // Out of the flow, so it does not push the header down.
            View(style: css!(position: PositionKind::Absolute, left: px(0), top: px(0))) {
                LabelMarker(accessibility: accessibility)
            }
            Show(when: move || ui.view.get() == PanelView::Prompt) {
                PromptPanel(ctx: ctx)
            }
            Show(when: move || ui.view.get() == PanelView::Login) {
                LoginPanel(ctx: ctx)
            }
            Show(when: move || ui.view.get() == PanelView::Purchase) {
                PurchasePanel(ctx: ctx)
            }
            Show(when: move || ui.view.get() == PanelView::Camera) {
                CameraPanel(ctx: ctx)
            }
        }
    }
}

/// Title row: the close button, the title and the settings button, or
/// the back button, the title and the close button in the other views.
#[component]
fn panel_header(ctx: Ctx, title: &'static str, #[prop(default = false)] back: bool) -> Element {
    let ui = ctx.ui;
    let close = render! {
        View(
            accessibility: Accessibility::new()
                .identifier("ai_debugger_close")
                .label("閉じる")
                .role(AccessibilityRole::Button),
            style: icon_button(),
            on_tap: move |_| collapse(ui),
        ) {
            Icon(svg: lucide::X, color: TEXT_HEX, size: ICON_SIZE)
        }
    };
    let (leading, trailing) = if back {
        let back = render! {
            View(
                accessibility: button_a11y("AI入力へ戻る"),
                style: icon_button(),
                on_tap: move |_| {
                    if !ui.busy.get_untracked() {
                        ui.error.set(None);
                        ui.view.set(PanelView::Prompt);
                    }
                },
            ) {
                Icon(svg: lucide::ArrowLeft, color: TEXT_HEX, size: ICON_SIZE)
            }
        };
        (back, close)
    } else {
        let settings = render! {
            View(
                accessibility: button_a11y("設定"),
                style: icon_button(),
                on_tap: move |_| {
                    if !ui.sending.get_untracked() {
                        open_settings(&ctx);
                    }
                },
            ) {
                Icon(svg: lucide::Settings, color: SUB_TEXT_HEX, size: ICON_SIZE)
            }
        };
        (close, settings)
    };
    render! {
        View(
            style: css!(
                height: px(49),
                flex_shrink: 0.0,
                padding: (px(0), px(12)),
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                gap: px(12),
            ).border_bottom(line(LINE_COLOR)),
        ) {
            Fragment { {leading} }
            Text(value: title, style: fill_line(label(TEXT_COLOR, 16.0, false).font_weight(FontWeight::Numeric(600))))
            Fragment { {trailing} }
        }
    }
}

// ---- Prompt -------------------------------------------------------------------------------------

#[component]
fn prompt_panel(ctx: Ctx) -> Element {
    let ui = ctx.ui;
    let controller = ctx.controller();
    let config = controller.config();
    let (has_auth, has_purchase, has_camera) = (
        config.auth.is_some(),
        config.purchase.is_some(),
        config.camera.is_some(),
    );
    let auth_text = {
        computed(move || {
            ui.refresh.get();
            match login_state(&ctx) {
                Some(Ok(true)) => "ログアウト".to_owned(),
                _ => "ログイン".to_owned(),
            }
        })
    };
    let auth_a11y = {
        computed(move || {
            ui.refresh.get();
            let identifier = match login_state(&ctx) {
                Some(Ok(true)) => "ai_debugger_auth_logout",
                _ => "ai_debugger_auth_login",
            };
            Accessibility::new()
                .identifier(identifier)
                .label("AIデバッガー認証")
                .role(AccessibilityRole::Button)
        })
    };
    let tools = if has_auth || has_purchase || has_camera {
        render! {
            View(style: css!(
                height: px(TOOLS_HEIGHT),
                flex_shrink: 0.0,
                padding: (px(0), px(8)),
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                gap: px(8),
                background_color: BACKGROUND_COLOR,
            ).border_bottom(line(LINE_COLOR))) {
                Show(when: move || has_auth) {
                    View(
                        accessibility: auth_a11y,
                        style: chip_style(false),
                        on_tap: {
                                                move |_| open_authentication(&ctx)
                        },
                    ) {
                        Text(value: auth_text, style: label(TEXT_COLOR, 12.0, false))
                    }
                }
                Show(when: move || has_purchase) {
                    View(
                        accessibility: button_a11y("AIデバッガー課金管理"),
                        style: chip_style(false),
                        on_tap: {
                                                move |_| open_purchase(&ctx)
                        },
                    ) {
                        Text(value: "課金管理", style: label(TEXT_COLOR, 12.0, false))
                    }
                }
                Show(when: move || has_camera) {
                    View(
                        accessibility: button_a11y("AIデバッガーカメラ管理"),
                        style: chip_style(false),
                        on_tap: {
                                                move |_| open_camera(&ctx)
                        },
                    ) {
                        Text(value: "カメラ", style: label(TEXT_COLOR, 12.0, false))
                    }
                }
            }
        }
    } else {
        render! { Fragment {} }
    };
    let status = computed(move || ui.status.get().unwrap_or_default());
    let request_label = computed(move || ui.request_type.get().label().to_owned());
    let mode_label = computed(move || ui.settings.get().manual_permission_mode.label().to_owned());
    let model_label = computed(move || ui.settings.get().manual_model.label().to_owned());
    let request_icon = computed(move || ui.request_type.get().icon().to_owned());
    let request_color = computed(move || ui.request_type.get().tone().icon.to_owned());
    let request_style = computed(move || selector_button(ui.request_type.get().tone()));
    let mode_icon_svg =
        computed(move || mode_icon(ui.settings.get().manual_permission_mode).to_owned());
    let mode_color = computed(move || {
        mode_tone(ui.settings.get().manual_permission_mode)
            .icon
            .to_owned()
    });
    let mode_style =
        computed(move || selector_button(mode_tone(ui.settings.get().manual_permission_mode)));
    let model_icon_svg = computed(move || model_icon(ui.settings.get().manual_model).to_owned());
    let model_color = computed(move || model_tone(ui.settings.get().manual_model).icon.to_owned());
    let model_style = computed(move || selector_button(model_tone(ui.settings.get().manual_model)));
    // The voice input exists only with the `voice` feature (development builds).
    #[cfg(feature = "voice")]
    let (voice_button, voice_partial) = if controller.voice_input_available() {
        let partial = computed(move || ui.voice_partial.get());
        (
            render! { VoiceButton(ctx: ctx) },
            render! {
                Show(when: move || ui.voice_partial.with(|text| !text.is_empty())) {
                    Text(value: partial, style: message(SUB_TEXT_COLOR).opacity(0.7))
                }
            },
        )
    } else {
        (render! { Fragment {} }, render! { Fragment {} })
    };
    #[cfg(not(feature = "voice"))]
    let (voice_button, voice_partial) = (render! { Fragment {} }, render! { Fragment {} });
    let send_icon = computed(move || {
        if ui.sending.get() {
            lucide::LoaderCircle
        } else {
            lucide::Send
        }
        .to_owned()
    });
    let send_style = computed(move || {
        let ready = !ui.sending.get() && ui.text.with(|text| !text.trim().is_empty());
        let color = if ready { PRIMARY_COLOR } else { DISABLED_COLOR };
        css!(
            height: px(CONTROL_SIZE),
            flex_shrink: 0.0,
            padding: (px(0), px(10)),
            border_radius: px(8),
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            gap: px(4),
            background_color: color,
        )
    });
    let send_a11y = computed(move || {
        button_a11y("送信").state(
            AccessibilityState::new()
                .disabled(ui.sending.get() || ui.text.with(|text| text.trim().is_empty())),
        )
    });
    let attach_button = if masamune_whisker_file_picker::is_supported() {
        render! {
            View(
                accessibility: button_a11y("ファイルを添付"),
                style: tool_button(),
                on_tap: move |_| attach_files(&ctx),
            ) {
                Icon(svg: lucide::Paperclip, color: TOOL_HEX, size: ICON_SIZE)
            }
        }
    } else {
        render! { Fragment {} }
    };
    // Seven buttons share one row: narrow phones get smaller gaps, then a send button without text.
    let bar_style = computed(move || {
        css!(
            height: px(CONTROL_SIZE + 16.0),
            flex_shrink: 0.0,
            padding: (px(0), px(8)),
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            gap: px(if placed_panel(&ui).width >= 372.0 { 8 } else { 4 }),
            background_color: BACKGROUND_COLOR,
        )
    });
    let send_text = move || placed_panel(&ui).width >= 340.0;
    load_project(&ctx);
    on_cleanup(move || ui.provider_list.set(false));
    render! {
        Fragment {
            PanelHeader(ctx: ctx, title: "AIデバッガー")
            Selectors(ui: ui)
            Fragment { {tools} }
            View(
                accessibility: Accessibility::new().label("AIデバッガー指示入力"),
                style: css!(flex_grow: 1.0, flex_shrink: 1.0, min_height: px(48), display: Display::Flex),
            ) {
                Input(
                    text: ui.text,
                    placeholder: "問題や修正したい内容を入力",
                    multiline: true,
                    style: css!(flex_grow: 1.0, padding: px(12), font_size: px(14), color: TEXT_COLOR),
                    placeholder_color: PLACEHOLDER_HEX,
                    caret_color: TEXT_HEX,
                )
            }
            Show(when: move || ui.attachments.with(|a| !a.is_empty())) {
                Attachments(ui: ui)
            }
            Fragment { {voice_partial} }
            Show(when: move || ui.status.with(Option::is_some)) {
                Text(value: status, style: message(SUB_TEXT_COLOR))
            }
            View(style: bar_style) {
                View(
                    accessibility: button_a11y("スクリーンショット"),
                    style: tool_button(),
                    on_tap: move |_| capture_screenshot(&ctx, false),
                ) {
                    Icon(svg: lucide::Camera, color: TOOL_HEX, size: ICON_SIZE)
                }
                Fragment { {voice_button} }
                Fragment { {attach_button} }
                View(style: css!(flex_grow: 1.0)) {}
                View(
                    accessibility: computed(move || button_a11y(&request_label.get())),
                    style: request_style,
                    on_tap: move |_| ui.request_type.update(|t| *t = t.next()),
                ) {
                    Icon(svg: request_icon, color: request_color, size: ICON_SIZE)
                }
                View(
                    accessibility: computed(move || button_a11y(&format!("Mode {}", mode_label.get()))),
                    style: mode_style,
                    on_tap: move |_| update_manual(&ctx, |s| {
                        s.manual_permission_mode = s.manual_permission_mode.next();
                    }),
                ) {
                    Icon(svg: mode_icon_svg, color: mode_color, size: ICON_SIZE)
                }
                View(
                    accessibility: computed(move || button_a11y(&format!("Model {}", model_label.get()))),
                    style: model_style,
                    on_tap: move |_| update_manual(&ctx, |s| {
                        s.manual_model = s.manual_model.next();
                    }),
                ) {
                    Icon(svg: model_icon_svg, color: model_color, size: ICON_SIZE)
                }
                View(
                    accessibility: send_a11y,
                    style: send_style,
                    on_tap: move |_| send(&ctx),
                ) {
                    Icon(svg: send_icon, color: "#FFFFFF", size: ICON_SIZE)
                    Show(when: send_text) {
                        Text(value: "送信", style: label(Color::rgb(255, 255, 255), 14.0, false))
                    }
                }
            }
            Show(when: move || ui.provider_list.get()) {
                ProviderList(ctx: ctx)
            }
        }
    }
}

/// Shows the project of the run, registering the run when that has not succeeded yet.
fn load_project(ctx: &Ctx) {
    let ui = ctx.ui;
    if matches!(ui.project.get_untracked(), Project::Named(_)) {
        return;
    }
    let controller = ctx.controller();
    ui.project.set(Project::Loading);
    spawn_local(async move {
        if let Err(error) = controller.register().await {
            log::debug!(target: LOG_TARGET, "AI Debugger project is unknown: {error}");
        }
        ui.project.set(
            controller
                .project_name()
                .map_or(Project::Unknown, Project::Named),
        );
    });
}

/// The project (always disabled: the server decides it) and the AI that handles the request.
#[component]
fn selectors(ui: Ui) -> Element {
    let project = computed(move || ui.project.with(|project| project.label().to_owned()));
    let project_a11y = computed(move || {
        Accessibility::new()
            .label(format!("プロジェクト {}", project.get()))
            .role(AccessibilityRole::Button)
            .state(AccessibilityState::new().disabled(true))
    });
    let provider = computed(move || provider_label(ui.settings.get().provider.as_deref()));
    let provider_a11y = computed(move || button_a11y(&format!("AIの選択 {}", provider.get())));
    let mark = computed(move || {
        provider_mark(ui.settings.get().provider.as_deref())
            .0
            .to_owned()
    });
    let mark_color = computed(move || {
        provider_mark(ui.settings.get().provider.as_deref())
            .1
            .to_owned()
    });
    let chevron = computed(move || {
        if ui.provider_list.get() {
            lucide::ChevronUp
        } else {
            lucide::ChevronDown
        }
        .to_owned()
    });
    render! {
        View(style: css!(
            flex_shrink: 0.0,
            padding: px(8),
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            gap: px(8),
            background_color: BACKGROUND_COLOR,
        ).border_bottom(line(LINE_COLOR))) {
            View(accessibility: project_a11y, style: select_style(LINE_COLOR).opacity(0.5)) {
                Text(value: project, style: fill_line(label(TEXT_COLOR, 14.0, false)))
                Icon(svg: lucide::ChevronDown, color: SUB_TEXT_HEX, size: ICON_SIZE)
            }
            View(
                accessibility: provider_a11y,
                style: select_style(FRAME_COLOR),
                on_tap: move |_| {
                    if !ui.sending.get_untracked() {
                        ui.provider_list.update(|open| *open = !*open);
                    }
                },
            ) {
                Icon(svg: mark, color: mark_color, size: ICON_SIZE)
                Text(value: provider, style: fill_line(label(TEXT_COLOR, 14.0, false)))
                Icon(svg: chevron, color: SUB_TEXT_HEX, size: ICON_SIZE)
            }
        }
    }
}

/// The open AI list over the panel; a tap outside closes it.
#[component]
fn provider_list(ctx: Ctx) -> Element {
    let ui = ctx.ui;
    let choices: Vec<Option<String>> = std::iter::once(None)
        .chain(ctx.controller().providers().iter().cloned().map(Some))
        .collect();
    // Stays inside a panel that had to shrink.
    let list_style = computed(move || {
        let room = placed_panel(&ui).height - PROVIDER_LIST_TOP - PANEL_GAP;
        css!(
            position: PositionKind::Absolute,
            top: px(PROVIDER_LIST_TOP),
            left: px(8),
            right: px(8),
            border_radius: px(8),
            background_color: CARD_COLOR,
        )
        .max_height(px(room.clamp(CONTROL_SIZE, PROVIDER_LIST_MAX_HEIGHT)))
        .border(line(FRAME_COLOR))
    });
    render! {
        View(
            style: css!(
                position: PositionKind::Absolute,
                top: px(0), left: px(0), right: px(0), bottom: px(0),
                z_index: 10,
            ),
            on_tap_catch: move |_| ui.provider_list.set(false),
        ) {
            ScrollView(style: list_style) {
                ForEach(
                    each: move || choices.clone(),
                    key: |provider: &Option<String>| provider.clone().unwrap_or_default(),
                    children: move |provider: ReadSignal<Option<String>>| {
                        let provider = provider.get_untracked();
                        let shown = provider_label(provider.as_deref());
                        let (mark, mark_color) = provider_mark(provider.as_deref());
                        let selected = ui.settings.get_untracked().provider == provider;
                        let a11y = button_a11y(&format!("AI {shown}")).state(AccessibilityState::new().selected(selected));
                        let check = if selected {
                            render! { Icon(svg: lucide::Check, color: PRIMARY_HEX, size: ICON_SIZE) }
                        } else {
                            render! { Fragment {} }
                        };
                        render! {
                            View(
                                accessibility: a11y,
                                style: css!(
                                    height: px(CONTROL_SIZE),
                                    padding: (px(0), px(12)),
                                    display: Display::Flex,
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    gap: px(8),
                                    background_color: if selected { LINE_COLOR } else { CARD_COLOR },
                                ),
                                on_tap_catch: move |_| {
                                    ui.provider_list.set(false);
                                    let provider = provider.clone();
                                    update_manual(&ctx, |settings| settings.provider = provider);
                                },
                            ) {
                                Icon(svg: mark, color: mark_color, size: ICON_SIZE)
                                Text(value: shown, style: fill_line(label(TEXT_COLOR, 14.0, false)))
                                Fragment { {check} }
                            }
                        }
                    },
                )
            }
        }
    }
}

/// Screenshots (tap: preview) and files, each with a remove button.
#[component]
fn attachments(ui: Ui) -> Element {
    render! {
        ScrollView(
            axis: ScrollAxis::Horizontal,
            show_scroll_indicator: false,
            style: css!(
                height: px(ATTACHMENTS_HEIGHT),
                flex_shrink: 0.0,
                padding: (px(8), px(12)),
                flex_direction: FlexDirection::Row,
                gap: px(8),
            ),
        ) {
            ForEach(
                each: move || ui.attachments.get(),
                key: |attachment: &Attachment| attachment.id,
                children: move |attachment: ReadSignal<Attachment>| {
                    let attachment = attachment.get_untracked();
                    let id = attachment.id;
                    let remove_label = match &attachment.file {
                        None => "スクリーンショットを削除".to_owned(),
                        Some(file) => format!("{}を削除", file.name),
                    };
                    let content = match attachment.file.clone() {
                        None => {
                            let path = attachment.path.clone();
                            let src = format!("file://{path}");
                            render! {
                                View(
                                    style: attachment_style().width(px(ATTACHMENT_SIZE)),
                                    on_tap: move |_| ui.preview.set(Some(path.clone())),
                                ) {
                                    Image(src: src, style: css!(width: px(ATTACHMENT_SIZE), height: px(ATTACHMENT_SIZE)))
                                }
                            }
                        }
                        Some(file) => render! {
                            View(style: attachment_style()
                                .max_width(px(192))
                                .padding_left(px(10))
                                .padding_right(px(28))) {
                                View(style: css!(flex_shrink: 0.0)) {
                                    Icon(svg: lucide::FileText, color: TEXT_HEX, size: ICON_SIZE)
                                }
                                Text(value: file.name, style: one_line(label(TEXT_COLOR, 12.0, false)))
                            }
                        },
                    };
                    render! {
                        View(style: css!(position: PositionKind::Relative, flex_shrink: 0.0)) {
                            Fragment { {content} }
                            View(
                                accessibility: button_a11y(&remove_label),
                                style: css!(
                                    position: PositionKind::Absolute,
                                    top: px(2),
                                    right: px(2),
                                    width: px(20),
                                    height: px(20),
                                    border_radius: px(10),
                                    display: Display::Flex,
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    background_color: Color::rgba(0, 0, 0, 0.6),
                                ),
                                on_tap_catch: move |_| {
                                    if ui.sending.get_untracked() {
                                        return;
                                    }
                                    attachment.discard();
                                    ui.attachments.update(|all| all.retain(|a| a.id != id));
                                },
                            ) {
                                Icon(svg: lucide::X, color: "#FFFFFF", size: "12")
                            }
                        }
                    }
                },
            )
        }
    }
}

// ---- Voice input --------------------------------------------------------------------------------

/// The running voice input of the panel; callbacks of an older session are ignored.
#[cfg(feature = "voice")]
#[derive(Default)]
struct VoiceInput {
    active: Cell<u64>,
    next: Cell<u64>,
    handle: RefCell<Option<crate::voice::session::VoiceHandle>>,
}

#[cfg(feature = "voice")]
impl VoiceInput {
    fn is_active(&self, generation: u64) -> bool {
        self.active.get() == generation
    }

    /// Forgets the current session (cancelling it when it still runs).
    fn release(&self) {
        self.active.set(0);
        let handle = self.handle.borrow_mut().take();
        drop(handle);
    }
}

/// Microphone button: starts the voice input, stops it (the last transcript is still inserted)
/// or cancels it while connecting.
#[cfg(feature = "voice")]
#[component]
fn voice_button(ctx: Ctx) -> Element {
    use crate::voice::session::VoiceState;

    let ui = ctx.ui;
    let input = Rc::new(VoiceInput::default());
    {
        // Closing the panel cancels the voice input.
        let input = input.clone();
        on_cleanup(move || {
            input.release();
            ui.voice_state.set(VoiceState::Idle);
            ui.voice_partial.set(String::new());
        });
    }
    let icon = computed(move || {
        match ui.voice_state.get() {
            VoiceState::Idle => lucide::Mic,
            VoiceState::Recording => lucide::CircleStop,
            VoiceState::Connecting | VoiceState::Stopping => lucide::LoaderCircle,
        }
        .to_owned()
    });
    let color = computed(move || {
        if ui.voice_state.get() == VoiceState::Recording {
            RED.icon
        } else {
            TOOL_HEX
        }
        .to_owned()
    });
    let style = computed(move || {
        if ui.voice_state.get() == VoiceState::Recording {
            selector_button(RED)
        } else {
            tool_button()
        }
    });
    render! {
        View(
            accessibility: button_a11y(crate::VOICE_INPUT_LABEL),
            style: style,
            on_tap: move |_| toggle_voice(&ctx, &input),
        ) {
            Icon(svg: icon, color: color, size: ICON_SIZE)
        }
    }
}

#[cfg(feature = "voice")]
fn toggle_voice(ctx: &Ctx, input: &Rc<VoiceInput>) {
    use crate::voice::session::{self, VoiceCallbacks, VoiceState};

    let ui = ctx.ui;
    match ui.voice_state.get_untracked() {
        VoiceState::Recording => {
            if let Some(handle) = input.handle.borrow().as_ref() {
                handle.stop();
            }
            return;
        }
        VoiceState::Connecting => {
            input.release();
            ui.voice_state.set(VoiceState::Idle);
            ui.voice_partial.set(String::new());
            return;
        }
        VoiceState::Stopping => return,
        VoiceState::Idle => {}
    }
    if ui.sending.get_untracked() {
        return;
    }
    let generation = input.next.get() + 1;
    input.next.set(generation);
    input.active.set(generation);
    ui.status.set(None);
    ui.voice_partial.set(String::new());
    let callbacks = VoiceCallbacks {
        state: Rc::new({
            let input = input.clone();
            move |state| {
                if !input.is_active(generation) {
                    return;
                }
                ui.voice_state.set(state);
                if state == VoiceState::Idle {
                    input.release();
                }
            }
        }),
        partial: Rc::new({
            let input = input.clone();
            move |text| {
                if input.is_active(generation) {
                    ui.voice_partial.set(text);
                }
            }
        }),
        committed: Rc::new({
            let input = input.clone();
            move |text: String| {
                if input.is_active(generation) {
                    // whisker-input does not expose the selection, so the text goes to the end.
                    ui.text.update(|value| {
                        *value = crate::insert_transcript(value, None, None, &text).0
                    });
                }
            }
        }),
        error: Rc::new({
            let input = input.clone();
            move |message| {
                if input.is_active(generation) {
                    ui.status.set(Some(message));
                }
            }
        }),
    };
    let handle = session::start(&ctx.controller(), callbacks);
    if input.is_active(generation) {
        *input.handle.borrow_mut() = Some(handle);
    }
}

/// Adds the command of the request type (the edit command to requirement edits, the improve
/// command to workflow improvements) unless the text already starts with it.
fn instruction_text(
    text: &str,
    request_type: RequestType,
    edit_command: &str,
    improve_command: &str,
) -> String {
    let command_text = match request_type {
        RequestType::BugFix => return text.to_owned(),
        RequestType::RequirementsEdit => edit_command,
        RequestType::WorkflowImprove => improve_command,
    };
    static COMMAND: OnceLock<Regex> = OnceLock::new();
    let command = COMMAND.get_or_init(|| Regex::new(r"^/\S+").expect("command pattern"));
    if command_text.is_empty() || command.find(text).map(|m| m.as_str()) == Some(command_text) {
        return text.to_owned();
    }
    format!("{command_text}\n\n{text}")
}

fn send(ctx: &Ctx) {
    let ui = ctx.ui;
    let text = ui.text.get_untracked().trim().to_owned();
    if text.is_empty() || ui.sending.get_untracked() {
        return;
    }
    let controller = ctx.controller().clone();
    let instruction = instruction_text(
        &text,
        ui.request_type.get_untracked(),
        &controller.config().edit_command,
        &controller.config().improve_command_text(),
    );
    let attachments = ui.attachments.get_untracked();
    ui.sending.set(true);
    ui.status.set(None);
    spawn_local(async move {
        let images: Vec<Vec<u8>> = attachments
            .iter()
            .filter(|attachment| attachment.is_screenshot())
            .filter_map(|attachment| std::fs::read(&attachment.path).ok())
            .collect();
        let files: Vec<AiDebugFile> = attachments
            .iter()
            .filter_map(|attachment| attachment.file.clone())
            .map(|file| AiDebugFile {
                path: file.path.into(),
                name: file.name,
                mime: file.mime,
            })
            .collect();
        match controller
            .send_with_files(&instruction, &images, &files, None, None)
            .await
        {
            Ok(session) => {
                ui.text.set(String::new());
                attachments.iter().for_each(Attachment::discard);
                ui.attachments.set(Vec::new());
                ui.expanded.set(false);
                ui.status.set(Some(match session {
                    Some(id) => format!("Session: {id}"),
                    None => "送信しました".into(),
                }));
            }
            Err(error) => ui.status.set(Some(error.to_string())),
        }
        ui.sending.set(false);
    });
}

fn update_manual(ctx: &Ctx, change: impl FnOnce(&mut AiDebugSettings)) {
    let mut settings = ctx.ui.settings.get_untracked();
    change(&mut settings);
    ctx.ui.settings.set(settings.clone());
    if let Err(error) = ctx.controller().update_settings(settings) {
        ctx.ui
            .status
            .set(Some(format!("設定の保存に失敗しました: {error}")));
    }
}

// ---- Login --------------------------------------------------------------------------------------

fn open_authentication(ctx: &Ctx) {
    let ui = ctx.ui;
    if ui.busy.get_untracked() {
        return;
    }
    let Some(auth) = ctx.controller().config().auth.clone() else {
        return;
    };
    match (auth.is_logged_in)() {
        Err(error) => {
            ui.error.set(Some(error));
            ui.view.set(PanelView::Login);
        }
        Ok(false) => {
            ui.error.set(None);
            ui.view.set(PanelView::Login);
        }
        Ok(true) => {
            ui.busy.set(true);
            ui.error.set(None);
            spawn_local(async move {
                if let Err(error) = (auth.logout)().await {
                    ui.error.set(Some(error));
                }
                ui.refresh.update(|r| *r += 1);
                ui.busy.set(false);
            });
        }
    }
}

/// Runs a login and returns to the prompt once the app reports a signed-in user.
fn run_login(
    ctx: &Ctx,
    login: impl std::future::Future<Output = Result<(), String>> + 'static,
    clear_password: bool,
) {
    let ui = ctx.ui;
    let Some(auth) = ctx.controller().config().auth.clone() else {
        return;
    };
    ui.busy.set(true);
    ui.error.set(None);
    spawn_local(async move {
        match login.await {
            Ok(()) => match (auth.is_logged_in)() {
                Ok(true) => {
                    if clear_password {
                        ui.password.set(String::new());
                    }
                    ui.view.set(PanelView::Prompt);
                }
                Ok(false) => ui
                    .error
                    .set(Some("ログイン状態を確認できませんでした".into())),
                Err(error) => ui.error.set(Some(error)),
            },
            Err(error) => ui.error.set(Some(error)),
        }
        ui.refresh.update(|r| *r += 1);
        ui.busy.set(false);
    });
}

fn login_with_form(ctx: &Ctx) {
    let ui = ctx.ui;
    if ui.busy.get_untracked() {
        return;
    }
    let Some(auth) = ctx.controller().config().auth.clone() else {
        return;
    };
    let email = ui.email.get_untracked().trim().to_owned();
    let password = ui.password.get_untracked();
    if email.is_empty() || password.is_empty() {
        ui.error
            .set(Some("メールアドレスとパスワードを入力してください".into()));
        return;
    }
    run_login(ctx, (auth.login)(email, password), true);
}

fn login_with_account(ctx: &Ctx, account: &AiDebugAccount) {
    if ctx.ui.busy.get_untracked() {
        return;
    }
    let Some(auth) = ctx.controller().config().auth.clone() else {
        return;
    };
    run_login(
        ctx,
        (auth.login)(account.id.clone(), account.password.clone()),
        false,
    );
}

fn login_anonymously(ctx: &Ctx) {
    if ctx.ui.busy.get_untracked() {
        return;
    }
    let Some(anonymous) = ctx
        .controller()
        .config()
        .auth
        .as_ref()
        .and_then(|auth| auth.anonymous_login.clone())
    else {
        return;
    };
    run_login(ctx, anonymous(), true);
}

/// `ai_debugger_auth_account_<alias or account_N>`, unless the alias is invalid or not unique.
fn account_identifier(accounts: &[AiDebugAccount], index: usize) -> Option<String> {
    static ALIAS: OnceLock<Regex> = OnceLock::new();
    let pattern =
        ALIAS.get_or_init(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$").expect("alias"));
    let alias_of = |i: usize, account: &AiDebugAccount| {
        account
            .alias
            .clone()
            .unwrap_or_else(|| format!("account_{i}"))
    };
    let alias = alias_of(index, &accounts[index]);
    let count = accounts
        .iter()
        .enumerate()
        .filter(|(i, account)| alias_of(*i, account) == alias)
        .count();
    (pattern.is_match(&alias) && count == 1).then(|| format!("ai_debugger_auth_account_{alias}"))
}

#[component]
fn login_panel(ctx: Ctx) -> Element {
    let ui = ctx.ui;
    let accounts = ctx.controller().config().accounts.clone();
    let has_anonymous = ctx
        .controller()
        .config()
        .auth
        .as_ref()
        .is_some_and(|auth| auth.anonymous_login.is_some());
    let error = computed(move || ui.error.get().unwrap_or_default());
    let running = move || ui.busy.get();
    let login_text = computed(move || {
        if running() {
            "ログイン中…"
        } else {
            "ログイン"
        }
        .to_owned()
    });
    let anonymous_text = computed(move || {
        if running() {
            "ログイン中…"
        } else {
            "匿名ログイン"
        }
        .to_owned()
    });
    let body = if accounts.is_empty() {
        render! {
            Fragment {
                View(accessibility: Accessibility::new().label("デバッグログイン メールアドレス")) {
                    Input(
                        text: ui.email,
                        placeholder: "メールアドレス",
                        keyboard_type: KeyboardType::Email,
                        auto_capitalize: AutoCapitalize::None,
                        autocorrect: false,
                        spell_check: false,
                        style: input_style().height(px(36)).width(percent(100)),
                        placeholder_color: PLACEHOLDER_HEX,
                    )
                }
                View(accessibility: Accessibility::new().label("デバッグログイン パスワード")) {
                    Input(
                        text: ui.password,
                        placeholder: "パスワード",
                        secure: true,
                        auto_capitalize: AutoCapitalize::None,
                        autocorrect: false,
                        spell_check: false,
                        style: input_style().height(px(36)).width(percent(100)),
                        placeholder_color: PLACEHOLDER_HEX,
                    )
                }
                View(
                    accessibility: button_a11y("デバッグログイン実行"),
                    style: action_button(),
                    on_tap: move |_| login_with_form(&ctx),
                ) {
                    Text(value: login_text, style: label(TEXT_COLOR, 13.0, true))
                }
            }
        }
    } else {
        let indexed: Vec<(usize, AiDebugAccount)> = accounts.iter().cloned().enumerate().collect();
        render! {
            ScrollView(style: css!(max_height: px(180))) {
                ForEach(
                    each: move || indexed.clone(),
                    key: |(index, _): &(usize, AiDebugAccount)| *index,
                    children: move |entry: ReadSignal<(usize, AiDebugAccount)>| {
                        let (index, account) = entry.get_untracked();
                        let mut a11y = Accessibility::new()
                            .label(format!(
                                "デバッグアカウントログイン {}",
                                account.alias.clone().unwrap_or_else(|| account.id.clone())
                            ))
                            .role(AccessibilityRole::Button);
                        if let Some(identifier) = account_identifier(&accounts, index) {
                            a11y = a11y.identifier(identifier);
                        }
                        let shown = account.alias.clone().unwrap_or_else(|| account.id.clone());
                                        render! {
                            View(
                                accessibility: a11y,
                                style: list_row(),
                                on_tap: move |_| login_with_account(&ctx, &account),
                            ) {
                                Text(value: shown, style: label(TEXT_COLOR, 13.0, false))
                            }
                        }
                    },
                )
            }
        }
    };
    render! {
        Fragment {
            PanelHeader(ctx: ctx, title: "デバッグログイン", back: true)
            View(style: panel_body()) {
            Fragment { {body} }
            Show(when: move || has_anonymous) {
                View(
                    accessibility: button_a11y("デバッグ匿名ログイン実行"),
                    style: action_button(),
                    on_tap: {
                                        move |_| login_anonymously(&ctx)
                    },
                ) {
                    Text(value: anonymous_text, style: label(TEXT_COLOR, 13.0, true))
                }
            }
            Show(when: move || ui.error.with(Option::is_some)) {
                Text(value: error, style: label(ERROR_COLOR, 12.0, false))
            }
            }
        }
    }
}

// ---- Purchase -----------------------------------------------------------------------------------

struct PurchaseState {
    products: Vec<AiDebugPurchaseProduct>,
    purchased: Vec<String>,
}

fn purchase_state(ctx: &Ctx) -> Result<PurchaseState, String> {
    let controller = ctx.controller();
    let Some(purchase) = controller.config().purchase.as_ref() else {
        return Ok(PurchaseState {
            products: Vec::new(),
            purchased: Vec::new(),
        });
    };
    let products = (purchase.products)();
    for (index, product) in products.iter().enumerate() {
        if products[..index].iter().any(|p| p.id == product.id) {
            return Err(format!("課金商品IDが重複しています: {}", product.id));
        }
    }
    let purchased = products
        .iter()
        .filter(|product| (purchase.is_purchased)(product))
        .map(|product| product.id.clone())
        .collect();
    Ok(PurchaseState {
        products,
        purchased,
    })
}

fn open_purchase(ctx: &Ctx) {
    ctx.ui.error.set(None);
    ctx.ui.refresh.update(|r| *r += 1);
    ctx.ui.view.set(PanelView::Purchase);
}

fn run_operation(
    ui: Ui,
    operation: impl std::future::Future<Output = Result<(), String>> + 'static,
) {
    if ui.busy.get_untracked() {
        return;
    }
    ui.busy.set(true);
    ui.error.set(None);
    spawn_local(async move {
        if let Err(error) = operation.await {
            ui.error.set(Some(error));
        }
        ui.refresh.update(|r| *r += 1);
        ui.busy.set(false);
    });
}

#[component]
fn purchase_panel(ctx: Ctx) -> Element {
    let ui = ctx.ui;
    let state = {
        computed(move || {
            ui.refresh.get();
            purchase_state(&ctx).map(|state| (state.products, state.purchased))
        })
    };
    let purchased = computed(move || match state.get() {
        Ok((products, purchased)) => products
            .into_iter()
            .filter(|p| purchased.contains(&p.id))
            .collect(),
        Err(_) => Vec::new(),
    });
    let available = computed(move || match state.get() {
        Ok((products, purchased)) => products
            .into_iter()
            .filter(|p| !purchased.contains(&p.id))
            .collect::<Vec<_>>(),
        Err(_) => Vec::new(),
    });
    let selected = computed(move || {
        let available = available.get();
        let current = ui.selected_product.get();
        available
            .iter()
            .find(|p| Some(&p.id) == current.as_ref())
            .or(available.first())
            .map(|p| p.id.clone())
    });
    let empty_text = computed(move || match state.get() {
        Ok((products, _)) if products.is_empty() => "課金アイテムがありません".to_owned(),
        Ok(_) => "すべてのアイテムが課金中です".to_owned(),
        Err(_) => String::new(),
    });
    let error = computed(move || {
        ui.error
            .get()
            .or_else(|| state.get().err())
            .unwrap_or_default()
    });
    let button_text = computed(move || {
        if ui.busy.get() {
            "処理中…"
        } else {
            "課金する"
        }
        .to_owned()
    });
    render! {
        Fragment {
            PanelHeader(ctx: ctx, title: "デバッグ課金", back: true)
            View(style: panel_body()) {
            ScrollView(style: css!(flex_grow: 1.0)) {
                Text(value: "課金中", style: label(TEXT_COLOR, 13.0, true))
                Show(when: move || purchased.with(Vec::is_empty)) {
                    Text(value: "課金中のアイテムはありません", style: label(SUB_TEXT_COLOR, 12.0, false))
                }
                ForEach(
                    each: move || purchased.get(),
                    key: |product: &AiDebugPurchaseProduct| product.id.clone(),
                    children: move |product: ReadSignal<AiDebugPurchaseProduct>| {
                        let product = product.get_untracked();
                                        let label_text = product.label.clone();
                        let a11y = button_a11y(&format!("課金解除 {}", product.id));
                        render! {
                            View(style: list_row().justify_content(JustifyContent::SpaceBetween)) {
                                Text(value: label_text, style: label(TEXT_COLOR, 13.0, false))
                                View(
                                    accessibility: a11y,
                                    style: icon_button(),
                                    on_tap: move |_| {
                                        let Some(purchase) = ctx.controller().config().purchase.clone() else {
                                            return;
                                        };
                                        run_operation(ctx.ui, (purchase.cancel)(product.clone()));
                                    },
                                ) {
                                    Icon(svg: lucide::X, color: TEXT_HEX, size: ICON_SIZE)
                                }
                            }
                        }
                    },
                )
                Show(when: move || available.with(Vec::is_empty)) {
                    Text(value: empty_text, style: label(SUB_TEXT_COLOR, 12.0, false))
                }
                LabelMarker(accessibility: Accessibility::new().label("デバッグ課金 商品選択"))
                View(style: css!(display: Display::Flex, flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, gap: px(6))) {
                    ForEach(
                        each: move || available.get(),
                        key: |product: &AiDebugPurchaseProduct| product.id.clone(),
                        children: move |product: ReadSignal<AiDebugPurchaseProduct>| {
                            let product = product.get_untracked();
                            let id = product.id.clone();
                            let shown = product.label.clone();
                            let is_selected = {
                                let id = id.clone();
                                computed(move || selected.get().as_ref() == Some(&id))
                            };
                            render! {
                                View(
                                    accessibility: computed(move || Accessibility::new()
                                        .label(product.label.clone())
                                        .role(AccessibilityRole::Radio)),
                                    style: computed(move || chip_style(is_selected.get())),
                                    on_tap: move |_| ui.selected_product.set(Some(id.clone())),
                                ) {
                                    Text(value: shown, style: label(TEXT_COLOR, 12.0, false))
                                }
                            }
                        },
                    )
                }
            }
            Show(when: move || available.with(|a| !a.is_empty())) {
                View(
                    accessibility: button_a11y("デバッグ強制課金実行"),
                    style: action_button(),
                    on_tap: {
                                        move |_| {
                            let Some(purchase) = ctx.controller().config().purchase.clone() else {
                                return;
                            };
                            let Some(id) = selected.get_untracked() else {
                                return;
                            };
                            let Some(product) = available.get_untracked().into_iter().find(|p| p.id == id) else {
                                return;
                            };
                            run_operation(ctx.ui, (purchase.purchase)(product));
                        }
                    },
                ) {
                    Text(value: button_text, style: label(TEXT_COLOR, 13.0, true))
                }
            }
            Show(when: move || !error.get().is_empty()) {
                Text(value: error, style: label(ERROR_COLOR, 12.0, false))
            }
            }
        }
    }
}

// ---- Camera -------------------------------------------------------------------------------------

struct CameraState {
    pictures: Vec<AiDebugCameraPicture>,
    active: Option<AiDebugCameraPicture>,
}

fn camera_state(ctx: &Ctx) -> Result<CameraState, String> {
    let controller = ctx.controller();
    let Some(camera) = controller.config().camera.as_ref() else {
        return Ok(CameraState {
            pictures: Vec::new(),
            active: None,
        });
    };
    let pictures = (camera.pictures)();
    for (index, picture) in pictures.iter().enumerate() {
        if pictures[..index].iter().any(|p| p.id == picture.id) {
            return Err(format!("カメラ画像IDが重複しています: {}", picture.id));
        }
    }
    let active: Vec<_> = pictures
        .iter()
        .filter(|picture| (camera.is_set)(picture))
        .cloned()
        .collect();
    if active.len() > 1 {
        return Err("設定中のカメラ画像が複数あります。".into());
    }
    Ok(CameraState {
        pictures,
        active: active.into_iter().next(),
    })
}

fn open_camera(ctx: &Ctx) {
    ctx.ui.error.set(None);
    ctx.ui.refresh.update(|r| *r += 1);
    ctx.ui.view.set(PanelView::Camera);
}

#[component]
fn camera_panel(ctx: Ctx) -> Element {
    let ui = ctx.ui;
    let state = {
        computed(move || {
            ui.refresh.get();
            camera_state(&ctx).map(|state| (state.pictures, state.active))
        })
    };
    let active = computed(move || state.get().ok().and_then(|(_, active)| active));
    let available = computed(move || match state.get() {
        Ok((pictures, active)) => pictures
            .into_iter()
            .filter(|p| Some(p) != active.as_ref())
            .collect::<Vec<_>>(),
        Err(_) => Vec::new(),
    });
    let selected = computed(move || {
        let available = available.get();
        let current = ui.selected_picture.get();
        available
            .iter()
            .find(|p| Some(&p.id) == current.as_ref())
            .or(available.first())
            .map(|p| p.id.clone())
    });
    let active_label = computed(move || active.get().map(|p| p.label).unwrap_or_default());
    let unset_a11y = computed(move || {
        button_a11y(&format!(
            "カメラ画像解除 {}",
            active.get().map(|p| p.id).unwrap_or_default()
        ))
    });
    let empty_text = computed(move || match state.get() {
        Ok((pictures, _)) if pictures.is_empty() => "カメラ画像がありません".to_owned(),
        Ok(_) => "選択できるカメラ画像がありません".to_owned(),
        Err(_) => String::new(),
    });
    let error = computed(move || {
        ui.error
            .get()
            .or_else(|| state.get().err())
            .unwrap_or_default()
    });
    let button_text = computed(move || {
        if ui.busy.get() {
            "処理中…"
        } else {
            "設定する"
        }
        .to_owned()
    });
    render! {
        Fragment {
            PanelHeader(ctx: ctx, title: "デバッグカメラ", back: true)
            View(style: panel_body()) {
            ScrollView(style: css!(flex_grow: 1.0)) {
                Text(value: "設定中", style: label(TEXT_COLOR, 13.0, true))
                Show(when: move || active.with(Option::is_none), fallback: {
                                move || {
                                        render! {
                            View(style: list_row().justify_content(JustifyContent::SpaceBetween)) {
                                Text(value: active_label, style: label(TEXT_COLOR, 13.0, false))
                                View(
                                    accessibility: unset_a11y,
                                    style: icon_button(),
                                    on_tap: move |_| {
                                        let Some(camera) = ctx.controller().config().camera.clone() else {
                                            return;
                                        };
                                        run_operation(ctx.ui, (camera.unset)());
                                    },
                                ) {
                                    Icon(svg: lucide::X, color: TEXT_HEX, size: ICON_SIZE)
                                }
                            }
                        }
                    }
                }) {
                    Text(value: "デバッグ画像は設定されていません", style: label(SUB_TEXT_COLOR, 12.0, false))
                }
                Show(when: move || available.with(Vec::is_empty)) {
                    Text(value: empty_text, style: label(SUB_TEXT_COLOR, 12.0, false))
                }
                LabelMarker(accessibility: Accessibility::new().label("デバッグカメラ 画像選択"))
                View(style: css!(display: Display::Flex, flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, gap: px(6))) {
                    ForEach(
                        each: move || available.get(),
                        key: |picture: &AiDebugCameraPicture| picture.id.clone(),
                        children: move |picture: ReadSignal<AiDebugCameraPicture>| {
                            let picture = picture.get_untracked();
                            let id = picture.id.clone();
                            let shown = picture.label.clone();
                            let is_selected = {
                                let id = id.clone();
                                computed(move || selected.get().as_ref() == Some(&id))
                            };
                            render! {
                                View(
                                    accessibility: computed(move || Accessibility::new()
                                        .label(picture.label.clone())
                                        .role(AccessibilityRole::Radio)),
                                    style: computed(move || chip_style(is_selected.get())),
                                    on_tap: move |_| ui.selected_picture.set(Some(id.clone())),
                                ) {
                                    Text(value: shown, style: label(TEXT_COLOR, 12.0, false))
                                }
                            }
                        },
                    )
                }
            }
            Show(when: move || available.with(|a| !a.is_empty())) {
                View(
                    accessibility: button_a11y("デバッグカメラ画像設定実行"),
                    style: action_button(),
                    on_tap: {
                                        move |_| {
                            let Some(camera) = ctx.controller().config().camera.clone() else {
                                return;
                            };
                            let Some(id) = selected.get_untracked() else {
                                return;
                            };
                            let Some(picture) = available.get_untracked().into_iter().find(|p| p.id == id) else {
                                return;
                            };
                            run_operation(ctx.ui, (camera.set)(picture));
                        }
                    },
                ) {
                    Text(value: button_text, style: label(TEXT_COLOR, 13.0, true))
                }
            }
            Show(when: move || !error.get().is_empty()) {
                Text(value: error, style: label(ERROR_COLOR, 12.0, false))
            }
            }
        }
    }
}

// ---- Preview ------------------------------------------------------------------------------------

#[component]
fn preview(ui: Ui) -> Element {
    let src = computed(move || {
        ui.preview
            .get()
            .map(|path| format!("file://{path}"))
            .unwrap_or_default()
    });
    render! {
        View(
            style: css!(
                position: PositionKind::Absolute,
                top: px(0), left: px(0), right: px(0), bottom: px(0),
                z_index: 2500,
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                background_color: Color::rgba(0, 0, 0, 0.85),
            ),
            on_tap_catch: move |_| ui.preview.set(None),
        ) {
            Image(src: src, style: css!(width: percent(90), height: percent(75)))
            View(
                accessibility: button_a11y("プレビューを閉じる"),
                style: icon_button(),
                on_tap_catch: move |_| ui.preview.set(None),
            ) {
                Icon(svg: lucide::X, color: TEXT_HEX, size: ICON_SIZE)
            }
        }
    }
}

// ---- Settings -----------------------------------------------------------------------------------

fn seconds_text(duration: Duration) -> String {
    let seconds = duration.as_secs_f64();
    if seconds.fract() == 0.0 {
        format!("{}", seconds as u64)
    } else {
        format!("{seconds:.1}")
    }
}

fn parse_seconds(text: &str) -> Option<Duration> {
    let seconds: f64 = text.trim().parse().ok()?;
    (seconds > 0.0 && seconds <= 86400.0).then(|| Duration::from_millis((seconds * 1000.0) as u64))
}

fn open_settings(ctx: &Ctx) {
    let ui = ctx.ui;
    let settings = ctx.controller().settings();
    ui.settings.set(settings.clone());
    ui.model_timeout
        .set(seconds_text(settings.model_load_timeout));
    ui.indicator_timeout
        .set(seconds_text(settings.indicator_timeout));
    ui.draft.set(settings);
    ui.settings_error.set(None);
    ui.settings_open.set(true);
}

/// Hides the whole overlay until the app restarts. The draft settings are discarded like Cancel.
fn hide_ui(ui: Ui) {
    hide_for_launch();
    ui.settings_open.set(false);
    ui.expanded.set(false);
    ui.preview.set(None);
    ui.notification.set(None);
    ui.hidden.set(true);
}

fn save_settings(ctx: &Ctx) {
    let ui = ctx.ui;
    let (Some(model), Some(indicator)) = (
        parse_seconds(&ui.model_timeout.get_untracked()),
        parse_seconds(&ui.indicator_timeout.get_untracked()),
    ) else {
        ui.settings_error
            .set(Some("0より大きく86400以下の秒数を入力してください".into()));
        return;
    };
    let mut draft = ui.draft.get_untracked();
    draft.model_load_timeout = model;
    draft.indicator_timeout = indicator;
    match ctx.controller().update_settings(draft) {
        Ok(()) => {
            ui.settings.set(ctx.controller().settings());
            ui.settings_open.set(false);
        }
        Err(error) => ui
            .settings_error
            .set(Some(format!("設定の保存に失敗しました: {error}"))),
    }
}

#[component]
fn settings_dialog(ctx: Ctx) -> Element {
    let ui = ctx.ui;
    let providers: Vec<Option<String>> = std::iter::once(None)
        .chain(ctx.controller().providers().iter().cloned().map(Some))
        .collect();
    let has_providers = providers.len() > 1;
    let providers = StoredValue::new(providers);
    let error = computed(move || ui.settings_error.get().unwrap_or_default());
    render! {
        View(
            style: css!(
                position: PositionKind::Absolute,
                top: px(0), left: px(0), right: px(0), bottom: px(0),
                z_index: 2400,
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                background_color: Color::rgba(0, 0, 0, 0.5),
            ),
            on_tap_catch: |_| {},
        ) {
            View(style: css!(
                width: percent(90),
                max_width: px(420),
                max_height: percent(85),
                padding: px(12),
                gap: px(12),
                border_radius: px(12),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                background_color: CARD_COLOR,
            ).border(line(LINE_COLOR))) {
                View(style: css!(display: Display::Flex, flex_direction: FlexDirection::Row, align_items: AlignItems::Center, gap: px(12))) {
                    View(
                        accessibility: button_a11y("設定を閉じる"),
                        style: icon_button(),
                        on_tap: move |_| ui.settings_open.set(false),
                    ) {
                        Icon(svg: lucide::X, color: TEXT_HEX, size: ICON_SIZE)
                    }
                    Text(value: "AIデバッガー設定", style: fill_line(label(TEXT_COLOR, 16.0, true)))
                }
                ScrollView(style: css!(flex_shrink: 1.0)) {
                    Show(when: move || has_providers) {
                        Text(value: "プロバイダー", style: label(TEXT_COLOR, 13.0, true))
                        View(style: wrap_row()) {
                            ForEach(
                                each: move || providers.get(),
                                key: |provider: &Option<String>| provider.clone().unwrap_or_default(),
                                children: move |provider: ReadSignal<Option<String>>| {
                                    let provider = provider.get_untracked();
                                    let shown = provider_label(provider.as_deref());
                                    let a11y = button_a11y(&format!(
                                        "AI Debugger provider {}",
                                        provider.clone().unwrap_or_else(|| "automatic".into())
                                    ));
                                    let selected = {
                                        let provider = provider.clone();
                                        computed(move || ui.draft.get().provider == provider)
                                    };
                                    render! {
                                        View(
                                            accessibility: a11y,
                                            style: computed(move || chip_style(selected.get())),
                                            on_tap: move |_| {
                                                let provider = provider.clone();
                                                ui.draft.update(|d| d.provider = provider);
                                            },
                                        ) {
                                            Text(value: shown, style: label(TEXT_COLOR, 12.0, false))
                                        }
                                    }
                                },
                            )
                        }
                    }
                    SessionSection(ui: ui, title: "エラー時", performance: false)
                    SessionSection(ui: ui, title: "計測超過時", performance: true)
                    Text(value: "超過判定時間（秒）", style: label(TEXT_COLOR, 13.0, true))
                    View(style: css!(display: Display::Flex, flex_direction: FlexDirection::Row, gap: px(8))) {
                        TimeoutField(text: ui.model_timeout, title: "モデル読込")
                        TimeoutField(text: ui.indicator_timeout, title: "インジケーター")
                    }
                    View(
                        accessibility: Accessibility::new()
                            .identifier("ai_debugger_hide")
                            .label("AI Debuggerを非表示")
                            .role(AccessibilityRole::Button),
                        style: chip_style(false).margin_top(px(8)),
                        on_tap: move |_| hide_ui(ui),
                    ) {
                        Text(value: "この起動中は非表示", style: label(TEXT_COLOR, 13.0, true))
                    }
                    Text(value: "再表示にはアプリの再起動が必要です", style: label(SUB_TEXT_COLOR, 11.0, false))
                }
                Show(when: move || !error.get().is_empty()) {
                    Text(value: error, style: label(ERROR_COLOR, 12.0, false))
                }
                View(style: css!(display: Display::Flex, flex_direction: FlexDirection::Row, justify_content: JustifyContent::FlexEnd, gap: px(8))) {
                    View(
                        accessibility: button_a11y("キャンセル"),
                        style: chip_style(false).height(px(36)).padding((px(0), px(16))),
                        on_tap: move |_| ui.settings_open.set(false),
                    ) {
                        Text(value: "キャンセル", style: label(TEXT_COLOR, 13.0, false))
                    }
                    View(
                        accessibility: button_a11y("保存"),
                        style: action_button().padding((px(0), px(16))),
                        on_tap: move |_| save_settings(&ctx),
                    ) {
                        Text(value: "保存", style: label(TEXT_COLOR, 13.0, true))
                    }
                }
            }
        }
    }
}

/// Model and permission chips of the error or performance incidents.
#[component]
fn session_section(ui: Ui, title: &'static str, performance: bool) -> Element {
    let models: Vec<AiDebugModel> = AiDebugModel::ALL.to_vec();
    let modes: Vec<AiDebugPermissionMode> = AiDebugPermissionMode::ALL.to_vec();
    render! {
        Fragment {
            Text(value: title, style: label(TEXT_COLOR, 13.0, true))
            View(style: wrap_row()) {
                ForEach(
                    each: move || models.clone(),
                    key: |model: &AiDebugModel| model.as_str(),
                    children: move |model: ReadSignal<AiDebugModel>| {
                        let model = model.get_untracked();
                        let selected = computed(move || {
                            let draft = ui.draft.get();
                            if performance { draft.performance_model == model } else { draft.error_model == model }
                        });
                        render! {
                            View(
                                accessibility: button_a11y(&format!("{title} Model {}", model.label())),
                                style: computed(move || chip_style(selected.get())),
                                on_tap: move |_| ui.draft.update(|d| {
                                    if performance { d.performance_model = model } else { d.error_model = model }
                                }),
                            ) {
                                Text(value: model.label(), style: label(TEXT_COLOR, 12.0, false))
                            }
                        }
                    },
                )
                ForEach(
                    each: move || modes.clone(),
                    key: |mode: &AiDebugPermissionMode| mode.as_str(),
                    children: move |mode: ReadSignal<AiDebugPermissionMode>| {
                        let mode = mode.get_untracked();
                        let selected = computed(move || {
                            let draft = ui.draft.get();
                            if performance {
                                draft.performance_permission_mode == mode
                            } else {
                                draft.error_permission_mode == mode
                            }
                        });
                        render! {
                            View(
                                accessibility: button_a11y(&format!("{title} Mode {}", mode.label())),
                                style: computed(move || chip_style(selected.get())),
                                on_tap: move |_| ui.draft.update(|d| {
                                    if performance {
                                        d.performance_permission_mode = mode
                                    } else {
                                        d.error_permission_mode = mode
                                    }
                                }),
                            ) {
                                Text(value: mode.label(), style: label(TEXT_COLOR, 12.0, false))
                            }
                        }
                    },
                )
            }
        }
    }
}

#[component]
fn timeout_field(text: RwSignal<String>, title: &'static str) -> Element {
    render! {
        View(style: css!(flex_grow: 1.0, display: Display::Flex, flex_direction: FlexDirection::Column, gap: px(4))) {
            LabelMarker(accessibility: Accessibility::new().label(title))
            Text(value: title, style: label(SUB_TEXT_COLOR, 11.0, false))
            View(style: css!(display: Display::Flex, flex_direction: FlexDirection::Row, align_items: AlignItems::Center, gap: px(4))) {
                Input(
                    text: text,
                    keyboard_type: KeyboardType::Decimal,
                    style: input_style().height(px(36)).flex_grow(1.0),
                )
                Text(value: "秒", style: label(SUB_TEXT_COLOR, 12.0, false))
            }
        }
    }
}

// ---- Styles -------------------------------------------------------------------------------------

fn label(color: Color, size: f32, bold: bool) -> Css {
    css!(
        color: color,
        font_size: px(size),
        font_weight: if bold { FontWeight::Bold } else { FontWeight::Normal },
    )
}

/// 1×1 node that exposes `accessibility` (a label of a group of elements) to UI automation
/// without turning the group's container into a single accessibility element. On iOS a labeled
/// view is an accessibility element and hides its children (buttons, inputs, radio chips) from
/// the hierarchy, so containers stay unlabeled and the label lives on this marker instead.
#[component]
fn label_marker(accessibility: Signal<Accessibility>) -> Element {
    render! {
        View(accessibility: accessibility, style: css!(width: px(1), height: px(1))) {}
    }
}

fn button_a11y(label: &str) -> Accessibility {
    Accessibility::new()
        .label(label)
        .role(AccessibilityRole::Button)
}

/// A black 10 % `box-shadow`, as Tailwind's `shadow-md` and `shadow-xl`.
fn shadow(y: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow::outer(
        px(0),
        px(y),
        px(blur),
        px(spread),
        Color::rgba(0, 0, 0, 0.1),
    )
}

fn line(color: Color) -> Border {
    Border::new().width(px(1)).solid().color(color)
}

/// Keeps a text on one line and ends it with an ellipsis when it does not fit.
fn one_line(style: Css) -> Css {
    style
        .white_space(WhiteSpace::Nowrap)
        .overflow(Overflow::Hidden)
        .text_overflow(TextOverflow::Ellipsis)
        .flex_shrink(1.0)
        .min_width(px(0))
}

/// [`one_line`] that takes the rest of the row without squeezing the icons next to it.
fn fill_line(style: Css) -> Css {
    one_line(style).flex_grow(1.0).flex_basis(px(0))
}

/// Status lines between the input and the bottom bar.
fn message(color: Color) -> Css {
    label(color, 12.0, false).padding((px(0), px(12), px(8), px(12)))
}

/// Framed icon buttons of the headers and rows.
fn icon_button() -> Css {
    css!(
        width: px(32),
        height: px(32),
        flex_shrink: 0.0,
        border_radius: px(6),
        display: Display::Flex,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        background_color: BACKGROUND_COLOR,
    )
    .border(line(LINE_COLOR))
}

fn select_style(border: Color) -> Css {
    css!(
        height: px(CONTROL_SIZE),
        padding: (px(0), px(12)),
        border_radius: px(8),
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        gap: px(8),
        background_color: BACKGROUND_COLOR,
    )
    .border(line(border))
}

fn control_button(background: Color, border: Color) -> Css {
    css!(
        width: px(CONTROL_SIZE),
        height: px(CONTROL_SIZE),
        flex_shrink: 0.0,
        border_radius: px(8),
        display: Display::Flex,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        background_color: background,
    )
    .border(line(border))
}

/// Screenshot, voice input and file buttons.
fn tool_button() -> Css {
    control_button(TOOL_COLOR, FRAME_COLOR)
}

/// Request type, mode and model buttons.
fn selector_button(tone: Tone) -> Css {
    let ((r, g, b), (fr, fg, fb)) = (tone.border, tone.fill);
    control_button(Color::rgba(fr, fg, fb, 0.2), Color::rgb(r, g, b))
}

fn attachment_style() -> Css {
    css!(
        height: px(ATTACHMENT_SIZE),
        border_radius: px(6),
        overflow: Overflow::Hidden,
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        gap: px(8),
        background_color: LINE_COLOR,
    )
}

/// Content of the login, purchase and camera views.
fn panel_body() -> Css {
    css!(
        flex_grow: 1.0,
        flex_shrink: 1.0,
        min_height: px(0),
        padding: px(12),
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        gap: px(8),
    )
}

fn chip_style(selected: bool) -> Css {
    let (background, border) = if selected {
        (Color::rgba(130, 24, 26, 0.2), PRIMARY_COLOR)
    } else {
        (BACKGROUND_COLOR, LINE_COLOR)
    };
    css!(
        padding: (px(6), px(10)),
        border_radius: px(8),
        display: Display::Flex,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        background_color: background,
    )
    .border(line(border))
}

fn action_button() -> Css {
    css!(
        height: px(36),
        flex_shrink: 0.0,
        border_radius: px(8),
        display: Display::Flex,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        background_color: PRIMARY_COLOR,
    )
}

fn list_row() -> Css {
    css!(
        min_height: px(40),
        padding: (px(4), px(10)),
        border_radius: px(8),
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        background_color: BACKGROUND_COLOR,
        margin_bottom: px(6),
    )
    .border(line(LINE_COLOR))
}

fn wrap_row() -> Css {
    css!(
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        gap: px(6),
        margin_bottom: px(8),
    )
}

fn input_style() -> Css {
    css!(
        padding: (px(8), px(10)),
        border_radius: px(8),
        font_size: px(14),
        color: TEXT_COLOR,
        background_color: BACKGROUND_COLOR,
    )
    .border(line(FRAME_COLOR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirement_edits_get_the_kiwame_command() {
        const KIWAME: &str = "/dev:kiwame:edit";
        assert_eq!(
            instruction_text("fix", RequestType::BugFix, KIWAME, ""),
            "fix"
        );
        assert_eq!(
            instruction_text("change copy", RequestType::RequirementsEdit, KIWAME, ""),
            "/dev:kiwame:edit\n\nchange copy"
        );
        assert_eq!(
            instruction_text(
                "/dev:kiwame:edit already",
                RequestType::RequirementsEdit,
                KIWAME,
                ""
            ),
            "/dev:kiwame:edit already"
        );
        assert_eq!(
            instruction_text("/other cmd", RequestType::RequirementsEdit, KIWAME, ""),
            "/dev:kiwame:edit\n\n/other cmd"
        );
    }

    #[test]
    fn requirement_edits_use_the_configured_command() {
        use crate::config::AiDebuggerConfig;
        use masamune_whisker_logger::Flavor;

        const HABAKI: &str = "/dev:habaki:edit";
        assert_eq!(
            AiDebuggerConfig::new(Flavor::Dev).edit_command,
            "/dev:kiwame:edit"
        );
        assert_eq!(
            AiDebuggerConfig::new(Flavor::Dev)
                .edit_command(HABAKI)
                .edit_command,
            HABAKI
        );
        assert_eq!(
            instruction_text("fix", RequestType::BugFix, HABAKI, ""),
            "fix"
        );
        assert_eq!(
            instruction_text("change copy", RequestType::RequirementsEdit, HABAKI, ""),
            "/dev:habaki:edit\n\nchange copy"
        );
        assert_eq!(
            instruction_text(
                "/dev:habaki:edit done",
                RequestType::RequirementsEdit,
                HABAKI,
                ""
            ),
            "/dev:habaki:edit done"
        );
        assert_eq!(
            instruction_text(
                "/dev:kiwame:edit x",
                RequestType::RequirementsEdit,
                HABAKI,
                ""
            ),
            "/dev:habaki:edit\n\n/dev:kiwame:edit x"
        );
    }

    #[test]
    fn workflow_improvements_get_the_improve_command() {
        use crate::config::AiDebuggerConfig;
        use masamune_whisker_logger::Flavor;

        let kiwame = AiDebuggerConfig::new(Flavor::Dev);
        assert_eq!(kiwame.improve_command_text(), "/dev:kiwame:improve");
        let habaki = AiDebuggerConfig::new(Flavor::Dev).edit_command("/dev:habaki:edit");
        assert_eq!(habaki.improve_command_text(), "/dev:habaki:improve");
        let custom = AiDebuggerConfig::new(Flavor::Dev).edit_command("/custom");
        assert_eq!(custom.improve_command_text(), "");
        let explicit = AiDebuggerConfig::new(Flavor::Dev)
            .edit_command("/dev:habaki:edit")
            .improve_command("/dev:habaki:refine");
        assert_eq!(explicit.improve_command_text(), "/dev:habaki:refine");

        const EDIT: &str = "/dev:habaki:edit";
        const IMPROVE: &str = "/dev:habaki:improve";
        let improve = |text| instruction_text(text, RequestType::WorkflowImprove, EDIT, IMPROVE);
        assert_eq!(improve("tighten"), "/dev:habaki:improve\n\ntighten");
        assert_eq!(
            improve("/dev:habaki:improve done"),
            "/dev:habaki:improve done"
        );
        assert_eq!(
            improve("/dev:habaki:edit x"),
            "/dev:habaki:improve\n\n/dev:habaki:edit x"
        );
        assert_eq!(
            instruction_text("tighten", RequestType::WorkflowImprove, EDIT, ""),
            "tighten"
        );
        assert_eq!(
            instruction_text("x", RequestType::RequirementsEdit, EDIT, IMPROVE),
            "/dev:habaki:edit\n\nx"
        );
    }

    #[test]
    fn screenshots_replace_the_oldest_and_keep_files() {
        let file = |n: usize| Attachment {
            id: 1000 + n as u64,
            path: format!("/f{n}"),
            file: Some(PickedFile {
                path: format!("/f{n}"),
                name: format!("f{n}"),
                mime: None,
                size: 1,
            }),
        };
        let mut attachments = vec![file(0)];
        for n in 0..3 {
            assert!(add_screenshot(&mut attachments, format!("/s{n}"), 2));
        }
        let paths: Vec<_> = attachments.iter().map(|a| a.path.as_str()).collect();
        assert_eq!(paths, ["/f0", "/s1", "/s2"]);

        let mut full: Vec<_> = (0..MAX_ATTACHMENTS).map(file).collect();
        assert!(!add_screenshot(&mut full, "/s".into(), 2));
        assert_eq!(full.len(), MAX_ATTACHMENTS);
    }

    const INSETS: (f32, f32, f32, f32) = (0.0, 47.0, 0.0, 34.0);
    const SCREEN: (f32, f32) = (360.0, 740.0);

    #[test]
    fn the_button_starts_at_the_top_right_and_stays_on_screen() {
        let place = |position| button_position(position, SCREEN, INSETS);
        assert_eq!(place(None), (304.0, 111.0));
        assert_eq!(place(Some((16.0, 80.0))), (16.0, 80.0));
        assert_eq!(place(Some((-5.0, 0.0))), (0.0, 47.0));
        assert_eq!(place(Some((999.0, 999.0))), (312.0, 658.0));
        // Unknown screen size.
        assert_eq!(button_position(None, (0.0, 0.0), INSETS), (8.0, 111.0));
    }

    #[test]
    fn the_panel_opens_next_to_the_button() {
        let rect = |button, keyboard, wanted| panel_rect(button, SCREEN, INSETS, keyboard, wanted);
        // Below the button, aligned with its right edge but inside the margins.
        let open = rect((304.0, 111.0), 0.0, 344.0);
        assert_eq!(
            open,
            Rect {
                left: 8.0,
                top: 167.0,
                width: 344.0,
                height: 344.0
            }
        );
        // Above a button in the lower half.
        let above = rect((304.0, 600.0), 0.0, 344.0);
        assert_eq!(above.top + above.height, 592.0);
        // Wide screens.
        let wide = panel_rect(
            (700.0, 64.0),
            (1024.0, 768.0),
            (0.0, 0.0, 0.0, 0.0),
            0.0,
            344.0,
        );
        assert_eq!((wide.left, wide.width), (364.0, PANEL_MAX_WIDTH));
    }

    #[test]
    fn the_panel_stays_between_the_safe_area_and_the_keyboard() {
        for x in [0.0, 150.0, 312.0] {
            for y in [47.0, 300.0, 369.0, 371.0, 658.0] {
                for keyboard in [0.0, 300.0, 400.0] {
                    for wanted in [344.0, 461.0] {
                        let rect = panel_rect((x, y), SCREEN, INSETS, keyboard, wanted);
                        assert!(rect.left >= 8.0 && rect.left + rect.width <= 352.0);
                        assert!(rect.top >= 55.0, "{rect:?}");
                        let end = 740.0 - keyboard.max(34.0) - 8.0;
                        assert!(rect.top + rect.height <= end + 0.01, "{rect:?}");
                        let full = (end - 55.0).min(wanted - PANEL_SHRINK);
                        assert!(rect.height >= full, "{rect:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_panel_grows_with_its_rows() {
        assert_eq!(panel_height(false, false), PANEL_HEIGHT);
        assert_eq!(
            panel_height(true, true),
            PANEL_HEIGHT + TOOLS_HEIGHT + ATTACHMENTS_HEIGHT
        );
        // The open AI list stays inside the panel.
        const { assert!(PROVIDER_LIST_TOP + PROVIDER_LIST_MAX_HEIGHT < PANEL_HEIGHT) };
    }

    #[test]
    fn request_types_cycle() {
        assert_eq!(RequestType::BugFix.next(), RequestType::RequirementsEdit);
        assert_eq!(
            RequestType::RequirementsEdit.next(),
            RequestType::WorkflowImprove
        );
        assert_eq!(RequestType::WorkflowImprove.next(), RequestType::BugFix);
    }

    #[test]
    fn account_identifiers() {
        let accounts = vec![
            AiDebugAccount::new("a@x.com", "p").alias("alice"),
            AiDebugAccount::new("b@x.com", "p"),
            AiDebugAccount::new("c@x.com", "p").alias("bad alias"),
            AiDebugAccount::new("d@x.com", "p").alias("dup"),
            AiDebugAccount::new("e@x.com", "p").alias("dup"),
        ];
        assert_eq!(
            account_identifier(&accounts, 0).as_deref(),
            Some("ai_debugger_auth_account_alice")
        );
        assert_eq!(
            account_identifier(&accounts, 1).as_deref(),
            Some("ai_debugger_auth_account_account_1")
        );
        assert_eq!(account_identifier(&accounts, 2), None);
        assert_eq!(account_identifier(&accounts, 3), None);
    }

    #[test]
    fn seconds_round_trip() {
        assert_eq!(seconds_text(Duration::from_secs(5)), "5");
        assert_eq!(seconds_text(Duration::from_millis(2500)), "2.5");
        assert_eq!(parse_seconds("2.5"), Some(Duration::from_millis(2500)));
        assert_eq!(parse_seconds("0"), None);
        assert_eq!(parse_seconds("86401"), None);
        assert_eq!(parse_seconds("x"), None);
    }

    #[test]
    fn auth_observation_values() {
        let snapshot = AiDebugAuthSnapshot {
            state: AiDebugAuthState::Unauthenticated,
            login_count: Some(0),
            ..Default::default()
        };
        let values = snapshot.observation("boot");
        assert_eq!(values[0], ("schema_version", "1".to_owned()));
        assert_eq!(values[2], ("identity", "none".to_owned()));
        assert_eq!(values[5], ("boot_id", "boot".to_owned()));
        assert_eq!(values[6], ("login_count", "0".to_owned()));
        let authenticated = AiDebugAuthSnapshot {
            state: AiDebugAuthState::Authenticated,
            identity: Some(String::new()),
            ..Default::default()
        };
        assert_eq!(
            authenticated.observation("b")[2],
            ("identity", "unsupported".to_owned())
        );
        assert!(boot_id().contains('-'));
        assert_eq!(base36(35), "z");
        assert_eq!(base36(36), "10");
    }
}
