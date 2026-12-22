//! Everything you see.

use std::path::{Path, PathBuf};

use gpui::{
    div, prelude::*, px, svg, AnyElement, ClickEvent, Context, Div, ElementId, Focusable,
    FontWeight, Hsla, MouseButton, Rgba, SharedString, Stateful, Window,
};
use ricochet_core::model::{format_size, METHODS};
use ricochet_core::snippets::Lang;
use ricochet_core::{sync, Node};

use crate::actions::*;
use crate::app::*;
use crate::text_input::mono_font_family;
use crate::theme::{Theme, ThemeId};

// ----- small building blocks -----

pub fn icon(name: &str, size: f32, color: impl Into<Hsla>) -> gpui::Svg {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(size))
        .flex_none()
        .text_color(color.into())
}

fn modifier() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    }
}

fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .h(px(28.))
        .rounded(px(6.))
        .border_1()
        .border_color(t.border_strong)
        .bg(t.raised)
        .text_color(t.text)
        .text_size(px(12.5))
        .cursor_pointer()
        .hover(|s| s.bg(t.hover))
        .child(label.into())
}

fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>, t: &Theme) -> Stateful<Div> {
    let hover = t.accent_hover;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .px(px(14.))
        .h(px(30.))
        .rounded(px(6.))
        .bg(t.accent)
        .text_color(t.accent_text)
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label.into())
}

fn ghost(id: impl Into<ElementId>, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|s| s.bg(t.hover))
}

fn method_badge(method: &str, t: &Theme, width: f32) -> Div {
    let m = if method == "DELETE" {
        "DEL"
    } else if method == "OPTIONS" {
        "OPT"
    } else {
        method
    };
    div()
        .w(px(width))
        .flex_none()
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .font_family(mono_font_family())
        .text_color(t.method_color(method))
        .child(m.to_string())
}

fn field(t: &Theme, focused: bool) -> Div {
    div()
        .flex()
        .items_center()
        .px(px(10.))
        .min_h(px(32.))
        .rounded(px(6.))
        .bg(t.raised)
        .border_1()
        .border_color(if focused { t.accent } else { t.border_strong })
}

fn section_label(text: &str, t: &Theme) -> Div {
    div()
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.text_faint)
        .child(text.to_uppercase())
}

fn avatar(name: &str, t: &Theme) -> Div {
    let initial = name
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    // A steady colour per person.
    let palette = [t.accent, t.info, t.success, t.purple, t.warning, t.danger];
    let ix = name
        .bytes()
        .fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize))
        % palette.len();
    let c = palette[ix];
    div()
        .size(px(22.))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(Rgba { a: 0.22, ..c })
        .text_color(c)
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .child(initial)
}

fn toggle(id: impl Into<ElementId>, on: bool, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(30.))
        .h(px(17.))
        .flex_none()
        .rounded_full()
        .p(px(2.))
        .cursor_pointer()
        .bg(if on { t.accent } else { t.border_strong })
        .flex()
        .when(on, |d| d.justify_end())
        .child(
            div()
                .size(px(13.))
                .rounded_full()
                .bg(if on { t.accent_text } else { t.text_muted }),
        )
}

fn tab_button(id: impl Into<ElementId>, label: String, active: bool, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(2.))
        .mr(px(16.))
        .h(px(34.))
        .flex()
        .items_center()
        .text_size(px(12.5))
        .cursor_pointer()
        .border_b_2()
        .border_color(if active {
            t.accent
        } else {
            gpui::transparent_black().into()
        })
        .text_color(if active { t.text } else { t.text_muted })
        .hover(|s| s.text_color(t.text))
        .child(label)
}

impl Render for Ricochet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Theme>().clone();
        let title = match &self.workspace {
            Some(ws) => format!("{} · Ricochet", ws.config.name),
            None => "Ricochet".into(),
        };
        window.set_window_title(&title);

        div()
            .id("root")
            .key_context("Ricochet")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Send, _, cx| this.send(cx)))
            .on_action(cx.listener(|this, _: &Save, _, cx| this.save_active(cx)))
            .on_action(cx.listener(|this, _: &NewRequest, _, cx| {
                let folder = this.root();
                this.new_request(folder, cx)
            }))
            .on_action(cx.listener(|this, _: &CloseTab, _, cx| {
                if let Some(i) = this.active {
                    this.close_tab(i, cx)
                }
            }))
            .on_action(
                cx.listener(|this, _: &ImportCurl, window, cx| this.show_import_curl(window, cx)),
            )
            .on_action(cx.listener(|this, _: &SyncNow, _, cx| this.share_changes(cx)))
            .on_action(
                cx.listener(|this, _: &OpenFolder, window, cx| this.show_open_folder(window, cx)),
            )
            .on_action(cx.listener(|this, _: &FocusUrl, window, cx| {
                window.focus(&this.url_input.read(cx).focus_handle(cx))
            }))
            .on_action(cx.listener(|this, _: &DismissOverlay, _, cx| {
                this.menu = None;
                this.dialog = None;
                cx.notify()
            }))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(t.bg)
            .text_color(t.text)
            .text_size(px(13.))
            .child(self.render_topbar(&t, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(&t, window, cx))
                    .child(div().w(px(1.)).h_full().bg(t.border))
                    .child(self.render_main(&t, window, cx)),
            )
            .child(self.render_statusbar(&t, cx))
            .children(self.render_menu(&t, window, cx))
            .children(self.render_dialog(&t, window, cx))
            .child(self.render_toasts(&t))
    }
}

impl Ricochet {
    // ----- top bar -----

