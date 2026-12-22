//! App state and everything that happens when you click: open, edit, send, save, sync.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{
    prelude::*, App, Context, Entity, FocusHandle, Focusable, Pixels, Point, Subscription, Task,
    Window,
};
use ricochet_core::checks::{self, CheckResult};
use ricochet_core::runner::{self, RunItem};
use ricochet_core::snippets::{self, Lang};
use ricochet_core::sync::{self, Commit};
use ricochet_core::{
    curl, env, exec, history, import, KeyValue, Node, Request, Response, Workspace,
};

use crate::state::{default_workspaces_dir, AppState};
use crate::text_input::{Highlight, InputEvent, TextInput};
use crate::theme::{Theme, ThemeId};

pub struct Tab {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub saved: Request,
    pub draft: Request,
    pub response: Option<Result<Response, String>>,
    /// Results of the request's checks on the last response.
    pub checks: Vec<CheckResult>,
    /// Values saved from the last response (`# @set`), or why one couldn't be read.
    pub captured: Vec<(String, Result<String, String>)>,
    pub sending: bool,
    pub last_edit: Option<(String, String)>,
    /// A teammate changed the file while you had unsaved edits.
    pub changed_on_disk: bool,
}

impl Tab {
    pub fn dirty(&self) -> bool {
        self.path.is_none() && self.draft != Request::default() || self.draft != self.saved
    }
}

