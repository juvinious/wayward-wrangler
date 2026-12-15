struct PendingAction<'a> {
    title: &'static str,
    description: &'a str,
    instruction: &'static str,
    reason: Option<&'a str>,
}

impl App {
    fn blocking_question(&self) -> Option<&Value> {
        let work = self.selected_development_workflow()?;
        let question = &work["question"];
        (work["status"] == "attention"
            && question["prompt"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty()))
        .then_some(question)
    }

    fn pending_actions(&self) -> Vec<PendingAction<'_>> {
        let mut actions = Vec::new();
        if !self.development_mode() {
            return actions;
        }
        if let Some(q) = self.blocking_question() {
            actions.push(PendingAction {
                title: "Coordinator asks",
                description: q["prompt"].as_str().unwrap(),
                reason: q["reason"].as_str(),
                instruction: "Press Enter to write a reply.",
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
                title: "Planning question",
                description: q["prompt"]
                    .as_str()
                    .unwrap_or("The coordinator has a question."),
                reason: None,
                instruction: "Use /answer to review and answer.",
            });
        }
        if self.proposal_needs_setup() {
            actions.push(PendingAction {
                title: "Choose project settings",
                description: "The plan needs a starting point and branch.",
                reason: None,
                instruction: "Press Esc, then F5 for project setup.",
            });
        } else if let Some(card) = self.coordination_card() {
            actions.push(PendingAction { title: "Review the plan", description: card["proposal"]["title"].as_str().unwrap_or("Your plan is ready."), reason: None, instruction: "Use /plan to read the proposal. Reply in chat to approve or request changes." });
        }
        if let Some(grant) = self
            .coordination_request()
            .map(|r| &r["provider_grant"])
            .filter(|g| g.is_object())
        {
            actions.push(PendingAction {
                title: "Provider access requested",
                description: grant["explanation"]
                    .as_str()
                    .unwrap_or("A task needs access to a provider."),
                reason: None,
                instruction: "Review the provider and role in the chat request.",
            });
        }
        if let Some(work) = self.selected_development_workflow()
            && (work["candidate"]["requires_handoff"] == true
                || work["candidate"]["state"] == "validating")
            && work["candidate"]["validation"]["accepted"] != true
            && !matches!(work["status"].as_str(), Some("delivered" | "cancelled"))
        {
            actions.push(PendingAction {
                title: "Validate the candidate",
                description: work["candidate"]["commit"]
                    .as_str()
                    .unwrap_or("Candidate ready for review."),
                reason: None,
                instruction: "Follow the candidate instructions in chat and report the result.",
            });
        }
        actions
    }

    fn actions_body(&self) -> (String, String) {
        let actions = self.pending_actions();
        let title = format!("Pending actions · current request ({})", actions.len());
        if actions.is_empty() {
            return (title, "No pending actions for this request.".into());
        }
        let mut sections = Vec::new();
        for action in actions {
            let mut section = format!("{}\n{}", action.title, action.description);
            if let Some(reason) = action
                .reason
                .filter(|s| !s.trim().is_empty() && *s != action.description)
            {
                section.push_str(&format!("\n\n{reason}"));
            }
            section.push_str(&format!("\n\n{}", action.instruction));
            sections.push(section);
        }
        (title, sections.join("\n\n"))
    }
}
