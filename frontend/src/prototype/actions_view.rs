#[derive(Clone, Copy, PartialEq, Eq)]
enum RequestKind {
    SignIn,
    AuthRetry,
    AuthFallback,
    Retry,
    Recheck,
    DeliveryFiles,
    Reply,
    Confirmation,
    Question,
    Setup,
    Plan,
    Provider,
    Candidate,
    BranchReview,
}

impl RequestKind {
    fn reply_choices(self) -> [&'static str; 3] {
        let assent = if self == Self::Confirmation { "Approve" } else { "Go ahead" };
        [assent, "Decline", "Custom reply"]
    }
}

#[derive(Clone, PartialEq)]
struct RequestKey(RequestKind, Value);

struct PendingAction<'a> {
    key: RequestKey,
    title: &'static str,
    description: &'a str,
    instruction: &'static str,
    reason: Option<&'a str>,
}

impl PendingAction<'_> {
    fn shows_attention_banner(&self) -> bool {
        matches!(
            self.key.0,
            RequestKind::SignIn | RequestKind::DeliveryFiles | RequestKind::Recheck | RequestKind::Retry | RequestKind::Confirmation | RequestKind::Reply
                | RequestKind::Question
                | RequestKind::Provider
                | RequestKind::Candidate | RequestKind::BranchReview
        )
    }
}

