use crate::{
    account::Field,
    screens::group,
    shell::Studio,
    storage::{BOARD, Column, TOUR},
    ui::*,
};
use anyhow::{Result, ensure};
use gpui::{prelude::*, *};
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
struct DragCard {
    id: String,
    title: String,
    column: usize,
}
impl Render for DragCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        panel()
            .w(px(248.))
            .p(px(14.))
            .shadow_lg()
            .bg(glass(FIELD, 0.97))
            .border_color(glass(BLUE, 0.55))
            .child(bold(self.title.clone(), 13., TEXT).truncate())
    }
}
impl Studio {
    pub fn resume_welcome(&mut self) {
        self.welcome = self
            .state
            .store
            .get(TOUR, "")
            .is_empty()
            .then(std::time::Instant::now);
    }
    pub fn finish_welcome(&mut self) {
        if let Err(e) = self.state.store.put(TOUR, "1") {
            self.state.status = e.to_string();
        }
        self.welcome = None;
    }
    pub fn welcome_panel(&self, cx: &Context<Self>) -> Div {
        let en = crate::locale::english();
        let elapsed = self.welcome.map_or(1., |at| at.elapsed().as_secs_f32());
        let enter = |d: Div, delay: f32| {
            let t = ease_out((elapsed - delay) / 0.16);
            d.relative().top(px(10. * (1. - t))).opacity(t)
        };
        let highlights = [
            (
                glyph!("cpu"),
                "מהירות טבעית עם Rust ו־GPUI",
                "Native Rust + GPUI speed",
            ),
            (
                glyph!("activity"),
                "",
                "25–35 MB ultra-low private memory footprint",
            ),
            (
                glyph!("shield-check"),
                "פרופיל מוצפן · בדיקות אבטחה לפי דרישה",
                "Encrypted profile · On-demand security checks",
            ),
        ];
        center()
            .absolute()
            .inset_0()
            .occlude()
            .bg(crate::ui::frost())
            .child(
                panel()
                    .w(px(464.))
                    .max_w(relative(0.94))
                    .items_center()
                    .p(px(28.))
                    .gap(px(18.))
                    .shadow_lg()
                    .bg(glass(PANEL, 0.98))
                    .border_color(glass(BLUE, 0.28))
                    .child(enter(
                        center()
                            .size(px(80.))
                            .rounded(px(18.))
                            .shadow(vec![BoxShadow {
                                inset: false,
                                color: glass(BLUE, 0.22).into(),
                                offset: point(px(0.), px(3.)),
                                blur_radius: px(52.),
                                spread_radius: px(3.),
                            }])
                            .child(self.logo(80.)),
                        0.,
                    ))
                    .child(enter(
                        col()
                            .items_center()
                            .gap(px(4.))
                            .child(label(
                                if en {
                                    "Welcome to"
                                } else {
                                    "ברוכים הבאים אל"
                                },
                                13.,
                                MUTED,
                            ))
                            .child(bold("R&A Studio Velocity", 24., TEXT)),
                        0.05,
                    ))
                    .child(
                        col().w_full().gap(px(8.)).children(
                            highlights
                                .into_iter()
                                .enumerate()
                                .map(|(i, (ic, he, eng))| {
                                    enter(
                                        div().child(
                                            row()
                                                .h(px(42.))
                                                .px(px(14.))
                                                .gap(px(10.))
                                                .justify_end()
                                                .bg(glass(FIELD, 0.74))
                                                .id(("welcome-highlight", i))
                                                .hover(|d| {
                                                    d.bg(glass(FIELD, 0.95))
                                                        .border_color(glass(BLUE, 0.32))
                                                })
                                                .border_1()
                                                .border_color(paint(LINE))
                                                .rounded(px(13.))
                                                .when(en || i != 1, |d| {
                                                    d.child(label(
                                                        if en { eng } else { he },
                                                        13.,
                                                        TEXT,
                                                    ))
                                                })
                                                .when(!en && i == 1, |d| {
                                                    d.child(
                                                        row()
                                                            .gap(px(4.))
                                                            .child(label("בלבד", 13., TEXT))
                                                            .child(label("25–35 MB", 13., TEXT))
                                                            .child(label(
                                                                "צריכת זיכרון אולטרה-נמוכה של",
                                                                13.,
                                                                TEXT,
                                                            )),
                                                    )
                                                })
                                                .child(icon(ic, 16., BLUE)),
                                        ),
                                        0.1 + i as f32 * 0.055,
                                    )
                                }),
                        ),
                    )
                    .child(
                        enter(
                            center()
                                .w_full()
                                .h(px(40.))
                                .rounded(px(10.))
                                .bg(paint(BLUE))
                                .child(bold(
                                    if en {
                                        "Get Started"
                                    } else {
                                        "התחל לעבוד"
                                    },
                                    14.,
                                    CANVAS,
                                )),
                            0.28,
                        )
                        .id("start-studio")
                        .cursor_pointer()
                        .hover(|d| d.opacity(0.88))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.finish_welcome();
                            cx.notify()
                        })),
                    ),
            )
    }
    pub fn new_card(&self, cx: &Context<Self>) -> Div {
        let names = ["לביצוע", "בתהליך", "הושלם"];
        let field = |i: usize| {
            row()
                .id(("choose-column", i))
                .justify_end()
                .px(px(10.))
                .h(px(28.))
                .gap(px(12.))
                .rounded(px(6.))
                .when(i == self.state.draft_column, |d| d.bg(glass(BLUE, 0.14)))
                .cursor_pointer()
                .hover(|d| d.bg(paint(BORDER)))
                .child(label(
                    names[i],
                    12.,
                    if i == self.state.draft_column {
                        BLUE
                    } else {
                        TEXT
                    },
                ))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.state.draft_column = i;
                    s.state.column_menu = false;
                    cx.notify()
                }))
        };
        col()
            .relative()
            .p(px(16.))
            .gap(px(12.))
            .bg(paint(PANEL))
            .flex_shrink_0()
            .border_b_1()
            .border_color(paint(BORDER))
            .child(
                row()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        col()
                            .relative()
                            .child(
                                row()
                                    .id("card-column")
                                    .px(px(10.))
                                    .gap(px(14.))
                                    .h(px(28.))
                                    .rounded(px(7.))
                                    .border_1()
                                    .border_color(paint(BORDER))
                                    .bg(paint(FIELD))
                                    .cursor_pointer()
                                    .child(icon(
                                        if self.state.column_menu {
                                            glyph!("chevron-up")
                                        } else {
                                            glyph!("chevron-down")
                                        },
                                        12.,
                                        TEXT,
                                    ))
                                    .child(label(names[self.state.draft_column], 12., TEXT))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.state.column_menu = !s.state.column_menu;
                                        cx.notify()
                                    })),
                            )
                            .when(self.state.column_menu, |d| {
                                d.child(deferred(
                                    popover()
                                        .absolute()
                                        .top(px(34.))
                                        .right_0()
                                        .w(px(116.))
                                        .children((0..3).map(field)),
                                ))
                            }),
                    )
                    .children([(true, "קוד"), (false, "פתק")].map(|(code, title)| {
                        let active = code == self.state.code;
                        chip(
                            if code {
                                glyph!("code-xml")
                            } else {
                                glyph!("file-code-2")
                            },
                            title,
                            false,
                        )
                        .id(title)
                        .h(px(28.))
                        .rounded(px(6.))
                        .when(active, |d| d.bg(paint(0x1d2937)).border_color(paint(BLUE)))
                        .cursor_pointer()
                        .hover(|d| d.border_color(paint(BLUE)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.state.code = code;
                            cx.notify()
                        }))
                    })),
            )
            .child(self.input(Field::Title, "כותרת משימה או פתק...", cx))
            .when(!self.state.code, |d| {
                d.child(
                    row().gap(px(5.)).children(
                        [
                            glyph!("bold"),
                            glyph!("italic"),
                            glyph!("underline"),
                            glyph!("code-xml"),
                            glyph!("block"),
                        ]
                        .into_iter()
                        .zip(crate::editor::MARKS)
                        .enumerate()
                        .map(|(index, (symbol, mark))| {
                            center()
                                .id(("card-format", index))
                                .size(px(29.))
                                .rounded(px(7.))
                                .bg(paint(FIELD))
                                .hover(|d| d.bg(paint(BORDER)))
                                .cursor_pointer()
                                .child(icon(symbol, 15., TEXT))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.state.input = Some(Field::Body);
                                    let mut result = Ok(());
                                    s.state.with_editor(Field::Body, |e| {
                                        result = e.wrap(mark);
                                    });
                                    if result.is_err() {
                                        s.state.status =
                                            crate::locale::localized("חריגה ממגבלת התווים".into())
                                                .to_string();
                                    }
                                    cx.notify();
                                }))
                        }),
                    ),
                )
            })
            .child(self.input(
                Field::Body,
                if self.state.code {
                    "הדבק קטע קוד..."
                } else {
                    "כתוב הערה קצרה..."
                },
                cx,
            ))
            .child(
                row()
                    .gap(px(8.))
                    .mt(px(4.))
                    .child(
                        center()
                            .id("save-card")
                            .px(px(16.))
                            .h(px(32.))
                            .rounded(px(8.))
                            .bg(paint(BLUE))
                            .child(bold(
                                if self.live.editing.is_some() {
                                    "שמירה"
                                } else {
                                    "הוסף כרטיס"
                                },
                                12.,
                                CANVAS,
                            ))
                            .cursor_pointer()
                            .hover(|d| d.bg(paint(HOVER)))
                            .active(|d| d.opacity(0.8))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.save_card();
                                cx.notify()
                            })),
                    )
                    .child(self.action("cancel-card", "ביטול", cx, |s, _| {
                        s.composer = false;
                        s.state.input = None;
                        s.live.editing = None
                    })),
            )
    }
    // Update only the changed record, retaining optional fields from older clients.
    fn update_board(
        &mut self,
        op: impl FnOnce(&mut Vec<Value>, u64) -> Result<Value>,
    ) -> Result<()> {
        let store = &mut self.state.store;
        let mut data: Vec<Value> = match store.prefs.get(BOARD) {
            None => Vec::new(),
            Some(Value::String(s)) => serde_json::from_str(s)?,
            Some(v) => serde_json::from_value(v.clone())?,
        };
        ensure!(data.len() == store.cards.len(), "Invalid board");
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
        let changed = op(&mut data, now)?;
        let m = json!({"type":"BOARD_SYNC","timestamp":now,"action":"upsert","card":changed});
        ensure!(crate::engine::protocol::valid(&m), "כרטיס גדול מדי");
        store.put(BOARD, &serde_json::to_string(&data)?)?;
        self.send(m);
        Ok(())
    }
    pub fn save_card(&mut self) {
        let title = self.state.draft_title.trim().to_string();
        if title.is_empty() {
            self.state.status = "נדרשת כותרת".into();
            return;
        }
        let body = self.state.draft_body.trim().to_string();
        let author = self.state.name();
        let code = self.state.code;
        let column = ["todo", "in_progress", "done"][self.state.draft_column];
        let edited = self.live.editing.clone();

        let result = self.update_board(move |list, now| {
            let mut value = if let Some(id) = edited {
                let old = list
                    .iter_mut()
                    .find(|x| x["id"] == id)
                    .ok_or_else(|| anyhow::anyhow!("הכרטיס כבר לא קיים"))?;
                old.clone()
            } else {
                json!({"id":format!("card-{now}-{}",uuid::Uuid::new_v4()),"column":"todo"})
            };
            value["column"] = json!(column);
            value["title"] = json!(title);
            value["body"] = json!(body);
            value["author"] = json!(author);
            value["updatedAt"] = json!(now);
            value["kind"] = json!(if code { "code" } else { "note" });
            if code {
                value["language"] = json!("ts");
            } else if let Some(obj) = value.as_object_mut() {
                obj.remove("language");
            }
            if let Some(old) = list.iter_mut().find(|v| v["id"] == value["id"]) {
                *old = value.clone()
            } else {
                list.insert(0, value.clone())
            }
            Ok(value)
        });
        if let Err(e) = result {
            self.state.status = e.to_string();
            return;
        }
        self.live.editing = None;
        self.state.clear_card_history();
        self.state.draft_title.clear();
        self.state.draft_body.clear();
        self.state.input = None;
        self.composer = false;
    }
    pub fn card_columns(&self, window: &Window, cx: &Context<Self>) -> Div {
        let names = if crate::locale::english() {
            ["To do", "In progress", "Done"]
        } else {
            ["לביצוע", "בתהליך", "הושלם"]
        };
        let mut board = row().flex_1().min_h_0().p(px(16.)).gap(px(16.));
        for i in (0..3).rev() {
            let count = self
                .state
                .store
                .cards
                .iter()
                .filter(|c| {
                    matches!(
                        (&c.column, i),
                        (Column::Todo, 0) | (Column::InProgress, 1) | (Column::Done, 2)
                    )
                })
                .count();
            let mut column = panel()
                .id(("column", i))
                .h_full()
                .min_w_0()
                .flex_1()
                .p(px(12.))
                .gap(px(12.))
                .overflow_y_scroll()
                .drag_over::<DragCard>(move |d, drag, _, _| {
                    if drag.column != i {
                        d.border_color(paint(BLUE)).bg(glass(ACTIVE, 0.33))
                    } else {
                        d
                    }
                })
                .on_drop(cx.listener(move |v, drag: &DragCard, _, cx| {
                    if drag.column == i {
                        return;
                    }
                    let result = v.update_board(|list, now| {
                        let item = list
                            .iter_mut()
                            .find(|e| e["id"] == drag.id)
                            .ok_or_else(|| anyhow::anyhow!("card"))?;
                        item["column"] = json!(["todo", "in_progress", "done"][i]);
                        item["updatedAt"] = json!(now);
                        Ok(item.clone())
                    });
                    if let Err(e) = result {
                        v.state.status = e.to_string()
                    }
                    cx.notify();
                }))
                .child(
                    row()
                        .gap(px(8.))
                        .child(mono(count.to_string(), 11., SUBTLE))
                        .child(div().flex_1())
                        .child(bold(names[i], 13., TEXT))
                        .child(dot([MUTED, BLUE, GREEN][i], 7.)),
                );
            for (index, card) in self.state.store.cards.iter().enumerate() {
                let target = match card.column {
                    Column::Todo => 0,
                    Column::InProgress => 1,
                    Column::Done => 2,
                };
                if target != i {
                    continue;
                }
                let drag = DragCard {
                    id: card.id.clone(),
                    title: card.title.clone(),
                    column: i,
                };
                let id = card.id.clone();
                let edit = id.clone();
                column = column.child(
                    group()
                        .flex_shrink_0()
                        .id(("card", index))
                        .bg(paint(FIELD))
                        .cursor_pointer()
                        .child(bold(card.title.clone(), 13., TEXT).max_w_full().truncate())
                        .child(div().w_full().min_w_0().text_size(px(12.)).whitespace_normal()
                            .when(crate::locale::english(), |d| d.text_left())
                            .when(!crate::locale::english(), |d| d.text_right())
                            .when(matches!(card.kind, crate::storage::Kind::Code), |d| d.font_family("Consolas").text_left().child(card.body.clone()))
                            .when(!matches!(card.kind, crate::storage::Kind::Code), |d| d.child(crate::feedback::preview::preview(&card.body, window))))
                        .child(row().gap(px(4.)).child(self.copy(("copy",index),card.body.clone(),cx)).child(self.action(("edit-card",index),"עריכה",cx,move|s,_|{if let Some(c)=s.state.store.cards.iter().find(|c|c.id==edit){s.state.column_menu=false;s.state.draft_column=i;s.state.draft_title=c.title.clone();s.state.draft_body=c.body.clone();s.state.code=matches!(c.kind,crate::storage::Kind::Code);s.state.clear_card_history();s.live.editing=Some(edit.clone());s.composer=true;s.state.input=Some(Field::Title)}})).child(self.action(("delete-card",index),"מחיקה",cx,move|s,_|{s.record(json!({"type":"BOARD_SYNC","timestamp":crate::engine::protocol::now(),"action":"delete","cardId":id}));}))).on_drag(drag, |d, _, _, cx| cx.new(|_| d.clone()))
                        .with_animation(SharedString::from(format!("kanban-card-{}",card.id)), Animation::new(std::time::Duration::from_millis(140)), |d,t| d.relative().top(px(5. * (1.-ease_out(t)))).opacity(0.55+0.45*ease_out(t))),
                );
            }
            if count == 0 {
                column = column.child(
                    center()
                        .h(px(96.))
                        .border_dashed()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(paint(LINE))
                        .child(label("גרור כרטיסים לכאן", 12., SUBTLE)),
                )
            }
            board = board.child(column);
        }
        board
    }
}
