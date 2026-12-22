// Application-owned conversational context. Inspection never changes the composer owner.
impl App {
    pub fn coordination_mode(&self) -> bool {
        self.live
            .as_ref()
            .and_then(|l| l.conversation.as_ref())
            .is_some_and(|c| c["coordination"]["version"] == 1)
    }
    fn coordination_request(&self) -> Option<&Value> {
        self.live.as_ref()?.conversation.as_ref()?["coordination"]["requests"]
            .as_array()?
            .iter()
            .find(|r| r["subject_id"] == self.conversation_subject)
    }
    fn coordination_card(&self) -> Option<&Value> {
        self.coordination_request()?
            .get("card")
            .filter(|c| c["ready"] == true)
    }
    fn coordination_status(&self) -> String {
        if self.live.as_ref().is_some_and(|l| l.phase != "running") {
            return "Paused".into();
        }
        let rows = self.queue_rows();
        if rows
            .iter()
            .any(|r| r["subject_id"] == self.conversation_subject && r["status"] == "reserved")
        {
            return "Preparing plan / replying".into();
        }
        if rows
            .iter()
            .any(|r| r["subject_id"] == self.conversation_subject && r["status"] == "queued")
        {
            return "Waiting for coordinator".into();
        }
        self.coordination_request()
            .and_then(|r| r["status"].as_str())
            .unwrap_or("Discussing")
            .into()
    }
    fn simple_coordination_view(&self) -> bool {
        self.coordination_mode() && !self.advanced_view
    }

    fn running_assignment_summary(&self) -> Option<String> {
        let mut workers = self.active_workers().into_iter().filter(|unit|
            !unit["recovery"].is_object() || unit["recovery"]["phase"] == "resolved");
        workers.next().map(|unit| {
            let role = Self::role_label(unit["role"].as_str().unwrap_or("implementation"));
            let title = unit["title"].as_str().or_else(|| unit["name"].as_str()).unwrap_or("Assignment in progress");
            let others = workers.count();
            if others == 0 { format!("{role} · {title}") }
            else { format!("{role} + {others} more · {title}") }
        })
    }

    fn provider_wait_status(kind: &Value, retry_at: &Value) -> (String,String) {
        let headline = match kind.as_str() {
            Some("quota") => "Coordinator quota exhausted",
            Some("context_overflow") => "Coordinator context is full",
            _ => "Coordinator rate limited",
        };
        let detail = if let Some(at) = retry_at.as_f64() {
            let seconds = (at - waywr_backend::execution::now()).ceil() as i64;
            if seconds > 0 {format!("Retry in {seconds}s · /model to switch")}
            else {"Preparing the next coordinator call".into()}
        } else if kind=="context_overflow" {
            "Required context exceeds this model’s limit. Use /model to choose a larger approved model.".into()
        } else {"No reset time supplied. Use /model to switch or retry after restoring quota.".into()};
        (headline.into(),detail)
    }

    /// The pinned summary describes the open topic. A saved call's usage or a
    /// different topic's workers cannot establish current activity here.
    fn everyday_status(&self, live: &LiveState) -> (String, String) {
        let work = self.selected_development_workflow().unwrap_or(&Value::Null);
        let recovery = &work["recovery"];
        let no_input = "No input needed".to_owned();
        match live.phase.as_str() {
            "paused" => return ("Session paused".into(), "Use /resume when you’re ready to continue".into()),
            "draining" | "exit-requested" => return ("Pausing the session".into(), "Waiting for work to settle".into()),
            "running" => {}
            _ => return ("Waiting for project status".into(), "You can keep drafting".into()),
        }
        match live.service_attention["status"].as_str() {
            Some("stopped") => return ("Project scheduling stopped".into(), "Open /status for the cause and next step".into()),
            Some("recovering") => return ("Project service recovering".into(), "Open /status for details".into()),
            _ => {}
        }

        let foreground = self.foreground_coordinator();
        let coordinator = if let Some(turn) = foreground {
            Some(if turn["interrupt_requested"] == true || self.interrupt_pending.as_ref().is_some_and(|(id,_)| turn["turn_id"] == *id) {
                "Stopping the coordinator"
            } else { "Coordinator replying" })
        } else if work["status"] == "running" && !Self::pending_operation_blocked(work) {
            match work["pending"]["kind"].as_str() {
                Some("coordinate") => Some("Coordinator reviewing progress"),
                Some("check") => Some("Running project checks"),
                _ => None,
            }
        } else { None };

        let assignment = match work["status"].as_str() {
            Some("running" | "attention") => self.running_assignment_summary(),
            _ => None,
        };
        if work["provider_blocked"].is_object() {
            if work["provider_blocked"]["proof"]["category"]=="authentication" {
                return ("Coordinator credentials rejected".into(),"Open /login, then F3 → Profiles → A to resume, or /model to switch.".into());
            }
            return ("Provider setup needs attention".into(), "Open F3 to review the provider and request policy".into());
        }
        if recovery["decision_needed"] == true && recovery["phase"] != "resolved" {
            return ("A decision is needed".into(), "Open /inspect to review the blocker".into());
        }
        if let Some(label) = coordinator {
            return (label.into(), assignment.unwrap_or(no_input));
        }
        let queue = &live.conversation.as_ref().unwrap_or(&Value::Null)["continuous"]["queue"];
        if let Some(wait)=queue.as_array().into_iter().flatten()
            .find(|r|r["subject_id"]==self.conversation_subject && r["provider_wait"].is_object()).map(|r|&r["provider_wait"]) {
            return Self::provider_wait_status(&wait["refusal_kind"], &wait["retry_at"]);
        }
        if work["capacity_refusal"].is_object() && work["pending"].is_null() && work["status"]=="running" {
            return Self::provider_wait_status(&work["capacity_refusal"]["refusal_kind"], &work["capacity_retry_at"]);
        }
        if recovery.is_object() && recovery["phase"] != "resolved" {
            let headline = match recovery["cause"].as_str() {
                Some("capacity") => "Waiting for provider capacity",
                Some("uncertain_execution") => "Waiting to confirm the last run",
                _ if recovery["scope"] == "assignment" => "An assignment is waiting",
                _ => "Work is waiting to resume",
            };
            let detail = assignment.unwrap_or_else(|| "No decision requested · /inspect for details".into());
            return (headline.into(), detail);
        }
        if let Some(label) = assignment {
            return (label, "No input needed · F6 all tasks".into());
        }

        let has_message = |status: &str| queue.as_array().into_iter().flatten()
            .any(|row| row["subject_id"] == self.conversation_subject && row["status"] == status);
        if has_message("held") {
            return ("A message is on hold".into(), "Open F7 to review it".into());
        }
        if has_message("queued") {
            return ("Message queued for the coordinator".into(), no_input);
        }
        match work["status"].as_str() {
            Some("delivered") => {
                let pr=self.pr_record(&work["work_id"]);
                if work["delivery"]["kind"] == "review-pr" && pr["observed_head"].is_null() {
                    return (format!("Ready to update PR #{}",work["delivery"]["destination"]["number"]),"/deliverable · Review and publish the repair".into());
                }
                let headline = if work["delivery"]["kind"] == "review-pr" { format!("PR #{} · {}",pr["number"],pr["phase"].as_str().unwrap_or("updated")) } else if work["delivery"]["kind"] == "github-pr" { "Pull request merged".into() }
                    else if let Some(target) = work["delivery"]["target"].as_str().or(work["main_branch"].as_str()) {
                        format!("Delivered to {target}")
                    } else { "Work delivered".into() };
                let hint=if pr["phase"]=="failed" {"/deliverable · Ask coordinator to fix failed CI"}
                    else if pr.is_object(){"/deliverable · View pull request"}
                    else{"/deliverable · Manage branches or prepare a pull request"};
                (headline, hint.into())
            }
            Some("cancelled") => ("Work cancelled".into(), "You can start a new request".into()),
            Some("cancelling") => ("Stopping work".into(), "Waiting for active assignments to settle".into()),
            Some("attention") => ("Work needs attention".into(), "Open /inspect for the blocker and next step".into()),
            Some("initializing") => ("Preparing the project".into(), no_input),
            Some("running") => ("Waiting for the next task step".into(), no_input),
            _ if self.model_setup_needed() => ("Set up the coordinator".into(), "Open F3 to choose a model".into()),
            _ if self.native_dialogue_blocked() => ("Coordinator unavailable".into(), "Open /status for the reason".into()),
            _ => ("Ready for your message".into(), "Describe the work or ask the coordinator a question".into()),
        }
    }