    fn render_topbar(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let ws_name = self
            .workspace
            .as_ref()
            .map(|w| w.config.name.clone())
            .unwrap_or_else(|| "No workspace".into());
        let env_label = self.env.clone().unwrap_or_else(|| "No environment".into());
        let st = &self.sync.status;
        let (sync_label, sync_color) = if self.sync.busy {
            ("Syncing…".to_string(), t.info)
        } else if st.has_conflicts() {
            ("Conflict".into(), t.danger)
        } else if !st.is_repo || !st.has_remote {
            ("Share".into(), t.text_muted)
        } else if !self.sync.incoming.is_empty() {
            (format!("{} new", self.sync.incoming.len()), t.info)
        } else if !st.changes.is_empty() || st.ahead > 0 {
            (
                format!("Share {}", st.changes.len().max(st.ahead as usize)),
                t.warning,
            )
        } else {
            ("Synced".into(), t.success)
        };

        div()
            .h(px(46.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .bg(t.panel)
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .size(px(26.))
                            .rounded(px(7.))
                            .bg(t.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon("logo", 17., t.accent_text)),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::BOLD)
                            .child("Ricochet"),
                    ),
            )
            .child(div().w(px(1.)).h(px(20.)).bg(t.border).mx(px(4.)))
            .child(
                div()
                    .id("ws-menu")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .h(px(30.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|s| s.bg(t.hover))
                    .child(icon("folder", 15., t.text_muted))
                    .child(div().font_weight(FontWeight::MEDIUM).child(ws_name))
                    .child(icon("chevron-down", 13., t.text_faint))
                    .on_click(cx.listener(|this, e: &ClickEvent, _, cx| {
                        this.menu = Some(OpenMenu {
                            kind: MenuKind::Workspace,
                            pos: e.position(),
                        });
                        cx.notify()
                    })),
            )
            .child(div().flex_1())
            .when(self.workspace.is_some(), |d| {
                d.child(
                    div()
                        .id("env-menu")
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .px(px(10.))
                        .h(px(30.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(t.border_strong)
                        .bg(t.raised)
                        .cursor_pointer()
                        .hover(|s| s.bg(t.hover))
                        .child(icon(
                            "globe",
                            14.,
                            if self.env.is_some() {
                                t.accent
                            } else {
                                t.text_faint
                            },
                        ))
                        .child(div().text_size(px(12.5)).child(env_label))
                        .child(icon("chevron-down", 12., t.text_faint))
                        .on_click(cx.listener(|this, e: &ClickEvent, _, cx| {
                            this.menu = Some(OpenMenu {
                                kind: MenuKind::Environment,
                                pos: e.position(),
                            });
                            cx.notify()
                        })),
                )
                .child(
                    div()
                        .id("sync-btn")
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .px(px(10.))
                        .h(px(30.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(t.border_strong)
                        .bg(t.raised)
                        .cursor_pointer()
                        .hover(|s| s.bg(t.hover))
                        .child(div().size(px(7.)).rounded_full().bg(sync_color))
                        .child(icon("users", 14., t.text_muted))
                        .child(div().text_size(px(12.5)).child(sync_label))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.side_tab = SideTab::Team;
                            cx.notify()
                        })),
                )
            })
            .child(
                ghost("theme-menu", t)
                    .size(px(30.))
                    .child(icon("palette", 16., t.text_muted))
                    .on_click(cx.listener(|this, e: &ClickEvent, _, cx| {
                        this.menu = Some(OpenMenu {
                            kind: MenuKind::Theme,
                            pos: e.position(),
                        });
                        cx.notify()
                    })),
            )
    }

    // ----- sidebar -----

    fn render_sidebar(
        &self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tabs = [
            (SideTab::Requests, "Requests", "folder"),
            (SideTab::Team, "Team", "users"),
            (SideTab::History, "History", "history"),
        ];
        let incoming = self.sync.incoming.len() + self.sync.status.changes.len();
        div()
            .w(px(280.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(t.panel)
            .child(
                div()
                    .flex()
                    .p(px(8.))
                    .gap(px(4.))
                    .border_b_1()
                    .border_color(t.border)
                    .children(tabs.into_iter().map(|(tab, label, ic)| {
                        let active = self.side_tab == tab;
                        div()
                            .id(SharedString::from(format!("side-{label}")))
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .text_size(px(12.))
                            .bg(if active {
                                t.selected
                            } else {
                                gpui::transparent_black().into()
                            })
                            .text_color(if active { t.text } else { t.text_muted })
                            .hover(|s| s.text_color(t.text))
                            .child(icon(ic, 13., if active { t.accent } else { t.text_faint }))
                            .child(label)
                            .when(tab == SideTab::Team && incoming > 0, |d| {
                                d.child(
                                    div()
                                        .px(px(5.))
                                        .rounded_full()
                                        .bg(t.accent_soft)
                                        .text_color(t.accent)
                                        .text_size(px(10.))
                                        .child(incoming.to_string()),
                                )
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.side_tab = tab;
                                cx.notify()
                            }))
                    })),
            )
            .child(match self.side_tab {
                SideTab::Requests => self.render_tree_panel(t, window, cx).into_any_element(),
                SideTab::Team => self.render_team_panel(t, window, cx).into_any_element(),
                SideTab::History => self.render_history_panel(t, cx).into_any_element(),
            })
    }

    fn render_tree_panel(
        &self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let filter = self.filter_input.read(cx).text().to_lowercase();
        let focused = self.filter_input.read(cx).is_focused(window);
        let mut rows: Vec<AnyElement> = Vec::new();
        let active_path = self.active_tab().and_then(|t| t.path.clone());
        let changed: Vec<PathBuf> = match &self.workspace {
            Some(ws) => self
                .sync
                .status
                .changes
                .iter()
                .map(|c| ws.root.join(&c.path))
                .collect(),
            None => Vec::new(),
        };
        self.tree_rows(
            &self.tree,
            0,
            &filter,
            active_path.as_deref(),
            &changed,
            t,
            cx,
            &mut rows,
        );
        let root = self.root();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .p(px(8.))
                    .child(
                        field(t, focused)
                            .flex_1()
                            .h(px(30.))
                            .gap(px(6.))
                            .child(icon("search", 13., t.text_faint))
                            .child(self.filter_input.clone()),
                    )
                    .child(
                        ghost("new-req", t)
                            .size(px(30.))
                            .border_1()
                            .border_color(t.border_strong)
                            .child(icon("plus", 15., t.text_muted))
                            .on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.new_request(this.root(), cx)
                                }),
                            ),
                    )
                    .child(
                        ghost("new-folder", t)
                            .size(px(30.))
                            .border_1()
                            .border_color(t.border_strong)
                            .child(icon("folder", 14., t.text_muted))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if let Some(r) = this.root() {
                                    this.show_new_folder(r, window, cx)
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .id("tree")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(6.))
                    .pb(px(10.))
                    .when(self.workspace.is_none(), |d| {
                        d.child(
                            div()
                                .p(px(12.))
                                .text_color(t.text_faint)
                                .text_size(px(12.))
                                .child("Open or create a workspace to see your requests."),
                        )
                    })
                    .when(self.workspace.is_some() && rows.is_empty(), |d| {
                        d.child(
                            div()
                                .p(px(12.))
                                .text_color(t.text_faint)
                                .text_size(px(12.))
                                .child(if filter.is_empty() {
                                    "No requests yet. Press + to make one."
                                } else {
                                    "Nothing matches that filter."
                                }),
                        )
                    })
                    .children(rows),
            )
            .when_some(root, |d, _| {
                d.child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .p(px(8.))
                        .border_t_1()
                        .border_color(t.border)
                        .child(
                            button("import", "Import", t)
                                .flex_1()
                                .justify_center()
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.show_import(window, cx)),
                                ),
                        )
                        .child(
                            button("run-all", "Run all", t)
                                .flex_1()
                                .justify_center()
                                .on_click(cx.listener(|this, _, _, cx| this.run_folder(None, cx))),
                        )
                        .child(
                            button("edit-env", "Variables", t)
                                .flex_1()
                                .justify_center()
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.edit_environment(None, cx)),
                                ),
                        ),
                )
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn tree_rows(
        &self,
        nodes: &[Node],
        depth: usize,
        filter: &str,
        active: Option<&Path>,
        changed: &[PathBuf],
        t: &Theme,
        cx: &mut Context<Self>,
        out: &mut Vec<AnyElement>,
    ) {
        for node in nodes {
            match node {
                Node::Folder {
                    name,
                    path,
                    children,
                } => {
                    let has_match = filter.is_empty()
                        || name.to_lowercase().contains(filter)
                        || subtree_matches(children, filter);
                    if !has_match {
                        continue;
                    }
                    let open = !filter.is_empty() || self.expanded.contains(path);
                    let p = path.clone();
                    let p2 = path.clone();
                    let p3 = path.clone();
                    out.push(
                        div()
                            .id(SharedString::from(format!("f:{}", path.display())))
                            .group("row")
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .h(px(28.))
                            .pl(px(8. + depth as f32 * 14.))
                            .pr(px(4.))
                            .rounded(px(5.))
                            .cursor_pointer()
                            .hover(|s| s.bg(t.hover))
                            .child(icon(
                                if open {
                                    "chevron-down"
                                } else {
                                    "chevron-right"
                                },
                                12.,
                                t.text_faint,
                            ))
                            .child(icon(
                                if open { "folder-open" } else { "folder" },
                                14.,
                                t.text_muted,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .text_color(t.text)
                                    .child(name.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .invisible()
                                    .group_hover("row", |s| s.visible())
                                    .child(
                                        ghost(
                                            SharedString::from(format!("fa:{}", path.display())),
                                            t,
                                        )
                                        .size(px(22.))
                                        .child(icon("plus", 13., t.text_muted))
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.new_request(Some(p2.clone()), cx)
                                            }),
                                        ),
                                    )
                                    .child(
                                        ghost(
                                            SharedString::from(format!("fm:{}", path.display())),
                                            t,
                                        )
                                        .size(px(22.))
                                        .child(div().text_color(t.text_muted).child("···"))
                                        .on_click(
                                            cx.listener(move |this, e: &ClickEvent, _, cx| {
                                                cx.stop_propagation();
                                                this.menu = Some(OpenMenu {
                                                    kind: MenuKind::TreeItem(p3.clone(), true),
                                                    pos: e.position(),
                                                });
                                                cx.notify()
                                            }),
                                        ),
                                    ),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| this.toggle_folder(&p, cx)))
                            .into_any_element(),
                    );
                    if open {
                        self.tree_rows(children, depth + 1, filter, active, changed, t, cx, out);
                    }
                }
                Node::Request { name, method, path } => {
                    if !filter.is_empty()
                        && !name.to_lowercase().contains(filter)
                        && !method.to_lowercase().contains(filter)
                    {
                        continue;
                    }
                    let is_active = active == Some(path.as_path());
                    let is_changed = changed.iter().any(|c| c == path);
                    let p = path.clone();
                    let p2 = path.clone();
                    out.push(
                        div()
                            .id(SharedString::from(format!("r:{}", path.display())))
                            .group("row")
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .h(px(28.))
                            .pl(px(8. + depth as f32 * 14. + 18.))
                            .pr(px(4.))
                            .rounded(px(5.))
                            .cursor_pointer()
                            .bg(if is_active {
                                t.selected
                            } else {
                                gpui::transparent_black().into()
                            })
                            .hover(|s| s.bg(t.hover))
                            .child(method_badge(method, t, 34.))
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .text_color(if is_active { t.text } else { t.text_muted })
                                    .child(name.clone()),
                            )
                            .when(is_changed, |d| {
                                d.child(div().size(px(6.)).rounded_full().bg(t.warning).mr(px(4.)))
                            })
                            .child(
                                div().invisible().group_hover("row", |s| s.visible()).child(
                                    ghost(SharedString::from(format!("rm:{}", path.display())), t)
                                        .size(px(22.))
                                        .child(div().text_color(t.text_muted).child("···"))
                                        .on_click(cx.listener(
                                            move |this, e: &ClickEvent, _, cx| {
                                                cx.stop_propagation();
                                                this.menu = Some(OpenMenu {
                                                    kind: MenuKind::TreeItem(p2.clone(), false),
                                                    pos: e.position(),
                                                });
                                                cx.notify()
                                            },
                                        )),
                                ),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| this.open_request(&p, cx)))
                            .into_any_element(),
                    );
                }
            }
        }
    }

    fn render_team_panel(
        &self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let st = self.sync.status.clone();
        let mut body = div()
            .id("team")
            .flex()
            .flex_col()
            .gap(px(14.))
            .p(px(12.))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();

        if self.workspace.is_none() {
            return body.child(
                div()
                    .text_color(t.text_faint)
                    .text_size(px(12.))
                    .child("Open a workspace first."),
            );
        }

        // Step 1: Git. Step 2: GitHub remote.
        if !st.is_repo || !st.has_remote {
            let focused = self.remote_input.read(cx).is_focused(window);
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(14.))
                    .rounded(px(10.))
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.border)
                    .child(div().flex().items_center().gap(px(8.)).child(icon("github", 18., t.text)).child(div().font_weight(FontWeight::SEMIBOLD).child("Share with your team")))
                    .child(div().text_size(px(12.)).text_color(t.text_muted).child(
                        "Every request is a small file. Put the workspace on GitHub and your team gets each change within seconds. Secrets in .local.env files never leave your computer.",
                    ))
                    .child(div().text_size(px(12.)).text_color(t.text_muted).child("1. Make an empty repo on GitHub.  2. Paste its URL here."))
                    .child(field(t, focused).child(self.remote_input.clone()))
                    .child(primary("connect", "Connect and share", t).on_click(cx.listener(|this, _, _, cx| this.connect_remote(cx))))
                    .child(div().text_size(px(11.)).text_color(t.text_faint).child("Uses the git sign-in you already have (SSH key or credential helper).")),
            );
        } else {
            let auto_pull = self
                .workspace
                .as_ref()
                .map(|w| w.config.sync.auto_pull)
                .unwrap_or(true);
            let auto_push = self
                .workspace
                .as_ref()
                .map(|w| w.config.sync.auto_push)
                .unwrap_or(false);
            let checked = self.sync.last_checked.map(|i| {
                let s = i.elapsed().as_secs();
                if s < 5 {
                    "just now".to_string()
                } else {
                    format!("{s}s ago")
                }
            });
            let remote_short = self
                .sync
                .remote
                .clone()
                .unwrap_or_default()
                .replace("git@github.com:", "")
                .replace("https://github.com/", "")
                .trim_end_matches(".git")
                .to_string();
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().size(px(8.)).rounded_full().bg(
                                if st.has_conflicts() || self.sync.error.is_some() {
                                    t.danger
                                } else {
                                    t.success
                                },
                            ))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(
                                if self.sync.error.is_some() {
                                    "Can't reach the remote"
                                } else {
                                    "Live with your team"
                                },
                            ))
                            .child(div().flex_1())
                            .when_some(self.sync.web.clone(), |d, url| {
                                d.child(
                                    ghost("open-gh", t)
                                        .child(icon("github", 14., t.text_muted))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_url(&url, cx)
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .text_color(t.text_muted)
                            .child(icon("branch", 13., t.text_faint))
                            .child(format!(
                                "{} · {}",
                                st.branch.clone().unwrap_or_else(|| "main".into()),
                                remote_short
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(t.text_muted)
                            .child(format!(
                                "{}  ·  checked {}",
                                st.summary(),
                                checked.unwrap_or_else(|| "…".into())
                            )),
                    )
                    .when_some(self.sync.error.clone(), |d, e| {
                        d.child(div().text_size(px(12.)).text_color(t.danger).child(e))
                    })
                    .child(div().h(px(1.)).bg(t.border).my(px(2.)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child("Get team changes automatically"),
                            )
                            .child(toggle("auto-pull", auto_pull, t).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.set_sync_option(Some(!auto_pull), None, cx)
                                },
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child("Share every save right away"),
                            )
                            .child(toggle("auto-push", auto_push, t).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.set_sync_option(None, Some(!auto_push), cx)
                                },
                            ))),
                    ),
            );
        }

        // Incoming changes.
        if !self.sync.incoming.is_empty() {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(section_label("New from your team", t))
                            .child(div().flex_1())
                            .child(
                                button("pull", "Get them", t)
                                    .on_click(cx.listener(|this, _, _, cx| this.pull(cx))),
                            ),
                    )
                    .children(self.sync.incoming.iter().map(|c| commit_row(c, t, true))),
            );
        }

        // Your changes.
        if st.is_repo {
            let focused = self.commit_input.read(cx).is_focused(window);
            let n = st.changes.len();
            let unsaved = self
                .tabs
                .iter()
                .filter(|t| t.path.is_some() && t.dirty())
                .count();
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(section_label(&format!("Your changes ({})", n), t))
                    .when(n == 0 && st.ahead == 0, |d| d.child(div().text_size(px(12.)).text_color(t.text_faint).child("Nothing to share. Your team has everything you've saved.")))
                    .children(st.changes.iter().take(12).map(|c| {
                        let (label, color) = match c.state.as_str() {
                            "?" | "A" => ("new", t.success),
                            "D" => ("deleted", t.danger),
                            "U" => ("conflict", t.danger),
                            "R" => ("moved", t.info),
                            _ => ("edited", t.warning),
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.))
                            .child(div().w(px(50.)).text_color(color).text_size(px(11.)).child(label))
                            .child(div().flex_1().truncate().text_color(t.text_muted).font_family(mono_font_family()).text_size(px(11.5)).child(c.path.clone()))
                    }))
                    .when(unsaved > 0, |d| d.child(div().text_size(px(11.5)).text_color(t.warning).child(format!("{unsaved} open request(s) have unsaved edits; sharing saves them first."))))
                    .when(n > 0 || st.ahead > 0 || unsaved > 0, |d| {
                        d.child(field(t, focused).mt(px(4.)).child(self.commit_input.clone())).child(
                            primary("share", if self.sync.busy { "Sharing…" } else { "Share with team" }, t)
                                .child(icon("cloud-up", 15., t.accent_text))
                                .on_click(cx.listener(|this, _, _, cx| this.share_changes(cx))),
                        )
                    }),
            );
        }

        // What arrived this session, then recent history.
        if !self.sync.arrived.is_empty() {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(section_label("Arrived while you worked", t))
                    .children(
                        self.sync
                            .arrived
                            .iter()
                            .take(8)
                            .map(|c| commit_row(c, t, false)),
                    ),
            );
        }
        if !self.sync.recent.is_empty() {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(section_label("Recent activity", t))
                    .children(
                        self.sync
                            .recent
                            .iter()
                            .take(15)
                            .map(|c| commit_row(c, t, false)),
                    ),
            );
        }
        body.child(
            button("sync-now", "Check now", t)
                .justify_center()
                .child(icon("sync", 13., t.text_muted))
                .on_click(cx.listener(|this, _, _, cx| this.refresh_sync(true, cx))),
        )
    }

    fn render_history_panel(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("history")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(6.))
            .when(self.history.is_empty(), |d| {
                d.child(
                    div()
                        .p(px(10.))
                        .text_size(px(12.))
                        .text_color(t.text_faint)
                        .child("Requests you send show up here. History stays on this computer."),
                )
            })
            .children(
                self.history
                    .iter()
                    .enumerate()
                    .rev()
                    .take(100)
                    .map(|(ix, e)| {
                        let status = match (e.status, &e.error) {
                            (Some(s), _) => {
                                div().text_color(t.status_color(s)).child(s.to_string())
                            }
                            (None, Some(_)) => div().text_color(t.danger).child("ERR"),
                            _ => div(),
                        };
                        div()
                            .id(("hist", ix))
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .px(px(8.))
                            .py(px(6.))
                            .rounded(px(5.))
                            .cursor_pointer()
                            .hover(|s| s.bg(t.hover))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(method_badge(&e.method, t, 34.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .truncate()
                                            .text_size(px(12.))
                                            .child(short_path(&e.url)),
                                    )
                                    .child(
                                        status.text_size(px(11.)).font_family(mono_font_family()),
                                    ),
                            )
                            .child(
                                div()
                                    .pl(px(40.))
                                    .text_size(px(11.))
                                    .text_color(t.text_faint)
                                    .child(format!(
                                        "{}{}",
                                        ago(&e.at),
                                        e.elapsed_ms
                                            .map(|m| format!(" · {m} ms"))
                                            .unwrap_or_default()
                                    )),
                            )
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.open_history_entry(ix, cx)),
                            )
                    }),
            )
    }

    // ----- main area -----

    fn render_main(
        &self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let main = div().flex().flex_col().flex_1().min_w_0().h_full();
        if self.workspace.is_none() && self.tabs.is_empty() {
            return main.child(self.render_welcome(t, cx));
        }
        let main = main.child(self.render_tabs(t, cx));
        match self.active_tab() {
            None => main.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(10.))
                    .text_color(t.text_faint)
                    .child(icon("logo", 44., t.border_strong))
                    .child(div().child("Pick a request on the left, or make a new one."))
                    .child(div().flex().gap(px(8.)).child(
                        primary("empty-new", format!("New request  {}N", modifier()), t).on_click(
                            cx.listener(|this, _, _, cx| this.new_request(this.root(), cx)),
                        ),
                    )),
            ),
            Some(_) => {
                let side = self.state.side_by_side;
                main.child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .when(!side, |d| d.flex_col())
                        .child(self.render_request(t, window, cx))
                        .child(if side {
                            div().w(px(1.)).h_full().bg(t.border)
                        } else {
                            div().h(px(1.)).w_full().bg(t.border)
                        })
                        .child(self.render_response(t, cx)),
                )
            }
        }
    }

    fn render_welcome(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let card = |id: &'static str, ic: &'static str, title: &'static str, text: &'static str| {
            div()
                .id(id)
                .w(px(230.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(18.))
                .rounded(px(12.))
                .bg(t.surface)
                .border_1()
                .border_color(t.border)
                .cursor_pointer()
                .hover(|s| s.border_color(t.accent))
                .child(
                    div()
                        .size(px(36.))
                        .rounded(px(9.))
                        .bg(t.accent_soft)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(ic, 19., t.accent)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(14.))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(t.text_muted)
                        .child(text),
                )
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(28.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.))
                    .child(div().size(px(56.)).rounded(px(14.)).bg(t.accent).flex().items_center().justify_center().child(icon("logo", 36., t.accent_text)))
                    .child(div().text_size(px(26.)).font_weight(FontWeight::BOLD).child("Ricochet"))
                    .child(div().text_color(t.text_muted).child("A fast, native API client. Your requests are files, shared with your team through GitHub.")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(14.))
                    .child(card("w-sample", "zap", "Try the sample", "A ready workspace with example requests. Press Send and see.").on_click(cx.listener(|this, _, _, cx| this.create_sample_workspace(cx))))
                    .child(card("w-new", "plus", "New workspace", "Start an empty folder of requests for your API.").on_click(cx.listener(|this, _, window, cx| this.show_new_workspace(window, cx))))
                    .child(card("w-open", "folder-open", "Open folder", "Open requests you already have, including VS Code .http files.").on_click(cx.listener(|this, _, window, cx| this.show_open_folder(window, cx))))
                    .child(card("w-join", "github", "Join your team", "Paste your team's GitHub repo URL to get their requests.").on_click(cx.listener(|this, _, window, cx| this.show_join_team(window, cx)))),
            )
            .when(!self.state.recent.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .w(px(500.))
                        .child(section_label("Recent", t))
                        .children(self.state.recent.iter().filter(|p| p.is_dir()).take(5).enumerate().map(|(i, p)| {
                            let p2 = p.clone();
                            div()
                                .id(("recent", i))
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .px(px(8.))
                                .h(px(28.))
                                .rounded(px(5.))
                                .cursor_pointer()
                                .hover(|s| s.bg(t.hover))
                                .child(icon("folder", 14., t.text_faint))
                                .child(div().text_size(px(12.5)).truncate().child(p.display().to_string()))
                                .on_click(cx.listener(move |this, _, _, cx| this.open_workspace(&p2, cx)))
                        })),
                )
            })
    }

    fn render_tabs(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("tabs")
            .h(px(38.))
            .flex_none()
            .flex()
            .items_end()
            .bg(t.panel)
            .border_b_1()
            .border_color(t.border)
            .overflow_x_scroll()
            .children(self.tabs.iter().enumerate().map(|(i, tab)| {
                let active = self.active == Some(i);
                let dirty = tab.dirty();
                div()
                    .id(("tab", tab.id as usize))
                    .group("tab")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(7.))
                    .h(px(38.))
                    .pl(px(12.))
                    .pr(px(6.))
                    .max_w(px(220.))
                    .cursor_pointer()
                    .border_r_1()
                    .border_color(t.border)
                    .bg(if active { t.surface } else { t.panel })
                    .when(active, |d| d.border_t_2().border_color(t.accent))
                    .hover(|s| s.bg(t.surface))
                    .child(method_badge(&tab.draft.method, t, 30.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.5))
                            .text_color(if active { t.text } else { t.text_muted })
                            .child(tab.draft.name.clone()),
                    )
                    .child(
                        div()
                            .id(("close", tab.id as usize))
                            .size(px(18.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .hover(|s| s.bg(t.hover))
                            .child(if dirty {
                                div()
                                    .size(px(7.))
                                    .rounded_full()
                                    .bg(t.accent)
                                    .into_any_element()
                            } else {
                                icon("x", 12., t.text_faint).into_any_element()
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.close_tab(i, cx)
                            })),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.activate(i, cx)))
            }))
            .child(
                ghost("tab-new", t)
                    .ml(px(4.))
                    .mb(px(6.))
                    .child(icon("plus", 14., t.text_muted))
                    .on_click(cx.listener(|this, _, _, cx| this.new_request(None, cx))),
            )
    }

    fn render_request(
        &self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tab = self.active_tab().unwrap();
        let method = tab.draft.method.clone();
        let url_focused = self.url_input.read(cx).is_focused(window);
        let name_focused = self.name_input.read(cx).is_focused(window);
        let missing = self.missing_vars();
        let rel = tab.path.as_ref().and_then(|p| {
            self.workspace
                .as_ref()
                .map(|w| w.relative(p).display().to_string())
        });
        let headers_n = tab.draft.headers.iter().filter(|h| h.enabled).count();
        let params_n = tab.draft.query_params().len();
        let side = self.state.side_by_side;

        let editor: AnyElement = match self.req_tab {
            ReqTab::Params => self.render_rows(true, t, window, cx).into_any_element(),
            ReqTab::Headers => self.render_rows(false, t, window, cx).into_any_element(),
            ReqTab::Body => self.render_body(t, window, cx).into_any_element(),
            ReqTab::Checks => self.render_checks_editor(t, window, cx).into_any_element(),
            ReqTab::Docs => div()
                .p(px(14.))
                .child(
                    div()
                        .p(px(10.))
                        .rounded(px(6.))
                        .bg(t.raised)
                        .border_1()
                        .border_color(if self.docs_input.read(cx).is_focused(window) {
                            t.accent
                        } else {
                            t.border
                        })
                        .child(self.docs_input.clone()),
                )
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .when(side, |d| d.w(gpui::relative(0.5)).h_full())
            .when(!side, |d| d.h(gpui::relative(0.46)).w_full())
            .min_h_0()
            .bg(t.surface)
            // Name, file and who last changed it.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(14.))
                    .pt(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(140.))
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .border_b_1()
                            .border_color(if name_focused {
                                t.accent
                            } else {
                                gpui::transparent_black().into()
                            })
                            .child(self.name_input.clone()),
                    )
                    .when_some(tab.last_edit.clone(), |d, (who, when)| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(11.5))
                                .text_color(t.text_faint)
                                .child(avatar(&who, t))
                                .child(format!("{who} · {when}")),
                        )
                    })
                    .when_some(rel.filter(|_| !side), |d, rel| {
                        d.child(
                            div()
                                .text_size(px(11.))
                                .text_color(t.text_faint)
                                .font_family(mono_font_family())
                                .child(rel),
                        )
                    })
                    .child(
                        button("save", format!("Save  {}S", modifier()), t)
                            .when(tab.dirty(), |b| {
                                b.border_color(t.accent).text_color(t.accent)
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.save_active(cx))),
                    ),
            )
            .when(tab.changed_on_disk, |d| {
                d.child(
                    div()
                        .mx(px(14.))
                        .mt(px(8.))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(Rgba { a: 0.12, ..t.info })
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(12.))
                        .child(icon("users", 14., t.info))
                        .child(
                            div()
                                .flex_1()
                                .child("A teammate changed this request. You have unsaved edits."),
                        )
                        .child(
                            button("reload", "Use theirs", t)
                                .on_click(cx.listener(|this, _, _, cx| this.reload_from_disk(cx))),
                        ),
                )
            })
            // Method, URL, Send.
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .px(px(14.))
                    .pt(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .h(px(38.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(if url_focused {
                                t.accent
                            } else {
                                t.border_strong
                            })
                            .bg(t.raised)
                            .child(
                                div()
                                    .id("method")
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .px(px(12.))
                                    .border_r_1()
                                    .border_color(t.border)
                                    .cursor_pointer()
                                    .hover(|s| s.bg(t.hover))
                                    .rounded_l(px(7.))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .font_family(mono_font_family())
                                            .text_size(px(12.5))
                                            .text_color(t.method_color(&method))
                                            .child(method.clone()),
                                    )
                                    .child(icon("chevron-down", 12., t.text_faint))
                                    .on_click(cx.listener(|this, e: &ClickEvent, _, cx| {
                                        this.menu = Some(OpenMenu {
                                            kind: MenuKind::Method,
                                            pos: e.position(),
                                        });
                                        cx.notify()
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_1()
                                    .min_w_0()
                                    .px(px(10.))
                                    .child(self.url_input.clone()),
                            ),
                    )
                    .child(
                        primary("send", if tab.sending { "Sending…" } else { "Send" }, t)
                            .h(px(38.))
                            .px(px(18.))
                            .child(icon("send", 15., t.accent_text))
                            .on_click(cx.listener(|this, _, _, cx| this.send(cx))),
                    ),
            )
            .when(!missing.is_empty(), |d| {
                d.child(
                    div()
                        .id("missing")
                        .mx(px(14.))
                        .mt(px(6.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(11.5))
                        .text_color(t.warning)
                        .cursor_pointer()
                        .child(icon("lock", 12., t.warning))
                        .child(format!(
                            "No value for {} in {}. Click to add it.",
                            missing
                                .iter()
                                .map(|m| format!("{{{{{m}}}}}"))
                                .collect::<Vec<_>>()
                                .join(", "),
                            self.env.clone().unwrap_or_else(|| "any environment".into())
                        ))
                        .on_click(cx.listener(|this, _, _, cx| this.edit_environment(None, cx))),
                )
            })
            // Sub tabs.
            .child(
                div()
                    .flex()
                    .px(px(14.))
                    .mt(px(6.))
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        tab_button(
                            "rt-params",
                            count_label("Params", params_n),
                            self.req_tab == ReqTab::Params,
                            t,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.req_tab = ReqTab::Params;
                            cx.notify()
                        })),
                    )
                    .child(
                        tab_button(
                            "rt-headers",
                            count_label("Headers", headers_n),
                            self.req_tab == ReqTab::Headers,
                            t,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.req_tab = ReqTab::Headers;
                            cx.notify()
                        })),
                    )
                    .child(
                        tab_button(
                            "rt-body",
                            if tab.draft.body.is_empty() {
                                "Body".into()
                            } else {
                                "Body •".into()
                            },
                            self.req_tab == ReqTab::Body,
                            t,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.req_tab = ReqTab::Body;
                            cx.notify()
                        })),
                    )
                    .child(
                        tab_button(
                            "rt-checks",
                            count_label("Checks", tab.draft.expects.len() + tab.draft.sets.len()),
                            self.req_tab == ReqTab::Checks,
                            t,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.req_tab = ReqTab::Checks;
                            cx.notify()
                        })),
                    )
                    .child(
                        tab_button("rt-docs", "Notes".into(), self.req_tab == ReqTab::Docs, t)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.req_tab = ReqTab::Docs;
                                cx.notify()
                            })),
                    ),
            )
            .child(
                div()
                    .id("req-editor")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(editor),
            )
    }

    /// The Checks tab: what to expect from the response, and values to save for later requests.
    fn render_checks_editor(
        &self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = self.checks_input.read(cx).is_focused(window);
        let examples: [(&str, &str); 6] = [
            ("status == 200", "Status code"),
            ("time < 500", "Took under 500 ms"),
            ("$.data[0].id exists", "A JSON value is there"),
            ("$.items.length > 0", "A list isn't empty"),
            ("header content-type contains json", "A header"),
            ("set token = $.access_token", "Save a value as {{token}}"),
        ];
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(14.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child("One check per line. Ricochet runs them after every send, and lines starting with set save a value from the response for the next requests."),
            )
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(6.))
                    .bg(t.raised)
                    .border_1()
                    .border_color(if focused { t.accent } else { t.border })
                    .child(self.checks_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(examples.iter().enumerate().map(|(ix, (code, label))| {
                        let code = code.to_string();
                        div()
                            .id(("check-example", ix))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(5.))
                            .border_1()
                            .border_color(t.border)
                            .bg(t.panel)
                            .cursor_pointer()
                            .hover(|s| s.border_color(t.accent))
                            .child(
                                div()
                                    .font_family(mono_font_family())
                                    .text_size(px(11.5))
                                    .text_color(t.text)
                                    .child(code.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(t.text_faint)
                                    .child(label.to_string()),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.add_check_line(&code, cx);
                            }))
                    })),
            )
    }

    fn render_rows(
        &self,
        is_param: bool,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rows = if is_param {
            &self.params
        } else {
            &self.headers
        };
        let quick = !is_param;
        div()
            .flex()
            .flex_col()
            .p(px(14.))
            .gap(px(0.))
            .child(
                div()
                    .flex()
                    .text_size(px(11.))
                    .text_color(t.text_faint)
                    .pb(px(6.))
                    .child(div().w(px(28.)))
                    .child(
                        div()
                            .flex_1()
                            .child(if is_param { "KEY" } else { "HEADER" }),
                    )
                    .child(div().flex_1().child("VALUE"))
                    .child(div().w(px(28.))),
            )
            .children(rows.iter().enumerate().map(|(ix, r)| {
                let last = ix + 1 == rows.len();
                let kf = r.key.read(cx).is_focused(window);
                let vf = r.value.read(cx).is_focused(window);
                let enabled = r.enabled;
                div()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(t.border)
                    .min_h(px(34.))
                    .child(
                        div()
                            .id(("en", ix + if is_param { 10_000 } else { 0 }))
                            .w(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .when(!last, |d| {
                                d.child(
                                    div()
                                        .size(px(14.))
                                        .rounded(px(3.))
                                        .border_1()
                                        .border_color(if enabled {
                                            t.accent
                                        } else {
                                            t.border_strong
                                        })
                                        .bg(if enabled {
                                            t.accent
                                        } else {
                                            gpui::transparent_black().into()
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(enabled, |d| {
                                            d.child(icon("check", 11., t.accent_text))
                                        }),
                                )
                            })
                            .on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.toggle_row(is_param, ix, cx)
                                }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .px(px(8.))
                            .py(px(6.))
                            .border_l_1()
                            .border_color(if kf { t.accent } else { t.border })
                            .when(!enabled, |d| d.opacity(0.5))
                            .child(r.key.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .px(px(8.))
                            .py(px(6.))
                            .border_l_1()
                            .border_color(if vf { t.accent } else { t.border })
                            .when(!enabled, |d| d.opacity(0.5))
                            .child(r.value.clone()),
                    )
                    .child(div().w(px(28.)).flex().justify_center().when(!last, |d| {
                        d.child(
                            ghost(("rm", ix + if is_param { 10_000 } else { 0 }), t)
                                .size(px(22.))
                                .child(icon("trash", 13., t.text_faint))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.remove_row(is_param, ix, cx)
                                })),
                        )
                    }))
            }))
            .when(quick, |d| {
                let presets = [
                    ("JSON", "Content-Type", "application/json"),
                    ("Bearer token", "Authorization", "Bearer {{token}}"),
                    ("Accept JSON", "Accept", "application/json"),
                ];
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .pt(px(10.))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(t.text_faint)
                                .child("Add:"),
                        )
                        .children(presets.into_iter().enumerate().map(|(i, (label, k, v))| {
                            button(("preset", i), label, t).h(px(24.)).on_click(
                                cx.listener(move |this, _, _, cx| this.add_header(k, v, cx)),
                            )
                        })),
                )
            })
            .when(is_param, |d| {
                d.child(
                    div()
                        .pt(px(10.))
                        .text_size(px(11.5))
                        .text_color(t.text_faint)
                        .child("Params stay in sync with the URL. Use {{name}} for a variable."),
                )
            })
    }

    fn render_body(
        &self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = self.body_input.read(cx).is_focused(window);
        div()
            .flex()
            .flex_col()
            .p(px(14.))
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div().text_size(px(11.5)).text_color(t.text_faint).child(
                            self.active_tab()
                                .and_then(|t| t.draft.header("content-type").map(str::to_string))
                                .unwrap_or_else(|| "No Content-Type header".into()),
                        ),
                    )
                    .child(div().flex_1())
                    .child(
                        button("fmt", "Format JSON", t)
                            .h(px(24.))
                            .on_click(cx.listener(|this, _, _, cx| this.format_body(cx))),
                    )
                    .child(
                        button("ct-json", "Set JSON type", t)
                            .h(px(24.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.add_header("Content-Type", "application/json", cx)
                            })),
                    ),
            )
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(6.))
                    .bg(t.raised)
                    .border_1()
                    .border_color(if focused { t.accent } else { t.border })
                    .text_size(px(12.5))
                    .child(self.body_input.clone()),
            )
    }

    fn render_response(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = self.active_tab().unwrap();
        let wrap = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .bg(t.surface);
        let header = |label: AnyElement| {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(14.))
                .h(px(40.))
                .flex_none()
                .min_w_0()
                .overflow_hidden()
                .border_b_1()
                .border_color(t.border)
                .child(label)
        };

        if tab.sending {
            return wrap
                .child(header(
                    div()
                        .text_color(t.text_muted)
                        .child("Response")
                        .into_any_element(),
                ))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(8.))
                        .text_color(t.text_muted)
                        .child(icon("send", 28., t.accent))
                        .child("Waiting for the server…"),
                );
        }
        match &tab.response {
            None => wrap
                .child(header(
                    div()
                        .text_color(t.text_muted)
                        .child("Response")
                        .into_any_element(),
                ))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(8.))
                        .text_color(t.text_faint)
                        .child(icon("send", 30., t.border_strong))
                        .child(format!(
                            "Press Send or {}Enter to see the response.",
                            modifier()
                        )),
                ),
            Some(Err(e)) => wrap
                .child(header(
                    div()
                        .text_color(t.danger)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Couldn't send")
                        .into_any_element(),
                ))
                .child(
                    div()
                        .p(px(16.))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .p(px(12.))
                                .rounded(px(8.))
                                .bg(Rgba {
                                    a: 0.10,
                                    ..t.danger
                                })
                                .text_color(t.danger)
                                .child(e.clone()),
                        )
                        .child(div().text_size(px(12.)).text_color(t.text_muted).child(
                            "Check the URL and the environment, or whether the server is running.",
                        )),
                ),
            Some(Ok(r)) => {
                let status_c = t.status_color(r.status);
                let body_text = self.response_view.read(cx).text().to_string();
                let code_text = self.code_view.read(cx).text().to_string();
                let code_lang = self.code_lang;
                let n_checks = tab.checks.len();
                let n_passed = tab.checks.iter().filter(|c| c.passed).count();
                let tabs = div()
                    .flex()
                    .items_center()
                    .px(px(14.))
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        tab_button("rs-body", "Body".into(), self.resp_tab == RespTab::Body, t)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.resp_tab = RespTab::Body;
                                cx.notify()
                            })),
                    )
                    .child(
                        tab_button(
                            "rs-headers",
                            count_label("Headers", r.headers.len()),
                            self.resp_tab == RespTab::Headers,
                            t,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.resp_tab = RespTab::Headers;
                            cx.notify()
                        })),
                    )
                    .child(
                        tab_button(
                            "rs-checks",
                            if n_checks == 0 && tab.captured.is_empty() {
                                "Checks".into()
                            } else if n_checks == 0 {
                                format!("Saved {}", tab.captured.len())
                            } else {
                                format!("Checks {n_passed}/{n_checks}")
                            },
                            self.resp_tab == RespTab::Checks,
                            t,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.resp_tab = RespTab::Checks;
                            cx.notify()
                        })),
                    )
                    .child(
                        tab_button("rs-code", "Code".into(), self.resp_tab == RespTab::Code, t)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.resp_tab = RespTab::Code;
                                this.refresh_curl(cx);
                                cx.notify()
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        ghost("copy-resp", t)
                            .child(icon("copy", 14., t.text_muted))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let text = match this.resp_tab {
                                    RespTab::Code => code_text.clone(),
                                    _ => body_text.clone(),
                                };
                                let what = if this.resp_tab == RespTab::Code {
                                    format!("{} code", code_lang.name())
                                } else {
                                    "Response".into()
                                };
                                this.copy_text(text, &what, cx)
                            })),
                    );
                let content: AnyElement = match self.resp_tab {
                    RespTab::Body => div()
                        .p(px(14.))
                        .text_size(px(12.5))
                        .child(self.response_view.clone())
                        .into_any_element(),
                    RespTab::Code => div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .px(px(14.))
                                .pt(px(12.))
                                .children(Lang::ALL.iter().enumerate().map(|(ix, lang)| {
                                    let lang = *lang;
                                    let on = lang == code_lang;
                                    div()
                                        .id(("code-lang", ix))
                                        .px(px(10.))
                                        .py(px(3.))
                                        .rounded(px(12.))
                                        .text_size(px(11.5))
                                        .cursor_pointer()
                                        .border_1()
                                        .border_color(if on { t.accent } else { t.border })
                                        .bg(if on {
                                            Rgba {
                                                a: 0.14,
                                                ..t.accent
                                            }
                                        } else {
                                            t.panel
                                        })
                                        .text_color(if on { t.accent } else { t.text_muted })
                                        .hover(|s| s.border_color(t.accent))
                                        .child(lang.name())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_code_lang(lang, cx)
                                        }))
                                })),
                        )
                        .child(
                            div()
                                .p(px(14.))
                                .text_size(px(12.5))
                                .child(self.code_view.clone()),
                        )
                        .into_any_element(),
                    RespTab::Checks => self.render_check_results(tab, t, cx).into_any_element(),
                    RespTab::Headers => div()
                        .p(px(14.))
                        .flex()
                        .flex_col()
                        .children(r.headers.iter().map(|(k, v)| {
                            div()
                                .flex()
                                .gap(px(12.))
                                .py(px(5.))
                                .border_b_1()
                                .border_color(t.border)
                                .text_size(px(12.))
                                .child(
                                    div()
                                        .w(px(200.))
                                        .flex_none()
                                        .text_color(t.syn_key)
                                        .font_family(mono_font_family())
                                        .child(k.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .text_color(t.text_muted)
                                        .font_family(mono_font_family())
                                        .child(v.clone()),
                                )
                        }))
                        .into_any_element(),
                };
                wrap.child(header(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .flex_1()
                        .min_w_0()
                        .child(div().flex_none().text_color(t.text_muted).child("Response"))
                        .child(
                            div()
                                .px(px(8.))
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(Rgba {
                                    a: 0.14,
                                    ..status_c
                                })
                                .text_color(status_c)
                                .font_weight(FontWeight::BOLD)
                                .font_family(mono_font_family())
                                .text_size(px(12.))
                                .child(format!("{} {}", r.status, r.status_text)),
                        )
                        .when(n_checks > 0, |d| {
                            let all = n_passed == n_checks;
                            let c = if all { t.success } else { t.danger };
                            d.child(
                                div()
                                    .id("checks-pill")
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .px(px(8.))
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .cursor_pointer()
                                    .bg(Rgba { a: 0.14, ..c })
                                    .text_color(c)
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(icon(if all { "check" } else { "x" }, 12., c))
                                    .child(format!("{n_passed}/{n_checks} checks"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.resp_tab = RespTab::Checks;
                                        cx.notify()
                                    })),
                            )
                        })
                        .child(stat("clock", format!("{} ms", r.elapsed_ms), t).flex_none())
                        .child(stat("file", format_size(r.size_bytes), t).flex_none())
                        .child(div().flex_1())
                        .child(
                            div()
                                .min_w_0()
                                .flex_shrink()
                                .text_size(px(11.))
                                .text_color(t.text_faint)
                                .truncate()
                                .font_family(mono_font_family())
                                .child(r.final_url.clone()),
                        )
                        .into_any_element(),
                ))
                .child(tabs)
                .child(
                    div()
                        .id("resp-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(content),
                )
            }
        }
    }

    fn render_check_results(
        &self,
        tab: &Tab,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let has_any = !tab.checks.is_empty() || !tab.captured.is_empty();
        div()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .when(!has_any, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(8.))
                        .py(px(10.))
                        .text_size(px(12.5))
                        .text_color(t.text_muted)
                        .child("This request has no checks yet. Add lines like status == 200 or $.id exists in the request's Checks tab, and they run on every send.")
                        .child(
                            ghost("goto-checks", t)
                                .px(px(10.))
                                .py(px(4.))
                                .border_1()
                                .border_color(t.border)
                                .text_color(t.text)
                                .child("Add checks")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.req_tab = ReqTab::Checks;
                                    cx.notify()
                                })),
                        ),
                )
            })
            .children(tab.checks.iter().map(|c| {
                let col = if c.passed { t.success } else { t.danger };
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(6.))
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .mt(px(2.))
                            .size(px(16.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(Rgba { a: 0.16, ..col })
                            .child(icon(if c.passed { "check" } else { "x" }, 10., col)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .font_family(mono_font_family())
                                    .text_size(px(12.))
                                    .text_color(t.text)
                                    .child(c.check.clone()),
                            )
                            .when_some(
                                if c.passed {
                                    None
                                } else {
                                    Some(c.message.clone().unwrap_or_else(|| {
                                        format!("Got {}", c.actual)
                                    }))
                                },
                                |d, m| {
                                    d.child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(t.danger)
                                            .child(m),
                                    )
                                },
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .max_w(px(220.))
                            .truncate()
                            .font_family(mono_font_family())
                            .text_size(px(11.))
                            .text_color(t.text_faint)
                            .child(c.actual.clone()),
                    )
            }))
            .when(!tab.captured.is_empty(), |d| {
                d.child(
                    div()
                        .pt(px(8.))
                        .text_size(px(11.))
                        .text_color(t.text_faint)
                        .child("SAVED FOR LATER REQUESTS"),
                )
                .children(tab.captured.iter().map(|(k, v)| {
                    let (val, col) = match v {
                        Ok(v) => (v.clone(), t.text_muted),
                        Err(e) => (e.clone(), t.danger),
                    };
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(t.border)
                        .font_family(mono_font_family())
                        .text_size(px(12.))
                        .child(
                            div()
                                .flex_none()
                                .text_color(t.accent)
                                .child(format!("{{{{{k}}}}}")),
                        )
                        .child(div().flex_1().min_w_0().truncate().text_color(col).child(val))
                }))
            })
    }

    // ----- status bar -----

    fn render_statusbar(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let st = &self.sync.status;
        div()
            .h(px(26.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(14.))
            .px(px(12.))
            .bg(t.panel)
            .border_t_1()
            .border_color(t.border)
            .text_size(px(11.5))
            .text_color(t.text_faint)
            .when_some(st.branch.clone(), |d, b| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(icon("branch", 12., t.text_faint))
                        .child(b),
                )
            })
            .when(self.workspace.is_some(), |d| {
                d.child(div().child(st.summary()))
            })
            .when(self.sync.busy, |d| {
                d.child(div().text_color(t.info).child("Syncing…"))
            })
            .child(div().flex_1())
            .child(
                div()
                    .id("layout")
                    .cursor_pointer()
                    .hover(|s| s.text_color(t.text))
                    .child(if self.state.side_by_side {
                        "Layout: side by side"
                    } else {
                        "Layout: stacked"
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_layout(cx))),
            )
            .child(
                div()
                    .id("shortcuts")
                    .cursor_pointer()
                    .hover(|s| s.text_color(t.text))
                    .child("Shortcuts")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_dialog(Dialog::Shortcuts, window, cx)
                    })),
            )
            .child(div().child(t.id.name()))
    }

    // ----- menus -----

    fn render_menu(
        &self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let item = |id: SharedString, label: String, selected: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .h(px(30.))
                .rounded(px(5.))
                .cursor_pointer()
                .text_size(px(12.5))
                .hover(|s| s.bg(t.hover))
                .child(div().w(px(14.)).child(if selected {
                    icon("check", 13., t.accent).into_any_element()
                } else {
                    div().into_any_element()
                }))
                .child(label)
        };
        let mut list = div()
            .id("menu")
            .absolute()
            .min_w(px(200.))
            .p(px(5.))
            .rounded(px(8.))
            .bg(t.raised)
            .border_1()
            .border_color(t.border_strong)
            .shadow_lg()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        match &menu.kind {
            MenuKind::Method => {
                let current = self
                    .active_tab()
                    .map(|t| t.draft.method.clone())
                    .unwrap_or_default();
                for m in METHODS {
                    let m2 = m.to_string();
                    list = list.child(
                        item(
                            SharedString::from(format!("m-{m}")),
                            String::new(),
                            *m == current,
                        )
                        .child(
                            div()
                                .font_family(mono_font_family())
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.method_color(m))
                                .child(m.to_string()),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.set_method(&m2, cx))),
                    );
                }
            }
            MenuKind::Environment => {
                list = list.child(
                    item(
                        "env-none".into(),
                        "No environment".into(),
                        self.env.is_none(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.set_env(None, cx))),
                );
                for e in &self.envs {
                    let e2 = e.clone();
                    list = list.child(
                        item(
                            SharedString::from(format!("env-{e}")),
                            e.clone(),
                            self.env.as_deref() == Some(e),
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.set_env(Some(e2.clone()), cx)),
                        ),
                    );
                }
                list = list.child(div().h(px(1.)).bg(t.border).my(px(4.)));
                list = list.child(
                    item("env-edit".into(), "Edit variables…".into(), false)
                        .on_click(cx.listener(|this, _, _, cx| this.edit_environment(None, cx))),
                );
                list = list.child(
                    item("env-new".into(), "New environment…".into(), false).on_click(cx.listener(
                        |this, _, _, cx| {
                            let mut n = "staging".to_string();
                            let mut i = 2;
                            while this.envs.contains(&n) {
                                n = format!("staging-{i}");
                                i += 1;
                            }
                            this.edit_environment(Some(n), cx)
                        },
                    )),
                );
            }
            MenuKind::Theme => {
                for id in ThemeId::ALL {
                    let swatch = Theme::get(id);
                    list = list.child(
                        item(
                            SharedString::from(format!("theme-{}", id.key())),
                            String::new(),
                            t.id == id,
                        )
                        .child(
                            div()
                                .flex()
                                .child(div().size(px(14.)).rounded_l(px(3.)).bg(swatch.panel))
                                .child(div().size(px(14.)).rounded_r(px(3.)).bg(swatch.accent)),
                        )
                        .child(id.name())
                        .on_click(cx.listener(move |this, _, _, cx| this.set_theme(id, cx))),
                    );
                }
            }
            MenuKind::Workspace => {
                list = list
                    .child(
                        item("ws-new".into(), "New workspace…".into(), false).on_click(
                            cx.listener(|this, _, window, cx| this.show_new_workspace(window, cx)),
                        ),
                    )
                    .child(
                        item("ws-open".into(), "Open folder…".into(), false).on_click(
                            cx.listener(|this, _, window, cx| this.show_open_folder(window, cx)),
                        ),
                    )
                    .child(
                        item("ws-join".into(), "Join a team from GitHub…".into(), false).on_click(
                            cx.listener(|this, _, window, cx| this.show_join_team(window, cx)),
                        ),
                    )
                    .when(self.workspace.is_some(), |l| {
                        l.child(
                            item(
                                "ws-import".into(),
                                "Import Postman or OpenAPI…".into(),
                                false,
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.show_import(window, cx)),
                            ),
                        )
                        .child(
                            item("ws-curl".into(), "Import a curl command…".into(), false)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.show_import_curl(window, cx)
                                })),
                        )
                    })
                    .child(
                        item("ws-sample".into(), "Open a sample workspace".into(), false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.menu = None;
                                this.create_sample_workspace(cx)
                            }),
                        ),
                    );
                let recent: Vec<PathBuf> = self
                    .state
                    .recent
                    .iter()
                    .filter(|p| Some(*p) != self.root().as_ref() && p.is_dir())
                    .take(5)
                    .cloned()
                    .collect();
                if !recent.is_empty() {
                    list = list.child(div().h(px(1.)).bg(t.border).my(px(4.))).child(
                        div()
                            .px(px(10.))
                            .py(px(4.))
                            .child(section_label("Recent", t)),
                    );
                    for (i, p) in recent.into_iter().enumerate() {
                        let label = p
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        list = list.child(
                            item(SharedString::from(format!("ws-r{i}")), label, false).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.menu = None;
                                    this.open_workspace(&p, cx)
                                }),
                            ),
                        );
                    }
                }
            }
            MenuKind::TreeItem(path, is_folder) => {
                let p = path.clone();
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if *is_folder {
                    let p1 = p.clone();
                    let p2 = p.clone();
                    let p3 = p.clone();
                    list = list
                        .child(item("ti-run".into(), "Run folder".into(), false).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.run_folder(Some(p3.clone()), cx)
                            }),
                        ))
                        .child(
                            item("ti-new".into(), "New request here".into(), false).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.menu = None;
                                    this.new_request(Some(p1.clone()), cx)
                                }),
                            ),
                        )
                        .child(
                            item("ti-folder".into(), "New folder here".into(), false).on_click(
                                cx.listener(move |this, _, window, cx| {
                                    this.show_new_folder(p2.clone(), window, cx)
                                }),
                            ),
                        );
                } else {
                    let p1 = p.clone();
                    list = list.child(item("ti-dup".into(), "Duplicate".into(), false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            this.duplicate(&p1, cx)
                        }),
                    ));
                }
                list = list.child(
                    item("ti-del".into(), "Delete…".into(), false)
                        .text_color(t.danger)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_dialog(
                                Dialog::ConfirmDelete {
                                    path: p.clone(),
                                    name: name.clone(),
                                },
                                window,
                                cx,
                            )
                        })),
                );
            }
        }

        // Keep the menu on screen.
        let vp = window.viewport_size();
        let pos = menu.pos;
        let left = (pos.x - px(20.)).min(vp.width - px(240.)).max(px(8.));
        let top = (pos.y + px(12.)).min(vp.height - px(320.)).max(px(8.));
        Some(
            div()
                .id("menu-scrim")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        cx.notify()
                    }),
                )
                .child(list.left(left).top(top))
                .into_any_element(),
        )
    }

    // ----- dialogs -----

    fn render_dialog(
        &self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dialog = self.dialog.as_ref()?;
        let box_ = |title: &str, width: f32| {
            div()
                .id("dialog")
                .w(px(width))
                .max_w(gpui::relative(0.9))
                .flex()
                .flex_col()
                .gap(px(12.))
                .p(px(20.))
                .rounded(px(12.))
                .bg(t.panel)
                .border_1()
                .border_color(t.border_strong)
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_string()),
                )
        };
        let actions = |ok: &'static str, busy: bool, cx: &mut Context<Self>| {
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .pt(px(4.))
                .child(
                    button("cancel", "Cancel", t).on_click(cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        cx.notify()
                    })),
                )
                .child(
                    primary("ok", if busy { "Working…" } else { ok }, t)
                        .on_click(cx.listener(|this, _, _, cx| this.confirm_dialog(cx))),
                )
        };
        let err = |e: &Option<String>| {
            e.clone()
                .map(|e| div().text_size(px(12.)).text_color(t.danger).child(e))
        };
        let hint = |s: &str| {
            div()
                .text_size(px(12.))
                .text_color(t.text_muted)
                .child(s.to_string())
        };
        let labelled = |label: &str,
                        input: gpui::Entity<crate::text_input::TextInput>,
                        window: &mut Window,
                        cx: &mut Context<Self>| {
            let f = input.read(cx).is_focused(window);
            div()
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(t.text_muted)
                        .child(label.to_string()),
                )
                .child(field(t, f).py(px(6.)).child(input))
        };

        let saved = if matches!(dialog, Dialog::Environment { .. }) {
            self.saved_values()
        } else {
            Vec::new()
        };
        let content = match dialog {
            Dialog::ImportCurl { input, error } => box_("Import a curl command", 620.)
                .child(hint("Paste a curl command from your browser's dev tools, the API docs or a teammate."))
                .child(labelled("curl command", input.clone(), window, cx))
                .children(err(error))
                .child(actions("Import", false, cx)),
            Dialog::OpenFolder { input, error } => box_("Open a folder", 560.)
                .child(hint("Any folder of .http files works, including ones made for VS Code's REST Client."))
                .child(labelled("Folder", input.clone(), window, cx))
                .children(err(error))
                .child(div().flex().child(button("browse", "Browse…", t).on_click(cx.listener(|this, _, _, cx| this.browse_for_folder(cx)))))
                .child(actions("Open", false, cx)),
            Dialog::NewWorkspace { name, path, error } => box_("New workspace", 560.)
                .child(labelled("Name", name.clone(), window, cx))
                .child(labelled("Folder", path.clone(), window, cx))
                .child(hint("It starts with a few example requests and a dev environment. You can share it on GitHub from the Team tab."))
                .children(err(error))
                .child(actions("Create", false, cx)),
            Dialog::JoinTeam { url, parent, error, busy } => box_("Join your team", 560.)
                .child(hint("Paste the GitHub repo your team keeps its requests in. Ricochet copies it to your computer and keeps it up to date."))
                .child(labelled("Repo URL", url.clone(), window, cx))
                .child(labelled("Put it in", parent.clone(), window, cx))
                .children(err(error))
                .child(actions("Join", *busy, cx)),
            Dialog::NewFolder { input, .. } => box_("New folder", 420.).child(labelled("Name", input.clone(), window, cx)).child(actions("Create", false, cx)),
            Dialog::ConfirmDelete { name, path } => box_("Delete?", 420.)
                .child(hint(&format!(
                    "{} will be deleted{}. If the workspace is shared, sharing removes it for your team too.",
                    name,
                    if path.is_dir() { " with everything in it" } else { "" }
                )))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(button("cancel", "Cancel", t).on_click(cx.listener(|this, _, _, cx| {
                            this.dialog = None;
                            cx.notify()
                        })))
                        .child(primary("ok", "Delete", t).bg(t.danger).on_click(cx.listener(|this, _, _, cx| this.confirm_dialog(cx)))),
                ),
            Dialog::Environment { env, shared, local } => box_(&format!("Variables: {env}"), 620.)
                .child(hint("One KEY=value per line. Use them anywhere as {{KEY}}."))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(div().flex().items_center().gap(px(6.)).text_size(px(11.5)).text_color(t.text_muted).child(icon("users", 12., t.text_muted)).child(format!("Shared with your team  ·  environments/{env}.env")))
                        .child(div().p(px(8.)).rounded(px(6.)).bg(t.raised).border_1().border_color(if shared.read(cx).is_focused(window) { t.accent } else { t.border_strong }).text_size(px(12.5)).child(shared.clone())),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(div().flex().items_center().gap(px(6.)).text_size(px(11.5)).text_color(t.text_muted).child(icon("lock", 12., t.text_muted)).child(format!("Private to this computer  ·  {env}.local.env (never shared)")))
                        .child(div().p(px(8.)).rounded(px(6.)).bg(t.raised).border_1().border_color(if local.read(cx).is_focused(window) { t.accent } else { t.border_strong }).text_size(px(12.5)).child(local.clone())),
                )
                .child(hint("Private values win over shared ones, so keep CHANGE_ME in the shared file and your real token here."))
                .when(!saved.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(11.5))
                                    .text_color(t.text_muted)
                                    .child(icon("zap", 12., t.text_muted))
                                    .child("Saved from responses (set lines in Checks)  ·  this computer only")
                                    .child(div().flex_1())
                                    .child(
                                        ghost("clear-saved", t)
                                            .px(px(8.))
                                            .h(px(22.))
                                            .text_size(px(11.5))
                                            .text_color(t.text_muted)
                                            .child("Clear")
                                            .on_click(cx.listener(|this, _, _, cx| this.clear_saved_values(cx))),
                                    ),
                            )
                            .child(
                                div()
                                    .id("saved-values")
                                    .max_h(px(120.))
                                    .overflow_y_scroll()
                                    .p(px(8.))
                                    .rounded(px(6.))
                                    .bg(t.raised)
                                    .border_1()
                                    .border_color(t.border)
                                    .font_family(mono_font_family())
                                    .text_size(px(12.))
                                    .children(saved.iter().map(|(k, v)| {
                                        div()
                                            .flex()
                                            .gap(px(8.))
                                            .child(div().flex_none().text_color(t.accent).child(k.clone()))
                                            .child(div().min_w_0().truncate().text_color(t.text_muted).child(v.clone()))
                                    })),
                            ),
                    )
                })
                .child(actions("Save", false, cx)),
            Dialog::Import { input, error } => box_("Import requests", 620.)
                .child(hint("Bring in a Postman collection or environment, or an OpenAPI or Swagger spec (JSON or YAML). Requests land in a new folder, and variables go into your environments without changing values you already have."))
                .child(labelled("File", input.clone(), window, cx))
                .children(err(error))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(button("browse", "Browse…", t).on_click(cx.listener(|this, _, _, cx| this.browse_import_file(cx))))
                        .child(button("curl", "Paste a curl command instead", t).on_click(cx.listener(|this, _, window, cx| this.show_import_curl(window, cx)))),
                )
                .child(actions("Import", false, cx)),
            Dialog::Runner(v) => self.render_runner(v, box_(&format!("Run: {}", v.title), 680.), t, cx),
            Dialog::Shortcuts => {
                let m = modifier();
                let rows = [
                    (format!("{m}Enter"), "Send the request"),
                    (format!("{m}S"), "Save"),
                    (format!("{m}N"), "New request"),
                    (format!("{m}W"), "Close tab"),
                    (format!("{m}L"), "Jump to the URL"),
                    (format!("{m}I"), "Import curl"),
                    (format!("{m}Shift+S"), "Share with team"),
                    (format!("{m}O"), "Open folder"),
                    ("Esc".to_string(), "Close menus and dialogs"),
                ];
                box_("Keyboard shortcuts", 420.)
                    .children(rows.into_iter().map(|(k, v)| {
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(12.5))
                            .child(div().text_color(t.text_muted).child(v))
                            .child(div().px(px(6.)).rounded(px(4.)).bg(t.raised).border_1().border_color(t.border).font_family(mono_font_family()).text_size(px(11.5)).child(k))
                    }))
                    .child(div().flex().justify_end().child(button("close", "Close", t).on_click(cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        cx.notify()
                    }))))
            }
        };

        Some(
            div()
                .id("scrim")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(t.scrim())
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if !matches!(this.dialog, Some(Dialog::JoinTeam { busy: true, .. })) {
                            this.dialog = None;
                            cx.notify()
                        }
                    }),
                )
                .child(content)
                .into_any_element(),
        )
    }

    fn render_runner(
        &self,
        v: &RunnerView,
        frame: Stateful<Div>,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let done = v.items.len();
        let passed = v.items.iter().filter(|i| i.passed()).count();
        let failed = done - passed;
        let total_ms: u128 = v
            .items
            .iter()
            .filter_map(|i| i.response.as_ref())
            .map(|r| r.elapsed_ms)
            .sum();
        let frac = if v.total == 0 {
            1.0
        } else {
            done as f32 / v.total as f32
        };
        let bar_c = if failed > 0 { t.danger } else { t.accent };
        let env = self.env.clone().unwrap_or_else(|| "no environment".into());
        let summary = if v.running {
            format!(
                "Sending {} of {}  ·  {env}",
                (done + 1).min(v.total),
                v.total
            )
        } else if failed == 0 {
            format!("All {done} passed in {total_ms} ms  ·  {env}")
        } else {
            format!("{passed} of {done} passed, {failed} failed  ·  {total_ms} ms  ·  {env}")
        };
        frame
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.5))
                            .text_color(if !v.running && failed > 0 {
                                t.danger
                            } else if !v.running {
                                t.success
                            } else {
                                t.text_muted
                            })
                            .when(!v.running, |d| {
                                d.child(icon(
                                    if failed == 0 { "check" } else { "x" },
                                    13.,
                                    if failed == 0 { t.success } else { t.danger },
                                ))
                            })
                            .child(summary),
                    )
                    .child(
                        div().h(px(6.)).w_full().rounded(px(3.)).bg(t.raised).child(
                            div()
                                .h_full()
                                .w(gpui::relative(frac))
                                .rounded(px(3.))
                                .bg(bar_c),
                        ),
                    ),
            )
            .child(
                div()
                    .id("run-items")
                    .max_h(px(380.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(v.items.iter().enumerate().map(|(ix, item)| {
                        let ok = item.passed();
                        let col = if ok { t.success } else { t.danger };
                        let n_checks = item.checks.len();
                        let n_ok = item.checks.iter().filter(|c| c.passed).count();
                        let why = if let Some(e) = &item.error {
                            Some(e.clone())
                        } else {
                            item.checks.iter().find(|c| !c.passed).map(|c| {
                                format!(
                                    "{}: {}",
                                    c.check,
                                    c.message
                                        .clone()
                                        .unwrap_or_else(|| format!("got {}", c.actual))
                                )
                            })
                        };
                        let status = item.response.as_ref().map(|r| r.status);
                        let ms = item.response.as_ref().map(|r| r.elapsed_ms);
                        div()
                            .id(("run-item", ix))
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .px(px(10.))
                            .py(px(7.))
                            .rounded(px(6.))
                            .bg(t.raised)
                            .border_1()
                            .border_color(t.border)
                            .cursor_pointer()
                            .hover(|s| s.border_color(t.border_strong))
                            .child(
                                div()
                                    .mt(px(2.))
                                    .size(px(16.))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .bg(Rgba { a: 0.16, ..col })
                                    .child(icon(if ok { "check" } else { "x" }, 10., col)),
                            )
                            .child(method_badge(&item.method, t, 44.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .text_color(t.text)
                                            .child(item.name.clone()),
                                    )
                                    .when_some(why, |d, w| {
                                        d.child(
                                            div().text_size(px(11.5)).text_color(t.danger).child(w),
                                        )
                                    }),
                            )
                            .when(n_checks > 0, |d| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(11.))
                                        .text_color(t.text_faint)
                                        .child(format!("{n_ok}/{n_checks} checks")),
                                )
                            })
                            .when_some(status, |d, s| {
                                let c = t.status_color(s);
                                d.child(
                                    div()
                                        .flex_none()
                                        .font_family(mono_font_family())
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(c)
                                        .child(s.to_string()),
                                )
                            })
                            .when_some(ms, |d, ms| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .w(px(56.))
                                        .text_right()
                                        .text_size(px(11.))
                                        .text_color(t.text_faint)
                                        .child(format!("{ms} ms")),
                                )
                            })
                            .on_click(cx.listener(move |this, _, _, cx| this.open_run_item(ix, cx)))
                    }))
                    .when(v.running && done < v.total, |d| {
                        d.child(
                            div()
                                .px(px(10.))
                                .py(px(7.))
                                .rounded(px(6.))
                                .border_1()
                                .border_color(t.border)
                                .text_size(px(12.))
                                .text_color(t.text_faint)
                                .child(format!("{} more to go…", v.total - done)),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .pt(px(4.))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(11.5))
                            .text_color(t.text_faint)
                            .child("Click a request to open it with its response."),
                    )
                    .child(
                        button("close", if v.running { "Stop" } else { "Close" }, t).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.dialog = None;
                                cx.notify()
                            }),
                        ),
                    )
                    .when(!v.running, |d| {
                        d.child(
                            primary("rerun", "Run again", t)
                                .on_click(cx.listener(|this, _, _, cx| this.rerun(cx))),
                        )
                    }),
            )
    }

    fn render_toasts(&self, t: &Theme) -> impl IntoElement {
        div()
            .absolute()
            .bottom(px(38.))
            .right(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(self.toasts.iter().map(|toast| {
                let (c, ic) = match toast.kind {
                    ToastKind::Success => (t.success, "check"),
                    ToastKind::Error => (t.danger, "x"),
                    ToastKind::Info => (t.info, "users"),
                };
                div()
                    .max_w(px(380.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(12.))
                    .py(px(9.))
                    .rounded(px(8.))
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.border_strong)
                    .shadow_lg()
                    .child(div().w(px(3.)).h(px(18.)).rounded_full().bg(c))
                    .child(icon(ic, 15., c))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .child(toast.text.clone()),
                    )
            }))
    }
}