impl App {
    fn pending_actions(&self) -> Vec<PendingAction<'_>> {
        let mut actions = Vec::new();
        if !self.development_mode() {
            return actions;
        }
        let work = self.selected_development_workflow();
        if let Some(work) = work
            && work["status"] == "attention"
            && let Some(prompt) = work["question"]["prompt"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
        {
            if work["question"]["kind"]=="assignment_sign_in" {
                let q=&work["question"];
                let mut reply=serde_json::json!({"work_id":work["work_id"],"revision":work["revision"],"coordination_version":1,
                    "question_sha256":waywr_backend::codec::canonical_sha256(q).unwrap_or_default(),"text":"retry"});
                let reason=q["reason"].as_str();
                actions.push(PendingAction {key:RequestKey(RequestKind::SignIn,serde_json::json!({"provider":q["provider"],
                    "reply":reply,"fallback_available":q["fallback_available"],"reason":q["reason"]})),title:"Sign in to continue",description:prompt,
                    reason,instruction:"Enter opens provider sign-in."});
                actions.push(PendingAction{key:RequestKey(RequestKind::AuthRetry,reply.clone()),title:"Already signed in",description:"Retry these assignments with the selected profiles.",
                    reason:None,instruction:"Enter retries the assignments."});
                if q["fallback_available"]==true {
                    reply["text"]=serde_json::json!("fallback");
                    actions.push(PendingAction{key:RequestKey(RequestKind::AuthFallback,reply),title:"Use approved fallback",
                        description:q["fallback_names"].as_str().unwrap_or("Alternate profile"),reason:None,instruction:"Enter resumes these assignments on the approved alternate profiles."});
                }
            } else {
            let (kind, title, instruction, answer) = match work["question"]["kind"].as_str() {
                Some("coordinator_retry") => (RequestKind::Retry, "Retry coordinator", "Enter requests one fresh decision.", Some("retry")),
                Some("check_prerequisite") => (RequestKind::Recheck, "Run checks again", "Press Enter after setup to rerun the saved checks.", Some("recheck")),
                Some("confirmation") => (RequestKind::Confirmation, "Proposed change", "Press Enter to approve, decline or write a custom reply.", None),
                _ => (RequestKind::Reply, "Coordinator asks", "Press Enter to choose a reply or write your own.", None),
            };
            let payload = if let Some(text) = answer {
                serde_json::json!({"work_id":work["work_id"],"revision":work["revision"],"coordination_version":1,
                    "question_sha256":waywr_backend::codec::canonical_sha256(&work["question"]).unwrap_or_default(),"text":text})
            } else {
                let mut question = serde_json::json!({"work_id":work["work_id"],
                    "question_sha256":waywr_backend::codec::canonical_sha256(&work["question"]).unwrap_or_default()});
                if !self.coordination_mode() { question["revision"] = work["revision"].clone(); }
                question
            };
            actions.push(PendingAction {
                key: RequestKey(kind, payload),
                title,
                description: prompt,
                reason: work["question"]["reason"].as_str(),
                instruction,
            });
            }
        }
        if let Some(work) = work
            && !matches!(work["status"].as_str(), Some("delivered" | "cancelled"))
            && work["recovery"]["cause"] == "delivery_checkout"
            && work["recovery"]["phase"] == "waiting"
            && let Some(detail) = work["recovery"]["detail"].as_str()
        {
            actions.push(PendingAction {
                key: RequestKey(RequestKind::DeliveryFiles, serde_json::json!([work["work_id"], work["recovery"]["recovery_id"]])),
                title: "Finish local delivery",
                description: detail,
                reason: None,
                instruction: "Waywr rechecks automatically and continues when the checkout is ready.",
            });
        }
        for q in self
            .live
            .as_ref()
            .and_then(|live| live.conversation.as_ref())
            .and_then(|chat| chat["questions"].as_array())
            .into_iter()
            .flatten()
            .filter(|q| {
                q["status"] == "open"
                    && (!self.continuous_mode()
                        || q["scope"]["subject_id"] == self.conversation_subject)
            })
        {
            actions.push(PendingAction {
                key: RequestKey(RequestKind::Question, Self::question_key(q)),
                title: "Planning question",
                description: q["prompt"]
                    .as_str()
                    .unwrap_or("The coordinator has a question."),
                reason: q["scope"]["rationale"].as_str(),
                instruction: "Choose an answer or write your own.",
            });
        }
        if self.proposal_needs_setup() {
            actions.push(PendingAction {
                key: RequestKey(
                    RequestKind::Setup,
                    self.coordination_request()
                        .map(|r| r["request_id"].clone())
                        .unwrap_or_default(),
                ),
                title: "Choose project settings",
                description: "The plan needs a starting point and branch.",
                reason: None,
                instruction: "Review the starting files and target branch in project settings.",
            });
        } else if let Some(card) = self.coordination_card() {
            actions.push(PendingAction {
                key: RequestKey(RequestKind::Plan, card["card_id"].clone()),
                title: "Review the plan",
                description: card["proposal"]["title"]
                    .as_str()
                    .unwrap_or("Your plan is ready."),
                reason: None,
                instruction: "Read the plan, then approve it or request changes.",
            });
        }
        if let Some(grant) = self
            .coordination_request()
            .map(|r| &r["provider_grant"])
            .filter(|g| g.is_object())
        {
            actions.push(PendingAction {
                key: RequestKey(RequestKind::Provider, grant["card_id"].clone()),
                title: "Review provider access",
                description: grant["explanation"]
                    .as_str()
                    .unwrap_or("A task needs access to a provider."),
                reason: None,
                instruction: "Review the provider and role in the chat request.",
            });
        }
        if let Some(work) = work
            && (work["candidate"]["requires_handoff"] == true
                || work["candidate"]["state"] == "validating")
            && work["candidate"]["validation"]["accepted"] != true
            && !matches!(work["status"].as_str(), Some("delivered" | "cancelled"))
        {
            let review = &work["branch_review"];
            if review["state"] == "offered" && review["action"].is_object() {
                actions.push(PendingAction {
                    key: RequestKey(RequestKind::BranchReview, review["action"].clone()),
                    title: "Review on working branch",
                    description: review["branch"].as_str().unwrap_or(""),
                    reason: None,
                    instruction: "You can review it in your normal checkout. Acceptance stays open.",
                });
            } else {
                let available = review["state"] == "available";
                actions.push(PendingAction {
                    key: RequestKey(RequestKind::Candidate, work["candidate"]["candidate_id"].clone()),
                    title: if available { "Ready to review on working branch" } else { "Review the finished work" },
                    description: if available { review["branch"].as_str().unwrap_or("") } else { review["reason"].as_str().unwrap_or("Check the finished work and report the result.") },
                    reason: None,
                    instruction: "Review the candidate and report the result.",
                });
            }
        }
        actions
    }

    fn question_key(q: &Value) -> Value {
        serde_json::json!({"question_id":q["question_id"], "revision":q["scope"]["question_revision"]})
    }