    fn coordination_context(&self, source: &str) -> Value {
        serde_json::json!({"version":1,"subject_id":self.conversation_subject,"request_id":self.coordination_request().map(|r|r["request_id"].clone()),"card_id":self.coordination_card().map(|c|c["card_id"].clone()),"reply_to_question":self.pending_conversation_question().map(|q|serde_json::json!({"question_id":q["question_id"],"revision":q["scope"]["question_revision"]})),"candidate":self.development_workflow().filter(|w|w["candidate"]["presented"]==true).map(|w|serde_json::json!({"work_id":w["work_id"],"candidate_id":w["candidate"]["candidate_id"],"commit":w["candidate"]["commit"]})),"development_question":self.development_workflow().filter(|w|!w["question"].is_null()).map(|w|serde_json::json!({"work_id":w["work_id"],"revision":w["revision"],"question_sha256":waywr_backend::codec::canonical_sha256(&w["question"]).unwrap_or_default()})),"provider_card_id":self.coordination_request().map(|r|r["provider_grant"]["card_id"].clone()),"provenance":{"kind":source,"deliberate_submission":true}})
    }
    fn role_label(role: &str) -> &str {
        match role {
            "coordinator" => "Coordinator",
            "implementation" => "Worker",
            "review" => "Reviewer",
            "qa" => "QA / Tester",
            other => other,
        }
    }

    fn worker_limit_label(limit: &Value) -> String {
        if limit == "unlimited" { "No limit".into() }
        else { limit.as_u64().map(|n|n.to_string()).unwrap_or_else(||"Unreported".into()) }
    }