fn stat(ic: &str, text: String, t: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(12.))
        .text_color(t.text_muted)
        .child(icon(ic, 12., t.text_faint))
        .child(text)
}

fn count_label(label: &str, n: usize) -> String {
    if n == 0 {
        label.to_string()
    } else {
        format!("{label} ({n})")
    }
}

fn subtree_matches(nodes: &[Node], filter: &str) -> bool {
    nodes.iter().any(|n| match n {
        Node::Folder { name, children, .. } => {
            name.to_lowercase().contains(filter) || subtree_matches(children, filter)
        }
        Node::Request { name, method, .. } => {
            name.to_lowercase().contains(filter) || method.to_lowercase().contains(filter)
        }
    })
}

fn commit_row(c: &sync::Commit, t: &Theme, incoming: bool) -> Div {
    let files = c
        .files
        .iter()
        .filter(|f| f.ends_with(".http"))
        .map(|f| {
            f.rsplit('/')
                .next()
                .unwrap_or(f)
                .trim_end_matches(".http")
                .to_string()
        })
        .collect::<Vec<_>>();
    div()
        .flex()
        .gap(px(9.))
        .when(incoming, |d| {
            d.p(px(8.)).rounded(px(8.)).bg(Rgba { a: 0.10, ..t.info })
        })
        .child(avatar(&c.author, t))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(c.author.clone()),
                        )
                        .child(div().text_color(t.text_faint).child(c.when.clone())),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(t.text_muted)
                        .truncate()
                        .child(c.subject.clone()),
                )
                .when(!files.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(t.text_faint)
                            .truncate()
                            .font_family(mono_font_family())
                            .child(files.join(", ")),
                    )
                }),
        )
}
