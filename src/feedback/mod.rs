mod preview;
use crate::editor;
mod secret;
pub(crate) mod transport;
mod view;
use crate::{shell::Studio, ui::*};
use editor::{Editor, MARKS};
use gpui::{prelude::*, *};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use transport::{Error, FileInfo, Report};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Category {
    Bug,
    Feature,
    Other,
}
impl Category {
    fn name(self, en: bool) -> &'static str {
        match (self, en) {
            (Self::Bug, true) => "Bug Report",
            (Self::Feature, true) => "Feature Request",
            (Self::Other, true) => "Other",
            (Self::Bug, false) => "דיווח באגים",
            (Self::Feature, false) => "הצעת פיצ'רים",
            (Self::Other, false) => "משהו אחר",
        }
    }
    fn color(self) -> u32 {
        match self {
            Self::Bug => 0xf87171,
            Self::Feature => BLUE,
            Self::Other => 0x94a3b8,
        }
    }
    fn symbol(self) -> Icon {
        match self {
            Self::Bug => glyph!("bug"),
            Self::Feature => glyph!("sparkles"),
            Self::Other => glyph!("message-square-code"),
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Field {
    Title,
    Body,
}
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Reading,
    Sending,
    Sent,
}
pub struct Feedback {
    id: Uuid,
    category: Option<Category>,
    title: Editor,
    body: Editor,
    field: Field,
    files: Vec<FileInfo>,
    hover: Option<usize>,
    preview: bool,
    phase: Phase,
    error: Option<Error>,
    transition: Instant,
    send: async_channel::Sender<Report>,
    cancel: Option<tokio::sync::oneshot::Sender<()>>,
}
impl Drop for Feedback {
    fn drop(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            let _ = cancel.send(());
        }
    }
}
impl Feedback {
    pub(crate) fn focus_editor(&mut self, field: Field) -> Option<&mut Editor> {
        if self.phase != Phase::Idle {
            return None;
        }
        self.field = field;
        Some(self.edit(field))
    }
    fn select(&mut self, c: Option<Category>) {
        self.category = c;
        self.hover = None;
        self.transition = Instant::now();
        self.error = None
    }
    pub(crate) fn edit(&mut self, f: Field) -> &mut Editor {
        match f {
            Field::Body => &mut self.body,
            Field::Title => &mut self.title,
        }
    }
    fn format(&mut self, i: usize) {
        if self.phase != Phase::Idle {
            return;
        }
        self.field = Field::Body;
        self.preview = false;
        self.error = self.body.wrap(MARKS[i]).err()
    }
    fn submit(&mut self) -> Result<(), Error> {
        if self.phase != Phase::Idle {
            return Ok(());
        }
        let Some(category) = self.category else {
            return Ok(());
        };
        transport::validate(&self.title.text, &self.body.text)?;
        if !transport::configured() {
            return Err(Error::Setup);
        }
        self.send
            .try_send(Report {
                category,
                title: self.title.text.clone(),
                body: self.body.text.clone(),
                files: self.files.clone(),
            })
            .map_err(|_| Error::Busy)?;
        self.phase = Phase::Sending;
        Ok(())
    }
}
impl Studio {
    pub(crate) fn open_feedback(&mut self, cx: &mut Context<Self>) {
        if self.feedback.is_some() || self.state.locked() {
            return;
        }
        self.live.focus = None;
        self.state.input = None;
        self.search = false;
        let id = Uuid::new_v4();
        let (send, rx) = async_channel::bounded(1);
        let (cancel, stop) = tokio::sync::oneshot::channel();
        self.feedback = Some(Box::new(Feedback::new(id, send, cancel)));
        cx.notify();
        if !transport::configured() || std::env::args_os().any(|v| v == "--visual-audit") {
            return;
        }
        let handle = self.engine.runtime();
        cx.spawn(async move |this, cx| {
            let (results, events) = async_channel::bounded(1);
            if let Ok(rt) = handle.await {
                rt.spawn(async move {
                    let work = async {
                        let client = match transport::client() {
                            Ok(c) => c,
                            Err(e) => {
                                let _ = results.send(Err(e)).await;
                                return;
                            }
                        };
                        let warm = transport::warm(client.clone());
                        tokio::pin!(warm);
                        let mut warming = true;
                        loop {
                            let report = tokio::select! {
                            _=&mut warm, if warming=>{warming=false;continue},
                            result=rx.recv()=>match result{Ok(r)=>r,Err(_)=>break}
                            };
                            if results
                                .send(transport::deliver(client.clone(), report).await)
                                .await
                                .is_err()
                            {
                                break;
                            }
                        }
                    };
                    tokio::select! {biased; _=stop=>{},_=work=>{}}
                });
            } else {
                let _ = results.send(Err(Error::Busy)).await;
            }
            while let Ok(result) = events.recv().await {
                let ok = result.is_ok();
                if !matches!(
                    this.update(cx, |s, cx| {
                        let Some(f) = s.feedback.as_mut().filter(|f| f.id == id) else {
                            return false;
                        };
                        f.phase = if ok { Phase::Sent } else { Phase::Idle };
                        f.error = result.err();
                        cx.notify();
                        true
                    }),
                    Ok(true)
                ) {
                    break;
                }
                if ok {
                    cx.background_executor()
                        .timer(Duration::from_millis(1450))
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        if s.feedback.as_ref().is_some_and(|f| f.id == id) {
                            s.feedback = None;
                            cx.notify()
                        }
                    });
                    break;
                }
            }
        })
        .detach();
    }
    fn attach(&mut self, paths: Option<Vec<PathBuf>>, cx: &mut Context<Self>) {
        let Some(f) = self.feedback.as_mut().filter(|f| f.phase == Phase::Idle) else {
            return;
        };
        let id = f.id;
        let previous = f.files.clone();
        f.phase = Phase::Reading;
        f.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let paths = match paths {
                Some(p) => p,
                None => rfd::AsyncFileDialog::new()
                    .add_filter(
                        "PNG · JPG · WEBP · GIF · MP4 · WEBM",
                        &["png", "jpg", "jpeg", "webp", "gif", "mp4", "webm"],
                    )
                    .pick_files()
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| p.path().to_owned())
                    .collect(),
            };
            let result = cx
                .background_executor()
                .spawn(async move { transport::add(previous, paths) })
                .await;
            let _ = this.update(cx, |s, cx| {
                if let Some(f) = s.feedback.as_mut().filter(|f| f.id == id) {
                    f.phase = Phase::Idle;
                    match result {
                        Ok(files) => f.files = files,
                        Err(e) => f.error = Some(e),
                    }
                    cx.notify()
                }
            });
        })
        .detach()
    }
    pub(crate) fn feedback_audit(&mut self, name: &str, cx: &mut Context<Self>) {
        self.open_feedback(cx);
        let Some(f) = self.feedback.as_mut() else {
            return;
        };
        if name == "feedback-menu" {
            return;
        }
        f.select(Some(Category::Bug));
        if name == "feedback-form" {
            return;
        }
        if name == "feedback-selection" {
            let _ = f.body.replace(
                if crate::locale::english() {
                    "**Test**"
                } else {
                    "**בדיקה**"
                },
                4096,
            );
            f.field = Field::Body;
            if let Ok(k) = Keystroke::parse("ctrl-a") {
                self.feedback_key(&k, cx);
            }
            return;
        }
        let _ = f.title.replace(
            if crate::locale::english() {
                "Keyboard navigation"
            } else {
                "ניווט באמצעות המקלדת"
            },
            150,
        );
        let _ = f.body.replace(
            if crate::locale::english() {
                "**Search** with `Ctrl+K`\n__Suggestion__: *show recent commands*"
            } else {
                "**חיפוש מהיר** באמצעות `Ctrl+K`\n__הצעה__: *להציג פקודות אחרונות*"
            },
            4096,
        );
        f.select(None);
        f.select(Some(Category::Feature));
        f.preview = true;
    }
    pub(crate) fn feedback_key(&mut self, k: &Keystroke, cx: &mut Context<Self>) {
        let Some(f) = self.feedback.as_mut() else {
            return;
        };
        if k.key == "escape" {
            self.feedback = None;
            cx.notify();
            return;
        }
        if f.phase != Phase::Idle {
            return;
        }
        if f.category.is_none() {
            if let Some(c) = match k.key.as_str() {
                "1" => Some(Category::Bug),
                "2" => Some(Category::Feature),
                "3" => Some(Category::Other),
                _ => None,
            } {
                f.select(Some(c))
            }
        } else if k.key == "tab"
            || (k.key == "enter" && f.field == Field::Title && !k.modifiers.control)
        {
            f.field = if f.field == Field::Title {
                Field::Body
            } else {
                Field::Title
            };
            f.preview = false
        } else if k.modifiers.control && k.key == "enter" {
            f.error = f.submit().err()
        } else if k.modifiers.control
            && let Some(i) = match k.key.as_str() {
                "b" => Some(0),
                "i" => Some(1),
                "u" => Some(2),
                "e" => Some(if k.modifiers.shift { 4 } else { 3 }),
                _ => None,
            }
        {
            f.format(i)
        } else if !(f.preview && f.field == Field::Body) {
            let limit = if f.field == Field::Title { 150 } else { 4096 };
            f.error = f.edit(f.field).key(k, limit, limit == 4096, cx).err()
        }
        cx.notify()
    }
}

