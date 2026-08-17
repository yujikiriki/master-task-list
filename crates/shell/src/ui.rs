//! DOM bind/render for View + event → Command parsing.

use core::{
    Bucket, Command, TaskId, TaskText, TopicId, View, ViewParams, Year,
};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Document, DragEvent, Element, Event, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement,
};

#[derive(Clone, Debug)]
pub enum UiEvent {
    Command(Command),
    ViewParams(ViewParams),
    CreateOffer,
    AcceptOffer,
    AcceptAnswer,
    Disconnect,
    ReclassifyRequest {
        id: TaskId,
        bucket: Bucket,
        year: Option<Year>,
        topic: Option<TopicId>,
    },
    /// Drop `id` immediately before `before_id` (or at end if None).
    MoveBefore {
        id: TaskId,
        before_id: Option<TaskId>,
    },
    DeviceLabelChanged(String),
    ValidationFailed(String),
}

pub struct Ui {
    document: Document,
    root: Element,
    params: ViewParams,
    error: Option<String>,
    recovery_notice: Option<String>,
    peer_status: String,
    peer_label: String,
    show_peer_label: bool,
    offer_out: String,
    answer_out: String,
}

impl Ui {
    pub fn mount() -> Result<Self, JsValue> {
        let window = web_sys::window().ok_or("no window")?;
        let document = window.document().ok_or("no document")?;
        let root = document
            .get_element_by_id("app")
            .ok_or("missing #app")?;
        let mut ui = Self {
            document,
            root,
            params: ViewParams::default(),
            error: None,
            recovery_notice: None,
            peer_status: "Disconnected".into(),
            peer_label: "Paired device".into(),
            show_peer_label: false,
            offer_out: String::new(),
            answer_out: String::new(),
        };
        ui.build_chrome()?;
        Ok(ui)
    }

    pub fn view_params(&self) -> &ViewParams {
        &self.params
    }

    pub fn set_error(&mut self, msg: impl Into<String>) {
        self.error = Some(msg.into());
    }

    pub fn clear_error(&mut self) {
        self.error = None;
    }

    pub fn set_peer_status(&mut self, status: impl Into<String>) {
        self.peer_status = status.into();
    }

    pub fn set_peer_label(&mut self, label: impl Into<String>) {
        self.peer_label = label.into();
    }

    pub fn set_show_peer_label(&mut self, show: bool) {
        self.show_peer_label = show;
    }

    pub fn set_recovery_notice(&mut self, msg: impl Into<String>) {
        self.recovery_notice = Some(msg.into());
    }

    pub fn clear_recovery_notice(&mut self) {
        self.recovery_notice = None;
    }

    pub fn set_offer_payload(&mut self, payload: impl Into<String>) {
        self.offer_out = payload.into();
    }

    pub fn set_answer_payload(&mut self, payload: impl Into<String>) {
        self.answer_out = payload.into();
    }

    pub fn offer_input(&self) -> String {
        self.textarea_value("pair-offer-in")
    }

    pub fn answer_input(&self) -> String {
        self.textarea_value("pair-answer-in")
    }