    fn role_summary(policy: &Value, role: &str) -> String {
        let pin = &policy["request_roles"][role];
        let (selection, source) = if pin.is_object() {
            (pin, "fixed for this request")
        } else if let Some(active) = policy["routing"]["profiles"].as_object().and_then(|profiles|
            profiles.values().find(|entry| role == "coordinator" && entry["source"] == "current coordinator binding")) {
            (active, "active")
        } else {
            (&policy["routing"]["defaults"][role], "default")
        };
        let profile = if selection["profile"].is_object() {
            &selection["profile"]
        } else if role == "coordinator" { &policy["coordinator"] } else { &policy["workers"] };
        let level = profile["options"]["reasoning"].as_str().or_else(||profile["effort"].as_str())
            .filter(|s| *s != "provider_default").map(|s| format!(" · {s}")).unwrap_or_default();
        format!("{}: {}/{}{level} ({source})",Self::role_label(role),
            profile["provider"].as_str().unwrap_or("?"),profile["model"].as_str().unwrap_or("?"))
    }
    fn delivery_terms(policy: &Value) -> String {
        let mut text = String::new();
        let workflow = &policy["project_workflow"];
        let target = workflow["target"].as_str().unwrap_or("main");
        if workflow["baseline_input"] == "initialize-files" {
            text.push_str(&format!("Start with {} project files. ",
                workflow["input_manifest"]["files"].as_u64().unwrap_or(0)));
        }
        if workflow["completion"] == "review-pr" {
            let dest = &workflow["pr_destination"];
            text.push_str(&format!("Prepare the checked repair for {} #{}. You confirm publication in /deliverable.\n",
                dest["repository"].as_str().unwrap_or("?"),dest["number"]));
        } else if workflow["completion"] == "github-pr" {
            text.push_str(&format!("Open a PR in {} via {} and {} merge into {target} after checks.\n",
                workflow["repository"].as_str().unwrap_or("?"),
                workflow["remote"].as_str().unwrap_or("?"),
                workflow["merge_method"].as_str().unwrap_or("?")));
        } else {
            text.push_str(&format!("Build, check and deliver to the working branch {target}.\n"));
            if let Some(destination) = workflow["merge_target"].as_str().filter(|d| *d != target) {
                text.push_str(&format!("Merge into {destination} when you confirm in /deliverable.\n"));
            }
        }
        if workflow["human_validation"] == true {
            text.push_str("You review the result before integration.\n");
        }
        if policy["dependency_network"] == true {
            text.push_str("Workers may download dependencies.\n");
        }
        if let Some(roots) = workflow["generated_outputs"].as_array().filter(|a| !a.is_empty()) {
            let names = roots.iter().filter_map(Value::as_str).collect::<Vec<_>>();
            text.push_str(&format!("Clean generated outputs in {}.\n", names.join(", ")));
        }
        text
    }
    fn proposal_card_text(card: &Value) -> String {
        let p = &card["proposal"];
        let policy = &card["policy"];
        let short = |value: &Value, n: usize| {
            let text = value.as_str().unwrap_or("");
            let mut s = text.chars().take(n).collect::<String>();
            if text.chars().count() > n {
                s.push('…');
            }
            s
        };
        let mut text = format!(
            "{} · proposal v{}\n{}\n",
            p["title"].as_str().unwrap_or("Request"),
            card["identity"]["base"]["revision"],
            short(&p["objective"], 240)
        );
        text.push_str(&Self::delivery_terms(policy));
        for role in waywr_backend::provider_selection::ROLES {
            if role == "qa" && policy["routing"]["roles"][role].as_array().is_none_or(Vec::is_empty) { continue; }
            text.push_str(&Self::role_summary(policy, role));
            text.push('\n');
        }
        for decision in p["unresolved_decisions"].as_array().into_iter().flatten() {
            text.push_str(&format!("Approving leaves this open: {}\n", decision.as_str().unwrap_or("")));
        }
        text.push_str("/plan for deliverables, acceptance checks and full permissions.");
        text
    }
    fn present_visible_card(&mut self, top: usize, height: usize, width: u16) {
        if !self.coordination_mode() || height == 0 || self.journal.connection != "connected" {
            return;
        }
        if self.modal != Modal::None && self.modal != Modal::PlanReview && !(self.modal == Modal::Scope && self.scope_step == 3) {
            return;
        }
        let Some(card) = self.coordination_card().cloned() else {
            return;
        };
        let Some(id) = card["card_id"].as_str() else {
            return;
        };
        if card["presented"] == true || self.card_presenting.as_deref() == Some(id) {
            return;
        }
        if self.modal == Modal::PlanReview && !self.plan_is_current() {return;}
        if self.modal == Modal::PlanReview || self.modal == Modal::Scope && self.scope_step == 3 {
            self.card_presenting = Some(id.into());
            self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"coordination.present","payload":{"subject_id":self.conversation_subject,"card_id":id}})));
            return;
        }
        if !self.advanced_view { return; }
        let mut line = 0;
        for message in self
            .journal
            .messages
            .iter()
            .filter(|m| self.visible_message(m))
        {
            let count = Paragraph::new(self.message_text(message, width))
                .wrap(Wrap { trim: false })
                .line_count(width.max(1));
            if self.card_seqs.get(&message.seq).is_some_and(|v| v == id)
                && line < top + height
                && line + count > top
            {
                self.card_presenting = Some(id.into());
                self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"coordination.present","payload":{"subject_id":self.conversation_subject,"card_id":id}})));
                break;
            }
            line += count;
        }
    }
    fn inline_card_action(&mut self) {
        match self.card_action {
            1 => self.submit_inline_approval("inline_approve"),
            2 => {
                self.focus = Focus::Composer;
                self.notice = "Describe the change to this proposal; approval stays pending".into();
            }
            3 | 4 => {
                let Some(card) = self.coordination_card() else {
                    return;
                };
                let value = serde_json::json!({"action":"coordination.disposition","payload":{"subject_id":self.conversation_subject,"card_id":card["card_id"],"disposition":if self.card_action==3{"defer"}else{"reject"}}});
                self.intent(LiveIntent::Dialogue(value));
            }
            _ => self.open(Modal::Scope),
        }
        self.mark();
    }
    fn coordination_event(&mut self, kind: &str, body: &Value) {
        if kind == "conversation.turn_completed" || kind == "conversation.turn_stopped" {
            if let Some(id) = body["turn_id"].as_str() {
                self.finished_turns.push_back(id.into());
                while self.finished_turns.len() > 64 {
                    self.finished_turns.pop_front();
                }
                if self.delivery_turn.as_deref() == Some(id) {
                    self.notice = if kind == "conversation.turn_completed" {
                        "Reply complete"
                    } else {
                        "Reply stopped; inspect this request"
                    }
                    .into();
                    self.delivery_turn = None;
                }
            }
        }
        if kind == "conversation.answer_continuation" {
            if body["subject_id"] != self.conversation_subject {
                return;
            }
            self.delivery_turn = body["turn_id"].as_str().map(str::to_owned);
            self.notice = "Answer saved; waiting for coordinator".into();
        }
        if kind == "conversation.turn_reserved"
            && self.delivery_turn.as_deref() == body["turn_id"].as_str()
        {
            self.notice = "Coordinator replying…".into();
        }
        if kind == "conversation.input_result" {
            if let Some(id) = body["input_id"].as_str() {
                self.finished_inputs.push_back(id.into());
                while self.finished_inputs.len() > 64 {
                    self.finished_inputs.pop_front();
                }
            }
            if body["submitted_subject"] != self.conversation_subject
                && body["subject_id"] != self.conversation_subject
            {
                return;
            }
            if body["submitted_subject"] == self.conversation_subject
                && body["subject_id"]
                    .as_str()
                    .is_some_and(|s| s != self.conversation_subject)
            {
                self.conversation_subject = body["subject_id"].as_str().unwrap().into();
                self.card_action = 0;
            }
            if let Some(turn) = body["outcome"]["turn_id"].as_str() {
                if self.finished_turns.iter().any(|v| v == turn) {
                    self.delivery_turn = None;
                    self.notice = "Reply complete".into();
                    return;
                }
                self.delivery_turn = Some(turn.into());
            }
            self.notice = if body["outcome"]["status"] == "rejected" {
                format!(
                    "Input refused: {}",
                    body["outcome"]["message"]
                        .as_str()
                        .unwrap_or("Inspect retained input")
                )
            } else if body["route"] == "authorize_scope" {
                "Proposal approved".into()
            } else if body["route"] == "answer_conversation" {
                if body["outcome"]["question"]["disposition"] == "defer" {
                    "Question deferred"
                } else {
                    "Answer saved; preparing proposal"
                }
                .into()
            } else if body["route"] == "clarify_provider" {
                "Name one exact configured profile or use F3".into()
            } else if body["route"] == "clarify_approval" {
                body["outcome"]["clarification"]["reason"].as_str()
                    .unwrap_or("Review the current proposal before approving.").into()
            } else {
                "Message accepted".into()
            };
        }
    }
    pub fn message_acknowledgement(&mut self, id: &str, out: &Value) -> bool {
        if out["input_id"].is_string()&&out["delivery"]=="pending"{
            self.notice="Steering pending · applies at the next agent boundary".into();return true;
        }
        if out["input_id"].is_string() {
            if !self.finished_inputs.iter().any(|v| v == id) {
                self.notice = "Message received; resolving its saved request context".into();
            }
            return true;
        }
        if let Some(turn) = out["turn_id"].as_str() {
            let status = self
                .live
                .as_ref()
                .and_then(|l| l.conversation.as_ref())
                .and_then(|c| c["turns"].as_array())
                .and_then(|a| a.iter().find(|t| t["turn_id"] == turn))
                .and_then(|t| t["status"].as_str());
            self.notice =
                if self.finished_turns.iter().any(|v| v == turn) || status == Some("completed") {
                    self.delivery_turn = None;
                    "Reply complete"
                } else if status == Some("reserved") {
                    self.delivery_turn = Some(turn.into());
                    "Coordinator replying…"
                } else {
                    self.delivery_turn = Some(turn.into());
                    "Message accepted; waiting for coordinator"
                }
                .into();
            return true;
        }
        false
    }
    fn discuss_selected_request(&mut self) {
        let subject = self
            .live
            .as_ref()
            .and_then(|l| l.selected(self.journal.selected_task))
            .and_then(|t| t["task_id"].as_str())
            .and_then(|task| {
                self.live.as_ref()?.conversation.as_ref()?["continuous"]["subjects"]
                    .as_array()?
                    .iter()
                    .find(|s| s["task_id"] == task)?["subject_id"]
                    .as_str()
            })
            .map(str::to_owned);
        if let Some(subject) = subject {
            if let Some(original) = self.input_history.take_original() {
                self.composer = Composer::from_draft(original);
                self.draft_reply = self.history_reply.take().filter(|v| !v.is_null());
            }
            let old = format!(
                "subject:{}:{}",
                self.conversation_subject,
                Self::request_draft_slot(self.journal.target)
            );
            if let Some(context) = self.draft_reply.take() {
                self.draft_replies.insert(old.clone(), context);
            }
            self.journal.drafts.insert(old, self.composer.snapshot());
            self.conversation_subject = subject;
            self.journal.target = Target::Coordinator;
            let key = format!(
                "subject:{}:{}",
                self.conversation_subject,
                Self::request_draft_slot(self.journal.target)
            );
            self.composer =
                Composer::from_draft(self.journal.drafts.get(&key).cloned().unwrap_or_default());
            self.draft_reply = self.draft_replies.get(&key).cloned();
            self.freeze_unbound_draft();
            self.card_action = 0;
            self.focus = Focus::Composer;
            self.mark();
        } else {
            self.notice = "The inspected task has no linked request".into();
        }
    }
}