    fn actions_body(&self) -> (String, String) {
        let actions = self.pending_actions();
        let title = format!("Inbox · current request ({})", actions.len());
        if actions.is_empty() {
            return (title, "No pending actions for this request.".into());
        }
        if self.inbox_details {
            let Some(a) = actions
                .iter()
                .find(|a| Some(&a.key) == self.inbox_selection.as_ref())
            else {
                return (
                    title,
                    "This request changed. Press Esc to return to the inbox.".into(),
                );
            };
            let mut body = match a.key.0 {
                RequestKind::BranchReview => format!("Place the checked commit {} on {} for review?",
                    a.key.1["commit"].as_str().unwrap_or("").chars().take(12).collect::<String>(), a.description),
                RequestKind::Provider => Self::provider_grant_text(
                    &self.coordination_request().unwrap()["provider_grant"],
                ),
                RequestKind::Candidate => self.development_view()["candidates"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|card| card["candidate_id"] == a.key.1)
                    .map(Self::candidate_text)
                    .unwrap_or_else(|| "Review the candidate instructions in chat.".into()),
                RequestKind::Plan => Self::proposal_card_text(self.coordination_card().unwrap()),
                _ => a.description.into(),
            };
            if a.key.0 == RequestKind::Candidate {
                if let Some(review) = self.development_view()["workflows"].as_array().into_iter().flatten()
                    .find(|w| w["candidate"]["candidate_id"] == a.key.1).map(|w| &w["branch_review"]) {
                    if review["state"] == "available" && let Some(branch) = review["branch"].as_str() {
                        body = format!("Review this commit on {branch} in your normal project checkout.\n\n{body}");
                    } else if let Some(reason) = review["reason"].as_str() {
                        body = format!("{reason}\n\n{body}");
                    }
                }
            }
            if a.key.0 == RequestKind::Reply
                && let Some(work) = self.selected_development_workflow()
                && work["integration_checkout"]["review_branch"].is_string()
            {
                body = format!("{}\n{body}", Self::checkout_guidance(work));
            }
            if let Some(reason) = a.reason.filter(|r| !r.is_empty() && *r != a.description) {
                body.push_str("\n\n");
                body.push_str(reason);
            }
            body.push_str("\n\n");
            body.push_str(a.instruction);
            return (a.title.into(), body);
        }
        let rows = actions
            .iter()
            .map(|a| {
                let preview = a.description.trim().lines().next().unwrap_or("");
                format!("{} · {preview}", a.title)
            })
            .collect::<Vec<_>>();
        (title, rows.join("\n"))
    }