    fn textarea_value(&self, id: &str) -> String {
        self.document
            .get_element_by_id(id)
            .and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok())
            .map(|t| t.value())
            .unwrap_or_default()
    }

    fn build_chrome(&mut self) -> Result<(), JsValue> {
        self.root.set_inner_html(
            r#"
<header>
  <div class="wrap">
    <h1>Master Task List</h1>
    <p class="subtitle">Local-first portfolio. Task state is stored on this device and recovered after a full browser close. Pair two LAN devices to sync live — no server.</p>
  </div>
</header>
<div class="toolbar">
  <div class="toolbar-inner">
    <input id="search" type="search" placeholder="Search tasks, topics…">
    <select id="bucketFilter">
      <option value="all">All categories</option>
      <option value="financial">Immediate Financial</option>
      <option value="active">Active Projects</option>
      <option value="next">Committed Next</option>
      <option value="experiment">Experiments</option>
      <option value="someday">Someday / Maybe</option>
    </select>
    <select id="yearFilter"><option value="all">All years</option></select>
    <span id="peerStatus" class="status">Peer: Disconnected</span>
    <label id="peerLabelWrap" class="peer-label hidden">
      <input id="deviceLabel" type="text" placeholder="Paired device" maxlength="64" aria-label="Local nickname for the paired device">
    </label>
  </div>
</div>
<div class="category-layout">
  <nav id="nav" class="category-nav" aria-label="Portfolio navigation"><div class="category-nav-inner"></div></nav>
  <main>
    <div id="error" class="error hidden"></div>
    <div id="recoveryNotice" class="notice hidden"></div>
    <div class="state-panel">
      <div><div class="n" id="totalCount">0</div><div class="k">Total</div></div>
      <div><div class="n" id="doneCount">0</div><div class="k">Done</div></div>
      <div><div class="n" id="openCount">0</div><div class="k">Outstanding</div></div>
      <div><div class="n" id="progressCount">0%</div><div class="k">Completion</div></div>
    </div>
    <section class="add-panel">
      <div class="add-row">
        <input id="addText" type="text" placeholder="Add a task…">
        <button id="addBtn" type="button">Add</button>
      </div>
      <details class="add-options">
        <summary>Options</summary>
        <div class="add-options-body">
          <select id="addBucket">
            <option value="financial">Immediate Financial</option>
            <option value="active">Active Projects</option>
            <option value="next">Committed Next</option>
            <option value="experiment">Experiments</option>
            <option value="someday">Someday / Maybe</option>
          </select>
          <select id="addYear"></select>
          <select id="addTopic"></select>
        </div>
      </details>
    </section>
    <div id="list"></div>
    <details class="pair-panel">
      <summary>Pair a device (LAN)</summary>
      <div class="pair-body">
        <p class="pair-help">Copy/paste pairing payloads between two browsers on the same network. No QR in this release.</p>
        <div class="pair-flow">
          <button id="createOffer" type="button">Create offer</button>
          <label>Offer out</label>
          <textarea id="pair-offer-out" readonly rows="3"></textarea>
          <label>Paste answer</label>
          <textarea id="pair-answer-in" rows="3"></textarea>
          <button id="acceptAnswer" type="button">Accept answer</button>
        </div>
        <div class="pair-flow">
          <label>Paste offer</label>
          <textarea id="pair-offer-in" rows="3"></textarea>
          <button id="acceptOffer" type="button">Accept offer / create answer</button>
          <label>Answer out</label>
          <textarea id="pair-answer-out" readonly rows="3"></textarea>
        </div>
        <button id="disconnect" type="button" class="pair-disconnect">Disconnect</button>
      </div>
    </details>
    <p class="footer-note">Task state is saved locally in this browser. Close and reopen to recover it. Pairing is still LAN-only, two devices at a time.</p>
  </main>
</div>
"#,
        );
        Ok(())
    }

    pub fn render(
        &mut self,
        view: &View,
        params: &ViewParams,
        topics: &[(TopicId, String)],
        years: &[String],
    ) {
        self.params = params.clone();
        self.render_filters(years);
        self.render_add_controls(topics, years);
        self.render_metrics(view);
        self.render_nav(view);
        self.render_list(view, topics, years);
        self.render_pairing_chrome();
        self.render_error();
        self.render_recovery_notice();
    }

    fn render_filters(&self, years: &[String]) {
        if let Some(sel) = self
            .document
            .get_element_by_id("yearFilter")
            .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        {
            let current = sel.value();
            sel.set_inner_html(r#"<option value="all">All years</option>"#);
            for y in years {
                let opt = self.document.create_element("option").unwrap();
                opt.set_attribute("value", y).ok();
                opt.set_text_content(Some(y));
                sel.append_child(&opt).ok();
            }
            if years.iter().any(|y| y == &current) || current == "all" {
                sel.set_value(&current);
            }
        }
        if let Some(sel) = self
            .document
            .get_element_by_id("bucketFilter")
            .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        {
            let v = match self.params.selected_bucket {
                None => "all",
                Some(b) => b.as_key(),
            };
            sel.set_value(v);
        }
        if let Some(search) = self
            .document
            .get_element_by_id("search")
            .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        {
            if search.value() != self.params.search_text {
                search.set_value(&self.params.search_text);
            }
        }
    }

    fn render_add_controls(&self, topics: &[(TopicId, String)], years: &[String]) {
        if let Some(sel) = element_by_id::<HtmlSelectElement>(&self.document, "addYear") {
            sel.set_inner_html(r#"<option value="">(no year)</option>"#);
            for y in years {
                append_option(&self.document, &sel, y, y, false);
            }
        }
        if let Some(sel) = element_by_id::<HtmlSelectElement>(&self.document, "addTopic") {
            sel.set_inner_html(r#"<option value="">(no topic)</option>"#);
            for (id, name) in topics {
                append_option(&self.document, &sel, id.as_str(), name, false);
            }
        }
    }

    fn render_metrics(&self, view: &View) {
        set_text(&self.document, "totalCount", &view.metrics.total.to_string());
        set_text(&self.document, "doneCount", &view.metrics.done.to_string());
        set_text(
            &self.document,
            "openCount",
            &view.metrics.outstanding.to_string(),
        );
        set_text(
            &self.document,
            "progressCount",
            &format!("{}%", view.metrics.completion_percent),
        );
        set_text(
            &self.document,
            "peerStatus",
            &format!("Peer: {}", self.peer_status),
        );
        if let Some(wrap) = self.document.get_element_by_id("peerLabelWrap") {
            wrap.set_class_name(if self.show_peer_label {
                "peer-label"
            } else {
                "peer-label hidden"
            });
        }
        if let Some(input) = self
            .document
            .get_element_by_id("deviceLabel")
            .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        {
            let focused = self
                .document
                .active_element()
                .map(|el| el.id() == "deviceLabel")
                .unwrap_or(false);
            if !focused && input.value() != self.peer_label {
                input.set_value(&self.peer_label);
            }
        }
    }

    fn render_nav(&self, view: &View) {
        let Some(nav) = self.document.get_element_by_id("nav") else {
            return;
        };
        let inner = nav
            .query_selector(".category-nav-inner")
            .ok()
            .flatten()
            .unwrap_or(nav.clone());
        inner.set_inner_html(r#"<div class="category-nav-title">Navigate</div>"#);
        for section in &view.sections {
            let group = self.document.create_element("div").unwrap();
            group.set_class_name("category-nav-group");
            let bucket = self.document.create_element("a").unwrap();
            bucket.set_class_name("category-nav-bucket");
            bucket.set_attribute("href", &format!("#bucket-{}", section.bucket.as_key())).ok();
            bucket.set_text_content(Some(section.bucket.short_label()));
            group.append_child(&bucket).ok();
            for year in &section.years {
                for topic in &year.topics {
                    let a = self.document.create_element("a").unwrap();
                    a.set_class_name("category-nav-topic");
                    a.set_attribute(
                        "href",
                        &format!(
                            "#topic-{}-{}",
                            section.bucket.as_key(),
                            topic.id.as_str().replace(' ', "_")
                        ),
                    )
                    .ok();
                    a.set_text_content(Some(&topic.label));
                    group.append_child(&a).ok();
                }
            }
            inner.append_child(&group).ok();
        }
    }

    fn render_list(&self, view: &View, topics: &[(TopicId, String)], years: &[String]) {
        let Some(list) = self.document.get_element_by_id("list") else {
            return;
        };
        let restore = capture_list_render_state(&self.document, &list);
        list.set_inner_html("");
        for section in &view.sections {
            let sec = self.document.create_element("section").unwrap();
            sec.set_class_name("portfolio-section");
            sec.set_id(&format!("bucket-{}", section.bucket.as_key()));
            sec.set_attribute("data-bucket", section.bucket.as_key()).ok();
            let head = self.document.create_element("div").unwrap();
            head.set_class_name("portfolio-head");
            append_heading(&self.document, &head, "h2", &section.label);
            sec.append_child(&head).ok();

            for year in &section.years {
                let y = self.document.create_element("div").unwrap();
                y.set_class_name("year");
                if let Some(label) = &year.year {
                    append_heading(&self.document, &y, "h3", label);
                }
                for topic in &year.topics {
                    let t = self.document.create_element("div").unwrap();
                    t.set_class_name("topic");
                    t.set_id(&format!(
                        "topic-{}-{}",
                        section.bucket.as_key(),
                        topic.id.as_str().replace(' ', "_")
                    ));
                    append_heading(&self.document, &t, "h4", &topic.label);
                    for task in &topic.tasks {
                        t.append_child(&self.task_row(task, topics, years, false))
                            .ok();
                    }
                    y.append_child(&t).ok();
                }
                sec.append_child(&y).ok();
            }
            list.append_child(&sec).ok();
        }

        if !view.done_tasks.is_empty() {
            let sec = self.document.create_element("section").unwrap();
            sec.set_class_name("portfolio-section");
            sec.set_id("doneSection");
            let head = self.document.create_element("div").unwrap();
            head.set_class_name("portfolio-head");
            append_heading(&self.document, &head, "h2", "Done");
            let p = self.document.create_element("p").unwrap();
            p.set_text_content(Some("Completed work. Uncheck to restore."));
            head.append_child(&p).ok();
            sec.append_child(&head).ok();
            let topic = self.document.create_element("div").unwrap();
            topic.set_class_name("topic");
            for task in &view.done_tasks {
                topic
                    .append_child(&self.task_row(task, topics, years, true))
                    .ok();
            }
            sec.append_child(&topic).ok();
            list.append_child(&sec).ok();
        }
        restore_list_render_state(&self.document, &list, &restore);
    }

    fn task_row(
        &self,
        task: &core::ViewTask,
        topics: &[(TopicId, String)],
        years: &[String],
        in_done: bool,
    ) -> Element {
        let row = self.document.create_element("div").unwrap();
        row.set_class_name(if task.completed {
            "task done"
        } else {
            "task"
        });
        row.set_attribute("data-task-id", task.id.as_str()).ok();
        row.set_attribute("draggable", "true").ok();

        row.append_child(&self.task_checkbox(task)).ok();
        row.append_child(&self.task_label(task)).ok();
        row.append_child(&self.task_meta(task)).ok();

        if !in_done {
            row.append_child(&self.task_reclass_panel(task, topics, years))
                .ok();
        }

        row
    }

    fn task_checkbox(&self, task: &core::ViewTask) -> HtmlInputElement {
        let checkbox = self
            .document
            .create_element("input")
            .unwrap()
            .dyn_into::<HtmlInputElement>()
            .unwrap();
        checkbox.set_type("checkbox");
        checkbox.set_checked(task.completed);
        checkbox.set_id(&format!("cb-{}", task.id.as_str()));
        checkbox
    }

    fn task_label(&self, task: &core::ViewTask) -> Element {
        let label = self.document.create_element("label").unwrap();
        label.set_attribute("contenteditable", "true").ok();
        label.set_text_content(Some(&task.text));
        label
    }

    fn task_meta(&self, task: &core::ViewTask) -> Element {
        let meta = self.document.create_element("span").unwrap();
        meta.set_class_name("meta");
        meta.set_text_content(Some(task.meta_label.as_deref().unwrap_or("")));
        meta
    }

    fn task_reclass_panel(
        &self,
        task: &core::ViewTask,
        topics: &[(TopicId, String)],
        years: &[String],
    ) -> Element {
        let reclass = self.document.create_element("details").unwrap();
        reclass.set_class_name("reclass");
        let summary = self.document.create_element("summary").unwrap();
        summary.set_text_content(Some("Move…"));
        reclass.append_child(&summary).ok();
        let reclass_body = self.document.create_element("div").unwrap();
        reclass_body.set_class_name("reclass-body");

        let bucket_sel = self
            .document
            .create_element("select")
            .unwrap()
            .dyn_into::<HtmlSelectElement>()
            .unwrap();
        bucket_sel.set_class_name("reclass-bucket");
        for b in Bucket::ALL {
            append_option(
                &self.document,
                &bucket_sel,
                b.as_key(),
                b.short_label(),
                b == task.bucket,
            );
        }
        reclass_body.append_child(&bucket_sel).ok();

        let year_sel = self
            .document
            .create_element("select")
            .unwrap()
            .dyn_into::<HtmlSelectElement>()
            .unwrap();
        year_sel.set_class_name("reclass-year");
        append_option(&self.document, &year_sel, "", "(year)", task.year.is_none());
        for y in years {
            append_option(
                &self.document,
                &year_sel,
                y,
                y,
                task.year.as_deref() == Some(y.as_str()),
            );
        }
        reclass_body.append_child(&year_sel).ok();

        let topic_sel = self
            .document
            .create_element("select")
            .unwrap()
            .dyn_into::<HtmlSelectElement>()
            .unwrap();
        topic_sel.set_class_name("reclass-topic");
        append_option(
            &self.document,
            &topic_sel,
            "",
            "(topic)",
            task.topic.is_none(),
        );
        for (id, name) in topics {
            append_option(
                &self.document,
                &topic_sel,
                id.as_str(),
                name,
                task.topic.as_ref().map(|t| t.as_str()) == Some(id.as_str()),
            );
        }
        reclass_body.append_child(&topic_sel).ok();
        reclass.append_child(&reclass_body).ok();
        reclass
    }

    fn render_pairing_chrome(&self) {
        if let Some(t) = self
            .document
            .get_element_by_id("pair-offer-out")
            .and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok())
        {
            t.set_value(&self.offer_out);
        }
        if let Some(t) = self
            .document
            .get_element_by_id("pair-answer-out")
            .and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok())
        {
            t.set_value(&self.answer_out);
        }
    }

    fn render_error(&self) {
        if let Some(el) = self.document.get_element_by_id("error") {
            match &self.error {
                Some(msg) => {
                    el.set_class_name("error");
                    el.set_text_content(Some(msg));
                }
                None => {
                    el.set_class_name("error hidden");
                    el.set_text_content(None);
                }
            }
        }
    }

    fn render_recovery_notice(&self) {
        if let Some(el) = self.document.get_element_by_id("recoveryNotice") {
            match &self.recovery_notice {
                Some(msg) => {
                    el.set_class_name("notice");
                    el.set_text_content(Some(msg));
                }
                None => {
                    el.set_class_name("notice hidden");
                    el.set_text_content(None);
                }
            }
        }
    }
}

/// Attach one-shot delegated listeners; `emit` receives UiEvents.
pub fn bind_delegated<F>(document: &Document, emit: F)
where
    F: FnMut(UiEvent) + 'static,
{
    let emit = std::rc::Rc::new(std::cell::RefCell::new(emit));

    // Search / filters (search is debounced to avoid full-list rebuild on every keystroke)
    let search_timer: std::rc::Rc<std::cell::RefCell<Option<i32>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));
    type DebouncedClosure =
        std::rc::Rc<std::cell::RefCell<Option<Closure<dyn FnMut()>>>>;
    let search_closure: DebouncedClosure =
        std::rc::Rc::new(std::cell::RefCell::new(None));

    if let Some(search) = document.get_element_by_id("search") {
        let emit2 = emit.clone();
        let doc = document.clone();
        let timer = search_timer.clone();
        let stored = search_closure.clone();
        let closure = Closure::wrap(Box::new(move |_ev: Event| {
            let Some(window) = web_sys::window() else {
                return;
            };
            if let Some(id) = timer.borrow_mut().take() {
                window.clear_timeout_with_handle(id);
            }
            stored.borrow_mut().take();

            let emit3 = emit2.clone();
            let doc2 = doc.clone();
            let timer2 = timer.clone();
            let stored2 = stored.clone();
            let debounced = Closure::once(move || {
                emit3.borrow_mut()(UiEvent::ViewParams(read_view_params_from_dom(&doc2)));
                timer2.borrow_mut().take();
                stored2.borrow_mut().take();
            });
            match window.set_timeout_with_callback_and_timeout_and_arguments_0(
                debounced.as_ref().unchecked_ref(),
                150,
            ) {
                Ok(id) => {
                    *timer.borrow_mut() = Some(id);
                    *stored.borrow_mut() = Some(debounced);
                }
                Err(_) => {
                    emit2.borrow_mut()(UiEvent::ViewParams(read_view_params_from_dom(&doc)));
                }
            }
        }) as Box<dyn FnMut(Event)>);
        search
            .add_event_listener_with_callback("input", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }

    for id in ["bucketFilter", "yearFilter"] {
        if let Some(sel) = document.get_element_by_id(id) {
            let emit2 = emit.clone();
            let doc = document.clone();
            let closure = Closure::wrap(Box::new(move |_ev: Event| {
                emit2.borrow_mut()(UiEvent::ViewParams(read_view_params_from_dom(&doc)));
            }) as Box<dyn FnMut(Event)>);
            sel.add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
        }
    }

    if let Some(btn) = document.get_element_by_id("addBtn") {
        let emit2 = emit.clone();
        let doc = document.clone();
        let closure = Closure::wrap(Box::new(move |_ev: Event| {
            submit_add_task(&doc, &emit2);
        }) as Box<dyn FnMut(Event)>);
        btn.add_event_listener_with_callback("click", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }

    // Enter in the add field submits, mirroring the Add button.
    if let Some(input) = document.get_element_by_id("addText") {
        let emit2 = emit.clone();
        let doc = document.clone();
        let closure = Closure::wrap(Box::new(move |ev: web_sys::KeyboardEvent| {
            if ev.key() == "Enter" {
                ev.prevent_default();
                submit_add_task(&doc, &emit2);
            }
        }) as Box<dyn FnMut(web_sys::KeyboardEvent)>);
        input
            .add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }

    if let Some(input) = document.get_element_by_id("deviceLabel") {
        let emit2 = emit.clone();
        let closure = Closure::wrap(Box::new(move |ev: Event| {
            let Some(t) = ev
                .target()
                .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            else {
                return;
            };
            emit2.borrow_mut()(UiEvent::DeviceLabelChanged(t.value()));
        }) as Box<dyn FnMut(Event)>);
        input
            .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }

    for (id, ev) in [
        ("createOffer", UiEvent::CreateOffer),
        ("acceptOffer", UiEvent::AcceptOffer),
        ("acceptAnswer", UiEvent::AcceptAnswer),
        ("disconnect", UiEvent::Disconnect),
    ] {
        if let Some(btn) = document.get_element_by_id(id) {
            let emit2 = emit.clone();
            let event = ev.clone();
            let closure = Closure::wrap(Box::new(move |_e: Event| {
                emit2.borrow_mut()(event.clone());
            }) as Box<dyn FnMut(Event)>);
            btn.add_event_listener_with_callback("click", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
        }
    }

    // Delegated list interactions
    if let Some(list) = document.get_element_by_id("list") {
        let emit2 = emit.clone();
        let closure = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            let Some(row) = closest(&target, ".task") else {
                return;
            };
            let Some(id) = row.get_attribute("data-task-id").map(TaskId::new) else {
                return;
            };

            if let Ok(input) = target.clone().dyn_into::<HtmlInputElement>() {
                if input.type_() == "checkbox" {
                    emit2.borrow_mut()(UiEvent::Command(Command::SetCompleted {
                        id,
                        completed: input.checked(),
                    }));
                    return;
                }
            }

            if target.get_attribute("contenteditable").as_deref() == Some("true")
                && ev.type_() == "blur"
            {
                match TaskText::try_new(target.text_content().unwrap_or_default()) {
                    Ok(text) => {
                        emit2.borrow_mut()(UiEvent::Command(Command::EditText { id, text }));
                    }
                    Err(e) => {
                        emit2.borrow_mut()(UiEvent::ValidationFailed(e.to_string()));
                    }
                }
                return;
            }

            if let Ok(sel) = target.clone().dyn_into::<HtmlSelectElement>() {
                let class = sel.class_name();
                if class.contains("reclass-") {
                    let bucket = row
                        .query_selector(".reclass-bucket")
                        .ok()
                        .flatten()
                        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
                        .and_then(|s| Bucket::parse(&s.value()))
                        .unwrap_or(Bucket::ActiveProjects);
                    let year = row
                        .query_selector(".reclass-year")
                        .ok()
                        .flatten()
                        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
                        .and_then(|s| {
                            let v = s.value();
                            if v.is_empty() {
                                None
                            } else {
                                Year::try_new(v).ok()
                            }
                        });
                    let topic = row
                        .query_selector(".reclass-topic")
                        .ok()
                        .flatten()
                        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
                        .and_then(|s| {
                            let v = s.value();
                            if v.is_empty() {
                                None
                            } else {
                                Some(TopicId::new(v))
                            }
                        });
                    emit2.borrow_mut()(UiEvent::ReclassifyRequest {
                        id,
                        bucket,
                        year,
                        topic,
                    });
                }
            }
        }) as Box<dyn FnMut(Event)>);
        list.add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
            .ok();
        // Capture phase: blur does not bubble.
        list.add_event_listener_with_callback_and_bool(
            "blur",
            closure.as_ref().unchecked_ref(),
            true,
        )
        .ok();
        closure.forget();

        // Drag reorder
        let emit3 = emit.clone();
        let _ = emit3;
        let drag_start = Closure::wrap(Box::new(move |ev: DragEvent| {
            let Some(target) = ev
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .and_then(|e| closest(&e, ".task"))
            else {
                return;
            };
            if let Some(id) = target.get_attribute("data-task-id") {
                if let Some(dt) = ev.data_transfer() {
                    dt.set_data("text/task-id", &id).ok();
                }
                target.class_list().add_1("dragging").ok();
            }
        }) as Box<dyn FnMut(DragEvent)>);
        list.add_event_listener_with_callback("dragstart", drag_start.as_ref().unchecked_ref())
            .ok();
        drag_start.forget();

        let drag_end = Closure::wrap(Box::new(move |ev: DragEvent| {
            let Some(target) = ev
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .and_then(|e| closest(&e, ".task"))
            else {
                return;
            };
            target.class_list().remove_1("dragging").ok();
        }) as Box<dyn FnMut(DragEvent)>);
        list.add_event_listener_with_callback("dragend", drag_end.as_ref().unchecked_ref())
            .ok();
        drag_end.forget();

        let drag_over = Closure::wrap(Box::new(move |ev: DragEvent| {
            ev.prevent_default();
        }) as Box<dyn FnMut(DragEvent)>);
        list.add_event_listener_with_callback("dragover", drag_over.as_ref().unchecked_ref())
            .ok();
        drag_over.forget();

        let emit4 = emit.clone();
        let drop = Closure::wrap(Box::new(move |ev: DragEvent| {
            ev.prevent_default();
            let Some(target) = ev
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .and_then(|e| closest(&e, ".task"))
            else {
                return;
            };
            let Some(to_id) = target.get_attribute("data-task-id") else {
                return;
            };
            let Some(from_id) = ev
                .data_transfer()
                .and_then(|dt| dt.get_data("text/task-id").ok())
            else {
                return;
            };
            if from_id == to_id {
                return;
            }
            emit4.borrow_mut()(UiEvent::MoveBefore {
                id: TaskId::new(from_id),
                before_id: Some(TaskId::new(to_id)),
            });
        }) as Box<dyn FnMut(DragEvent)>);
        list.add_event_listener_with_callback("drop", drop.as_ref().unchecked_ref())
            .ok();
        drop.forget();
    }
}