#[cfg(test)]
mod coordination_ui_tests {
    use super::*;
    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }
    pub(super) fn app() -> App {
        let mut a = tests::continuous_app();
        let scope = a.live.as_ref().unwrap().detail.as_ref().unwrap()["scope"].clone();
        a.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"] = serde_json::json!({"version":1,"requests":[{"request_id":"old","subject_id":"discussion","task_id":"t-scope","scope":scope,"status":"Awaiting your approval","card":null},{"request_id":"new","subject_id":"discussion-new","task_id":null,"scope":null,"status":"Discussing","card":null}]});
        a
    }
    #[test]
    fn coordination_unbound_owner_survives_inspection_targets_and_restart() {
        let mut a = app();
        a.conversation_subject = "discussion-new".into();
        a.input(Event::Paste("My new draft".into()));
        a.set_target(Target::Coordinator);
        assert_eq!(a.conversation_subject, "discussion-new");
        assert_eq!(a.composer.text(), "My new draft");
        assert!(a.current_scope().is_none());
        a.select_task(0);
        a.open(Modal::Settings);
        a.input(key(KeyCode::Esc));
        assert_eq!(a.message_payload("answer")["subject_id"], "discussion-new");
        let state = a.conversation_ui_state();
        let mut b = app();
        b.restore_conversation_ui(&state).unwrap();
        assert_eq!(b.conversation_subject, "discussion-new");
        assert_eq!(b.composer.text(), "My new draft");
        assert!(b.current_scope().is_none());
        b.discuss_selected_request();
        assert_eq!(b.conversation_subject, "discussion");
        assert!(b.current_scope().is_some());
    }
    #[test]
    fn coordination_completed_turn_wins_a_late_delivery_acknowledgement() {
        let mut a = app();
        a.coordination_event(
            "conversation.turn_completed",
            &serde_json::json!({"turn_id":"c-one"}),
        );
        a.message_acknowledgement(
            "command",
            &serde_json::json!({"turn_id":"c-one","status":"accepted"}),
        );
        assert_eq!(a.notice, "Reply complete");
        a.coordination_event("conversation.input_result",&serde_json::json!({"input_id":"late-input","subject_id":"discussion","submitted_subject":"discussion","route":"submit_message","outcome":{"status":"accepted","turn_id":"c-one"}}));
        assert_eq!(a.notice, "Reply complete");
        assert!(a.delivery_turn.is_none());

        a.coordination_event("conversation.input_result",&serde_json::json!({"input_id":"input","submitted_subject":"discussion","subject_id":"discussion","route":"authorize_scope","outcome":{"status":"accepted"}}));
        a.message_acknowledgement(
            "input",
            &serde_json::json!({"input_id":"input","status":"accepted"}),
        );
        assert_eq!(a.notice, "Proposal approved");
    }
}

