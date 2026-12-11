//! Khung "Hỏi AI": người dùng hỏi bằng lời, trợ lý tự tìm trong dữ liệu trên máy rồi trả lời.
//!
//! - Lần đầu mở là màn hình thiết lập: chọn nhà cung cấp, nhập khoá API và tên mô hình, đọc và
//!   đồng ý với cảnh báo dữ liệu. Chưa đồng ý thì không có gì được gửi đi.
//! - Mọi lời gọi mạng chạy trên Tokio (`spawn_bg`), giao diện chỉ nhận kết quả về.
//! - Phần lõi (công cụ đọc dữ liệu, gọi nhà cung cấp) nằm ở `app::ai`.

use gpui::prelude::*;
use gpui::{
    AnyElement, AsyncApp, Context, Entity, FontWeight, MouseButton, Render, ScrollHandle,
    SharedString, Subscription, Window, div, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::text::TextView;

use crate::app::ai::{self, AiConfig, AiSession, ClaudeLevel, Provider};
use crate::app::{AppStore, spawn_bg};
use crate::i18n::{Lang, t};
use crate::ui::common::modal_backdrop;
use crate::ui::icons::{IconKind, icon};
use crate::ui::theme::{Palette, hexa};

#[derive(Clone, Copy, PartialEq)]
enum Role {
    User,
    Assistant,
    Error,
}

struct ChatItem {
    role: Role,
    text: String,
}

pub struct AiPanelView {
    store: Entity<AppStore>,
    question_input: Entity<InputState>,
    key_input: Entity<InputState>,
    model_input: Entity<InputState>,
    cfg: AiConfig,
    key_present: bool,
    /// Đang ở màn hình thiết lập (lần đầu, hoặc khi bấm nút bánh răng).
    setup_open: bool,
    consent: bool,
    setup_error: String,
    session: Option<AiSession>,
    items: Vec<ChatItem>,
    /// Các bước trợ lý đang làm cho câu hỏi hiện tại ("Tìm tin nhắn …").
    progress: Vec<String>,
    busy: bool,
    scroll: ScrollHandle,
    was_open: bool,
    _subs: Vec<Subscription>,
}

impl AiPanelView {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lang = store.read(cx).lang();
        let question_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t(
                lang,
                "Hỏi về tin nhắn, tệp, hoặc nhờ tóm tắt…",
                "Ask about messages, files, or request a summary…",
            ))
        });
        let key_input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(t(lang, "Dán khoá API vào đây", "Paste your API key here"))
        });
        let model_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t(lang, "Tên mô hình", "Model name"))
        });
        let sub_q = cx.subscribe_in(
            &question_input,
            window,
            |this, _inp, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.send(window, cx);
                } else {
                    cx.notify();
                }
            },
        );
        let sub_k = cx.subscribe(&key_input, |_this, _, _ev: &InputEvent, cx| cx.notify());
        let sub_m = cx.subscribe(&model_input, |_this, _, _ev: &InputEvent, cx| cx.notify());
        Self {
            store,
            question_input,
            key_input,
            model_input,
            cfg: AiConfig::default(),
            key_present: false,
            setup_open: true,
            consent: false,
            setup_error: String::new(),
            session: None,
            items: Vec::new(),
            progress: Vec::new(),
            busy: false,
            scroll: ScrollHandle::new(),
            was_open: false,
            _subs: vec![sub_q, sub_k, sub_m],
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.was_open = false;
        self.store.update(cx, |s, cx| {
            s.ai_open = false;
            cx.notify();
        });
    }

    /// Nạp cấu hình và trạng thái khoá mỗi lần mở (đọc keyring/tệp trên luồng nền).
    fn reload(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let loaded = spawn_bg(async move {
                tokio::task::spawn_blocking(|| {
                    let cfg = ai::load_config();
                    let present = ai::has_key(cfg.provider);
                    (cfg, present)
                })
                .await
                .ok()
            })
            .await
            .ok()
            .flatten();
            let Some((cfg, present)) = loaded else { return };
            let _ = this.update(cx, |view, cx| {
                view.setup_open = !(cfg.enabled && present);
                view.consent = cfg.enabled;
                view.cfg = cfg;
                view.key_present = present;
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_provider(&mut self, provider: Provider, window: &mut Window, cx: &mut Context<Self>) {
        if self.cfg.provider == provider {
            return;
        }
        // Giữ lại tên mô hình đang gõ cho nhà cung cấp cũ trước khi đổi.
        let typed = self.model_input.read(cx).value().trim().to_string();
        if !typed.is_empty() {
            self.cfg.set_model(&typed);
        }
        self.cfg.provider = provider;
        self.key_present = false;
        self.setup_error.clear();
        let model = self.cfg.model();
        self.model_input
            .update(cx, |st, cx| st.set_value(model, window, cx));
        self.key_input
            .update(cx, |st, cx| st.set_value("", window, cx));
        cx.notify();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let present = spawn_bg(async move {
                tokio::task::spawn_blocking(move || ai::has_key(provider))
                    .await
                    .unwrap_or(false)
            })
            .await
            .unwrap_or(false);
            let _ = this.update(cx, |view, cx| {
                if view.cfg.provider == provider {
                    view.key_present = present;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn open_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.cfg.model();
        self.model_input
            .update(cx, |st, cx| st.set_value(model, window, cx));
        self.setup_error.clear();
        self.setup_open = true;
        cx.notify();
    }

    fn save_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.store.read(cx).lang();
        let key = self.key_input.read(cx).value().trim().to_string();
        let model = self.model_input.read(cx).value().trim().to_string();
        if !self.consent {
            self.setup_error = t(
                lang,
                "Hãy đánh dấu đồng ý ở trên trước khi bật.",
                "Tick the consent box above before turning this on.",
            )
            .to_string();
            cx.notify();
            return;
        }
        if key.is_empty() && !self.key_present {
            self.setup_error =
                t(lang, "Chưa nhập khoá API.", "No API key entered.").to_string();
            cx.notify();
            return;
        }
        if model.is_empty() && self.cfg.provider != Provider::Claude {
            self.setup_error = t(
                lang,
                "Chưa nhập tên mô hình.",
                "No model name entered.",
            )
            .to_string();
            cx.notify();
            return;
        }
        if self.cfg.provider != Provider::Claude {
            self.cfg.set_model(&model);
        }
        self.cfg.enabled = true;
        let cfg = self.cfg.clone();
        self.key_input
            .update(cx, |st, cx| st.set_value("", window, cx));
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                tokio::task::spawn_blocking(move || -> Result<(), String> {
                    if !key.is_empty() {
                        zalo_app::ai_keys::set(cfg.provider.key(), &key)?;
                    }
                    ai::save_config(&cfg)
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(()) => {
                        view.key_present = true;
                        view.setup_open = false;
                        view.setup_error.clear();
                        // Đổi nhà cung cấp hoặc mô hình thì bắt đầu cuộc trò chuyện mới.
                        view.session = None;
                    }
                    Err(e) => view.setup_error = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Tắt AI và xoá khoá của nhà cung cấp đang chọn khỏi kho khoá hệ thống.
    fn disable_and_forget(&mut self, cx: &mut Context<Self>) {
        self.cfg.enabled = false;
        self.consent = false;
        self.session = None;
        self.items.clear();
        self.progress.clear();
        let cfg = self.cfg.clone();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                tokio::task::spawn_blocking(move || -> Result<(), String> {
                    zalo_app::ai_keys::set(cfg.provider.key(), "")?;
                    ai::save_config(&cfg)
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                view.key_present = false;
                view.setup_open = true;
                view.setup_error = res.err().unwrap_or_default();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn pick_level(&mut self, level: ClaudeLevel, cx: &mut Context<Self>) {
        if self.cfg.claude_level == level {
            return;
        }
        self.cfg.claude_level = level;
        let cfg = self.cfg.clone();
        spawn_bg(async move {
            let _ = tokio::task::spawn_blocking(move || ai::save_config(&cfg)).await;
        });
        cx.notify();
    }

    fn new_chat(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.session = None;
        self.items.clear();
        self.progress.clear();
        cx.notify();
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.setup_open {
            return;
        }
        let question = self.question_input.read(cx).value().trim().to_string();
        if question.is_empty() {
            return;
        }
        self.question_input
            .update(cx, |st, cx| st.set_value("", window, cx));
        self.items.push(ChatItem {
            role: Role::User,
            text: question.clone(),
        });
        self.progress.clear();
        self.busy = true;
        self.scroll.scroll_to_bottom();
        cx.notify();

        let provider = self.cfg.provider;
        let mut session = self
            .session
            .take()
            .unwrap_or_else(|| AiSession::new(provider, self.cfg.model()));
        // Claude chọn mô hình theo mức cho TỪNG câu hỏi; các trường hợp khác dùng mô hình đã cấu hình.
        let use_levels = self.cfg.claude_uses_levels();
        let level = self.cfg.claude_level;
        if !use_levels {
            session.model = self.cfg.model();
        }
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let handle = spawn_bg(async move {
            let key = tokio::task::spawn_blocking(move || zalo_app::ai_keys::get(provider.key()))
                .await
                .ok()
                .flatten();
            let Some(key) = key else {
                return (
                    session,
                    Err("Chưa có khoá API. Mở phần thiết lập để nhập khoá.".to_string()),
                );
            };
            if use_levels {
                let picked = if level == ClaudeLevel::Auto {
                    ai::route_claude(&key, &question).await
                } else {
                    level
                };
                session.model = picked.model().to_string();
                let _ = tx.send(format!("Mức {} · {}", picked.label(), picked.model()));
            }
            ai::ask(session, key, question, move |line| {
                let _ = tx.send(line);
            })
            .await
        });

        // Dòng tiến trình: hiện từng bước trợ lý đang đọc gì.
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            while let Some(line) = rx.recv().await {
                let alive = this.update(cx, |view, cx| {
                    view.progress.push(line);
                    view.scroll.scroll_to_bottom();
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let outcome = handle.await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.progress.clear();
                match outcome {
                    Ok((session, Ok(answer))) => {
                        view.session = Some(session);
                        view.items.push(ChatItem {
                            role: Role::Assistant,
                            text: answer,
                        });
                    }
                    Ok((session, Err(e))) => {
                        view.session = Some(session);
                        view.items.push(ChatItem {
                            role: Role::Error,
                            text: e,
                        });
                    }
                    Err(e) => view.items.push(ChatItem {
                        role: Role::Error,
                        text: format!("Tác vụ bị gián đoạn: {e}"),
                    }),
                }
                view.scroll.scroll_to_bottom();
                cx.notify();
            });
        })
        .detach();
    }

    fn render_setup(&self, lang: Lang, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut chips = div().flex().flex_wrap().gap(px(8.0));
        for p in Provider::ALL {
            let active = self.cfg.provider == p;
            let view = cx.entity().clone();
            chips = chips.child(
                div()
                    .id(SharedString::from(format!("ai-provider-{}", p.key())))
                    .px(px(12.0))
                    .py(px(7.0))
                    .rounded(px(9.0))
                    .border_1()
                    .border_color(if active { pal.accent } else { pal.border })
                    .bg(if active { pal.accent_soft } else { pal.surface2 })
                    .text_size(px(12.5))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if active { pal.accent_fg } else { pal.text })
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        view.update(cx, |this, cx| this.pick_provider(p, window, cx));
                    })
                    .child(p.label()),
            );
        }

        let label = |text: &'static str| {
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(pal.text2)
                .child(text)
        };
        let field = |input: &Entity<InputState>| {
            div()
                .px(px(10.0))
                .py(px(4.0))
                .rounded(px(9.0))
                .bg(pal.surface2)
                .border_1()
                .border_color(pal.border)
                .child(Input::new(input).appearance(false))
        };

        let key_hint = if self.key_present {
            t(
                lang,
                "Đã có khoá được lưu cho nhà cung cấp này. Để trống nếu muốn giữ nguyên.",
                "A key is already saved for this provider. Leave blank to keep it.",
            )
        } else {
            t(
                lang,
                "Khoá chỉ được lưu trong kho khoá của hệ điều hành trên máy này.",
                "The key is stored only in this computer's OS keychain.",
            )
        };
        let model_hint = match self.cfg.provider {
            Provider::Claude => t(
                lang,
                "Claude chọn mô hình theo mức ngay trong khung hỏi: Nhanh (Haiku 5.5), Thường (Sonnet 5.5), Khó (Opus 5.5), hoặc Tự động để app tự xếp mức theo câu hỏi.",
                "Claude picks a model by level right in the chat: Fast (Haiku 5.5), Normal (Sonnet 5.5), Hard (Opus 5.5), or Auto to let the app choose per question.",
            ),
            Provider::OpenAi | Provider::Gemini => t(
                lang,
                "Nhập đúng tên mô hình mà khoá của bạn dùng được (xem trên trang của nhà cung cấp).",
                "Enter the exact model name your key can use (see the provider's site).",
            ),
        };

        let view_consent = cx.entity().clone();
        let consent_on = self.consent;
        let consent_row = div()
            .id("ai-consent")
            .flex()
            .items_start()
            .gap(px(10.0))
            .p(px(12.0))
            .rounded(px(11.0))
            .bg(hexa(0xf59e0b, if pal.is_dark { 0.12 } else { 0.10 }))
            .border_1()
            .border_color(hexa(0xf59e0b, 0.35))
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                view_consent.update(cx, |this, cx| {
                    this.consent = !this.consent;
                    this.setup_error.clear();
                    cx.notify();
                });
            })
            .child(
                div()
                    .mt(px(1.0))
                    .size(px(18.0))
                    .rounded(px(5.0))
                    .border_1()
                    .border_color(if consent_on { pal.accent } else { pal.muted })
                    .bg(if consent_on { pal.accent } else { pal.surface })
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .when(consent_on, |el| el.child(icon(IconKind::Check, 12.0, pal.accent_ink))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(px(12.5))
                    .text_color(pal.text)
                    .child(t(
                        lang,
                        "Tôi hiểu rằng khi tôi hỏi, những tin nhắn và tệp liên quan tới câu hỏi (kể cả tin của người khác gửi cho tôi) sẽ được gửi tới nhà cung cấp AI tôi chọn, và việc dùng khoá API có thể tốn phí. Trợ lý chỉ đọc, không gửi tin thay tôi. Hội thoại đã ẩn bằng mã PIN không được đưa cho AI.",
                        "I understand that when I ask a question, the messages and files relevant to it (including messages other people sent me) are sent to the AI provider I choose, and that using my API key may cost money. The assistant only reads; it never sends messages for me. Conversations hidden with a PIN are never given to the AI.",
                    )),
            );

        let view_save = cx.entity().clone();
        let view_off = cx.entity().clone();
        let can_disable = self.key_present || self.cfg.enabled;

        let mut col = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(pal.text2)
                    .child(t(
                        lang,
                        "Trợ lý AI giúp bạn tìm lại tin nhắn, tệp và tóm tắt hội thoại bằng cách hỏi bằng lời. Tính năng này mặc định tắt và dùng khoá API của chính bạn.",
                        "The AI assistant helps you find messages and files and summarize conversations by asking in plain language. It is off by default and uses your own API key.",
                    )),
            )
            .child(label(t(lang, "Nhà cung cấp", "Provider")))
            .child(chips)
            .child(label(t(lang, "Khoá API", "API key")))
            .child(field(&self.key_input))
            .child(div().text_size(px(11.5)).text_color(pal.muted).child(key_hint))
            .child(label(t(lang, "Mô hình", "Model")))
            .when(self.cfg.provider != Provider::Claude, |el| {
                el.child(field(&self.model_input))
            })
            .child(div().text_size(px(11.5)).text_color(pal.muted).child(model_hint))
            .child(consent_row);

        if !self.setup_error.is_empty() {
            col = col.child(
                div()
                    .text_size(px(12.5))
                    .text_color(pal.danger)
                    .child(self.setup_error.clone()),
            );
        }

        let mut actions = div().flex().items_center().justify_between().gap(px(10.0));
        actions = actions.child(if can_disable {
            div()
                .id("ai-disable")
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(9.0))
                .border_1()
                .border_color(pal.border)
                .text_size(px(12.5))
                .text_color(pal.danger)
                .cursor_pointer()
                .hover(move |s| s.bg(pal.surface2))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    view_off.update(cx, |this, cx| this.disable_and_forget(cx));
                })
                .child(t(lang, "Tắt AI và xoá khoá", "Turn off and delete key"))
                .into_any_element()
        } else {
            div().into_any_element()
        });
        actions = actions.child(
            div()
                .id("ai-save")
                .px(px(16.0))
                .py(px(8.0))
                .rounded(px(9.0))
                .bg(pal.accent)
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(pal.accent_ink)
                .cursor_pointer()
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    view_save.update(cx, |this, cx| this.save_setup(window, cx));
                })
                .child(t(lang, "Lưu và bật", "Save and turn on")),
        );
        col.child(actions).into_any_element()
    }

    fn render_chat(&self, lang: Lang, pal: Palette) -> AnyElement {
        let mut col = div().flex().flex_col().gap(px(10.0));
        if self.items.is_empty() && !self.busy {
            let hint = |text: &'static str| {
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .bg(pal.surface2)
                    .text_size(px(12.5))
                    .text_color(pal.text2)
                    .child(text)
            };
            col = col
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(pal.muted)
                        .child(t(lang, "Bạn có thể hỏi ví dụ:", "You can ask, for example:")),
                )
                .child(hint(t(
                    lang,
                    "Hôm nay nhóm công việc bàn những gì, có việc nào giao cho tôi không?",
                    "What did the work group discuss today, and was anything assigned to me?",
                )))
                .child(hint(t(
                    lang,
                    "Tìm tin nhắn nói về báo giá trong tháng này.",
                    "Find messages about the quotation from this month.",
                )))
                .child(hint(t(
                    lang,
                    "Ai đang chờ tôi trả lời trong các tin chưa đọc?",
                    "Who is waiting for my reply among unread messages?",
                )));
        }
        for (i, item) in self.items.iter().enumerate() {
            let (bg, fg, align_end) = match item.role {
                Role::User => (pal.mine, pal.text, true),
                Role::Assistant => (pal.surface2, pal.text, false),
                Role::Error => (hexa(0xef4444, 0.12), pal.danger, false),
            };
            let body: AnyElement = if item.role == Role::Assistant {
                TextView::markdown(
                    SharedString::from(format!("ai-answer-{i}")),
                    item.text.clone(),
                )
                .selectable(true)
                .text_size(px(13.5))
                .text_color(fg)
                .into_any_element()
            } else {
                div().child(item.text.clone()).into_any_element()
            };
            let bubble = div()
                .max_w(px(560.0))
                .min_w(px(0.0))
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(12.0))
                .bg(bg)
                .text_size(px(13.5))
                .text_color(fg)
                .child(body);
            let mut row = div().w_full().flex();
            if align_end {
                row = row.justify_end();
            }
            col = col.child(row.child(bubble));
        }
        if self.busy {
            let mut box_ = div()
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(12.0))
                .bg(pal.surface2)
                .flex()
                .flex_col()
                .gap(px(4.0))
                .text_size(px(12.5))
                .text_color(pal.muted);
            for line in &self.progress {
                box_ = box_.child(div().child(format!("• {line}")));
            }
            box_ = box_.child(div().child(t(lang, "Đang suy nghĩ…", "Thinking…")));
            col = col.child(div().w_full().flex().child(box_));
        }
        col.into_any_element()
    }
}

