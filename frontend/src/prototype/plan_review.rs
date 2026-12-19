// The selected view belongs to the terminal. The service owns proposal identity and approval.
impl App {
    fn set_view_mode(&mut self, advanced: bool) {
        self.advanced_view = advanced;
        self.reviewed_plan = None;
        self.modal = Modal::None;
        self.notice = if advanced {
            "Advanced view"
        } else {
            "Simple view"
        }
        .into();
        self.mark();
    }

    fn plan_change_draft(&self) -> Value {
        if self.revision_editor.text().is_empty() || !self.plan_is_current() {
            return Value::Null;
        }
        serde_json::json!({"card_id":self.reviewed_plan,"draft":self.revision_editor.snapshot(),
            "editing":self.modal==Modal::PlanChanges})
    }

    fn restore_plan_change(&mut self, value: &Value) {
        if self.advanced_view
            || !self
                .coordination_card()
                .is_some_and(|c| c["card_id"] == value["card_id"])
            || !value["card_id"].is_string()
        {
            return;
        }
        if let Ok(draft) = serde_json::from_value::<Draft>(value["draft"].clone())
            && draft.text.len() <= super::editor::MAX_DRAFT
        {
            self.reviewed_plan = value["card_id"].as_str().map(str::to_owned);
            self.revision_editor = Composer::from_draft(draft);
            if value["editing"] == true {
                self.open(Modal::PlanChanges);
            }
        }
    }

    fn simple_plan_ready(&self) -> bool {
        !self.advanced_view
            && self.coordination_card().is_some()
            && self
                .live
                .as_ref()
                .is_some_and(|live| live.phase == "running")
    }

    fn open_plan_review(&mut self) {
        let Some(id) = self
            .coordination_card()
            .and_then(|c| c["card_id"].as_str())
            .map(str::to_owned)
        else {
            return;
        };
        if self.reviewed_plan.as_deref() != Some(id.as_str()) {
            self.revision_editor = Composer::default();
            self.revision_editor
                .area
                .set_placeholder_text("Describe your changes…");
        }
        self.reviewed_plan = Some(id);
        self.open(Modal::PlanReview);
    }

    fn offer_plan_review(&mut self) {
        if self.simple_plan_ready()
            && self.modal == Modal::None
            && self.focus == Focus::Composer
            && self.composer.text().is_empty()
            && !self.menu
            && self.journal.scroll_back == 0
            && self.journal.connection == "connected"
            && !self.plan_is_current()
        {
            self.open_plan_review();
        }
    }

    fn plan_is_current(&self) -> bool {
        self.reviewed_plan.as_deref().is_some_and(|id| {
            self.coordination_card()
                .is_some_and(|card| card["card_id"] == id)
        })
    }

    fn plan_body(&self) -> (String, String) {
        if self.modal == Modal::ViewMode {
            return (
                "Choose a view".into(),
                format!(
                    "{} Simple\n  Follow current work, answer requests and review the plan.\n\n{} Advanced\n  See call usage, worker activity, scope and policy details.",
                    if self.modal_action == 0 { "›" } else { " " },
                    if self.modal_action == 1 { "›" } else { " " }
                ),
            );
        }
        if !self.plan_is_current() {
            return ("Plan updated".into(),"The plan you opened has changed. Return to the conversation to review the current plan.".into());
        }
        if self.modal == Modal::PlanChanges {
            return (
                "Request changes".into(),
                "What should the coordinator change before you approve?".into(),
            );
        }
        let card = self.coordination_card().unwrap();
        let p = &card["proposal"];
        let mut body = format!(
            "{}\n\n{}",
            p["title"].as_str().unwrap_or("Plan"),
            p["objective"].as_str().unwrap_or("")
        );
        for (field, label) in [
            ("deliverables", "What you’ll get"),
            ("acceptance_criteria", "How it will be checked"),
            ("in_scope", "Included"),
            ("out_of_scope", "Excluded"),
            ("constraints", "Constraints"),
            ("unresolved_decisions", "Open decisions"),
        ] {
            let Some(items) = p[field].as_array().filter(|v| !v.is_empty()) else {
                continue;
            };
            body.push_str(&format!("\n\n{label}"));
            for item in items.iter().filter_map(Value::as_str) {
                body.push_str(&format!("\n• {item}"));
            }
        }
        let policy = &card["policy"];
        if policy["workers"].is_object() {
            body.push_str("\n\nTeam for this request");
            for role in waywr_backend::provider_selection::ROLES {
                body.push('\n');
                body.push_str(&Self::role_summary(policy,role));
            }
            body.push_str(&format!("\nMax workers · {}", Self::worker_limit_label(&policy["workers"]["concurrency"])));
        }
        body.push_str("\n\nOn approval\n");
        body.push_str(&Self::delivery_terms(&card["policy"]));
        let title = card["identity"]["base"]["revision"]
            .as_u64()
            .map(|rev| format!("Review your plan · revision {rev}"))
            .unwrap_or_else(|| "Review your plan".into());
        (title, body)
    }