impl App {
    fn submit_inline_approval(&mut self, source: &str) {
        let context = self.coordination_context(source);
        self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"coordination.submit","payload":{"subject_id":self.conversation_subject,"text":"approve","interaction":context}})));
    }
    fn provider_grant_text(card: &Value) -> String {
        format!(
            "**Allow provider for {}?**\nExact destination: {}/{} · effort {} · role {} · profile {}.\n{}\nPreferences are saved; this grant is still pending. Reply **allow provider** to approve this exact destination/role, or use F3 for detail.",
            card["role"].as_str().unwrap_or("this role"),
            card["profile"]["provider"].as_str().unwrap_or("?"),
            card["profile"]["model"].as_str().unwrap_or("?"),
            card["profile"]["effort"].as_str().unwrap_or("?"),
            card["role"].as_str().unwrap_or("?"),
            card["profile_id"].as_str().unwrap_or("?"),
            card["explanation"]
                .as_str()
                .unwrap_or("Only the displayed role and project context.")
        )
    }
    fn restore_proposal_cards(&mut self) {
        let cards = self
            .live
            .as_ref()
            .and_then(|l| l.conversation.as_ref())
            .and_then(|c| c["coordination"]["requests"].as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|r| {
                        r.get("card")
                            .filter(|c| c["ready"] == true && c["event_seq"].is_number())
                            .cloned()
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for card in cards {
            let seq = card["event_seq"].as_u64().unwrap();
            let id = card["card_id"].as_str().unwrap_or("").to_owned();
            self.card_seqs.insert(seq, id);
            if !self.journal.messages.iter().any(|m| m.seq == seq) {
                self.journal.messages.push(super::scenario::Message {
                    at: card["at"].as_f64(),
                    seq,
                    speaker: "Waywr".into(),
                    text: Self::proposal_card_text(&card),
                    task_id: card["identity"]["base"]["task_id"]
                        .as_str()
                        .unwrap_or("")
                        .into(),
                    task_version: card["identity"]["base"]["revision"].as_u64().unwrap_or(0) as u32,
                    simulated: false,
                    source_sha256: String::new(),
                    activity: None,
                    detail_only: false,
                });
            }
        }
    }
}

#[cfg(test)]
mod proposal_presentation_tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }
    #[test]
    fn simple_plan_review_opens_on_a_ready_revision_and_approves_it_directly() {
        let mut app = tests::continuous_app();
        let scope = app.current_scope().unwrap().clone();
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"] = serde_json::json!({"version":1,"requests":[{"subject_id":"discussion","request_id":"request",
            "scope":scope,"card":{"card_id":"approved-revision","ready":true,"presented":true,
            "identity":{"base":scope["base"]},"proposal":scope["record"]["proposal"]}}]});
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| app.render(frame, Duration::ZERO))
            .unwrap();
        let screen: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(
            screen.contains("Review your plan"),
            "Ready proposal did not open for review"
        );
        assert!(screen.contains("Fixed sample data"));
        assert!(screen.contains("Approve") && screen.contains("Request changes"));
        assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Enter));
        let Some(LiveIntent::Dialogue(command)) = app.take_intent() else {
            panic!("Expected direct approval")
        };
        assert_eq!(command["payload"]["text"], "approve");
        assert_eq!(
            command["payload"]["interaction"]["card_id"],
            "approved-revision"
        );
    }
    #[test]
    fn simple_plan_and_task_show_role_models_from_the_request() {
        let mut app = tests::continuous_app();
        let live = app.live.as_mut().unwrap();
        let profile = |model| serde_json::json!({"profile":{"provider":"local","model":model}});
        let chat = live.conversation.as_mut().unwrap();
        let policy = serde_json::json!({"workers":{"concurrency":"unlimited"},
            "routing":{"roles":{"qa":["qa-hash"]},"defaults":{"qa":profile("tester"),"implementation":profile("builder"),"review":profile("general"),
                "coordinator":profile("draft-model")},"profiles":{"bound":{"source":"current coordinator binding",
                    "profile":{"provider":"local","model":"planner"}}}},
            "request_roles":{"review":profile("auditor")}});
        chat["coordination"] = serde_json::json!({"version":1,"requests":[{"subject_id":"discussion",
            "card":{"card_id":"team","ready":true,"proposal":{"title":"Add search"},"policy":policy}}]});
        live.tasks = vec![serde_json::json!({"task_id":"search","title":"Add search"})];
        chat["development"]["units"] = serde_json::json!([{"work_id":"search","title":"Review filtering",
            "role":"review","status":"running","selection":profile("auditor")},
            {"work_id":"search","title":"Verify filtering","role":"qa","status":"failed","selection":profile("tester"),
                "qa_result":{"checked_commit":"0123456789abcdef","status":"failed","checks":[
                    {"criterion":"No matches","argv":["python3","test_filter.py"],"success":false}]}}]);
        app.open_plan_review();
        let (_, body) = app.plan_body();
        for text in ["Worker: local/builder", "Reviewer: local/auditor","QA / Tester: local/tester","Coordinator: local/planner","Max workers · No limit"] {
            assert!(body.contains(text),"{body}");
        }
        let tasks = app.tasks_text();
        assert!(tasks.contains("Reviewer · Review filtering · running · local/auditor"));
        for text in ["QA / Tester · Verify filtering · failed · local/tester","QA failed · 0123456789ab","Failed · No matches","test_filter.py"] {
            assert!(tasks.contains(text),"{tasks}");
        }
    }
    #[test]
    fn guided_plan_revision_uses_a_separate_editor_and_advanced_view_survives_reopening() {
        let mut app = tests::continuous_app();
        let scope = app.current_scope().unwrap().clone();
        let mut terminal = Terminal::new(TestBackend::new(60, 18)).unwrap();
        app.input(Event::Paste("unfinished chat".into()));
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"] = serde_json::json!({
            "version":1,"requests":[{"subject_id":"discussion","request_id":"request","scope":scope,
            "card":{"ready":true,"card_id":"first","identity":{"base":scope["base"]},"proposal":scope["record"]["proposal"]}}]});
        terminal.draw(|f| app.render(f, Duration::ZERO)).unwrap();
        assert_eq!(app.modal, Modal::None);
        assert!(app.take_intent().is_none());
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["development"] =
            serde_json::json!({"workflows":[],"units":[]});
        app.input(key(KeyCode::F(9)));
        app.input(key(KeyCode::Enter));
        assert_eq!(app.modal, Modal::PlanReview);
        terminal.draw(|f| app.render(f, Duration::ZERO)).unwrap();
        let Some(LiveIntent::Dialogue(present)) = app.take_intent() else {
            panic!("Missing presentation")
        };
        assert_eq!(present["action"], "coordination.present");
        app.input(key(KeyCode::Right));
        app.input(key(KeyCode::Enter));
        app.input(Event::Paste("Keep the history between restarts".into()));
        let saved = app.conversation_ui_state();
        let mut reopened = tests::continuous_app();
        reopened.live.as_mut().unwrap().conversation =
            app.live.as_ref().unwrap().conversation.clone();
        reopened.restore_conversation_ui(&saved).unwrap();
        assert_eq!(reopened.modal, Modal::PlanChanges);
        assert_eq!(
            reopened.revision_editor.text(),
            "Keep the history between restarts"
        );
        assert_eq!(reopened.composer.text(), "unfinished chat");
        app.input(key(KeyCode::Enter));
        let Some(LiveIntent::Dialogue(change)) = app.take_intent() else {
            panic!("Missing change")
        };
        assert_eq!(change["payload"]["request_revision"], true);
        assert_eq!(
            change["payload"]["text"],
            "Keep the history between restarts"
        );
        assert_eq!(change["payload"]["interaction"]["card_id"], "first");
        assert_eq!(app.composer.text(), "unfinished chat");

        app.open_plan_review();
        app.input(key(KeyCode::Char('!')));
        assert_eq!(app.modal, Modal::PlanChanges);
        assert!(app.revision_editor.text().contains('!'));
        app.input(key(KeyCode::Esc));
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"]["requests"][0]
            ["card"]["card_id"] = serde_json::json!("revised");
        app.input(key(KeyCode::Enter));
        assert!(
            app.take_intent().is_none(),
            "An unseen revision cannot receive the old approval"
        );
        app.input(key(KeyCode::Esc));
        app.composer.clear();
        terminal.draw(|f| app.render(f, Duration::ZERO)).unwrap();
        let Some(LiveIntent::Dialogue(shown)) = app.take_intent() else {
            panic!("Missing new presentation")
        };
        assert_eq!(shown["payload"]["card_id"], "revised");
        app.input(key(KeyCode::Enter));
        let Some(LiveIntent::Dialogue(approve)) = app.take_intent() else {
            panic!("Missing approval")
        };
        assert_eq!(approve["payload"]["interaction"]["card_id"], "revised");

        for ch in "/mode advanced".chars() {
            app.input(key(KeyCode::Char(ch)));
        }
        app.input(key(KeyCode::Enter));
        assert_eq!(app.conversation_ui_state()["view_mode"], "advanced");
        let mut reopened = tests::continuous_app();
        reopened
            .restore_conversation_ui(&app.conversation_ui_state())
            .unwrap();
        assert!(reopened.advanced_view);
        for ch in "/mode".chars() {
            reopened.input(key(KeyCode::Char(ch)));
        }
        reopened.input(key(KeyCode::Enter));
        assert_eq!(reopened.modal, Modal::ViewMode);
        reopened.input(key(KeyCode::Up));
        reopened.input(key(KeyCode::Enter));
        assert!(!reopened.advanced_view);
    }
    #[test]
    fn new_project_prompts_for_setup_in_chat_and_keeps_the_draft() {
        let mut app = tests::continuous_app();
        let chat = app.live.as_mut().unwrap().conversation.as_mut().unwrap();
        chat["coordination"] = serde_json::json!({"version":1,"requests":[{"subject_id":"discussion","status":"Project setup needed","card":{"ready":false,"setup_required":true,"policy":{"project_workflow":{"revision":3}}}}]});
        chat["development"]["project_setup"] = serde_json::json!({"settings":{"revision":3,"baseline":"HEAD","baseline_input":"committed","target":null,"completion":"checked-local","retention":"retain"},"observed":{"head":null}});
        app.input(Event::Paste("my draft".into()));
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| app.render(frame, Duration::ZERO)).unwrap();
        let screen: String = terminal.backend().buffer().content.iter().map(|cell| cell.symbol()).collect();
        assert!(screen.contains("Use project files on branch waywr-work"), "{screen}");
        app.input(key(KeyCode::F(5)));
        let Some(LiveIntent::Dialogue(command)) = app.take_intent() else { panic!("Missing setup choice") };
        assert_eq!(command["action"], "project.setup");
        assert_eq!(command["payload"]["expected_revision"], 3);
        assert_eq!(command["payload"]["settings"]["baseline_input"], "initialize-files");
        assert_eq!(command["payload"]["settings"]["target"], "waywr-work");
        assert_eq!(command["payload"]["settings"]["retention"], "retain");
        assert_eq!(app.composer.text(), "my draft");
        assert!(app.take_intent().is_none());
    }
    #[test]
    fn coordination_card_presentation_and_explicit_inline_approval_share_exact_identity() {
        let mut a = tests::continuous_app();
        a.advanced_view = true;
        let head = a.current_scope().unwrap().clone();
        let card = serde_json::json!({"card_id":"exact-card","ready":true,"presented":false,"event_seq":500,"identity":{"base":head["base"],"request_id":"request","subject_id":"discussion"},"proposal":head["record"]["proposal"],"policy":{"provider":"codex","model":"gpt-6.1-sol","dependency_network":false,"main_policy":"checked-fast-forward","workers":{"concurrency":2},"fallback":[]}});
        a.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"] = serde_json::json!({"version":1,"requests":[{"subject_id":"discussion","request_id":"request","scope":head,"status":"Awaiting your approval","card":card.clone()}]});
        let summary = App::proposal_card_text(&card);
        assert!(!summary.contains("legacy:"), "Internal policy commentary in the proposal");
        assert!(summary.contains("/plan"));
        let prose =
            "A failed check, rejected input, and blocked source must be handled before delivery.";
        a.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"]["requests"][0]["card"]
            ["proposal"]["constraints"] = serde_json::json!([prose]);
        a.restore_proposal_cards();
        a.open(Modal::Help);
        let mut t = Terminal::new(TestBackend::new(120, 50)).unwrap();
        t.draw(|f| a.render(f, Duration::ZERO)).unwrap();
        assert!(
            a.take_intent().is_none(),
            "A covered card was not presented"
        );
        a.input(key(KeyCode::Esc));
        t.draw(|f| a.render(f, Duration::ZERO)).unwrap();
        let screen: String = t.backend().buffer().content.iter().map(|cell| cell.symbol()).collect();
        assert!(screen.contains("Approve this plan?"));
        assert!(screen.contains("Type approve"));
        let Some(LiveIntent::Dialogue(shown)) = a.take_intent() else {
            panic!("Visible card needs presentation receipt")
        };
        assert_eq!(shown["action"], "coordination.present");
        assert_eq!(shown["payload"]["card_id"], "exact-card");
        let message = a.journal.messages.iter().find(|m| m.seq == 500).unwrap();
        let rendered = a.message_text(message, 100).to_string();
        assert!(rendered.contains("Awaiting your approval"));
        assert!(!rendered.contains("**"));
        assert!(!rendered.contains("• unavailable · Failed"));
        assert!(
            !rendered.contains(prose),
            "Detailed constraints belong in Details"
        );
        a.card_action = 1;
        a.focus = Focus::Composer;
        a.input(key(KeyCode::Enter));
        assert_eq!(a.modal, Modal::Scope);
        assert!(a.take_intent().is_none(), "Empty Enter cannot approve");
        a.input(key(KeyCode::Esc));
        a.card_action = 0;
        a.input(key(KeyCode::Tab));
        assert_eq!(a.focus, Focus::Activity, "Tab should focus the displayed choices");
        a.input(key(KeyCode::Right));
        a.input(key(KeyCode::Enter));
        let Some(LiveIntent::Dialogue(approval)) = a.take_intent() else {
            panic!()
        };
        assert_eq!(approval["action"], "coordination.submit");
        assert_eq!(approval["payload"]["text"], "approve");
        assert_eq!(approval["payload"]["interaction"]["card_id"], "exact-card");
        assert_eq!(a.modal, Modal::None);
        assert!(a.take_intent().is_none(), "No second confirmation");
    }
    #[test]
    fn coordination_draft_targets_survive_refresh_recall_and_restart() {
        let mut a = tests::continuous_app();
        let head = a.current_scope().unwrap().clone();
        a.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"] = serde_json::json!({"version":1,"requests":[{"subject_id":"discussion","scope":head,"card":{"card_id":"first","ready":true}}]});
        a.input_history.remember(Draft {
            text: "older input".into(),
            ..Draft::default()
        });
        a.input(Event::Paste("approve".into()));
        assert_eq!(
            a.message_payload("approve")["interaction"]["card_id"],
            "first"
        );
        a.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"]["requests"][0]["card"]
            ["card_id"] = serde_json::json!("second");
        assert_eq!(
            a.message_payload("approve")["interaction"]["card_id"],
            "first"
        );
        a.input(key(KeyCode::Up));
        assert_eq!(
            a.message_payload("older input")["interaction"]["card_id"],
            "second"
        );
        let saved = a.conversation_ui_state();
        assert_eq!(
            saved["draft_contexts"]["subject:discussion:chat"]["card_id"],
            "first"
        );
        a.input(key(KeyCode::Down));
        assert_eq!(a.composer.text(), "approve");
        assert_eq!(
            a.message_payload("approve")["interaction"]["card_id"],
            "first"
        );
        let mut restored = tests::continuous_app();
        restored.live.as_mut().unwrap().conversation =
            a.live.as_ref().unwrap().conversation.clone();
        restored.restore_conversation_ui(&saved).unwrap();
        assert_eq!(restored.composer.text(), "approve");
        assert_eq!(
            restored.message_payload("approve")["interaction"]["card_id"],
            "first"
        );
    }
    #[test]
    fn coordination_fresh_approval_after_command_and_restart_uses_the_current_card() {
        let mut a = tests::continuous_app();
        let head = a.current_scope().unwrap().clone();
        a.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"] = serde_json::json!({"version":1,"requests":[{"subject_id":"discussion","scope":head,"card":{"card_id":"old-policy","ready":true}}]});
        for c in "/detach".chars() {
            a.input(key(KeyCode::Char(c)));
        }
        assert_eq!(a.draft_reply.as_ref().unwrap()["card_id"], "old-policy");
        a.input(key(KeyCode::Enter));
        assert!(a.detached);
        assert_eq!(a.modal, Modal::None);
        assert!(a.composer.text().is_empty());
        assert!(a.draft_reply.is_none());
        a.input(key(KeyCode::Esc));
        // Reproduce an empty draft/context written by the previous release.
        a.draft_reply = Some(a.coordination_context("typed"));
        let mut saved = a.conversation_ui_state();
        assert!(saved["draft_contexts"]["subject:discussion:chat"].is_null());
        saved["draft_contexts"]["subject:discussion:chat"] = a.draft_reply.clone().unwrap();
        a.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"]["requests"][0]["card"]
            ["card_id"] = serde_json::json!("current-policy");
        let mut b = tests::continuous_app();
        b.live.as_mut().unwrap().conversation = a.live.as_ref().unwrap().conversation.clone();
        b.restore_conversation_ui(&saved).unwrap();
        assert!(b.draft_reply.is_none());
        for c in "I approve".chars() {
            b.input(key(KeyCode::Char(c)));
        }
        b.input(key(KeyCode::Enter));
        assert!(matches!(b.take_intent(),Some(LiveIntent::SubmitTask(text)) if text=="I approve"));
        assert_eq!(
            b.modal,
            Modal::None,
            "A fresh chat approval must not open a mandatory menu"
        );
        assert_eq!(
            b.message_payload("I approve")["interaction"]["card_id"],
            "current-policy"
        );
    }
    #[test]
    fn coordination_repaired_legacy_draft_never_binds_to_a_future_proposal() {
        let mut a = coordination_ui_tests::app();
        a.composer = Composer::from_draft(Draft {
            text: "approve".into(),
            ..Draft::default()
        });
        a.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"]["resume_subject"] =
            serde_json::json!("discussion-new");
        a.restore_conversation_ui(
            &serde_json::json!({"schema_version":1,"subject_id":"discussion"}),
        )
        .unwrap();
        assert_eq!(a.conversation_subject, "discussion-new");
        assert!(a.composer.text().is_empty());
        a.discuss_selected_request();
        assert_eq!(a.composer.text(), "approve");
        a.live.as_mut().unwrap().conversation.as_mut().unwrap()["coordination"]["requests"][0]["card"] =
            serde_json::json!({"card_id":"future","ready":true});
        assert!(a.message_payload("approve")["interaction"]["card_id"].is_null());
    }
}

