use crate::{
    auth::{Action, Auth},
    screens::group,
    shell::{Page, Studio},
    storage::*,
    ui::*,
};
use anyhow::{Context as _, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::{prelude::*, *};
use std::{path::PathBuf, sync::Arc};
use zeroize::Zeroizing;

#[derive(PartialEq, Eq, Hash, Copy, Clone)]
pub(crate) enum Field {
    Title,
    Body,
    Name,
    Password,
    New,
    Confirm,
    Removal,
}
#[derive(PartialEq, Copy, Clone)]
pub(crate) enum Mode {
    Normal,
    Import,
    Delete,
    Recover,
}
pub struct Account {
    pub store: Store,
    pub(crate) early_access: bool,
    pub(crate) auth: Option<Auth>,
    pub status: String,
    diagnostic: Option<String>,
    show_diagnostic: bool,
    pub busy: bool,
    pub(crate) input: Option<Field>,
    pub draft_title: String,
    pub draft_column: usize,
    pub column_menu: bool,
    volume_drag: Option<u8>,
    pub draft_body: String,
    pub code: bool,
    pub(crate) mode: Mode,
    recovery_code: Option<Zeroizing<String>>,
    username: String,
    remember_login: bool,
    pass: Zeroizing<String>,
    new_pass: Zeroizing<String>,
    removal: Zeroizing<String>,
    confirm: Zeroizing<String>,
    show: Option<Field>,
    pub(crate) language_open: bool,
    profile_choices: Option<Vec<crate::profiles::Choice>>,
    import: Option<PathBuf>,
    avatar: Option<Arc<Image>>,
    banner: Option<Arc<Image>>,
    edits: std::collections::HashMap<Field, crate::editor::Editor>,
}
fn image(value: Option<&str>) -> Option<Arc<Image>> {
    let (head, raw) = value?.split_once(',')?;
    let format = match head {
        "data:image/png;base64" => ImageFormat::Png,
        "data:image/jpeg;base64" => ImageFormat::Jpeg,
        "data:image/webp;base64" => ImageFormat::Webp,
        _ => return None,
    };
    Some(Arc::new(Image::from_bytes(
        format,
        STANDARD.decode(raw).ok()?,
    )))
}
impl Account {
    pub(crate) fn report_error(&mut self, error: &anyhow::Error) {
        use crate::locale::{Message, RetryLogin, retry_login, typed};
        self.show_diagnostic = false;
        if let Some(retry) = error.downcast_ref::<RetryLogin>() {
            self.status = retry_login(retry.0);
            self.diagnostic = None;
            return;
        }
        self.status = typed(Message::ErrorFailed).into();
        self.diagnostic = Some(error.downcast_ref::<std::io::Error>().map_or_else(
            || format!("{} · Operation failed", crate::engine::VERSION),
            |io| {
                format!(
                    "{} · I/O {:?} · OS code {:?}",
                    crate::engine::VERSION,
                    io.kind(),
                    io.raw_os_error()
                )
            },
        ));
    }

    pub fn new() -> Self {
        let mut store = Store::load().unwrap_or_else(|e| fatal(e));
        let mut auth = Auth::open(&store.dir).unwrap_or_else(|e| fatal(e));
        let mut status = String::new();
        if let Some(key) = auth
            .session
            .as_ref()
            .and_then(crate::auth::Session::data_key)
        {
            if let Err(error) = store.enable_password(key) {
                auth.lock().unwrap_or_else(|e| fatal(e));
                status = error.to_string();
            }
        } else if auth.session.is_some() {
            auth.lock().unwrap_or_else(|e| fatal(e));
        }
        let mut state = Self {
            early_access: crate::updater::early_access(&store.dir),
            store,
            auth: Some(auth),
            status: String::new(),
            diagnostic: None,
            show_diagnostic: false,
            busy: false,
            input: None,
            draft_title: String::new(),
            draft_column: 0,
            column_menu: false,
            volume_drag: None,
            draft_body: String::new(),
            code: false,
            mode: Mode::Normal,
            recovery_code: None,
            username: String::new(),
            remember_login: false,
            pass: Default::default(),
            new_pass: Default::default(),
            removal: Default::default(),
            confirm: Default::default(),
            show: None,
            language_open: false,
            profile_choices: None,
            import: None,
            avatar: None,
            banner: None,
            edits: Default::default(),
        };
        if state.locked() {
            state.store.park();
        }
        state.reset_fields();
        state.status = status;
        state.images();
        let name = state.name();
        if !name.is_empty() {
            let _ = crate::profiles::remember_name(&state.store.dir, &name);
        }
        if let Some(msg) = &state.store.warning {
            state.status = msg.clone()
        }
        state
    }
    fn images(&mut self) {
        let id = self
            .auth
            .as_ref()
            .and_then(|a| a.session.as_ref())
            .map(|s| &s.identity);
        self.avatar = image(id.and_then(|i| i.avatar_data_url.as_deref()));
        self.banner = image(id.and_then(|i| i.banner_data_url.as_deref()));
    }
    pub fn locked(&self) -> bool {
        self.auth.as_ref().is_none_or(|a| a.session.is_none())
    }
    fn register(&self) -> bool {
        self.auth.as_ref().is_some_and(|a| a.username.is_none()) && self.mode != Mode::Import
    }
    pub fn name(&self) -> String {
        self.auth
            .as_ref()
            .and_then(|a| a.username.clone())
            .unwrap_or_default()
    }
    pub fn reset_fields(&mut self) {
        self.mode = Mode::Normal;
        self.username = self.name();
        self.show = None;
        self.language_open = false;
        self.profile_choices = None;
        self.column_menu = false;
        self.edits.clear();
        self.volume_drag = None;
        self.remember_login = false;
        self.pass = Default::default();
        self.new_pass = Default::default();
        self.removal = Default::default();
        self.confirm = Default::default();
        self.import = None;
        self.status.clear();
        self.input = if self.locked() {
            Some(if self.register() || self.mode == Mode::Recover {
                Field::Name
            } else {
                Field::Password
            })
        } else {
            None
        };
    }
    pub fn lock(&mut self) -> Result<()> {
        let result = self.auth.as_mut().map_or(Ok(()), Auth::lock);
        self.recovery_code = None;
        self.draft_title.clear();
        self.draft_body.clear();
        self.code = false;
        self.images();
        result
    }
    fn set(&mut self, k: &str, v: &str) -> Result<()> {
        self.store.put(k, v)?;
        Ok(())
    }
    pub fn clear_card_history(&mut self) {
        self.edits.remove(&Field::Title);
        self.edits.remove(&Field::Body);
    }
    pub fn with_editor(&mut self, f: Field, op: impl FnOnce(&mut crate::editor::Editor)) {
        let mut editor = self.edits.remove(&f).unwrap_or_else(|| {
            let mut e = crate::editor::Editor::default();
            e.place_end(self.text(f).len());
            e
        });
        editor.external(self.text(f), op);
        self.edits.insert(f, editor);
    }
    fn text(&mut self, f: Field) -> &mut String {
        match f {
            Field::Title => &mut self.draft_title,
            Field::Body => &mut self.draft_body,
            Field::Name => &mut self.username,
            Field::Password => &mut self.pass,
            Field::New => &mut self.new_pass,
            Field::Confirm => &mut self.confirm,
            Field::Removal => &mut self.removal,
        }
    }
}
fn fatal(e: anyhow::Error) -> ! {
    rfd::MessageDialog::new()
        .set_title("R&A Studio Velocity")
        .set_description(format!(
            "לא ניתן לקרוא את הנתונים המקומיים. הקובץ לא יוחלף.\n{e}"
        ))
        .show();
    std::process::exit(1)
}
impl Studio {
    pub fn avatar(&self, n: f32) -> AnyElement {
        if let Some(im) = &self.state.avatar {
            img(im.clone())
                .size(px(n))
                .rounded(px(n * 0.21))
                .flex_shrink_0()
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else {
            center()
                .size(px(n))
                .rounded(px(8.))
                .bg(paint(0x203044))
                .child(bold(
                    self.state.name().chars().take(2).collect::<String>(),
                    13.,
                    BLUE,
                ))
                .into_any_element()
        }
    }
    pub(crate) fn button(
        &self,
        id: &'static str,
        content: Div,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Context<Self>) -> Result<()> + 'static,
    ) -> Stateful<Div> {
        content
            .id(id)
            .keyboard_control()
            .cursor_pointer()
            .hover(move |s| {
                if matches!(id, "he" | "en") {
                    s.bg(paint(BORDER))
                } else {
                    s.opacity(0.86)
                }
            })
            .active(|s| s.opacity(0.68))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.state.busy {
                    return;
                }
                if !matches!(id, "technical-details" | "copy-diagnostics") {
                    this.state.status.clear();
                }
                if let Err(e) = action(this, cx) {
                    this.state.report_error(&e);
                }
                cx.notify();
            }))
    }
    pub(crate) fn input(&self, f: Field, title: &'static str, cx: &Context<Self>) -> Div {
        let a = &self.state;
        let value = match f {
            Field::Title => &a.draft_title,
            Field::Body => &a.draft_body,
            Field::Name => &a.username,
            Field::Password => &*a.pass,
            Field::New => &*a.new_pass,
            Field::Confirm => &*a.confirm,
            Field::Removal => &*a.removal,
        };
        let secret = matches!(
            f,
            Field::Password | Field::New | Field::Confirm | Field::Removal
        );
        let active = a.input == Some(f);
        let card = matches!(f, Field::Title | Field::Body);
        let inline = !a.locked() && self.page == Page::Settings && a.mode == Mode::Normal;
        let hint = if inline || card || f == Field::Password {
            crate::locale::translate(title)
        } else {
            ""
        };
        let input = row()
            .h(px(match f {
                Field::Title => 36.,
                Field::Body => 78.,
                _ if inline => 36.,
                _ => 44.,
            }))
            .w_full()
            .px(px(12.))
            .rounded(px(12.))
            .bg(paint(if card { FIELD } else { PANEL }))
            .when(card || inline, |d| d.rounded(px(9.)).bg(paint(FIELD)))
            .when(f == Field::Removal, |d| d.bg(glass(0x140b10, 0.65)))
            .border_1()
            .border_color(paint(if active { BLUE } else { BORDER }))
            .when(secret && !inline, |s| {
                s.child(self.button(
                    match f {
                        Field::New => "show-new",
                        Field::Confirm => "show-confirm",
                        _ => "show-pass",
                    },
                    center().size(px(22.)).child(icon(
                        glyph!("eye"),
                        15.,
                        if a.show == Some(f) { BLUE } else { MUTED },
                    )),
                    cx,
                    move |v, _| {
                        v.state.show = if v.state.show == Some(f) {
                            None
                        } else {
                            Some(f)
                        };
                        Ok(())
                    },
                ))
            })
            .when(f == Field::Body, |r| r.py(px(8.)))
            .child(crate::editor::Target::Account(f).surface(
                value,
                hint,
                a.edits.get(&f),
                active,
                crate::editor::Style {
                    multi: f == Field::Body,
                    code: f == Field::Body && a.code,
                    secret: secret && a.show != Some(f),
                    right: !crate::locale::english() && !(card && a.code),
                },
                cx,
            ));
        col()
            .w_full()
            .gap(px(4.))
            .items_end()
            .when(crate::locale::english(), |s| s.items_start())
            .when(!card && !inline, |d| d.child(bold(title, 12., TEXT)))
            .child(input)
    }
    pub fn form_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let k = &event.keystroke;
        let editing = self.composer && self.page == Page::Board && !self.state.locked();
        if !editing && !self.state.locked() && !(self.page == Page::Settings && self.tab == 2) {
            return false;
        }
        if k.modifiers.control && k.key == "k" {
            return false;
        }
        if editing {
            if self.state.input == Some(Field::Body)
                && !self.state.code
                && let Some(index) = crate::editor::markup_shortcut(k)
            {
                self.state.with_editor(Field::Body, |e| {
                    let _ = e.wrap(crate::editor::MARKS[index]);
                });
                return true;
            }
            match k.key.as_str() {
                "escape" => {
                    self.composer = false;
                    self.state.input = None;
                    return true;
                }
                "tab" => {
                    self.state.input = Some(if self.state.input == Some(Field::Title) {
                        Field::Body
                    } else {
                        Field::Title
                    });

                    return true;
                }
                "enter" if self.state.input == Some(Field::Body) && !k.modifiers.control => {
                    self.state.with_editor(Field::Body, |e| {
                        let _ = e.key(k, 10000, true, cx);
                    });
                    return true;
                }
                "enter" => {
                    self.save_card();
                    return true;
                }
                _ => {}
            }
        }
        if k.key == "escape" {
            self.state.reset_fields();
            return true;
        }
        let f = self.state.input.unwrap_or(Field::Name);
        if k.key == "enter" {
            if self.state.register() && f == Field::Name {
                self.state.input = Some(Field::Password);
            } else if self.state.locked() || self.state.mode != Mode::Normal {
                self.submit(cx);
            } else if f == Field::Removal {
                self.prepare_removal();
            } else if f == Field::Name {
                if let Err(e) = self.edit(None) {
                    self.state.status = e.to_string();
                }
            } else {
                self.change(cx);
            }
            return true;
        }
        if k.key == "tab" {
            let fields: &[Field] = if self.state.register() {
                &[Field::Name, Field::Password]
            } else if self.state.locked() || self.state.mode != Mode::Normal {
                &[Field::Password]
            } else {
                &[
                    Field::Name,
                    Field::Password,
                    Field::New,
                    Field::Confirm,
                    Field::Removal,
                ]
            };
            let i = fields.iter().position(|x| Some(*x) == self.state.input);
            self.state.input = Some(
                fields[i.map_or(0, |p| {
                    (p + if k.modifiers.shift {
                        fields.len() - 1
                    } else {
                        1
                    }) % fields.len()
                })],
            );

            return true;
        }
        if self.state.input.is_none() {
            return false;
        }
        self.state.status.clear();
        let limit = match f {
            Field::Name => {
                if self.state.mode == Mode::Recover {
                    96
                } else {
                    32
                }
            }
            Field::Title => 128,
            Field::Body => 10000,
            _ => 1024,
        };
        self.state.with_editor(f, |e| {
            let _ = e.key(k, limit, f == Field::Body, cx);
        });
        true
    }
    fn prepare_removal(&mut self) {
        let password = std::mem::take(&mut self.state.removal);
        self.state.reset_fields();
        self.state.pass = password;
        self.state.mode = Mode::Delete;
        self.state.input = Some(Field::Password)
    }
    fn change(&mut self, cx: &mut Context<Self>) {
        if !crate::vault::equal(
            self.state.new_pass.as_bytes(),
            self.state.confirm.as_bytes(),
        ) {
            self.state.status = "הסיסמאות אינן תואמות".into();
            return;
        }
        let pass = std::mem::take(&mut self.state.new_pass);
        self.run_auth(Action::Change(pass), cx);
    }
    fn submit(&mut self, cx: &mut Context<Self>) {
        let a = match self.state.mode {
            Mode::Import => {
                if let Some(p) = self.state.import.clone() {
                    Action::Import(p)
                } else {
                    return;
                }
            }
            Mode::Delete => Action::Delete,
            Mode::Recover => {
                if !crate::vault::equal(self.state.pass.as_bytes(), self.state.confirm.as_bytes()) {
                    self.state.status = crate::locale::message("recovery.password_mismatch").into();
                    return;
                }
                Action::Recover(Zeroizing::new(std::mem::take(&mut self.state.username)))
            }
            _ if self.state.register() => Action::Register(self.state.username.clone()),
            _ => Action::Login,
        };
        self.run_auth(a, cx);
    }
    fn run_auth(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(mut auth) = self.state.auth.take() else {
            return;
        };
        self.state.busy = true;
        let password = std::mem::take(&mut self.state.pass);
        let changed = matches!(action, Action::Change(_));
        let deleting = matches!(action, Action::Delete);
        if deleting {
            self.stop_session();
        }
        let unlock = matches!(
            action,
            Action::Login | Action::Register(_) | Action::Recover(_)
        );
        let remember = (unlock && self.state.remember_login) || (changed && auth.remember);
        let job = cx.background_spawn(async move {
            auth.remember = false;
            let res = auth.run(action, &password).and_then(|()| {
                if unlock {
                    auth.protect_workspace(&password)?;
                }
                Ok(())
            });
            let fresh = if deleting && res.is_ok() {
                auth.profile()
                    .parent()
                    .and_then(std::path::Path::parent)
                    .map(|root| Store::open(root.to_owned(), None))
            } else {
                None
            };
            (auth, res, fresh)
        });
        cx.spawn(async move |this, cx| {
            let (auth, result, fresh) = job.await;
            let _ = this.update(cx, |v, cx| {
                v.state.auth = Some(auth);
                v.state.busy = false;
                v.state.show = None;
                if std::mem::take(&mut v.pending_session_lock) && !v.state.locked() {
                    v.request_session_lock(cx);
                    return;
                }
                if let Err(e) = result {
                    if deleting {
                        let key = v
                            .state
                            .auth
                            .as_ref()
                            .and_then(|a| a.session.as_ref())
                            .and_then(crate::auth::Session::data_key);
                        if crate::storage::password_protected(&v.state.store.dir).unwrap_or(false)
                            && key.is_some_and(|key| v.state.store.enable_password(key).is_ok())
                        {
                            v.start_storage_writer(cx);
                            v.engine = Self::start_engine(&v.state, cx);
                        }
                    }
                    v.state.report_error(&e);
                    v.state.input = Some(Field::Password);
                    if changed {
                        v.state.confirm = Default::default();
                    }
                } else {
                    let name = v.state.name();
                    if !name.is_empty() {
                        let _ = crate::profiles::remember_name(&v.state.store.dir, &name);
                    }
                    v.state.reset_fields();
                    v.state.images();
                    match fresh {
                        Some(Ok(store)) => v.state.store = store,
                        Some(Err(error)) => v.state.status = error.to_string(),
                        None => {}
                    }
                    if changed {
                        let saved = v.state.auth.as_mut().map(|a| a.remember_device(remember));
                        v.state.status = match saved {
                            Some(Err(error)) => error.to_string(),
                            _ => "הסיסמה שונתה".into(),
                        };
                    } else if v.state.locked() {
                        v.stop_session();
                        v.page = Page::Login;
                    } else {
                        let key = v
                            .state
                            .auth
                            .as_ref()
                            .and_then(|a| a.session.as_ref())
                            .and_then(crate::auth::Session::data_key);
                        if let Err(e) = key
                            .ok_or_else(|| anyhow::anyhow!("missing workspace key"))
                            .and_then(|key| v.state.store.enable_password(key))
                        {
                            let _ = v.state.lock();
                            v.state.report_error(&e);
                            v.page = Page::Login;
                            cx.notify();
                            return;
                        }
                        if let Some(auth) = v.state.auth.as_mut()
                            && let Err(error) = auth.remember_device(remember)
                        {
                            v.state.status = error.to_string();
                        }
                        v.start_storage_writer(cx);
                        v.engine = Self::start_engine(&v.state, cx);
                        v.navigate(Page::Board);
                        v.resume_welcome();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn edit(&mut self, image: Option<(bool, Option<String>)>) -> Result<()> {
        self.state
            .auth
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("SESSION_LOCKED"))?
            .edit(&self.state.username, image)?;
        self.state.reset_fields();
        self.state.images();
        crate::profiles::remember_name(&self.state.store.dir, &self.state.name())?;
        self.state.status = crate::locale::message("accounts.saved").into();
        Ok(())
    }
    fn pick(&mut self, banner: bool) -> Result<()> {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
            .pick_file()
        else {
            return Ok(());
        };
        ensure!(path.metadata()?.len() <= 2621440, "התמונה גדולה מדי");
        let mime = match path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "png" => "png",
            "webp" => "webp",
            _ => "jpeg",
        };
        self.edit(Some((
            banner,
            Some(format!(
                "data:image/{mime};base64,{}",
                STANDARD.encode(std::fs::read(path)?)
            )),
        )))
    }
    fn import_button(&self, cx: &Context<Self>) -> Stateful<Div> {
        self.button(
            "import",
            chip(
                glyph!("upload"),
                crate::locale::message("accounts.import"),
                false,
            )
            .h(px(36.))
            .w_full(),
            cx,
            |v, _| {
                if let Some(file) = rfd::FileDialog::new()
                    .add_filter("R&A", &["rastudio"])
                    .pick_file()
                {
                    v.state.reset_fields();
                    v.state.mode = Mode::Import;
                    v.state.import = Some(file);
                    v.state.input = Some(Field::Password);
                }
                Ok(())
            },
        )
    }
    fn confirmation(&self, cx: &Context<Self>) -> Div {
        let deleting = self.state.mode == Mode::Delete;
        group()
            .w_full()
            .child(bold(
                if deleting {
                    "מחיקת פרופיל"
                } else {
                    "ייבוא פרופיל מוצפן"
                },
                15.,
                TEXT,
            ))
            .child(label(
                if deleting {
                    "הפעולה תמחק את הפרופיל המקומי"
                } else {
                    "לאחר אימות הסיסמה הפרופיל המקומי יוחלף"
                },
                12.,
                MUTED,
            ))
            .child(self.input(Field::Password, "סיסמה", cx))
            .child(
                row()
                    .gap(px(8.))
                    .child(self.button(
                        "cancel-auth",
                        chip(glyph!("x"), "ביטול", false),
                        cx,
                        |v, _| {
                            v.state.reset_fields();
                            Ok(())
                        },
                    ))
                    .child(self.button(
                        "confirm",
                        chip(
                            glyph!("check"),
                            if deleting {
                                "אישור מחיקה"
                            } else {
                                "ייבוא פרופיל מוצפן"
                            },
                            true,
                        ),
                        cx,
                        |v, cx| {
                            v.submit(cx);
                            Ok(())
                        },
                    )),
            )
    }
    fn flag(en: bool) -> Div {
        static FLAGS: [std::sync::OnceLock<Arc<Image>>; 2] =
            [const { std::sync::OnceLock::new() }; 2];
        let data = FLAGS[en as usize].get_or_init(|| {
            Arc::new(Image::from_bytes(
                ImageFormat::Svg,
                if en { glyph!("us") } else { glyph!("il") }.to_vec(),
            ))
        });
        center().w(px(24.)).h(px(16.)).flex_shrink_0().child(
            img(data.clone())
                .w(px(if en { 23. } else { 22. }))
                .h(px(if en { 12. } else { 16. }))
                .object_fit(ObjectFit::Contain),
        )
    }
    pub fn language(&self, cx: &Context<Self>) -> Div {
        let en = crate::locale::english();
        let compact = self.state.locked();
        let open = self.state.language_open;
        let title = if en {
            "English"
        } else if compact {
            "עברית"
        } else {
            "עברית (Hebrew)"
        };
        let trigger = self.button(
            "lang",
            row()
                .w_full()
                .h(px(if compact { 36. } else { 40. }))
                .px(px(12.))
                .gap(px(8.))
                .rounded(px(10.))
                .bg(paint(FIELD))
                .border_1()
                .border_color(paint(LINE))
                .when(compact, |r| r.flex_row_reverse().bg(glass(PANEL, 0.95)))
                .when(!compact && !en, |r| r.flex_row())
                .child(icon(
                    if compact != open {
                        glyph!("chevron-up")
                    } else {
                        glyph!("chevron-down")
                    },
                    12.,
                    MUTED,
                ))
                .child(div().flex_1())
                .child(bold(title, 13., TEXT))
                .child(Self::flag(en)),
            cx,
            |v, _| {
                v.state.language_open = !v.state.language_open;
                Ok(())
            },
        );
        col()
            .relative()
            .w(px(if compact { 116. } else { 320. }))
            .child(trigger)
            .when(open, |s| {
                let mut menu = popover()
                    .absolute()
                    .left_0()
                    .w(px(if compact { 176. } else { 320. }))
                    .when(compact, |d| d.bottom(px(42.)))
                    .when(!compact, |d| d.top(px(46.)));
                for (id, name) in [("he", "עברית (Hebrew)"), ("en", "English")] {
                    menu = menu.child(
                        self.button(
                            id,
                            row()
                                .h(px(36.))
                                .px(px(10.))
                                .gap(px(8.))
                                .rounded(px(8.))
                                .when(en == (id == "en"), |r| {
                                    r.bg(paint(0x1d2937)).child(label("✓", 13., BLUE))
                                })
                                .child(div().flex_1())
                                .child(bold(
                                    if compact && id == "he" {
                                        "עברית"
                                    } else {
                                        name
                                    },
                                    13.,
                                    if en == (id == "en") { BLUE } else { TEXT },
                                ))
                                .child(Self::flag(id == "en")),
                            cx,
                            move |v, _| {
                                v.state.language_open = false;
                                v.state.set(LANGUAGE, id)
                            },
                        ),
                    );
                }
                s.child(deferred(menu))
            })
    }
    fn remember_toggle(&self, login: bool, cx: &Context<Self>) -> Stateful<Div> {
        let checked = if login {
            self.state.remember_login
        } else {
            self.state.auth.as_ref().is_some_and(|a| a.remember)
        };
        let en = crate::locale::english();
        let content = row()
            .w_full()
            .min_h(px(55.))
            .justify_end()
            .when(en, |d| d.flex_row_reverse())
            .px(px(14.))
            .gap(px(10.))
            .bg(paint(PANEL))
            .rounded(px(12.))
            .border_1()
            .border_color(paint(if checked { BLUE } else { LINE }))
            .child(stack(
                crate::locale::message("accounts.remember"),
                crate::locale::message("accounts.remember_detail"),
            ))
            .child(icon(
                if checked {
                    glyph!("check")
                } else {
                    glyph!("square")
                },
                16.,
                if checked { BLUE } else { MUTED },
            ));
        self.button(
            if login {
                "remember-login"
            } else {
                "remember-settings"
            },
            content,
            cx,
            move |v, _| {
                if login {
                    v.state.remember_login = !checked;
                } else if let Some(auth) = v.state.auth.as_mut() {
                    auth.remember_device(!checked)?;
                }
                Ok(())
            },
        )
    }
    pub(crate) fn status_view(&self, cx: &Context<Self>) -> Div {
        use crate::locale::{Message, typed};
        let details = self
            .state
            .diagnostic
            .as_ref()
            .filter(|_| self.state.status == typed(Message::ErrorFailed));
        col()
            .gap(px(4.))
            .child(label(self.state.status.clone(), 12., AMBER).whitespace_normal())
            .when_some(details, |view, details| {
                let copy = details.clone();
                view.child(self.button(
                    "technical-details",
                    center().child(label(typed(Message::ErrorDetails), 12., BLUE)),
                    cx,
                    |studio, _| {
                        studio.state.show_diagnostic = !studio.state.show_diagnostic;
                        Ok(())
                    },
                ))
                .when(self.state.show_diagnostic, |view| {
                    view.child(mono(details.clone(), 11., MUTED))
                        .child(self.button(
                            "copy-diagnostics",
                            center().child(label(typed(Message::ErrorCopy), 12., BLUE)),
                            cx,
                            move |_, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                                Ok(())
                            },
                        ))
                })
            })
    }
    fn change_profile(&mut self, id: Option<uuid::Uuid>, create: bool, cx: &mut Context<Self>) {
        if self.state.busy || !self.state.locked() {
            return;
        }
        self.state.busy = true;
        let current_language = self.state.store.get(LANGUAGE, "he").to_owned();
        let job = cx.background_spawn(async move {
            let home = crate::profiles::home()?;
            let id = if create {
                Some(crate::profiles::create(&home)?)
            } else {
                id
            };
            let dir = crate::profiles::resolved(&home, id)?;
            let mut store = Store::open(dir.clone(), None)?;
            let auth = Auth::open_locked(&dir)?;
            // A locked workspace cannot read its encrypted UI preferences yet.
            if store.get(LANGUAGE, "").is_empty() {
                store.prefs.insert(LANGUAGE.into(), current_language.into());
            }
            store.park();
            crate::profiles::select(&home, id)?;
            let early_access = crate::updater::early_access(&dir);
            Ok::<_, anyhow::Error>((store, auth, early_access))
        });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |studio, cx| {
                studio.state.busy = false;
                match result {
                    Ok((store, auth, early_access)) => {
                        studio.stop_session();
                        studio.state.store = store;
                        studio.state.early_access = early_access;
                        studio.state.auth = Some(auth);
                        studio.state.reset_fields();
                        studio.state.images();
                        studio.schedule_update_check(cx);
                    }
                    Err(error) => studio.state.report_error(&error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn profile_switcher(&self, cx: &Context<Self>) -> Div {
        use crate::locale::{english, message};
        let header = row()
            .w_full()
            .h(px(70.))
            .px(px(14.))
            .gap(px(12.))
            .justify_end()
            .when(english(), |d| d.flex_row_reverse())
            .bg(paint(PANEL))
            .rounded(px(12.))
            .border_1()
            .border_color(paint(LINE))
            .child(icon(glyph!("chevron-down"), 14., MUTED))
            .child(div().flex_1())
            .child(stack(
                &if self.state.name().is_empty() {
                    message("accounts.switch").to_owned()
                } else {
                    self.state.name()
                },
                message("accounts.protected"),
            ))
            .child(self.avatar(40.));
        let mut panel = col().w_full().gap(px(6.)).child(self.button(
            "profile-switcher",
            header,
            cx,
            |studio, cx| {
                if studio.state.profile_choices.take().is_some() {
                    return Ok(());
                }
                studio.state.busy = true;
                let job = cx.background_spawn(async move {
                    crate::profiles::choices(&crate::profiles::home()?)
                });
                cx.spawn(async move |view, cx| {
                    let result = job.await;
                    let _ = view.update(cx, |studio, cx| {
                        studio.state.busy = false;
                        match result {
                            Ok(choices) => studio.state.profile_choices = Some(choices),
                            Err(error) => studio.state.report_error(&error),
                        }
                        cx.notify();
                    });
                })
                .detach();
                Ok(())
            },
        ));
        if let Some(choices) = &self.state.profile_choices {
            let mut list = group()
                .id("profile-list")
                .max_h(px(116.))
                .overflow_y_scroll()
                .p(px(4.));
            for (index, choice) in choices.iter().enumerate() {
                let id = choice.id;
                let name = choice
                    .label
                    .clone()
                    .unwrap_or_else(|| message("accounts.default").into());
                list = list.child(
                    row()
                        .id(("profile-choice", index))
                        .keyboard_control()
                        .h(px(31.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(|s| s.bg(paint(FIELD)))
                        .when(!english(), |d| d.justify_end())
                        .child(label(name, 12., TEXT))
                        .on_click(cx.listener(move |s, _, _, cx| s.change_profile(id, false, cx))),
                );
            }
            panel = panel.child(list);
        }
        panel
    }

    pub fn auth_form(&self, cx: &Context<Self>) -> Div {
        use crate::locale::{english, message};
        let reg = self.state.register();
        let recovering = self.state.mode == Mode::Recover;
        let returning = !reg && !recovering;
        let form = col()
            .w(px(380.))
            .gap(px(12.))
            .items_end()
            .when(english(), |s| s.items_start());
        if self.state.mode == Mode::Import {
            return form.child(self.confirmation(cx));
        }
        form.child(
            col()
                .items_end()
                .when(english(), |s| s.items_start())
                .gap(px(4.))
                .child(if !recovering && !reg && !english() {
                    row()
                        .child(bold(crate::locale::PRODUCT_NAME, 24., TEXT))
                        .child(bold(message("accounts.signin_title"), 24., TEXT))
                } else {
                    bold(
                        message(if recovering {
                            "recovery.restore_title"
                        } else if reg {
                            "accounts.create_title"
                        } else {
                            "accounts.signin_title"
                        }),
                        24.,
                        TEXT,
                    )
                })
                .child(label(
                    message(if recovering {
                        "recovery.restore_detail"
                    } else if reg {
                        "accounts.choose_password"
                    } else {
                        "accounts.signin_detail"
                    }),
                    13.,
                    MUTED,
                )),
        )
        .child(if returning {
            self.profile_switcher(cx)
        } else {
            self.input(
                Field::Name,
                message(if recovering {
                    "recovery.key_label"
                } else {
                    "accounts.name"
                }),
                cx,
            )
        })
        .when(reg && !recovering, |d| d.child(self.profile_switcher(cx)))
        .child(self.input(
            Field::Password,
            message(if recovering {
                "recovery.new_password"
            } else {
                "accounts.password"
            }),
            cx,
        ))
        .when(recovering, |d| {
            d.child(self.input(Field::Confirm, message("recovery.confirm_password"), cx))
        })
        .child(
            row()
                .w_full()
                .gap(px(6.))
                .when(!english(), |d| d.flex_row_reverse())
                .child(div().flex_1().child(self.remember_toggle(true, cx)))
                .when(
                    returning && self.state.auth.as_ref().is_some_and(Auth::has_remembered),
                    |d| {
                        d.child(self.button(
                            "forget-device",
                            chip(glyph!("lock-keyhole"), message("accounts.forget"), false),
                            cx,
                            |v, _| {
                                v.state.remember_login = false;
                                if let Some(auth) = v.state.auth.as_mut() {
                                    auth.forget()?;
                                }
                                v.state.status = message("accounts.forgotten").into();
                                Ok(())
                            },
                        ))
                    },
                ),
        )
        .child(
            self.button(
                "submit",
                chip(
                    glyph!("lock-keyhole"),
                    message(if recovering {
                        "recovery.restore"
                    } else if reg {
                        "accounts.create_title"
                    } else {
                        "accounts.signin"
                    }),
                    true,
                )
                .w_full()
                .h(px(44.))
                .rounded(px(12.)),
                cx,
                |s, cx| {
                    s.submit(cx);
                    Ok(())
                },
            ),
        )
        .child(rule().w_full())
        .child(
            row()
                .w_full()
                .gap(px(8.))
                .when(!english(), |d| d.flex_row_reverse())
                .child(div().flex_1().min_w_0().child(self.import_button(cx)))
                .child(
                    div().flex_1().min_w_0().child(
                        self.button(
                            "recovery-action",
                            chip(
                                glyph!("key-round"),
                                message(if recovering {
                                    "recovery.cancel"
                                } else if returning {
                                    "accounts.recovery"
                                } else {
                                    "accounts.back"
                                }),
                                false,
                            )
                            .w_full()
                            .h(px(36.)),
                            cx,
                            move |s, cx| {
                                if recovering {
                                    s.state.reset_fields();
                                } else if returning {
                                    s.state.reset_fields();
                                    s.state.mode = Mode::Recover;
                                    s.state.username.clear();
                                    s.state.input = Some(Field::Name);
                                } else {
                                    s.change_profile(None, false, cx);
                                }
                                Ok(())
                            },
                        ),
                    ),
                ),
        )
        .when(!recovering, |d| {
            d.child(
                self.button(
                    "new-account",
                    chip(glyph!("plus"), message("accounts.create"), false)
                        .w_full()
                        .h(px(34.)),
                    cx,
                    |s, cx| {
                        s.change_profile(None, true, cx);
                        Ok(())
                    },
                ),
            )
        })
    }

    fn choices(
        &self,
        key: &'static str,
        options: &[(&'static str, &'static str)],
        cx: &Context<Self>,
    ) -> Div {
        let notice = &self.state.store.notice;
        let current = match key {
            "position" => &notice.position,
            "soundPreset" => {
                if notice.sound_preset == "mute" {
                    "mute"
                } else {
                    "mixkit"
                }
            }
            "accentColor" => &notice.accent_color,
            _ => self.state.store.get(
                key,
                match key {
                    THEME => "dark",
                    crate::storage::AUTO_LOCK => "off",
                    "snapshotRetentionCount" => "20",
                    "snapshotRetentionBytes" => "1073741824",
                    _ => "10000",
                },
            ),
        };
        if matches!(key, "position" | "soundPreset" | "accentColor") {
            let mut stack = col().w_full().gap(px(8.));
            for chunk in options.chunks(if key == "accentColor" { 4 } else { 2 }) {
                let mut line = row()
                    .w_full()
                    .gap(px(8.))
                    .when(key == "position", |r| r.flex_row())
                    .when(key != "position", |r| {
                        r.flex_row_reverse()
                            .when(crate::locale::english(), |r| r.flex_row())
                    });
                for &(value, title) in chunk {
                    let active = current == value;
                    let mut base = center()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .gap(px(6.))
                        .h(px(if key == "position" { 76. } else { 40. }))
                        .px(px(10.))
                        .bg(paint(if active { 0x1d2937 } else { FIELD }))
                        .border_1()
                        .border_color(paint(if active { BLUE } else { BORDER }))
                        .rounded(px(10.));
                    if key == "position" {
                        base = base.child(
                            div()
                                .absolute()
                                .w(px(28.))
                                .h(px(10.))
                                .rounded(px(3.))
                                .bg(if active {
                                    paint(BLUE)
                                } else {
                                    rgba(0xffffff33)
                                })
                                .when(value.starts_with("top"), |d| d.top(px(6.)))
                                .when(value.starts_with("bottom"), |d| d.bottom(px(6.)))
                                .when(value.ends_with("left"), |d| d.left(px(6.)))
                                .when(value.ends_with("right"), |d| d.right(px(6.))),
                        )
                    }
                    base =
                        base.child(label(title, 12., if active { BLUE } else { MUTED }).truncate());
                    if key == "accentColor" {
                        base = base.child(dot(notice_color(value), 10.))
                    }
                    if key == "soundPreset" {
                        base = base.child(label(
                            if value == "mute" { "×" } else { "♫" },
                            13.,
                            if active { BLUE } else { MUTED },
                        ))
                    }
                    line = line.child(self.button(value, base, cx, move |v, _| {
                        let mut n = serde_json::to_value(&v.state.store.notice)?;
                        n[key] = value.into();
                        v.state.set(NOTIFY, &n.to_string())
                    }));
                }
                stack = stack.child(line)
            }
            return stack;
        }
        let mut controls = row().flex_wrap().gap(px(8.));
        for &(value, title) in options {
            let active = current == value;
            controls = controls.child(
                self.button(
                    value,
                    center()
                        .h(px(36.))
                        .min_w(px(if key == THEME { 121. } else { 98. }))
                        .px(px(10.))
                        .bg(paint(if active { 0x1d2937 } else { FIELD }))
                        .border_1()
                        .border_color(paint(if active { BLUE } else { BORDER }))
                        .rounded(px(10.))
                        .child(label(title, 12.5, if active { BLUE } else { MUTED })),
                    cx,
                    move |v, cx| {
                        if key == crate::storage::AUTO_LOCK {
                            v.state.set(key, value)?;
                            v.arm_auto_lock(cx);
                            return Ok(());
                        }
                        if key == THEME || key == "pollIntervalMs" {
                            v.state.set(key,value)?;if key=="pollIntervalMs"{v.send(serde_json::json!({"type":"ENGINE_CONFIG","pollIntervalMs":value.parse::<u64>()?}));}return Ok(());
                        }
                        let mut n = serde_json::to_value(&v.state.store.notice)?;
                        n[key] = value.into();
                        v.state.set(NOTIFY, &n.to_string())
                    },
                ),
            );
        }
        controls
    }
    fn toggle(&self, k: &'static str, cx: &Context<Self>) -> Stateful<Div> {
        let on = self.state.store.get(k, "1") == "1";
        self.button(
            k,
            row()
                .w(px(44.))
                .h(px(24.))
                .p(px(2.))
                .rounded_full()
                .bg(paint(if on { BLUE } else { BORDER }))
                .when(!on, |s| s.justify_end())
                .child(dot(0xffffff, 20.)),
            cx,
            move |v, _| v.state.set(k, if on { "0" } else { "1" }),
        )
    }
    fn security_settings(&self, body: Div, cx: &Context<Self>) -> Div {
        let recovery_enabled = self
            .state
            .auth
            .as_ref()
            .and_then(|auth| auth.session.as_ref())
            .is_some_and(|session| session.recovery_enabled());
        body.child(
            panel()
                .overflow_hidden()
                .flex_shrink_0()
                .child(
                    div()
                        .w_full()
                        .h(px(112.))
                        .flex_shrink_0()
                        .overflow_hidden()
                        .relative()
                        .bg(paint(FIELD))
                        .when_some(self.state.banner.clone(), |r, i| {
                            r.child(
                                img(i)
                                    .absolute()
                                    .inset_0()
                                    .size_full()
                                    .object_fit(ObjectFit::Cover)
                                    .rounded_t(px(15.)),
                            )
                        })
                        .child(
                            row()
                                .absolute()
                                .top(px(10.))
                                .when(crate::locale::english(), |d| d.right(px(12.)))
                                .when(!crate::locale::english(), |d| d.left(px(12.)))
                                .gap(px(6.))
                                .when(self.state.banner.is_some(), |r| {
                                    r.child(self.button(
                                        "clear-banner",
                                        chip(glyph!("x"), "הסר", false).bg(glass(CANVAS, 0.85)),
                                        cx,
                                        |s, _| s.edit(Some((true, None))),
                                    ))
                                })
                                .child(
                                    self.button(
                                        "banner",
                                        chip(glyph!("upload"), "החלף באנר", false)
                                            .bg(glass(CANVAS, 0.85)),
                                        cx,
                                        |s, _| s.pick(true),
                                    ),
                                ),
                        ),
                )
                .child(
                    col()
                        .px(px(20.))
                        .pb(px(20.))
                        .gap(px(14.))
                        .child(
                            row()
                                .gap(px(8.))
                                .h(px(64.))
                                .w_full()
                                .when(self.state.avatar.is_some(), |r| {
                                    r.child(self.button(
                                        "clear-pic",
                                        chip(glyph!("x"), "הסר", false),
                                        cx,
                                        |s, _| s.edit(Some((false, None))),
                                    ))
                                })
                                .child(self.button(
                                    "pic",
                                    chip(glyph!("camera"), "החלף תמונה", false),
                                    cx,
                                    |s, _| s.pick(false),
                                ))
                                .child(div().flex_1())
                                .child(stack(&self.state.name(), "מוצפן ומאובטח מקומית במכשיר זה"))
                                .child(
                                    center()
                                        .relative()
                                        .top(px(-32.))
                                        .flex_shrink_0()
                                        .size(px(70.))
                                        .rounded(px(16.))
                                        .overflow_hidden()
                                        .border_1()
                                        .border_color(paint(BORDER))
                                        .bg(paint(PANEL))
                                        .child(self.avatar(62.)),
                                ),
                        )
                        .child(
                            row()
                                .gap(px(10.))
                                .child(
                                    self.button(
                                        "save",
                                        center()
                                            .bg(paint(BLUE))
                                            .rounded(px(10.))
                                            .h(px(36.))
                                            .px(px(16.))
                                            .child(bold("שמור שם", 12., CANVAS)),
                                        cx,
                                        |s, _| s.edit(None),
                                    ),
                                )
                                .child(div().min_w_0().flex_1().child(self.input(
                                    Field::Name,
                                    "שם משתמש",
                                    cx,
                                ))),
                        ),
                ),
        )
        .child(
            group()
                .child(
                    row()
                        .gap(px(9.))
                        .child(stack(
                            "שינוי סיסמה מאובטח",
                            "יש לאמת את הסיסמה הנוכחית לפני הצפנה מחדש של הפרופיל.",
                        ))
                        .child(icon(glyph!("key-round"), 16., BLUE)),
                )
                .child(
                    row().w_full().gap(px(8.)).children(
                        [
                            (Field::Confirm, "אימות סיסמה"),
                            (Field::New, "סיסמה חדשה"),
                            (Field::Password, "סיסמה נוכחית"),
                        ]
                        .map(|(f, t)| div().flex_1().min_w_0().child(self.input(f, t, cx))),
                    ),
                )
                .child(row().w_full().child(self.button(
                    "rotate",
                    chip(glyph!("lock-keyhole"), "עדכן סיסמה", false).border_color(paint(ACTIVE)),
                    cx,
                    |s, cx| {
                        s.change(cx);
                        Ok(())
                    },
                ))),
        )
        .child(
            group()
                .child(stack(
                    crate::locale::message("recovery.title"),
                    crate::locale::message("recovery.detail"),
                ))
                .when(!recovery_enabled, |d| {
                    d.child(self.button(
                        "recovery-create",
                        chip(
                            glyph!("key-round"),
                            crate::locale::message("recovery.create"),
                            false,
                        ),
                        cx,
                        |v, _| {
                            let auth = v.state.auth.as_mut().context("SESSION_LOCKED")?;
                            let code = Zeroizing::new(auth.enable_recovery()?);
                            v.engine.set_recovery_key(auth.session.as_ref().and_then(|session| session.recovery_key()).cloned());
                            v.state.recovery_code = Some(code);
                            Ok(())
                        },
                    ))
                })
                .when_some(self.state.recovery_code.as_ref(), |d, code| {
                    let copy = code.clone();
                    d.child(label(
                        crate::locale::message("recovery.warning"),
                        12.,
                        MUTED,
                    ))
                    .child(mono(code.to_string(), 13., BLUE))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(self.button(
                                "recovery-copy",
                                chip(
                                    glyph!("copy"),
                                    crate::locale::message("recovery.copy"),
                                    false,
                                ),
                                cx,
                                move |v, cx| {
                                    v.desktop.copy_sensitive(&copy, cx)?;
                                    v.state.status =
                                        crate::locale::message("recovery.copied").into();
                                    Ok(())
                                },
                            ))
                            .child(self.button(
                                "recovery-hide",
                                chip(
                                    glyph!("x"),
                                    crate::locale::message("recovery.dismiss"),
                                    false,
                                ),
                                cx,
                                |v, _| {
                                    v.state.recovery_code = None;
                                    Ok(())
                                },
                            )),
                    )
                }),
        )
        .child(
            panel().p(px(16.)).child(
                row()
                    .gap(px(8.))
                    .flex_wrap()
                    .child(self.go(
                        "lock-settings",
                        chip(glyph!("lock-keyhole"), "התנתק ונעל", false),
                        Page::Login,
                        cx,
                    ))
                    .child(div().flex_1())
                    .child(self.import_button(cx))
                    .child(self.button(
                        "export",
                        chip(glyph!("external-link"), "ייצוא פרופיל מוצפן", false),
                        cx,
                        |v, _| {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("R&A", &["rastudio"])
                                .set_file_name("ra-studio-profile.rastudio")
                                .save_file()
                            {
                                let src = v
                                    .state
                                    .auth
                                    .as_ref()
                                    .ok_or_else(|| anyhow::anyhow!("SESSION_LOCKED"))?
                                    .profile();
                                ensure!(p != src, "בחר יעד אחר");
                                atomic(&p, &std::fs::read(src)?)?;
                                v.state.status = "הפרופיל יוצא בהצלחה".into()
                            }
                            Ok(())
                        },
                    )),
            ),
        )
        .child(
            group()
                .bg(glass(RED, 0.055))
                .border_color(glass(RED, 0.32))
                .child(
                    row()
                        .gap(px(8.))
                        .child(bold("אזור סכנה", 14., RED))
                        .child(icon(glyph!("triangle-alert"), 16., RED)),
                )
                .child(
                    label(
                        "Removes the active profile and saves its encrypted workspace in an archive.",
                        12.,
                        MUTED,
                    )
                    .whitespace_normal(),
                )
                .child(
                    row()
                        .w_full()
                        .gap(px(10.))
                        .child(
                            self.button(
                                "delete",
                                center()
                                    .gap(px(6.))
                                    .px(px(14.))
                                    .h(px(36.))
                                    .rounded(px(10.))
                                    .bg(glass(RED, 0.13))
                                    .border_1()
                                    .border_color(glass(RED, 0.5))
                                    .child(bold("Delete and archive profile", 12., RED))
                                    .child(icon(glyph!("trash-2"), 14., RED)),
                                cx,
                                |s, _| {
                                    s.prepare_removal();
                                    Ok(())
                                },
                            ),
                        )
                        .child(div().flex_1().min_w_0().child(self.input(
                            Field::Removal,
                            "הזן את הסיסמה הנוכחית לאישור המחיקה",
                            cx,
                        ))),
                ),
        )
        .child(self.remember_toggle(false, cx))
        .child(group().child(stack(
            crate::locale::typed(crate::locale::Message::AutoLock),
            crate::locale::typed(crate::locale::Message::AutoLockDetail),
        )).child(self.choices(crate::storage::AUTO_LOCK, &[
            ("off", crate::locale::typed(crate::locale::Message::AutoLockOff)),
            ("5", crate::locale::typed(crate::locale::Message::AutoLockFive)),
            ("15", crate::locale::typed(crate::locale::Message::AutoLockFifteen)),
            ("30", crate::locale::typed(crate::locale::Message::AutoLockThirty)),
        ], cx)))
    }
    fn commit_volume(&mut self) {
        if let Some(volume) = self.state.volume_drag.take() {
            let mut n = self.state.store.notice.clone();
            n.volume = volume;
            if let Err(e) = serde_json::to_string(&n)
                .map_err(anyhow::Error::from)
                .and_then(|json| self.state.set(NOTIFY, &json))
            {
                self.state.status = e.to_string()
            }
        }
    }
    fn volume_slider(&self, cx: &Context<Self>) -> Div {
        let vol = self
            .state
            .volume_drag
            .unwrap_or(self.state.store.notice.volume)
            .min(100);
        col()
            .w_full()
            .gap(px(5.))
            .child(
                row()
                    .child(mono(format!("{vol}%"), 12., BLUE))
                    .child(div().flex_1())
                    .child(bold("עוצמת התראות", 12., TEXT)),
            )
            .child(
                row()
                    .gap(px(14.))
                    .child(
                        self.button(
                            "preview-volume",
                            center()
                                .h(px(30.))
                                .px(px(10.))
                                .rounded(px(8.))
                                .border_1()
                                .border_color(paint(BORDER))
                                .bg(paint(FIELD))
                                .child(label("השמעת צליל", 12., BLUE)),
                            cx,
                            move |_, _| {
                                crate::desktop::Desktop::play(vol);
                                Ok(())
                            },
                        ),
                    )
                    .child(self.range_slider(false, cx)),
            )
    }
    pub(crate) fn range_slider(&self, length: bool, cx: &Context<Self>) -> Stateful<Div> {
        let vol = if length {
            (self
                .live
                .field("length")
                .parse::<u8>()
                .unwrap_or(24)
                .clamp(8, 64)
                - 8) as f32
                * 100.
                / 56.
        } else {
            self.state
                .volume_drag
                .unwrap_or(self.state.store.notice.volume)
                .min(100) as f32
        };
        let bounds = std::rc::Rc::new(std::cell::Cell::new((0f32, 1f32)));
        let area = bounds.clone();
        let locate = move |x: Pixels| {
            let (left, width) = bounds.get();
            let t = ((f32::from(x) - left) / width).clamp(0., 1.);
            if length {
                8 + (56. * t).round() as u8
            } else {
                (100. * t).round() as u8
            }
        };
        let start = locate.clone();

        let apply = move |s: &mut Self, n| {
            if length {
                s.live.length_drag = true;
                s.set_length(n)
            } else {
                s.state.volume_drag = Some(n)
            }
        };
        let stop = move |s: &mut Self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>| {
            if length {
                s.live.length_drag = false;
            } else if s.state.volume_drag.is_some() {
                s.commit_volume();
                cx.notify();
            }
        };
        div()
            .id(if length {
                "secret-length"
            } else {
                "notification-volume"
            })
            .h(px(30.))
            .flex_1()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    apply(s, start(e.position.x));
                    cx.notify()
                }),
            )
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                if e.dragging()
                    && (if length {
                        s.live.length_drag
                    } else {
                        s.state.volume_drag.is_some()
                    })
                {
                    apply(s, locate(e.position.x));
                    cx.notify()
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(stop))
            .on_mouse_up_out(MouseButton::Left, cx.listener(stop))
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, w, _| {
                        let x = f32::from(b.origin.x) + 7.;
                        let width = (f32::from(b.size.width) - 14.).max(1.);
                        let y = b.origin.y + px(15.);
                        area.set((x, width));
                        let filled = width * vol / 100.;
                        for (left, span, h, c) in [
                            (x, width, 5., BORDER),
                            (x, filled, 5., BLUE),
                            (x + filled - 7., 14., 14., BLUE),
                            (x + filled - 4., 8., 8., 0xffffff),
                        ] {
                            if span > 0. {
                                w.paint_quad(
                                    fill(
                                        Bounds::new(
                                            point(px(left), y - px(h / 2.)),
                                            size(px(span), px(h)),
                                        ),
                                        paint(c),
                                    )
                                    .corner_radii(px(h / 2.)),
                                )
                            }
                        }
                    },
                )
                .size_full(),
            )
    }
    pub fn settings_content(&self, cx: &Context<Self>) -> Div {
        let body = col().gap(px(20.)).pb(px(36.));
        let setting = || {
            row()
                .justify_between()
                .min_h(px(76.))
                .px(px(16.))
                .bg(paint(PANEL))
                .border_1()
                .border_color(paint(LINE))
                .rounded(px(16.))
        };
        match self.tab {
            0 => body
                .child(
                    group()
                        .child(stack(
                            "שפת ממשק",
                            "מחליף שפה וכיוון ממשק בכל התוכנה ובתפריט המגש.",
                        ))
                        .child(self.language(cx)),
                )
                .child(
                    group()
                        .child(stack(
                            "ערכת נושא",
                            "התאמה אוטומטית למצב כהה/בהיר של Windows או נעל לפי בחירתך.",
                        ))
                        .child(self.choices(
                            THEME,
                            &[
                                ("dark", "כהה"),
                                ("light", "בהיר"),
                                ("system", "מערכת"),
                                (
                                    "high-contrast",
                                    crate::locale::typed(
                                        crate::locale::Message::AppearanceContrast,
                                    ),
                                ),
                            ],
                            cx,
                        )),
                )
                .child(setting().child(self.toggle(FLOAT, cx)).child(stack(
                    "חלונית שיחה צפה",
                    "הצגת חלונית שיחה גם במעבר בין מסכים.",
                )))
                .child(
                    setting()
                        .child(self.button(
                            "welcome",
                            chip(
                                glyph!("sparkles"),
                                crate::locale::message("updates.welcome"),
                                false,
                            ),
                            cx,
                            |v, _| {
                                v.navigate(Page::Welcome);
                                Ok(())
                            },
                        ))
                        .child(stack("פתח מסך פתיחה", "היכרות עם סביבת העבודה")),
                ),
            1 => body
                .child(
                    group()
                        .child(bold("מיקום התראות על שולחן העבודה", 14., TEXT))
                        .child(label(
                            "בחר באיזו פינה במסך של Windows יופיעו ההתראות הצפות מעל כל חלון.",
                            12.5,
                            MUTED,
                        ))
                        .child(self.choices(
                            "position",
                            &[
                                ("top-left", "שמאל למעלה"),
                                ("top-right", "ימין למעלה"),
                                ("bottom-left", "שמאל למטה"),
                                ("bottom-right", "ימין למטה"),
                            ],
                            cx,
                        )),
                )
                .child(
                    group()
                        .child(bold("צליל התראה", 14., TEXT))
                        .child(self.choices(
                            "soundPreset",
                            &[("mixkit", "Velocity Chime"), ("mute", "שקט")],
                            cx,
                        ))
                        .child(self.volume_slider(cx)),
                )
                .child(
                    group()
                        .child(bold("צבע הדגשה להתראות", 14., TEXT))
                        .child(label(
                            "קובע את צבע המסגרת והזוהר של חלונית ההתראה החיצונית.",
                            12.5,
                            MUTED,
                        ))
                        .child(self.choices(
                            "accentColor",
                            &[
                                ("cyan", "ציאן טקטי"),
                                ("electric", "כחול חשמלי"),
                                ("emerald", "ירוק אמרלד"),
                                ("amber", "כתום ענבר"),
                            ],
                            cx,
                        ))
                        .child(
                            row().w_full().justify_start().child(
                                chip(glyph!("bell"), "שלח התראת ניסיון", true)
                                    .id("demo")
                                    .h(px(40.))
                                    .cursor_pointer()
                                    .hover(|d| d.bg(paint(HOVER)))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.preview_notice(cx);
                                        cx.notify()
                                    })),
                            ),
                        ),
                ),
            2 if self.state.mode != Mode::Normal => body.child(self.confirmation(cx)),
            2 => self.security_settings(body, cx),
            3 => body.child(self.devices(cx)),
            4 => body
                .child(
                    group()
                        .child(bold("מרווח סריקה", 14., TEXT))
                        .child(self.choices(
                            "pollIntervalMs",
                            &[("5000", "5 s"), ("10000", "10 s"), ("20000", "20 s")],
                            cx,
                        )),
                )
                .child(
                    setting()
                        .child(self.toggle("lowResourceMode", cx))
                        .child(bold("שמירה על משאבים", 14., TEXT)),
                )
                .child(
                    group()
                        .child(stack(
                            crate::locale::message("snapshot.retention"),
                            crate::locale::message("snapshot.count"),
                        ))
                        .child(self.choices(
                            "snapshotRetentionCount",
                            &[("10", "10"), ("20", "20"), ("50", "50")],
                            cx,
                        ))
                        .child(stack(
                            crate::locale::message("snapshot.size"),
                            crate::locale::message("snapshot.size"),
                        ))
                        .child(self.choices(
                            "snapshotRetentionBytes",
                            &[
                                ("536870912", "512 MiB"),
                                ("1073741824", "1 GiB"),
                                ("5368709120", "5 GiB"),
                            ],
                            cx,
                        )),
                ),
            _ => body
                .child(self.about_velocity(cx))
                .child(self.updates_card(cx)),
        }
    }
    fn about_velocity(&self, cx: &Context<Self>) -> Div {
        let en = crate::locale::english();
        let description = crate::locale::message("updates.about_description");
        group()
            .p(px(24.))
            .gap(px(18.))
            .child(
                row()
                    .w_full()
                    .gap(px(14.))
                    .child(brand_version())
                    .child(div().flex_1())
                    .child(stack(
                        crate::locale::PRODUCT_NAME,
                        crate::locale::message("updates.about"),
                    ))
                    .child(self.logo(56.)),
            )
            .child(
                col()
                    .gap(px(5.))
                    .when(!en, |d| d.items_end())
                    .child(
                        label(description, 13., MUTED)
                            .whitespace_normal()
                            .when(!en, |d| d.text_right()),
                    )
                    .when(!en, |d| {
                        d.child(
                            row()
                                .gap(px(4.))
                                .child(label("120 FPS", 13., MUTED))
                                .child(label(
                                    crate::locale::message("updates.frame_target"),
                                    13.,
                                    MUTED,
                                )),
                        )
                    }),
            )
            .child(rule())
            .child(stack(
                crate::locale::message("updates.architecture"),
                crate::locale::message("updates.architecture_detail"),
            ))
            .child(self.go(
                "about-welcome",
                chip(glyph!("sparkles"), "פתח מסך פתיחה", false),
                Page::Welcome,
                cx,
            ))
            .child(rule())
            .child(
                label(crate::locale::message("updates.copyright"), 12., MUTED)
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .bg(glass(FIELD, 0.8)),
            )
    }
}