/// Read the add-task fields, emit an `AddTask` command, then clear the text input.
/// Shared by the Add button click and the Enter keydown on `#addText`.
fn submit_add_task<F>(document: &Document, emit: &std::rc::Rc<std::cell::RefCell<F>>)
where
    F: FnMut(UiEvent) + 'static,
{
    let input = document
        .get_element_by_id("addText")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok());
    let text = input.as_ref().map(|i| i.value()).unwrap_or_default();
    let Ok(text) = TaskText::try_new(text) else {
        emit.borrow_mut()(UiEvent::ValidationFailed(
            "task text must be non-empty after trim".into(),
        ));
        return;
    };
    let bucket = document
        .get_element_by_id("addBucket")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        .and_then(|s| Bucket::parse(&s.value()))
        .unwrap_or(Bucket::ActiveProjects);
    let year = document
        .get_element_by_id("addYear")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        .and_then(|s| {
            let v = s.value();
            if v.is_empty() {
                None
            } else {
                Year::try_new(v).ok()
            }
        });
    let topic = document
        .get_element_by_id("addTopic")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        .and_then(|s| {
            let v = s.value();
            if v.is_empty() {
                None
            } else {
                Some(TopicId::new(v))
            }
        });
    emit.borrow_mut()(UiEvent::Command(Command::AddTask {
        text,
        bucket,
        year,
        topic,
    }));
    if let Some(i) = input {
        i.set_value("");
    }
}