pub struct Row {
    pub key: Entity<TextInput>,
    pub value: Entity<TextInput>,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuKind {
    Method,
    Environment,
    Theme,
    Workspace,
    TreeItem(PathBuf, bool),
}

pub struct OpenMenu {
    pub kind: MenuKind,
    pub pos: Point<Pixels>,
}

pub enum Dialog {
    ImportCurl {
        input: Entity<TextInput>,
        error: Option<String>,
    },
    OpenFolder {
        input: Entity<TextInput>,
        error: Option<String>,
    },
    NewWorkspace {
        name: Entity<TextInput>,
        path: Entity<TextInput>,
        error: Option<String>,
    },
    JoinTeam {
        url: Entity<TextInput>,
        parent: Entity<TextInput>,
        error: Option<String>,
        busy: bool,
    },
    NewFolder {
        parent: PathBuf,
        input: Entity<TextInput>,
    },
    ConfirmDelete {
        path: PathBuf,
        name: String,
    },
    Environment {
        env: String,
        shared: Entity<TextInput>,
        local: Entity<TextInput>,
    },
    Import {
        input: Entity<TextInput>,
        error: Option<String>,
    },
    Runner(RunnerView),
    Shortcuts,
}

/// The folder runner's live results.
pub struct RunnerView {
    pub title: String,
    pub folder: Option<PathBuf>,
    pub total: usize,
    pub items: Vec<RunItem>,
    pub running: bool,
    pub run_id: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SideTab {
    Requests,
    Team,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReqTab {
    Params,
    Headers,
    Body,
    Checks,
    Docs,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RespTab {
    Body,
    Headers,
    Checks,
    Code,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

pub struct Toast {
    pub id: usize,
    pub text: String,
    pub kind: ToastKind,
}

#[derive(Default)]
pub struct SyncView {
    pub status: sync::Status,
    pub incoming: Vec<Commit>,
    pub recent: Vec<Commit>,
    pub last_checked: Option<Instant>,
    pub busy: bool,
    pub error: Option<String>,
    pub remote: Option<String>,
    pub web: Option<String>,
    /// Commits pulled in during this session, newest first, for the "Live" feed.
    pub arrived: Vec<Commit>,
}

pub struct Ricochet {
    pub state: AppState,
    pub workspace: Option<Workspace>,
    pub tree: Vec<Node>,
    pub expanded: HashSet<PathBuf>,
    pub envs: Vec<String>,
    pub env: Option<String>,
    pub tabs: Vec<Tab>,
    pub active: Option<usize>,
    next_tab_id: u64,

    pub name_input: Entity<TextInput>,
    pub url_input: Entity<TextInput>,
    pub body_input: Entity<TextInput>,
    pub docs_input: Entity<TextInput>,
    pub response_view: Entity<TextInput>,
    pub checks_input: Entity<TextInput>,
    pub code_view: Entity<TextInput>,
    pub code_lang: Lang,
    next_run_id: u64,
    pub filter_input: Entity<TextInput>,
    pub commit_input: Entity<TextInput>,
    pub remote_input: Entity<TextInput>,
    pub headers: Vec<Row>,
    pub params: Vec<Row>,

    pub side_tab: SideTab,
    pub req_tab: ReqTab,
    pub resp_tab: RespTab,
    pub menu: Option<OpenMenu>,
    pub dialog: Option<Dialog>,
    pub sync: SyncView,
    pub toasts: Vec<Toast>,
    next_toast: usize,
    pub history: Vec<history::Entry>,
    pub focus: FocusHandle,

    subs: Vec<Subscription>,
    row_subs: Vec<Subscription>,
    dialog_subs: Vec<Subscription>,
    sync_loop: Option<Task<()>>,
}

fn input(cx: &mut App, f: impl FnOnce(TextInput) -> TextInput) -> Entity<TextInput> {
    cx.new(|cx| f(TextInput::new(cx)))
}

impl Ricochet {
    pub fn new(open: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = AppState::load();
        let theme = ThemeId::from_key(&state.theme).unwrap_or(ThemeId::Ember);
        cx.set_global(Theme::get(theme));

        let name_input = input(cx, |t| t.placeholder("Request name"));
        let url_input = input(cx, |t| {
            t.placeholder("Enter a URL, or paste a curl command")
                .highlight(Highlight::Vars)
                .mono()
        });
        let body_input = input(cx, |t| {
            t.placeholder("Request body (JSON, text, form data…)")
                .multiline(12)
                .mono()
                .highlight(Highlight::Json)
        });
        let docs_input = input(cx, |t| {
            t.placeholder("Notes for your team: what this request is for, what it needs…")
                .multiline(6)
        });
        let response_view = input(cx, |t| {
            t.multiline(1).mono().read_only().highlight(Highlight::Json)
        });
        let code_view = input(cx, |t| t.multiline(1).mono().read_only());
        let checks_input = input(cx, |t| {
            t.placeholder(
                "status == 200\n$.id exists\nheader content-type contains json\nset token = $.access_token",
            )
            .multiline(4)
            .mono()
            .highlight(Highlight::Vars)
        });
        let filter_input = input(cx, |t| t.placeholder("Filter requests"));
        let commit_input = input(cx, |t| t.placeholder("What changed? (optional)"));
        let remote_input = input(cx, |t| {
            t.placeholder("git@github.com:team/api-requests.git").mono()
        });

        let mut this = Self {
            state,
            workspace: None,
            tree: Vec::new(),
            expanded: HashSet::new(),
            envs: Vec::new(),
            env: None,
            tabs: Vec::new(),
            active: None,
            next_tab_id: 1,
            name_input,
            url_input,
            body_input,
            docs_input,
            response_view,
            checks_input,
            code_view,
            code_lang: Lang::Curl,
            next_run_id: 1,
            filter_input,
            commit_input,
            remote_input,
            headers: Vec::new(),
            params: Vec::new(),
            side_tab: SideTab::Requests,
            req_tab: ReqTab::Params,
            resp_tab: RespTab::Body,
            menu: None,
            dialog: None,
            sync: SyncView::default(),
            toasts: Vec::new(),
            next_toast: 0,
            history: Vec::new(),
            focus: cx.focus_handle(),
            subs: Vec::new(),
            row_subs: Vec::new(),
            dialog_subs: Vec::new(),
            sync_loop: None,
        };

        this.subs.push(
            cx.subscribe(&this.name_input.clone(), |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Changed) {
                    let v = this.name_input.read(cx).text().to_string();
                    this.with_draft(cx, |d| d.name = v);
                }
            }),
        );
        this.subs.push(cx.subscribe(
            &this.url_input.clone(),
            |this, _, e: &InputEvent, cx| match e {
                InputEvent::Changed => {
                    let text = this.url_input.read(cx).text().to_string();
                    this.with_draft(cx, |d| d.url = text);
                    this.rebuild_params(cx);
                }
                // Pasting a whole curl command into the URL bar imports it.
                InputEvent::Pasted(p) if p.trim_start().starts_with("curl ") => {
                    let text = this.url_input.read(cx).text().to_string();
                    if text.trim_start().starts_with("curl ") {
                        this.import_curl_text(&text, cx);
                    }
                }
                InputEvent::Submit => this.send(cx),
                _ => {}
            },
        ));
        this.subs.push(
            cx.subscribe(&this.body_input.clone(), |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Changed) {
                    let v = this.body_input.read(cx).text().to_string();
                    this.with_draft(cx, |d| d.body = v);
                }
            }),
        );
        this.subs.push(
            cx.subscribe(&this.docs_input.clone(), |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Changed) {
                    let v = this.docs_input.read(cx).text().to_string();
                    this.with_draft(cx, |d| d.description = v);
                }
            }),
        );
        this.subs.push(
            cx.subscribe(&this.checks_input.clone(), |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Changed) {
                    let v = this.checks_input.read(cx).text().to_string();
                    this.with_draft(cx, |d| d.set_checks_text(&v));
                }
            }),
        );
        this.subs.push(
            cx.subscribe(&this.filter_input.clone(), |_, _, _: &InputEvent, cx| {
                cx.notify()
            }),
        );
        this.subs.push(
            cx.subscribe(&this.commit_input.clone(), |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Submit) {
                    this.share_changes(cx);
                }
            }),
        );
        this.subs.push(
            cx.subscribe(&this.remote_input.clone(), |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Submit) {
                    this.connect_remote(cx);
                }
            }),
        );

        let start = open
            .or_else(|| this.state.last_workspace.clone())
            .filter(|p| p.is_dir());
        if let Some(path) = start {
            this.open_workspace(&path, cx);
        }
        window.focus(&this.focus);
        this
    }

    // ----- workspace -----

    pub fn open_workspace(&mut self, path: &Path, cx: &mut Context<Self>) {
        match Workspace::open(path) {
            Ok(ws) => {
                let root = ws.root.clone();
                self.tabs.clear();
                self.active = None;
                self.expanded.clear();
                self.envs = env::list_environments(&root);
                let remembered = self
                    .state
                    .environments
                    .get(&root.to_string_lossy().to_string())
                    .cloned();
                self.env = remembered
                    .filter(|e| self.envs.contains(e))
                    .or_else(|| {
                        ws.config
                            .default_environment
                            .clone()
                            .filter(|e| self.envs.contains(e))
                    })
                    .or_else(|| self.envs.first().cloned());
                self.history = history::load(&ws.local_dir(), 200);
                self.workspace = Some(ws);
                self.state.remember_workspace(&root);
                self.state.save();
                self.reload_tree(cx);
                // Expand top-level folders and open the first request.
                for n in &self.tree {
                    if let Node::Folder { path, .. } = n {
                        self.expanded.insert(path.clone());
                    }
                }
                if let Some(first) = self
                    .workspace
                    .as_ref()
                    .and_then(|w| w.request_paths().into_iter().next())
                {
                    self.open_request(&first, cx);
                }
                self.refresh_sync(false, cx);
                self.start_sync_loop(cx);
            }
            Err(e) => self.toast(format!("{e}"), ToastKind::Error, cx),
        }
        cx.notify();
    }

    pub fn reload_tree(&mut self, cx: &mut Context<Self>) {
        self.tree = self
            .workspace
            .as_ref()
            .map(|w| w.tree())
            .unwrap_or_default();
        if let Some(ws) = &self.workspace {
            self.envs = env::list_environments(&ws.root);
        }
        cx.notify();
    }

    pub fn create_sample_workspace(&mut self, cx: &mut Context<Self>) {
        let mut dir = default_workspaces_dir().join("sample-api");
        let mut n = 2;
        while dir.exists() {
            dir = default_workspaces_dir().join(format!("sample-api-{n}"));
            n += 1;
        }
        match Workspace::create(&dir, "Sample API", true) {
            Ok(ws) => {
                let _ = sync::init(&ws.root);
                self.open_workspace(&ws.root.clone(), cx);
                self.toast(
                    "Sample workspace ready. Press Send to try a request.",
                    ToastKind::Success,
                    cx,
                );
            }
            Err(e) => self.toast(
                format!("Couldn't create the sample: {e}"),
                ToastKind::Error,
                cx,
            ),
        }
    }

    pub fn root(&self) -> Option<PathBuf> {
        self.workspace.as_ref().map(|w| w.root.clone())
    }

    // ----- tabs -----

    pub fn active_tab(&self) -> Option<&Tab> {
        self.active.and_then(|i| self.tabs.get(i))
    }

    fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        self.active.and_then(|i| self.tabs.get_mut(i))
    }

    fn with_draft(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Request)) {
        if let Some(t) = self.active_tab_mut() {
            f(&mut t.draft);
            cx.notify();
        }
    }

    pub fn open_request(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Some(i) = self
            .tabs
            .iter()
            .position(|t| t.path.as_deref() == Some(path))
        {
            self.activate(i, cx);
            return;
        }
        let Some(ws) = &self.workspace else { return };
        match ws.load(path) {
            Ok(req) => {
                let last_edit = sync::last_edit(&ws.root, path);
                let tab = Tab {
                    id: self.next_tab_id,
                    path: Some(path.to_path_buf()),
                    saved: req.clone(),
                    draft: req,
                    response: None,
                    checks: Vec::new(),
                    captured: Vec::new(),
                    sending: false,
                    last_edit,
                    changed_on_disk: false,
                };
                self.next_tab_id += 1;
                // Replace an untouched tab instead of piling up.
                let insert_at = self
                    .active
                    .map(|i| i + 1)
                    .unwrap_or(self.tabs.len())
                    .min(self.tabs.len());
                self.tabs.insert(insert_at, tab);
                self.activate(insert_at, cx);
            }
            Err(e) => self.toast(format!("{e}"), ToastKind::Error, cx),
        }
    }

    pub fn new_request(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        let req = Request::new(
            "New request",
            "GET",
            if self.envs.is_empty() {
                ""
            } else {
                "{{baseUrl}}/"
            },
        );
        if let (Some(ws), Some(folder)) = (&self.workspace, folder.clone()) {
            match ws.create_request(&folder, &req) {
                Ok(p) => {
                    self.expanded.insert(folder);
                    self.reload_tree(cx);
                    self.open_request(&p, cx);
                    self.req_tab = ReqTab::Params;
                    return;
                }
                Err(e) => {
                    self.toast(format!("{e}"), ToastKind::Error, cx);
                    return;
                }
            }
        }
        let tab = Tab {
            id: self.next_tab_id,
            path: None,
            saved: req.clone(),
            draft: req,
            response: None,
            checks: Vec::new(),
            captured: Vec::new(),
            sending: false,
            last_edit: None,
            changed_on_disk: false,
        };
        self.next_tab_id += 1;
        self.tabs.push(tab);
        let i = self.tabs.len() - 1;
        self.activate(i, cx);
    }

    pub fn activate(&mut self, i: usize, cx: &mut Context<Self>) {
        if i >= self.tabs.len() {
            return;
        }
        let switched = self.active_tab().map(|t| t.id) != Some(self.tabs[i].id);
        self.active = Some(i);
        let draft = self.tabs[i].draft.clone();
        self.name_input
            .update(cx, |t, cx| t.set_text(draft.name.clone(), cx));
        self.url_input
            .update(cx, |t, cx| t.set_text(draft.url.clone(), cx));
        self.body_input
            .update(cx, |t, cx| t.set_text(draft.body.clone(), cx));
        self.docs_input
            .update(cx, |t, cx| t.set_text(draft.description.clone(), cx));
        self.checks_input
            .update(cx, |t, cx| t.set_text(draft.checks_text(), cx));
        self.rebuild_header_rows(&draft.headers, cx);
        self.rebuild_params(cx);
        self.show_response(cx);
        if switched
            && !matches!(draft.method.as_str(), "GET" | "HEAD" | "DELETE" | "OPTIONS")
            && self.req_tab == ReqTab::Params
            && !draft.body.is_empty()
        {
            self.req_tab = ReqTab::Body;
        }
        cx.notify();
    }

    pub fn close_tab(&mut self, i: usize, cx: &mut Context<Self>) {
        if i >= self.tabs.len() {
            return;
        }
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            self.active = None;
        } else {
            let next = match self.active {
                Some(a) if a > i => a - 1,
                Some(a) if a == i => i.min(self.tabs.len() - 1),
                Some(a) => a,
                None => 0,
            };
            self.activate(next, cx);
        }
        cx.notify();
    }

    pub fn set_method(&mut self, m: &str, cx: &mut Context<Self>) {
        let m = m.to_string();
        self.with_draft(cx, |d| d.method = m);
        self.menu = None;
    }

    // ----- header and param rows -----

    fn make_row(&mut self, kv: &KeyValue, cx: &mut Context<Self>, is_param: bool) -> Row {
        let key = input(cx, |t| {
            t.placeholder(if is_param { "Parameter" } else { "Header" })
                .with_text(kv.key.clone())
                .highlight(Highlight::Vars)
        });
        let value = input(cx, |t| {
            t.placeholder("Value")
                .with_text(kv.value.clone())
                .highlight(Highlight::Vars)
        });
        for e in [&key, &value] {
            let sub = cx.subscribe(e, move |this, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Changed) {
                    if is_param {
                        this.params_changed(cx);
                    } else {
                        this.headers_changed(cx);
                    }
                }
            });
            self.row_subs.push(sub);
        }
        Row {
            key,
            value,
            enabled: kv.enabled,
        }
    }

    fn rebuild_header_rows(&mut self, headers: &[KeyValue], cx: &mut Context<Self>) {
        self.row_subs.clear();
        let mut rows = Vec::new();
        for h in headers {
            rows.push(self.make_row(h, cx, false));
        }
        rows.push(self.make_row(&KeyValue::new("", ""), cx, false));
        self.headers = rows;
        // Params rows lost their subscriptions too; rebuild them.
        let params: Vec<KeyValue> = self
            .active_tab()
            .map(|t| t.draft.query_params())
            .unwrap_or_default();
        self.params = self.rows_for_params(&params, cx);
    }

    fn rows_for_params(&mut self, params: &[KeyValue], cx: &mut Context<Self>) -> Vec<Row> {
        let mut rows = Vec::new();
        for p in params {
            rows.push(self.make_row(p, cx, true));
        }
        rows.push(self.make_row(&KeyValue::new("", ""), cx, true));
        rows
    }

    /// The URL changed: show its query string as rows.
    fn rebuild_params(&mut self, cx: &mut Context<Self>) {
        let params: Vec<KeyValue> = self
            .active_tab()
            .map(|t| t.draft.query_params())
            .unwrap_or_default();
        let current: Vec<KeyValue> = self
            .row_values(&self.params, cx)
            .into_iter()
            .filter(|r| !r.key.is_empty())
            .collect();
        if current == params {
            return;
        }
        // Disabled params live only in the rows; keep them.
        self.params = self.rows_for_params(&params, cx);
    }

    fn row_values(&self, rows: &[Row], cx: &App) -> Vec<KeyValue> {
        rows.iter()
            .map(|r| KeyValue {
                key: r.key.read(cx).text().to_string(),
                value: r.value.read(cx).text().to_string(),
                enabled: r.enabled,
            })
            .collect()
    }

    fn headers_changed(&mut self, cx: &mut Context<Self>) {
        let rows = self.row_values(&self.headers, cx);
        if rows
            .last()
            .map(|r| !r.key.is_empty() || !r.value.is_empty())
            .unwrap_or(true)
        {
            let row = self.make_row(&KeyValue::new("", ""), cx, false);
            self.headers.push(row);
        }
        let headers: Vec<KeyValue> = rows
            .into_iter()
            .filter(|r| !r.key.trim().is_empty())
            .collect();
        self.with_draft(cx, |d| d.headers = headers);
    }

    fn params_changed(&mut self, cx: &mut Context<Self>) {
        let rows = self.row_values(&self.params, cx);
        if rows
            .last()
            .map(|r| !r.key.is_empty() || !r.value.is_empty())
            .unwrap_or(true)
        {
            let row = self.make_row(&KeyValue::new("", ""), cx, true);
            self.params.push(row);
        }
        let mut url = String::new();
        self.with_draft(cx, |d| {
            d.set_query_params(&rows);
            url = d.url.clone();
        });
        self.url_input.update(cx, |t, cx| t.set_text(url, cx));
    }

    pub fn toggle_row(&mut self, is_param: bool, ix: usize, cx: &mut Context<Self>) {
        let rows = if is_param {
            &mut self.params
        } else {
            &mut self.headers
        };
        if let Some(r) = rows.get_mut(ix) {
            r.enabled = !r.enabled;
        }
        if is_param {
            self.params_changed(cx)
        } else {
            self.headers_changed(cx)
        }
    }

    pub fn remove_row(&mut self, is_param: bool, ix: usize, cx: &mut Context<Self>) {
        let rows = if is_param {
            &mut self.params
        } else {
            &mut self.headers
        };
        if ix + 1 < rows.len() {
            rows.remove(ix);
        }
        if is_param {
            self.params_changed(cx)
        } else {
            self.headers_changed(cx)
        }
    }

    pub fn add_header(&mut self, key: &str, value: &str, cx: &mut Context<Self>) {
        let mut headers = self
            .active_tab()
            .map(|t| t.draft.headers.clone())
            .unwrap_or_default();
        if let Some(h) = headers.iter_mut().find(|h| h.key.eq_ignore_ascii_case(key)) {
            h.value = value.into();
        } else {
            headers.push(KeyValue::new(key, value));
        }
        self.with_draft(cx, |d| d.headers = headers.clone());
        self.rebuild_header_rows(&headers, cx);
    }

    pub fn format_body(&mut self, cx: &mut Context<Self>) {
        let body = self.body_input.read(cx).text().to_string();
        match serde_json::from_str::<serde_json::Value>(&body) {
            Ok(v) => {
                let pretty = serde_json::to_string_pretty(&v).unwrap_or(body);
                self.body_input
                    .update(cx, |t, cx| t.set_text(pretty.clone(), cx));
                self.with_draft(cx, |d| d.body = pretty);
            }
            Err(_) => self.toast(
                "The body isn't valid JSON (variables like {{id}} need quotes to format)",
                ToastKind::Error,
                cx,
            ),
        }
    }

    // ----- save -----

    pub fn save_active(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.active else { return };
        let Some(ws) = self.workspace.clone() else {
            self.toast("Open a workspace to save requests", ToastKind::Error, cx);
            return;
        };
        let tab = &self.tabs[i];
        let draft = tab.draft.clone();
        let result = match &tab.path {
            Some(p) => {
                let p = if draft.name != tab.saved.name {
                    ws.rename_file_for(p, &draft.name)
                } else {
                    Ok(p.clone())
                };
                p.and_then(|p| ws.save(&p, &draft).map(|_| p))
            }
            None => ws.create_request(Path::new(""), &draft),
        };
        match result {
            Ok(p) => {
                let tab = &mut self.tabs[i];
                tab.path = Some(p);
                tab.saved = draft.clone();
                tab.changed_on_disk = false;
                self.reload_tree(cx);
                if ws.config.sync.auto_push && self.sync.status.has_remote {
                    self.run_sync(format!("Update {}", draft.name), cx);
                } else {
                    self.refresh_sync(false, cx);
                }
            }
            Err(e) => self.toast(format!("Couldn't save: {e}"), ToastKind::Error, cx),
        }
        cx.notify();
    }

    pub fn duplicate(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(ws) = &self.workspace else { return };
        match ws.duplicate(path) {
            Ok(p) => {
                self.reload_tree(cx);
                self.open_request(&p, cx);
            }
            Err(e) => self.toast(format!("{e}"), ToastKind::Error, cx),
        }
    }

    pub fn delete_path(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(ws) = &self.workspace else { return };
        match ws.delete(path) {
            Ok(()) => {
                while let Some(i) = self.tabs.iter().position(|t| {
                    t.path
                        .as_deref()
                        .map(|p| p.starts_with(path))
                        .unwrap_or(false)
                }) {
                    self.close_tab(i, cx);
                }
                self.reload_tree(cx);
                self.refresh_sync(false, cx);
            }
            Err(e) => self.toast(format!("{e}"), ToastKind::Error, cx),
        }
    }

    // ----- send -----

    pub fn send(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else { return };
        if tab.sending {
            return;
        }
        let tab_id = tab.id;
        let req = tab.draft.clone();
        let file = tab.path.as_ref().and_then(|p| {
            self.workspace
                .as_ref()
                .map(|w| w.relative(p).to_string_lossy().to_string())
        });
        let vars = self.current_vars();
        let local = self.workspace.as_ref().map(|w| w.local_dir());
        let env_name = self.env.clone();
        if let Some(t) = self.active_tab_mut() {
            t.sending = true;
        }
        cx.notify();
        let bg = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let req2 = req.clone();
            let local2 = local.clone();
            let (result, checked, saved) = bg
                .spawn(async move {
                    let result = exec::send(&req2, &vars, &exec::SendOptions::default());
                    let (mut checked, mut saved) = (Vec::new(), Vec::new());
                    if let Ok(resp) = &result {
                        let (resolved, _) = env::resolve(&req2, &vars);
                        checked = checks::evaluate_all(&resolved.expects, resp);
                        saved = checks::captures(&req2.sets, resp);
                        let ok: Vec<(String, String)> = saved
                            .iter()
                            .filter_map(|(k, v): &(String, Result<String, String>)| {
                                v.as_ref().ok().map(|v| (k.clone(), v.clone()))
                            })
                            .collect();
                        if let Some(dir) = &local2 {
                            let _ = checks::store_saved(dir, env_name.as_deref(), &ok);
                        }
                    }
                    (result, checked, saved)
                })
                .await;
            let entry = history::Entry {
                at: chrono_now(),
                method: req.method.clone(),
                url: req.url.clone(),
                status: result.as_ref().ok().map(|r| r.status),
                elapsed_ms: result.as_ref().ok().map(|r| r.elapsed_ms),
                error: result.as_ref().err().map(|e| e.to_string()),
                file,
            };
            if let Some(dir) = &local {
                let _ = history::append(dir, &entry);
            }
            this.update(cx, |this, cx| {
                this.history.push(entry);
                if let Some(t) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                    t.sending = false;
                    t.response = Some(result.map_err(|e| e.to_string()));
                    t.checks = checked;
                    t.captured = saved;
                }
                if this.active_tab().map(|t| t.id) == Some(tab_id) {
                    this.show_response(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn show_response(&mut self, cx: &mut Context<Self>) {
        let lang = self.code_lang;
        let (body, code_text) = match self.active_tab() {
            Some(t) => {
                let body = match &t.response {
                    Some(Ok(r)) => r.pretty_body(),
                    _ => String::new(),
                };
                let vars = self.current_vars();
                let (resolved, _) = env::resolve(&t.draft, &vars);
                (body, snippets::generate(&resolved, lang))
            }
            None => (String::new(), String::new()),
        };
        self.response_view.update(cx, |v, cx| v.set_text(body, cx));
        self.code_view.update(cx, |v, cx| v.set_text(code_text, cx));
    }

    /// Add a line to the active request's checks (from the examples under the editor).
    pub fn add_check_line(&mut self, line: &str, cx: &mut Context<Self>) {
        let mut text = self.checks_input.read(cx).text().to_string();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(line);
        self.checks_input
            .update(cx, |t, cx| t.set_text(text.clone(), cx));
        self.with_draft(cx, |d| d.set_checks_text(&text));
    }

    pub fn set_code_lang(&mut self, lang: Lang, cx: &mut Context<Self>) {
        self.code_lang = lang;
        self.show_response(cx);
        cx.notify();
    }

    /// Values saved from responses for the current environment.
    pub fn saved_values(&self) -> Vec<(String, String)> {
        let Some(ws) = &self.workspace else {
            return Vec::new();
        };
        let mut v: Vec<(String, String)> = checks::load_saved(&ws.local_dir(), self.env.as_deref())
            .into_iter()
            .collect();
        v.sort();
        v
    }

    pub fn clear_saved_values(&mut self, cx: &mut Context<Self>) {
        let Some(ws) = &self.workspace else { return };
        match checks::clear_saved(&ws.local_dir(), self.env.as_deref()) {
            Ok(()) => self.toast("Cleared saved values", ToastKind::Success, cx),
            Err(e) => self.toast(format!("Couldn't clear them: {e}"), ToastKind::Error, cx),
        }
        self.show_response(cx);
        cx.notify();
    }

    // ----- runner -----

    /// Send every request in `folder` (the whole workspace if `None`) in order.
    pub fn run_folder(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.clone() else {
            return;
        };
        let paths = runner::requests_in(&ws, folder.as_deref());
        if paths.is_empty() {
            self.toast("There are no requests to run there", ToastKind::Info, cx);
            return;
        }
        let title = match &folder {
            Some(f) => f
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "Folder".into()),
            None => ws.config.name.clone(),
        };
        let run_id = self.next_run_id;
        self.next_run_id += 1;
        self.menu = None;
        self.dialog_subs.clear();
        self.dialog = Some(Dialog::Runner(RunnerView {
            title,
            folder: folder.clone(),
            total: paths.len(),
            items: Vec::new(),
            running: true,
            run_id,
        }));
        cx.notify();
        let env_name = self.env.clone();
        let bg = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            for p in paths {
                let ws2 = ws.clone();
                let env2 = env_name.clone();
                let (item, url) = bg
                    .spawn(async move {
                        let url = ws2.load(&p).map(|r| r.url).unwrap_or_default();
                        let item = runner::run_one(
                            &ws2,
                            &p,
                            env2.as_deref(),
                            &exec::SendOptions::default(),
                        );
                        (item, url)
                    })
                    .await;
                let entry = history::Entry {
                    at: chrono_now(),
                    method: item.method.clone(),
                    url,
                    status: item.response.as_ref().map(|r| r.status),
                    elapsed_ms: item.response.as_ref().map(|r| r.elapsed_ms),
                    error: item.error.clone(),
                    file: Some(ws.relative(&item.path).to_string_lossy().to_string()),
                };
                let keep_going = this
                    .update(cx, |this, cx| {
                        let Some(Dialog::Runner(v)) = &mut this.dialog else {
                            return false;
                        };
                        if v.run_id != run_id {
                            return false;
                        }
                        v.items.push(item);
                        let _ = history::append(&ws.local_dir(), &entry);
                        this.history.push(entry);
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    return;
                }
            }
            this.update(cx, |this, cx| {
                if let Some(Dialog::Runner(v)) = &mut this.dialog {
                    if v.run_id == run_id {
                        v.running = false;
                    }
                }
                this.show_response(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn rerun(&mut self, cx: &mut Context<Self>) {
        if let Some(Dialog::Runner(v)) = &self.dialog {
            if !v.running {
                let folder = v.folder.clone();
                self.run_folder(folder, cx);
            }
        }
    }

    /// Open a request from the runner with its result in the response pane.
    pub fn open_run_item(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(Dialog::Runner(v)) = &self.dialog else {
            return;
        };
        let Some(item) = v.items.get(ix).cloned() else {
            return;
        };
        self.dialog = None;
        self.open_request(&item.path, cx);
        if let Some(t) = self.active_tab_mut() {
            t.response = Some(match (item.response, item.error) {
                (Some(r), _) => Ok(r),
                (None, e) => Err(e.unwrap_or_default()),
            });
            t.checks = item.checks;
            t.captured = item.saved;
        }
        self.resp_tab = if self
            .active_tab()
            .map(|t| t.checks.iter().any(|c| !c.passed))
            .unwrap_or(false)
        {
            RespTab::Checks
        } else {
            RespTab::Body
        };
        self.show_response(cx);
        cx.notify();
    }

    // ----- import -----

    pub fn show_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.is_none() {
            self.toast("Open a workspace first", ToastKind::Error, cx);
            return;
        }
        let i = input(cx, |t| {
            t.mono()
                .placeholder("/path/to/collection.json or openapi.yaml")
        });
        self.open_dialog(
            Dialog::Import {
                input: i,
                error: None,
            },
            window,
            cx,
        );
    }

    pub fn browse_import_file(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(p) = paths.into_iter().next() {
                    this.update(cx, |this, cx| {
                        if let Some(Dialog::Import { input, .. }) = &this.dialog {
                            let text = p.to_string_lossy().to_string();
                            input.update(cx, |t, cx| t.set_text(text, cx));
                        }
                        this.confirm_dialog(cx);
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    fn import_file(&mut self, path: &Path, cx: &mut Context<Self>) -> Result<(), String> {
        let Some(ws) = self.workspace.clone() else {
            return Err("Open a workspace first".into());
        };
        let imported = import::parse_file(path).map_err(|e| format!("{e:#}"))?;
        let applied = import::apply(&ws, &imported, None).map_err(|e| format!("{e:#}"))?;
        self.reload_tree(cx);
        if !applied.folder.as_os_str().is_empty() {
            let mut p = ws.root.join(&applied.folder);
            self.expanded.insert(p.clone());
            // Open the sub-folders too, so the new requests are in view.
            for f in &applied.files {
                p = f.parent().map(Path::to_path_buf).unwrap_or_default();
                while p.starts_with(&ws.root) && p != ws.root {
                    self.expanded.insert(p.clone());
                    if !p.pop() {
                        break;
                    }
                }
            }
        }
        if let Some(first) = applied.files.first() {
            self.open_request(first, cx);
            self.req_tab = ReqTab::Params;
        }
        let n = applied.files.len();
        let mut msg = format!(
            "Imported {n} request{} ({})",
            if n == 1 { "" } else { "s" },
            imported.kind
        );
        if !applied.environments.is_empty() {
            let names: Vec<String> = applied
                .environments
                .iter()
                .map(|e| {
                    if e == "global" {
                        "all environments".to_string()
                    } else {
                        e.clone()
                    }
                })
                .collect();
            msg.push_str(&format!(" and added variables to {}", names.join(", ")));
        }
        self.toast(msg, ToastKind::Success, cx);
        self.refresh_sync(false, cx);
        Ok(())
    }

    pub fn refresh_curl(&mut self, cx: &mut Context<Self>) {
        self.show_response(cx);
    }

    pub fn copy_text(&mut self, text: String, what: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.toast(format!("{what} copied"), ToastKind::Success, cx);
    }

    // ----- curl import -----

    pub fn import_curl_text(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        match curl::from_curl(text) {
            Ok(mut req) => {
                if let Some(t) = self.active_tab() {
                    if t.path.is_some() && t.draft.name != "New request" {
                        req.name = t.draft.name.clone();
                    }
                }
                if self.active.is_none() {
                    self.new_request(None, cx);
                }
                self.with_draft(cx, |d| *d = req.clone());
                if let Some(i) = self.active {
                    self.activate(i, cx);
                }
                self.req_tab = if req.body.is_empty() {
                    ReqTab::Headers
                } else {
                    ReqTab::Body
                };
                self.toast("Imported from curl", ToastKind::Success, cx);
                true
            }
            Err(e) => {
                self.toast(format!("{e}"), ToastKind::Error, cx);
                false
            }
        }
    }

    // ----- environment -----

    pub fn set_env(&mut self, env: Option<String>, cx: &mut Context<Self>) {
        self.env = env.clone();
        if let Some(root) = self.root() {
            let key = root.to_string_lossy().to_string();
            match env {
                Some(e) => {
                    self.state.environments.insert(key, e);
                }
                None => {
                    self.state.environments.remove(&key);
                }
            }
            self.state.save();
        }
        self.menu = None;
        self.show_response(cx);
        cx.notify();
    }

    /// Variables for the active request: its file's `@name = value` lines, then the environment.
    pub fn current_vars(&self) -> env::Vars {
        let path = self.active_tab().and_then(|t| t.path.clone());
        self.workspace
            .as_ref()
            .map(|w| w.variables_for(path.as_deref(), self.env.as_deref()))
            .unwrap_or_default()
    }

    /// Variables used in the active request that have no value.
    pub fn missing_vars(&self) -> Vec<String> {
        let Some(t) = self.active_tab() else {
            return Vec::new();
        };
        env::resolve(&t.draft, &self.current_vars()).1
    }

    pub fn edit_environment(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        let name = name
            .or_else(|| self.env.clone())
            .unwrap_or_else(|| "dev".into());
        let dir = root.join("environments");
        let shared = std::fs::read_to_string(dir.join(format!("{name}.env"))).unwrap_or_default();
        let local =
            std::fs::read_to_string(dir.join(format!("{name}.local.env"))).unwrap_or_default();
        let shared = input(cx, |t| {
            t.multiline(6)
                .mono()
                .with_text(shared)
                .placeholder("baseUrl=https://api.example.com")
        });
        let local = input(cx, |t| {
            t.multiline(4)
                .mono()
                .with_text(local)
                .placeholder("token=your-secret-token")
        });
        self.menu = None;
        self.dialog = Some(Dialog::Environment {
            env: name,
            shared,
            local,
        });
        cx.notify();
    }

    pub fn save_environment(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        if let Some(Dialog::Environment {
            env: name,
            shared,
            local,
        }) = &self.dialog
        {
            let dir = root.join("environments");
            let _ = std::fs::create_dir_all(&dir);
            let s = shared.read(cx).text().to_string();
            let l = local.read(cx).text().to_string();
            let r1 = std::fs::write(dir.join(format!("{name}.env")), ensure_newline(&s));
            let r2 = if l.trim().is_empty() {
                let _ = std::fs::remove_file(dir.join(format!("{name}.local.env")));
                Ok(())
            } else {
                std::fs::write(dir.join(format!("{name}.local.env")), ensure_newline(&l))
            };
            let name = name.clone();
            if let Err(e) = r1.and(r2) {
                self.toast(format!("Couldn't save: {e}"), ToastKind::Error, cx);
                return;
            }
            self.dialog = None;
            self.envs = env::list_environments(&root);
            self.set_env(Some(name), cx);
            self.refresh_sync(false, cx);
        }
    }

    // ----- theme and layout -----

    pub fn set_theme(&mut self, id: ThemeId, cx: &mut Context<Self>) {
        cx.set_global(Theme::get(id));
        self.state.theme = id.key().into();
        self.state.save();
        self.menu = None;
        cx.refresh_windows();
        cx.notify();
    }

    pub fn toggle_layout(&mut self, cx: &mut Context<Self>) {
        self.state.side_by_side = !self.state.side_by_side;
        self.state.save();
        cx.notify();
    }

    // ----- toasts -----

    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind, cx: &mut Context<Self>) {
        let id = self.next_toast;
        self.next_toast += 1;
        self.toasts.push(Toast {
            id,
            text: text.into(),
            kind,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
        let bg = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            bg.timer(Duration::from_secs(if kind == ToastKind::Error {
                7
            } else {
                4
            }))
            .await;
            this.update(cx, |this, cx| {
                this.toasts.retain(|t| t.id != id);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    // ----- dialogs -----

    pub fn open_dialog(&mut self, d: Dialog, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.dialog_subs.clear();
        let focus = match &d {
            Dialog::ImportCurl { input, .. }
            | Dialog::Import { input, .. }
            | Dialog::OpenFolder { input, .. }
            | Dialog::NewFolder { input, .. } => Some(input.clone()),
            Dialog::NewWorkspace { name, .. } => Some(name.clone()),
            Dialog::JoinTeam { url, .. } => Some(url.clone()),
            Dialog::Environment { shared, .. } => Some(shared.clone()),
            _ => None,
        };
        if let Some(f) = &focus {
            window.focus(&f.read(cx).focus_handle(cx));
            let sub = cx.subscribe(f, |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Submit) {
                    this.confirm_dialog(cx);
                }
            });
            self.dialog_subs.push(sub);
        }
        self.dialog = Some(d);
        cx.notify();
    }

    pub fn show_import_curl(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let i = input(cx, |t| {
            t.multiline(6)
                .mono()
                .placeholder("curl https://api.example.com/users -H 'Accept: application/json'")
        });
        self.open_dialog(
            Dialog::ImportCurl {
                input: i,
                error: None,
            },
            window,
            cx,
        );
    }

    pub fn show_open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start = self
            .root()
            .map(|r| r.to_string_lossy().to_string())
            .unwrap_or_else(|| default_workspaces_dir().to_string_lossy().to_string());
        let i = input(cx, |t| {
            t.mono()
                .with_text(start)
                .placeholder("/path/to/your/requests")
        });
        self.open_dialog(
            Dialog::OpenFolder {
                input: i,
                error: None,
            },
            window,
            cx,
        );
    }

    pub fn browse_for_folder(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(p) = paths.into_iter().next() {
                    this.update(cx, |this, cx| {
                        this.dialog = None;
                        this.open_workspace(&p, cx);
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    pub fn show_new_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = input(cx, |t| t.with_text("My API").placeholder("Workspace name"));
        let path = input(cx, |t| {
            t.mono().with_text(
                default_workspaces_dir()
                    .join("my-api")
                    .to_string_lossy()
                    .to_string(),
            )
        });
        self.open_dialog(
            Dialog::NewWorkspace {
                name,
                path,
                error: None,
            },
            window,
            cx,
        );
    }

    pub fn show_join_team(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = input(cx, |t| {
            t.mono().placeholder("git@github.com:team/api-requests.git")
        });
        let parent = input(cx, |t| {
            t.mono()
                .with_text(default_workspaces_dir().to_string_lossy().to_string())
        });
        self.open_dialog(
            Dialog::JoinTeam {
                url,
                parent,
                error: None,
                busy: false,
            },
            window,
            cx,
        );
    }

    pub fn show_new_folder(
        &mut self,
        parent: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let i = input(cx, |t| t.placeholder("Folder name"));
        self.open_dialog(Dialog::NewFolder { parent, input: i }, window, cx);
    }

    pub fn confirm_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        match dialog {
            Dialog::ImportCurl { input, .. } => {
                let text = input.read(cx).text().to_string();
                if !self.import_curl_text(&text, cx) {
                    self.dialog = Some(Dialog::ImportCurl {
                        input,
                        error: curl::from_curl(&text).err().map(|e| e.to_string()),
                    });
                }
            }
            Dialog::OpenFolder { input, .. } => {
                let p = PathBuf::from(expand_home(input.read(cx).text().trim()));
                if p.is_dir() {
                    self.open_workspace(&p, cx);
                } else {
                    self.dialog = Some(Dialog::OpenFolder {
                        input,
                        error: Some("That folder doesn't exist".into()),
                    });
                }
            }
            Dialog::NewWorkspace { name, path, .. } => {
                let n = name.read(cx).text().trim().to_string();
                let p = PathBuf::from(expand_home(path.read(cx).text().trim()));
                if p.join(ricochet_core::workspace::CONFIG_FILE).exists() {
                    self.dialog = Some(Dialog::NewWorkspace {
                        name,
                        path,
                        error: Some("There's already a workspace there".into()),
                    });
                } else {
                    match Workspace::create(&p, if n.is_empty() { "My API" } else { &n }, true) {
                        Ok(ws) => {
                            let _ = sync::init(&ws.root);
                            self.open_workspace(&ws.root.clone(), cx);
                        }
                        Err(e) => {
                            self.dialog = Some(Dialog::NewWorkspace {
                                name,
                                path,
                                error: Some(e.to_string()),
                            })
                        }
                    }
                }
            }
            Dialog::JoinTeam { url, parent, .. } => {
                let u = url.read(cx).text().trim().to_string();
                let p = PathBuf::from(expand_home(parent.read(cx).text().trim()));
                if u.is_empty() {
                    self.dialog = Some(Dialog::JoinTeam {
                        url,
                        parent,
                        error: Some("Paste the repo's URL".into()),
                        busy: false,
                    });
                    cx.notify();
                    return;
                }
                self.dialog = Some(Dialog::JoinTeam {
                    url: url.clone(),
                    parent: parent.clone(),
                    error: None,
                    busy: true,
                });
                let bg = cx.background_executor().clone();
                cx.spawn(async move |this, cx| {
                    let u2 = u.clone();
                    let result = bg.spawn(async move { sync::clone(&u2, &p) }).await;
                    this.update(cx, |this, cx| match result {
                        Ok(dir) => {
                            this.dialog = None;
                            this.open_workspace(&dir, cx);
                            this.toast(
                                "Joined. You'll see your team's changes as they push them.",
                                ToastKind::Success,
                                cx,
                            );
                        }
                        Err(e) => {
                            this.dialog = Some(Dialog::JoinTeam {
                                url,
                                parent,
                                error: Some(e.to_string()),
                                busy: false,
                            });
                            cx.notify();
                        }
                    })
                    .ok();
                })
                .detach();
            }
            Dialog::NewFolder { parent, input } => {
                let n = input.read(cx).text().trim().to_string();
                if let Some(ws) = &self.workspace {
                    match ws.create_folder(&parent, if n.is_empty() { "folder" } else { &n }) {
                        Ok(p) => {
                            self.expanded.insert(parent);
                            self.expanded.insert(p.clone());
                            self.reload_tree(cx);
                            self.new_request(Some(p), cx);
                        }
                        Err(e) => self.toast(format!("{e}"), ToastKind::Error, cx),
                    }
                }
            }
            Dialog::ConfirmDelete { path, .. } => self.delete_path(&path, cx),
            d @ Dialog::Environment { .. } => {
                self.dialog = Some(d);
                self.save_environment(cx);
            }
            Dialog::Import { input, .. } => {
                let p = PathBuf::from(expand_home(input.read(cx).text().trim()));
                let result = if p.as_os_str().is_empty() {
                    Err("Choose a Postman collection or an OpenAPI file".to_string())
                } else {
                    self.import_file(&p, cx)
                };
                if let Err(e) = result {
                    self.dialog = Some(Dialog::Import {
                        input,
                        error: Some(e),
                    });
                }
            }
            Dialog::Runner(v) => {
                self.dialog = Some(Dialog::Runner(v));
                self.rerun(cx);
            }
            Dialog::Shortcuts => {}
        }
        cx.notify();
    }

    // ----- team sync -----

    pub fn refresh_sync(&mut self, fetch: bool, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        let bg = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let (status, incoming, recent, remote, web, fetch_err) = bg
                .spawn(async move {
                    let mut fetch_err = None;
                    if fetch && sync::is_repo(&root) && sync::status(&root).has_remote {
                        fetch_err = sync::fetch(&root).err().map(|e| e.to_string());
                    }
                    (
                        sync::status(&root),
                        sync::incoming(&root),
                        sync::recent(&root, 25),
                        sync::remote_url(&root),
                        sync::web_url(&root),
                        fetch_err,
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                this.sync.status = status;
                this.sync.incoming = incoming;
                this.sync.recent = recent;
                this.sync.remote = remote;
                this.sync.web = web;
                if fetch {
                    this.sync.last_checked = Some(Instant::now());
                    this.sync.error = fetch_err;
                }
                let auto_pull = this
                    .workspace
                    .as_ref()
                    .map(|w| w.config.sync.auto_pull)
                    .unwrap_or(false);
                if fetch
                    && auto_pull
                    && !this.sync.incoming.is_empty()
                    && !this.sync.busy
                    && !this.sync.status.has_conflicts()
                {
                    this.pull(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn start_sync_loop(&mut self, cx: &mut Context<Self>) {
        let bg = cx.background_executor().clone();
        self.sync_loop = Some(cx.spawn(async move |this, cx| {
            // First check right away, then on the workspace's interval.
            let mut first = true;
            loop {
                let secs = this
                    .update(cx, |this, _| {
                        this.workspace
                            .as_ref()
                            .map(|w| w.config.sync.interval_secs.max(5))
                            .unwrap_or(10)
                    })
                    .unwrap_or(10);
                if !first {
                    bg.timer(Duration::from_secs(secs)).await;
                }
                first = false;
                if this
                    .update(cx, |this, cx| this.refresh_sync(true, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    /// Pull teammates' changes and reload what they touched.
    pub fn pull(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        self.sync.busy = true;
        cx.notify();
        let bg = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let r2 = root.clone();
            let result = bg.spawn(async move { sync::pull(&r2) }).await;
            this.update(cx, |this, cx| {
                this.sync.busy = false;
                match result {
                    Ok(commits) if !commits.is_empty() => {
                        this.after_pull(&root, &commits, cx);
                    }
                    Ok(_) => {}
                    Err(e) => {
                        this.sync.error = Some(e.to_string());
                        this.toast(e.to_string(), ToastKind::Error, cx);
                    }
                }
                this.refresh_sync(false, cx);
            })
            .ok();
        })
        .detach();
    }

    fn after_pull(&mut self, root: &Path, commits: &[Commit], cx: &mut Context<Self>) {
        let mut touched: HashSet<PathBuf> = HashSet::new();
        for c in commits {
            for f in &c.files {
                touched.insert(root.join(f));
            }
        }
        let authors: Vec<String> = {
            let mut a: Vec<String> = commits.iter().map(|c| c.author.clone()).collect();
            a.dedup();
            a
        };
        for c in commits.iter().rev() {
            self.sync.arrived.insert(0, c.clone());
        }
        self.sync.arrived.truncate(30);
        self.reload_tree(cx);
        // Reload open tabs whose files changed. Tabs with your own unsaved edits keep them.
        let ws = self.workspace.clone();
        let mut reload_active = false;
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            let Some(p) = tab.path.clone() else { continue };
            if !touched.contains(&p) {
                continue;
            }
            let dirty = tab.draft != tab.saved;
            if let Some(ws) = &ws {
                if let Ok(req) = ws.load(&p) {
                    if dirty {
                        tab.changed_on_disk = true;
                    } else {
                        tab.saved = req.clone();
                        tab.draft = req;
                        tab.last_edit = sync::last_edit(&ws.root, &p);
                        if Some(i) == self.active {
                            reload_active = true;
                        }
                    }
                }
            }
        }
        if reload_active {
            if let Some(i) = self.active {
                self.activate(i, cx);
            }
        }
        let n: usize = touched.len();
        self.toast(
            format!(
                "{} updated {} request{}",
                authors.join(", "),
                n,
                if n == 1 { "" } else { "s" }
            ),
            ToastKind::Info,
            cx,
        );
    }

    pub fn reload_from_disk(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.active else { return };
        let (Some(ws), Some(p)) = (self.workspace.clone(), self.tabs[i].path.clone()) else {
            return;
        };
        if let Ok(req) = ws.load(&p) {
            let t = &mut self.tabs[i];
            t.saved = req.clone();
            t.draft = req;
            t.changed_on_disk = false;
            t.last_edit = sync::last_edit(&ws.root, &p);
            self.activate(i, cx);
        }
    }

    pub fn share_changes(&mut self, cx: &mut Context<Self>) {
        let msg = self.commit_input.read(cx).text().to_string();
        // Save open edits first so they go out too.
        let dirty: Vec<usize> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.path.is_some() && t.dirty())
            .map(|(i, _)| i)
            .collect();
        let active = self.active;
        for i in dirty {
            self.active = Some(i);
            self.save_active_silent(cx);
        }
        self.active = active;
        self.run_sync(msg, cx);
        self.commit_input.update(cx, |t, cx| t.set_text("", cx));
    }

    fn save_active_silent(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.active else { return };
        let Some(ws) = &self.workspace else { return };
        let tab = &self.tabs[i];
        if let Some(p) = &tab.path {
            if ws.save(p, &tab.draft).is_ok() {
                let d = tab.draft.clone();
                self.tabs[i].saved = d;
            }
        }
        cx.notify();
    }

    pub fn run_sync(&mut self, message: String, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        if self.sync.busy {
            return;
        }
        self.sync.busy = true;
        cx.notify();
        let bg = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let r2 = root.clone();
            let result = bg
                .spawn(async move {
                    if !sync::is_repo(&r2) {
                        sync::init(&r2)?;
                    }
                    sync::sync(&r2, &message)
                })
                .await;
            this.update(cx, |this, cx| {
                this.sync.busy = false;
                match result {
                    Ok(out) => {
                        if !out.pulled.is_empty() {
                            let pulled = out.pulled.clone();
                            this.after_pull(&root, &pulled, cx);
                        }
                        let text = match (
                            out.committed || out.pushed,
                            this.sync.status.has_remote || out.pushed,
                        ) {
                            (true, true) => "Shared with your team",
                            (true, false) => "Saved in Git. Connect a GitHub repo to share it.",
                            (false, _) if out.pulled.is_empty() => "Already up to date",
                            _ => "Up to date",
                        };
                        this.sync.error = None;
                        this.toast(text, ToastKind::Success, cx);
                    }
                    Err(e) => {
                        this.sync.error = Some(e.to_string());
                        this.toast(e.to_string(), ToastKind::Error, cx);
                    }
                }
                this.refresh_sync(false, cx);
            })
            .ok();
        })
        .detach();
    }

    pub fn connect_remote(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        let url = self.remote_input.read(cx).text().trim().to_string();
        if !sync::is_repo(&root) {
            if let Err(e) = sync::init(&root) {
                self.toast(e.to_string(), ToastKind::Error, cx);
                return;
            }
        }
        match sync::set_remote(&root, &url) {
            Ok(()) => {
                self.toast("Connected. Sharing your requests now…", ToastKind::Info, cx);
                self.run_sync("Share requests with the team".into(), cx);
            }
            Err(e) => self.toast(e.to_string(), ToastKind::Error, cx),
        }
    }

    pub fn set_sync_option(
        &mut self,
        auto_pull: Option<bool>,
        auto_push: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        if let Some(ws) = &mut self.workspace {
            if let Some(v) = auto_pull {
                ws.config.sync.auto_pull = v;
            }
            if let Some(v) = auto_push {
                ws.config.sync.auto_push = v;
            }
            if let Err(e) = ws.save_config() {
                self.toast(format!("{e}"), ToastKind::Error, cx);
            }
        }
        self.refresh_sync(false, cx);
        cx.notify();
    }

    pub fn open_url(&self, url: &str, cx: &mut Context<Self>) {
        cx.open_url(url);
    }

    pub fn open_history_entry(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(e) = self.history.get(ix).cloned() else {
            return;
        };
        if let (Some(file), Some(root)) = (&e.file, self.root()) {
            let p = root.join(file);
            if p.exists() {
                self.open_request(&p, cx);
                return;
            }
        }
        self.new_request(None, cx);
        let req = Request::new(
            format!("{} {}", e.method, short_path(&e.url)),
            e.method.clone(),
            e.url.clone(),
        );
        self.with_draft(cx, |d| *d = req);
        if let Some(i) = self.active {
            self.activate(i, cx);
        }
    }

    pub fn toggle_folder(&mut self, path: &Path, cx: &mut Context<Self>) {
        if !self.expanded.remove(path) {
            self.expanded.insert(path.to_path_buf());
        }
        cx.notify();
    }
}

fn ensure_newline(s: &str) -> String {
    if s.ends_with('\n') || s.is_empty() {
        s.to_string()
    } else {
        format!("{s}\n")
    }
}

fn expand_home(p: &str) -> String {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return format!("{}/{}", home.to_string_lossy(), rest);
        }
    }
    p.to_string()
}

pub fn short_path(url: &str) -> String {
    let no_scheme = url.split("://").nth(1).unwrap_or(url);
    let path = no_scheme.split_once('/').map(|(_, p)| p).unwrap_or("");
    let path = path.split('?').next().unwrap_or("");
    if path.is_empty() {
        "/".into()
    } else {
        format!("/{path}")
    }
}

fn chrono_now() -> String {
    // RFC 3339 without pulling chrono into the app crate.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    secs.to_string()
}

/// "just now", "5 min ago" for a unix timestamp string from history.
pub fn ago(at: &str) -> String {
    let Ok(secs) = at.parse::<u64>() else {
        return String::new();
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(secs);
    let d = now.saturating_sub(secs);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86399 => format!("{} h ago", d / 3600),
        _ => format!("{} d ago", d / 86400),
    }
}