impl App {
    fn freeze_unbound_draft(&mut self) {
        if self.coordination_mode()
            && self.draft_reply.is_none()
            && !self.composer.text().is_empty()
        {
            let mut c = self.coordination_context("legacy unsent draft");
            for key in [
                "card_id",
                "candidate",
                "reply_to_question",
                "development_question",
                "provider_card_id",
            ] {
                c[key] = Value::Null;
            }
            self.draft_reply = Some(c);
        }
    }
    fn request_draft_slot(target: Target) -> &'static str {
        if matches!(target, Target::Coordinator | Target::NewTask) {
            "chat"
        } else {
            target.key()
        }
    }
}

impl App {
    fn confirm_inline_answer(&mut self) {
        if let Some(a) = self.question_suggestion().cloned() {
            let sha = waywr_backend::codec::canonical_sha256(&a["body"]).unwrap_or_default();
            self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"confirm_question_disposition","payload":{"action_id":a["action_id"],"suggestion_sha256":sha,"answer":a["body"]["action"]["payload"]["answer"],"coordination_version":1}})));
            self.notice = "Saving the displayed source-bound answer".into();
        }
    }
}

impl App {
    pub fn presentation_delivery_failed(&mut self) {
        self.card_presenting = None;
    }
}

impl App {
    pub fn retain_submission_context(&mut self, submitted: &Value) {
        if submitted["interaction"]["version"] == 1
            && submitted["interaction"]["subject_id"] == self.conversation_subject
        {
            self.draft_reply = Some(submitted["interaction"].clone());
        }
    }
    pub fn message_submitted(&mut self) {
        self.discard_reply_context();
    }
    fn discard_reply_context(&mut self) {
        self.draft_reply = None;
        self.history_reply = None;
        let key = format!(
            "subject:{}:{}",
            self.conversation_subject,
            Self::request_draft_slot(self.journal.target)
        );
        self.draft_replies.remove(&key);
    }
}