fn read_view_params_from_dom(document: &Document) -> ViewParams {
    let mut params = ViewParams::default();
    if let Some(search) = element_by_id::<HtmlInputElement>(document, "search") {
        params.search_text = search.value();
    }
    if let Some(bucket) = element_by_id::<HtmlSelectElement>(document, "bucketFilter") {
        params.selected_bucket = Bucket::parse(&bucket.value());
    }
    if let Some(year) = element_by_id::<HtmlSelectElement>(document, "yearFilter") {
        params.selected_year = if year.value() == "all" {
            None
        } else {
            Year::try_new(year.value()).ok()
        };
    }
    params
}

struct ListRenderState {
    open_reclass: Vec<String>,
    edit_focus: Option<EditFocus>,
}

struct EditFocus {
    task_id: String,
    caret: u32,
}

fn capture_list_render_state(document: &Document, list: &Element) -> ListRenderState {
    let mut open_reclass = Vec::new();
    if let Ok(nodes) = list.query_selector_all("details.reclass[open]") {
        for i in 0..nodes.length() {
            if let Some(node) = nodes.item(i) {
                if let Ok(details) = node.dyn_into::<Element>() {
                    if let Some(row) = closest(&details, ".task") {
                        if let Some(id) = row.get_attribute("data-task-id") {
                            open_reclass.push(id);
                        }
                    }
                }
            }
        }
    }
    ListRenderState {
        open_reclass,
        edit_focus: capture_edit_focus(document),
    }
}