impl Render for AiPanelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, lang, pal) = {
            let s = self.store.read(cx);
            (
                s.ai_open,
                s.lang(),
                crate::ui::theme::palette(&s.shell_settings.theme),
            )
        };
        if !open {
            self.was_open = false;
            return div().into_any_element();
        }
        if !self.was_open {
            self.was_open = true;
            self.reload(cx);
        }

        let vp = window.viewport_size();
        let card_w = (f32::from(vp.width) - 28.0).clamp(380.0, 680.0);
        let card_h = (f32::from(vp.height) - 48.0).clamp(420.0, 760.0);

        let view_close_bg = cx.entity().clone();
        let view_close = cx.entity().clone();
        let view_setup = cx.entity().clone();
        let view_new = cx.entity().clone();
        let view_send = cx.entity().clone();

        let subtitle = if self.setup_open {
            t(lang, "Thiết lập", "Setup").to_string()
        } else {
            format!("{} · {}", self.cfg.provider.label(), self.cfg.model_label())
        };
        let head_btn = |id: &'static str, kind: IconKind| {
            div()
                .id(id)
                .size(px(30.0))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(pal.surface2))
                .child(icon(kind, 15.0, pal.text2))
        };
        let mut header_actions = div().flex().items_center().gap(px(4.0));
        if !self.setup_open {
            header_actions = header_actions
                .child(head_btn("ai-new-chat", IconKind::Plus).on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    view_new.update(cx, |this, cx| this.new_chat(cx));
                }))
                .child(head_btn("ai-open-setup", IconKind::Settings).on_click(
                    move |_, window, cx| {
                        cx.stop_propagation();
                        view_setup.update(cx, |this, cx| this.open_setup(window, cx));
                    },
                ));
        }
        header_actions = header_actions.child(head_btn("ai-close", IconKind::Close).on_click(
            move |_, _, cx| {
                cx.stop_propagation();
                view_close.update(cx, |this, cx| this.close(cx));
            },
        ));

        let header = div()
            .px(px(16.0))
            .py(px(12.0))
            .border_b_1()
            .border_color(pal.border)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .min_w(px(0.0))
                    .child(icon(IconKind::Sparkles, 18.0, pal.accent_fg))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(pal.text)
                                    .child(t(lang, "Hỏi AI", "Ask AI")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(pal.muted)
                                    .child(subtitle),
                            ),
                    ),
            )
            .child(header_actions);

        let body = if self.setup_open {
            self.render_setup(lang, pal, cx)
        } else {
            self.render_chat(lang, pal)
        };

        let mut card = div()
            .id("ai-panel-card")
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .w(px(card_w))
            .h(px(card_h))
            .rounded(px(16.0))
            .bg(pal.surface)
            .border_1()
            .border_color(pal.border_strong)
            .shadow_lg()
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .id("ai-panel-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p(px(16.0))
                    .child(body),
            );

        if !self.setup_open && self.cfg.claude_uses_levels() {
            let mut row = div()
                .px(px(14.0))
                .pt(px(8.0))
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(pal.muted)
                        .child(t(lang, "Mức:", "Level:")),
                );
            for lvl in ClaudeLevel::ALL {
                let active = self.cfg.claude_level == lvl;
                let view_lvl = cx.entity().clone();
                row = row.child(
                    div()
                        .id(SharedString::from(format!("ai-level-{}", lvl.key())))
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded_full()
                        .border_1()
                        .border_color(if active { pal.accent } else { pal.border })
                        .bg(if active { pal.accent_soft } else { pal.surface2 })
                        .text_size(px(11.5))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if active { pal.accent_fg } else { pal.text2 })
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            view_lvl.update(cx, |this, cx| this.pick_level(lvl, cx));
                        })
                        .child(lvl.label()),
                );
            }
            card = card.child(row);
        }

        if !self.setup_open {
            let busy = self.busy;
            card = card.child(
                div()
                    .px(px(14.0))
                    .py(px(10.0))
                    .border_t_1()
                    .border_color(pal.border)
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(10.0))
                            .bg(pal.surface2)
                            .border_1()
                            .border_color(pal.border)
                            .child(Input::new(&self.question_input).appearance(false)),
                    )
                    .child(
                        div()
                            .id("ai-send")
                            .size(px(36.0))
                            .rounded(px(10.0))
                            .bg(if busy { pal.surface3 } else { pal.accent })
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .cursor_pointer()
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                view_send.update(cx, |this, cx| this.send(window, cx));
                            })
                            .child(icon(
                                IconKind::Send,
                                16.0,
                                if busy { pal.muted } else { pal.accent_ink },
                            )),
                    ),
            );
        }

        modal_backdrop(
            "ai-panel-backdrop",
            pal,
            move |_, cx| {
                view_close_bg.update(cx, |this, cx| this.close(cx));
            },
            card,
        )
    }
}

pub fn render_ai_panel(view: &Entity<AiPanelView>) -> AnyElement {
    view.clone().into_any_element()
}