impl Feedback {
    fn new(
        id: Uuid,
        send: async_channel::Sender<Report>,
        cancel: tokio::sync::oneshot::Sender<()>,
    ) -> Self {
        Self {
            id,
            category: None,
            title: Editor::default(),
            body: Editor::default(),
            field: Field::Title,
            files: vec![],
            hover: None,
            preview: false,
            phase: Phase::Idle,
            error: None,
            transition: Instant::now(),
            send,
            cancel: Some(cancel),
        }
    }
}

#[cfg(test)]
#[core::prelude::v1::test]
fn changing_category_preserves_draft_and_drop_cancels() {
    let (tx, _) = async_channel::bounded(1);
    let (cancel, mut stop) = tokio::sync::oneshot::channel();
    let mut f = Feedback::new(Uuid::new_v4(), tx, cancel);
    f.select(Some(Category::Bug));
    f.title.replace("כותרת", 150).expect("title");
    f.body.replace("description", 4096).expect("body");
    f.files.push(FileInfo {
        path: "sample.png".into(),
        size: 8,
        mime: "image/png",
    });
    f.select(None);
    f.select(Some(Category::Feature));
    assert_eq!(f.title.text.as_str(), "כותרת");
    assert_eq!(f.body.text.as_str(), "description");
    assert_eq!(f.files.len(), 1);
    drop(f);
    assert!(stop.try_recv().is_ok());
}