fn capture_edit_focus(document: &Document) -> Option<EditFocus> {
    let active = document.active_element()?;
    let el: Element = active.dyn_into().ok()?;
    if el.get_attribute("contenteditable").as_deref() != Some("true") {
        return None;
    }
    let row = closest(&el, ".task")?;
    let task_id = row.get_attribute("data-task-id")?;
    Some(EditFocus {
        task_id,
        caret: caret_offset_in(&el),
    })
}

fn caret_offset_in(_element: &Element) -> u32 {
    let Some(window) = web_sys::window() else {
        return 0;
    };
    let Some(selection) = window.get_selection().ok().flatten() else {
        return 0;
    };
    if selection.range_count() == 0 {
        return 0;
    }
    let Ok(range) = selection.get_range_at(0) else {
        return 0;
    };
    range.start_offset().unwrap_or(0)
}

fn restore_list_render_state(document: &Document, list: &Element, state: &ListRenderState) {
    for id in &state.open_reclass {
        let selector = format!(".task[data-task-id=\"{id}\"] details.reclass");
        if let Ok(Some(details)) = list.query_selector(&selector) {
            details.set_attribute("open", "").ok();
        }
    }
    if let Some(focus) = &state.edit_focus {
        let selector = format!(
            ".task[data-task-id=\"{}\"] label[contenteditable=\"true\"]",
            focus.task_id
        );
        if let Ok(Some(label)) = list.query_selector(&selector) {
            restore_label_focus(document, &label, focus.caret);
        }
    }
}