    fn inbox_controls(&self) -> &'static str {
        let actions = self.pending_actions();
        if actions.is_empty() {
            return "Esc close";
        }
        let Some(selected) = actions
            .iter()
            .find(|a| Some(&a.key) == self.inbox_selection.as_ref())
        else {
            return if self.inbox_details {
                "Request changed · Esc inbox"
            } else {
                "Requests updated · ↑/↓ select · Esc close"
            };
        };
        match (selected.key.0, self.inbox_details) {
            (RequestKind::Recheck, false) => "↑/↓ select · Enter rerun checks · D details · Esc close",
            (RequestKind::Recheck, true) => "Enter rerun checks · Esc inbox",
            (RequestKind::Retry, false) => "↑/↓ select · Enter retry · D details · Esc close",
            (RequestKind::Retry, true) => "Enter retry · Esc inbox",
            (_, false) => "↑/↓ select · Enter open · D details · Esc close",
            (RequestKind::BranchReview, true) => "Enter place on working branch · Esc later",
            (RequestKind::DeliveryFiles, true) => "↑/↓ scroll · Esc inbox",
            (RequestKind::SignIn, true) => "Enter sign in · Esc inbox",
            (RequestKind::AuthRetry | RequestKind::AuthFallback, true) => "Enter continue · Esc inbox",
            (RequestKind::Confirmation | RequestKind::Reply | RequestKind::Question, true) => "↑/↓ scroll · Enter answer · Esc inbox",
            (RequestKind::Setup, true) => "↑/↓ scroll · Enter settings · Esc inbox",
            (RequestKind::Plan, true) => "↑/↓ scroll · Enter review plan · Esc inbox",
            (RequestKind::Candidate | RequestKind::Provider, true) => "↑/↓ scroll · Enter reply in chat · Esc inbox",
        }
    }

    fn inbox_question_body(&self) -> (String, String) {
        let Some(q) = self
            .pending_conversation_question()
            .filter(|q| Some(Self::question_key(q)) == self.question_modal_key)
        else {
            return (
                "Question changed".into(),
                "Return to the inbox to see what still needs an answer.".into(),
            );
        };
        let mut rows = vec![
            q["prompt"]
                .as_str()
                .unwrap_or("Your answer is needed.")
                .to_owned(),
            String::new(),
        ];
        let options = q["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        for (i, option) in options
            .chain(std::iter::once("Write an answer"))
            .enumerate()
        {
            rows.push(format!(
                "{} {}",
                if self.question_choice == Some(i) {
                    "›"
                } else {
                    " "
                },
                option
            ));
        }
        if self.question_choice == Some(q["options"].as_array().map_or(0, Vec::len)) {
            rows.push(self.question_text.clone());
        }
        ("Answer the coordinator".into(), rows.join("\n"))
    }

    fn scroll_to_inbox_answer(&mut self) {
        let Some(index) = self.question_choice else {
            return;
        };
        let Some(q) = self.pending_conversation_question() else {
            return;
        };
        let width = self.modal_rect.width.saturating_sub(2).max(1);
        let height = self.modal_rect.height.saturating_sub(4).max(1);
        let prompt = q["prompt"].as_str().unwrap_or("");
        let options = q["options"]
            .as_array()
            .into_iter()
            .flatten()
            .take(index)
            .filter_map(Value::as_str)
            .map(|s| format!("  {s}"))
            .collect::<Vec<_>>();
        let preceding = format!("{prompt}\n\n{}", options.join("\n"));
        let lines = Paragraph::new(Self::safe(&preceding))
            .wrap(Wrap { trim: false })
            .line_count(width);
        self.modal_scroll = lines
            .saturating_add(2)
            .saturating_sub(height as usize)
            .min(u16::MAX as usize) as u16;
    }

    fn inbox_reply_slot(question: &Value) -> String {
        format!("subject:inbox-reply:{}:{}", question["work_id"].as_str().unwrap_or(""),
            question["question_sha256"].as_str().unwrap_or(""))
    }

    fn selected_inbox_request(&self) -> Option<PendingAction<'_>> {
        self.pending_actions().into_iter().find(|a| Some(&a.key) == self.inbox_selection.as_ref())
    }

    fn offer_branch_review(&mut self) {
        if self.modal != Modal::None || self.focus != Focus::Composer || !self.composer.text().is_empty()
            || self.menu || self.journal.scroll_back != 0 || self.journal.connection != "connected" { return; }
        let Some(key) = self.single_branch_review() else { return; };
        if self.seen_branch_review.as_ref() == Some(&key.1) { return; }
        self.seen_branch_review = Some(key.1.clone());
        self.open(Modal::Actions);
        self.inbox_inline = true;
        self.inbox_details = true;
    }

    fn single_branch_review(&self) -> Option<RequestKey> {
        let actions = self.pending_actions();
        match actions.as_slice() {
            [action] if action.key.0 == RequestKind::BranchReview => Some(action.key.clone()),
            _ => None,
        }
    }

    fn open_notification(&mut self) -> bool {
        let actions = self.pending_actions();
        if actions.is_empty() { return false; }
        let direct = actions.len() == 1 && matches!(actions[0].key.0,
            RequestKind::Reply | RequestKind::Question | RequestKind::Confirmation | RequestKind::BranchReview);
        self.open(Modal::Actions);
        if direct {
            self.inbox_key(KeyEvent::new(KeyCode::Enter,KeyModifiers::NONE));
            self.inbox_inline = true;
        }
        true
    }

    fn inbox_reply_input(&mut self, event: Event) {
        if matches!(event, Event::Resize(..)) { self.mark(); return; }
        if let Event::Key(k) = &event && k.kind != KeyEventKind::Release {
            match k.code {
                KeyCode::PageUp => self.modal_scroll = self.modal_scroll.saturating_sub(6),
                KeyCode::PageDown => self.modal_scroll = self.modal_scroll.saturating_add(6).min(self.modal_scroll_limit),
                _ => {}
            }
            if matches!(k.code, KeyCode::PageUp | KeyCode::PageDown) { self.mark(); return; }
        }
        if let Some(path) = self.reply_file_path.as_mut() {
            match &event {
                Event::Key(k) if k.kind == KeyEventKind::Release => return,
                Event::Key(k) if k.code == KeyCode::Esc => {
                    self.reply_file_path = None;
                    self.notice.clear();
                }
                Event::Key(k) if k.code == KeyCode::Enter => {
                    if k.kind != KeyEventKind::Press { return; }
                    let name = path.text();
                    let Some(root) = &self.reply_project else { return };
                    match super::reply_file::append(root, &name, &self.scope_editor.text()) {
                        Ok(text) => {
                            let draft = Draft {text, ..self.scope_editor.snapshot()};
                            self.scope_editor = Composer::from_draft(draft.clone());
                            if let Some(key) = &self.inbox_selection {
                                self.journal.drafts.insert(Self::inbox_reply_slot(&key.1), draft);
                            }
                            self.reply_file_path = None;
                            self.modal_action = 2;
                            self.notice = format!("Attached {name} · review your reply and press Enter to send");
                        }
                        Err(error) => self.notice = format!("Could not attach file: {error}"),
                    }
                }
                _ => { if let EditResult::Refused(reason) = path.input(event) { self.notice = reason.into(); } }
            }
            self.mark();
            return;
        }
        if matches!(&event, Event::Key(k) if k.code == KeyCode::Esc && k.kind == KeyEventKind::Press) {
            self.modal = if self.inbox_inline { Modal::None } else { Modal::Actions };
            self.inbox_inline = false;
            self.modal_scroll = 0;
            self.mark();
            return;
        }
        let Some(key) = self.inbox_selection.as_ref() else { return };
        let slot = Self::inbox_reply_slot(&key.1);
        if self.inbox_reply_pending.values().any(|pending| pending == &slot) { return; }
        if let Event::Key(k) = &event && k.kind != KeyEventKind::Release {
            if k.code == KeyCode::Char('o') && k.modifiers == KeyModifiers::CONTROL && self.reply_project.is_some() {
                let mut path = Composer::default();
                path.area.set_placeholder_text("Path relative to this project…");
                self.reply_file_path = Some(path);
                self.notice.clear();
                self.mark();
                return;
            }
            let step = match k.code {
                KeyCode::Tab => 1, KeyCode::BackTab => 2,
                KeyCode::Right if self.modal_action != 2 || self.scope_editor.text().is_empty() => 1,
                KeyCode::Left if self.modal_action != 2 || self.scope_editor.text().is_empty() => 2,
                _ => 0,
            };
            if step > 0 { self.modal_action = (self.modal_action + step) % 3; self.mark(); return; }
        }
        if matches!(&event, Event::Key(k) if k.code == KeyCode::Enter && !k.modifiers.contains(KeyModifiers::SHIFT)) {
            let text = match self.modal_action {
                0 | 1 => key.0.reply_choices()[self.modal_action].into(),
                _ => self.scope_editor.text(),
            };
            if text.len() > waywr_backend::development::MAX_REPLY_BYTES {
                self.notice = "Shorten the reply to 16,000 bytes before sending".into();
                self.mark();
                return;
            }
            if matches!(event, Event::Key(k) if k.kind == KeyEventKind::Press)
                && !text.trim().is_empty() && self.journal.connection == "connected"
                && self.selected_inbox_request().is_some() {
                let mut payload = key.1.clone();
                payload["text"] = Value::String(text);
                if self.coordination_mode() {
                    payload["coordination_version"] = 1.into();
                    payload["revision"] = self.selected_development_workflow().unwrap()["revision"].clone();
                }
                self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"development.reply","payload":payload})));
            }
            return;
        }
        if !matches!(event, Event::Paste(_) | Event::Key(_)) || matches!(event, Event::Key(k) if k.code == KeyCode::F(2)) {return;}
        match self.scope_editor.input(event) {
            EditResult::Changed => {
                self.modal_action = 2;
                let draft = self.scope_editor.snapshot();
                if draft.text.is_empty() { self.journal.drafts.remove(&slot); }
                else { self.journal.drafts.insert(slot,draft); }
            }
            EditResult::Refused(reason) => self.notice = reason.into(),
            _ => {}
        }
        self.mark();
    }

    pub fn inbox_reply_queued(&mut self, action: &str, id: &str) {
        if action == "development.reply" && self.modal == Modal::InboxReply
            && let Some(key) = self.inbox_selection.as_ref() {
            self.inbox_reply_pending.insert(id.into(),Self::inbox_reply_slot(&key.1));
            self.mark();
        }
    }

    pub fn inbox_reply_result(&mut self, id: &str, result: &Value) {
        let Some(slot) = self.inbox_reply_pending.remove(id) else {return};
        if result["status"] == "accepted" {
            self.journal.drafts.remove(&slot);
            if self.modal == Modal::InboxReply && self.inbox_selection.as_ref().is_some_and(|k|Self::inbox_reply_slot(&k.1)==slot) {
                self.modal = Modal::None;
            }
        }

        self.mark();
    }

    fn inbox_key(&mut self, key: KeyEvent) {
        let actions = self.pending_actions();
        let selected = actions
            .iter()
            .position(|a| Some(&a.key) == self.inbox_selection.as_ref());
        let last = actions.len().saturating_sub(1);
        let step = self.modal_rect.height.saturating_sub(4).max(1) as usize;
        if !self.inbox_details {
            let next = match key.code {
                KeyCode::Up | KeyCode::BackTab => Some(selected.unwrap_or(1).saturating_sub(1)),
                KeyCode::Down | KeyCode::Tab => Some(selected.map_or(0, |i| i + 1).min(last)),
                KeyCode::PageUp => Some(selected.unwrap_or(0).saturating_sub(step)),
                KeyCode::PageDown => Some((selected.unwrap_or(0) + step).min(last)),
                KeyCode::Home => Some(0),
                KeyCode::End => Some(last),
                _ => None,
            };
            if let Some(i) = next {
                self.inbox_selection = actions.get(i).map(|a| a.key.clone());
                self.mark();
                return;
            }
        }
        match key.code {
            KeyCode::Esc if self.inbox_inline => {
                self.inbox_inline = false;
                self.modal = Modal::None;
            }
            KeyCode::Esc if self.inbox_details => self.inbox_details = false,
            KeyCode::Esc => self.modal = Modal::None,
            KeyCode::Char('d' | 'D') if selected.is_some() => {
                self.inbox_details = !self.inbox_details
            }
            KeyCode::Enter if key.kind == KeyEventKind::Press => {
                let Some(i) = selected else { return };
                let key = actions[i].key.clone();
                if key.0 == RequestKind::BranchReview { self.seen_branch_review = Some(key.1.clone()); }
                match key.0 {
                    RequestKind::BranchReview if !self.inbox_details => self.inbox_details = true,
                    RequestKind::BranchReview => {
                        if self.journal.connection != "connected" { return; }
                        self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"candidate.review_on_branch","payload":key.1})));
                        self.modal = Modal::None;
                        self.inbox_inline = false;
                    }
                    RequestKind::DeliveryFiles => self.inbox_details = true,
                    RequestKind::SignIn => {
                        let provider=key.1["provider"].as_str().unwrap_or("");
                        self.open_login(Some(provider.into()));
                        if let Some(login)=self.login.as_mut() {
                            login.providers.retain(|p|p["id"]==provider);
                            if login.providers.is_empty(){login.providers.push(serde_json::json!({"id":provider}));}
                            login.provider=0;
                            login.stage=1;
                            login.assignment=Some(key.1);
                        }
                    }
                    RequestKind::AuthRetry | RequestKind::AuthFallback | RequestKind::Recheck | RequestKind::Retry => {
                        self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"development.reply","payload":key.1})));
                        self.modal = Modal::None;
                    }
                    RequestKind::Question => {
                        self.open(Modal::Question);
                        self.scroll_to_inbox_answer();
                        return;
                    }
                    RequestKind::Reply | RequestKind::Confirmation => {
                        let slot = Self::inbox_reply_slot(&key.1);
                        self.scope_editor = Composer::from_draft(self.journal.drafts.get(&slot).cloned().unwrap_or_default());
                        self.scope_editor.area.set_placeholder_text("Write your reply…");
                        self.notice.clear();
                        self.reply_file_path = None;
                        self.open(Modal::InboxReply);
                        if key.0 == RequestKind::Reply || !self.scope_editor.text().is_empty() { self.modal_action = 2; }
                    }
                    RequestKind::Setup => {
                        self.open(Modal::Settings);
                        self.provider_section = 6;
                        self.provider_row = 0;
                    }
                    RequestKind::Plan => {
                        if self.simple_plan_ready() { self.open_plan_review(); } else if self.select_conversation_scope() {
                            self.scope_open();
                        } else {
                            self.inbox_details = true;
                        }
                    }
                    RequestKind::Candidate | RequestKind::Provider if !self.inbox_details => {
                        self.inbox_details = true
                    }
                    RequestKind::Candidate | RequestKind::Provider => {
                        let seq = match key.0 {
                            RequestKind::Candidate => self.development_view()["candidates"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .find(|c| c["candidate_id"] == key.1)
                                .and_then(|c| c["event_seq"].as_u64()),
                            _ => self
                                .coordination_request()
                                .and_then(|r| r["provider_grant"]["event_seq"].as_u64()),
                        };
                        if let Some(seq) = seq {
                            self.journal.scroll_anchor_seq = Some(seq);
                            self.journal.scroll_anchor_line = 0;
                        }
                        self.modal = Modal::None;
                        self.set_target(Target::Coordinator);
                    }
                }
            }
            _ => return,
        }
        self.modal_scroll = 0;
        self.mark();
    }
}
