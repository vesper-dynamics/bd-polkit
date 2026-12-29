//! Native GPUI prompt. No input field for secrets or real account selection.
use bd_gui::{
    ButtonVariant, Icon, Role, badge, button, button_variant, card, col, color, divider_h,
    drag_spacer, icon_button, resize_grips, row, section_label, titlebar_shell,
};
use bd_polkit::{
    fixture::Fixture,
    model::{Outcome, Prompt, Snapshot},
};
use gpui::{Context, Div, IntoElement, Window, div, prelude::*, px};
use std::time::Duration;

pub struct Authentication {
    fixture: Fixture,
    snapshot: Snapshot,
    selected: Option<u32>,
    reviewed: Option<Prompt>,
}
impl Authentication {
    pub fn new(fixture: Fixture, cx: &mut Context<Self>) -> Self {
        let snapshot = fixture.model.snapshot();
        let selected = snapshot
            .prompt
            .as_ref()
            .and_then(|p| p.identities.first().copied());
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                if weak
                    .update(cx, |v, cx| {
                        let next = v.fixture.model.snapshot();
                        if next != v.snapshot {
                            v.selected = next
                                .prompt
                                .as_ref()
                                .and_then(|p| p.identities.first().copied());
                            v.reviewed = None;
                            v.snapshot = next;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            fixture,
            snapshot,
            selected,
            reviewed: None,
        }
    }
    fn chrome(&self, w: &Window) -> Div {
        let client = matches!(w.window_decorations(), gpui::Decorations::Client { .. });
        titlebar_shell()
            .child(
                row()
                    .h_full()
                    .px_3()
                    .gap_2()
                    .child(div().text_color(color(Role::Accent)).child("◆"))
                    .child("Baby Dragon Authentication")
                    .when(client, |d| {
                        d.on_mouse_down(gpui::MouseButton::Left, |e, w, _| {
                            if e.click_count == 2 {
                                w.zoom_window()
                            } else {
                                w.start_window_move()
                            }
                        })
                        .on_mouse_down(gpui::MouseButton::Right, |e, w, _| {
                            w.show_window_menu(e.position)
                        })
                    }),
            )
            .child(drag_spacer(client))
            .when(client, |d| {
                d.child(
                    icon_button("auth-close", Icon::Close, "Close fixture", false)
                        .on_click(|_, w, _| w.remove_window()),
                )
            })
    }
    fn panel(&self, cx: &mut Context<Self>) -> Div {
        let body = if let Some(prompt) = self.snapshot.prompt.as_ref() {
            let prompt = prompt.clone();
            let mut identity_buttons = row().gap_2();
            for uid in &prompt.identities {
                let uid = *uid;
                let label = if uid == 1000 {
                    "Dragon (fixture)"
                } else {
                    "Visitor (fixture)"
                };
                identity_buttons = identity_buttons.child(
                    button(
                        if uid == 1000 {
                            "identity-dragon"
                        } else {
                            "identity-visitor"
                        },
                        label,
                        self.selected == Some(uid),
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.selected = Some(uid);
                        v.reviewed = None;
                        cx.notify();
                    })),
                );
            }
            let reviewing = self.reviewed.as_ref() == Some(&prompt);
            col().gap_4()
                .child(section_label("Mock action"))
                .child(div().text_size(px(17.)).child(prompt.message.clone()))
                .child(div().text_color(color(Role::Muted)).text_size(px(12.)).child(prompt.action.clone()))
                .child(section_label("Synthetic identity"))
                .child(identity_buttons)
                .child(div().p_3().bg(bd_gui::canvas_bg()).rounded(px(7.)).text_color(color(Role::Muted))
                    .child(if reviewing {
                        "You reviewed the fixture challenge. Acknowledgement will end the request with a mock error, not grant authorization."
                    } else {
                        "No password or authentication helper is available. Review the challenge only to exercise the agent lifecycle."
                    }))
                .child(row().gap_2().justify_end()
                    .child(button_variant("cancel", "Cancel", ButtonVariant::Secondary).on_click(cx.listener(|v,_,_,cx| {
                        if let Some(prompt) = &v.snapshot.prompt { v.fixture.model.cancel(prompt); }
                        cx.notify();
                    })))
                    .child(button_variant("review-confirm", if reviewing { "Acknowledge fixture" } else { "Review challenge" }, ButtonVariant::Primary)
                        .on_click(cx.listener(|v,_,_,cx| {
                            if let Some(prompt) = v.snapshot.prompt.clone() {
                                if v.reviewed.as_ref() == Some(&prompt) {
                                    if let Some(uid) = v.selected { v.fixture.model.acknowledge(&prompt, uid); }
                                } else {
                                    v.reviewed = Some(prompt);
                                }
                            }
                            cx.notify();
                        }))))
                .child(button_variant("authority-cancel", "Simulate authority cancellation", ButtonVariant::Secondary).on_click(cx.listener(|v,_,_,cx| {
                    v.fixture.cancel_from_authority(); cx.notify();
                })))
        } else {
            let (title, text) = match self.snapshot.outcome {
                Some(Outcome::AcknowledgedFixture) => (
                    "Fixture reviewed",
                    "The mock agent returned a failure. No identity was authenticated and no privilege was granted.",
                ),
                Some(Outcome::Cancelled) => (
                    "Request cancelled",
                    "The mock authority received a cancellation. Nothing was authorized.",
                ),
                Some(Outcome::TimedOut) => (
                    "Request expired",
                    "The synthetic challenge timed out. Nothing was authorized.",
                ),
                None => (
                    "Waiting for fixture",
                    "The private mock authority is preparing a synthetic request.",
                ),
            };
            col()
                .gap_4()
                .child(div().text_size(px(21.)).child(title))
                .child(div().text_color(color(Role::Muted)).child(text))
                .child(
                    button_variant(
                        "new-request",
                        "New synthetic request",
                        ButtonVariant::Secondary,
                    )
                    .on_click(cx.listener(|v, _, _, cx| {
                        if !v.fixture.busy() {
                            v.fixture.begin();
                        }
                        cx.notify();
                    })),
                )
        };
        card()
            .p_6()
            .gap_5()
            .w_full()
            .max_w(px(520.))
            .child(div().text_size(px(27.)).child("Authentication request"))
            .child(badge("DEVELOPMENT FIXTURE ONLY", true))
            .child(body)
    }
}
impl gpui::Render for Authentication {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(bd_gui::canvas_bg())
            .text_color(color(Role::Body))
            .child(self.chrome(w))
            .child(divider_h())
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .id("auth-body")
                    .overflow_y_scroll()
                    .child(
                        div()
                            .w_full()
                            .min_h(px(490.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .p_6()
                            .child(self.panel(cx)),
                    ),
            )
            .child(divider_h())
            .child(
                row()
                    .px_4()
                    .py_2()
                    .child(
                        div()
                            .flex_1()
                            .text_color(color(Role::Muted))
                            .child("Private mock D-Bus · no credentials · no elevated commands"),
                    )
                    .child(badge("NO REAL AUTH", false)),
            )
            .children(resize_grips(w))
    }
}