fn restore_label_focus(document: &Document, label: &Element, caret: u32) {
    if let Ok(html) = label.clone().dyn_into::<web_sys::HtmlElement>() {
        html.focus().ok();
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(selection) = window.get_selection().ok().flatten() else {
        return;
    };
    let Ok(range) = document.create_range() else {
        return;
    };
    let text_len = label.text_content().unwrap_or_default().len() as u32;
    let offset = caret.min(text_len);
    if let Some(text_node) = label.first_child() {
        let _ = range.set_start(&text_node, offset);
        range.collapse();
        let _ = selection.remove_all_ranges();
        let _ = selection.add_range(&range);
    }
}

fn element_by_id<T: JsCast>(document: &Document, id: &str) -> Option<T> {
    document.get_element_by_id(id)?.dyn_into::<T>().ok()
}

fn append_option(
    document: &Document,
    select: &HtmlSelectElement,
    value: &str,
    label: &str,
    selected: bool,
) {
    let opt = document.create_element("option").unwrap();
    opt.set_attribute("value", value).ok();
    opt.set_text_content(Some(label));
    if selected {
        opt.set_attribute("selected", "selected").ok();
    }
    select.append_child(&opt).ok();
}

fn append_heading(document: &Document, parent: &Element, tag: &str, text: &str) {
    let heading = document.create_element(tag).unwrap();
    heading.set_text_content(Some(text));
    parent.append_child(&heading).ok();
}

fn closest(el: &Element, sel: &str) -> Option<Element> {
    let mut cur: Option<Element> = Some(el.clone());
    while let Some(node) = cur {
        if node.matches(sel).unwrap_or(false) {
            return Some(node);
        }
        cur = node.parent_element();
    }
    None
}

fn set_text(doc: &Document, id: &str, text: &str) {
    if let Some(el) = doc.get_element_by_id(id) {
        el.set_text_content(Some(text));
    }
}