    fn plan_controls(&self) -> String {
        match self.modal {
            Modal::ViewMode => "↑/↓ choose · Enter apply · Esc back".into(),
            _ if !self.plan_is_current() => "Esc back".into(),
            Modal::PlanReview | Modal::PlanChanges if self.journal.connection != "connected" => {
                "Reconnecting · Esc back".into()
            }
            Modal::PlanReview if self.live.as_ref().is_some_and(|l| l.phase != "running") => {
                "Session paused · Esc back".into()
            }
            Modal::PlanChanges => "Enter send changes · Ctrl-J new line · Esc back".into(),
            _ => {
                let row = ["Approve", "Request changes", "Advanced"]
                    .iter()
                    .enumerate()
                    .map(|(i, label)| {
                        format!(
                            "{}[{label}]",
                            if self.modal_action == i { "›" } else { " " }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("  ");
                format!("{row}\n←/→ choose · Enter select · ↑/↓ scroll · Esc later")
            }
        }
    }

    fn plan_input(&mut self, event: &Event) -> bool {
        if !matches!(
            self.modal,
            Modal::PlanReview | Modal::PlanChanges | Modal::ViewMode
        ) {
            return false;
        }
        if let Event::Key(k) = event
            && k.kind == KeyEventKind::Release
        {
            return true;
        }
        if self.modal != Modal::ViewMode && !self.plan_is_current() {
            if matches!(event,Event::Key(k) if k.code==KeyCode::Esc) {
                self.modal = Modal::None;
            }
            self.mark();
            return true;
        }
        // If a plan appeared just as the user began typing, keep that text.
        if self.modal == Modal::PlanReview
            && (matches!(event, Event::Paste(_))
                || matches!(event,Event::Key(k) if matches!(k.code,KeyCode::Char(_))
                && !k.modifiers.intersects(KeyModifiers::CONTROL|KeyModifiers::ALT)))
        {
            self.open(Modal::PlanChanges);
        }
        if self.modal == Modal::PlanChanges {
            match event {
                Event::Key(k) if k.code == KeyCode::Esc => self.open(Modal::PlanReview),
                Event::Key(k) if k.code == KeyCode::Enter && k.modifiers.is_empty() => {
                    let text = self.revision_editor.text();
                    if k.kind == KeyEventKind::Press
                        && !text.trim().is_empty()
                        && self.journal.connection == "connected"
                    {
                        let context = self.coordination_context("plan_revision");
                        self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"coordination.submit",
                            "payload":{"subject_id":self.conversation_subject,"text":text,"request_revision":true,"interaction":context}})));
                        self.modal = Modal::None;
                        self.notice = "Requested plan changes".into();
                        // Retain the note until a new card arrives so a failed send can be edited.
                    }
                }
                _ => {
                    self.revision_editor.input(event.clone());
                }
            }
            self.mark();
            return true;
        }
        let Event::Key(k) = event else { return true };
        let mode = self.modal == Modal::ViewMode;
        let count = if mode { 2 } else { 3 };
        match k.code {
            KeyCode::Esc => self.modal = Modal::None,
            KeyCode::Up | KeyCode::Down if mode => self.modal_action = 1 - self.modal_action,
            KeyCode::Left | KeyCode::BackTab => {
                self.modal_action = (self.modal_action + count - 1) % count
            }
            KeyCode::Right | KeyCode::Tab => self.modal_action = (self.modal_action + 1) % count,
            KeyCode::Enter if k.kind == KeyEventKind::Press => {
                if mode {
                    self.set_view_mode(self.modal_action == 1);
                } else {
                    match self.modal_action {
                        0 if self.journal.connection == "connected"
                            && self.live.as_ref().is_some_and(|l| l.phase == "running") =>
                        {
                            self.submit_inline_approval("inline_approve");
                            self.modal = Modal::None;
                        }
                        1 => self.open(Modal::PlanChanges),
                        2 => {
                            self.scope_open();
                        }
                        _ => {}
                    }
                }
            }
            KeyCode::Up
            | KeyCode::Down
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::PageUp
            | KeyCode::PageDown => self.handle_modal(*k),
            _ => {}
        }
        self.mark();
        true
    }
}
