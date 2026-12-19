// A local review of a saved profile. Only explicit confirmation emits a switch;
// backend profile, policy, generation and settlement checks remain authoritative.
struct CoordinatorChoice {
    base: Value,
    revision: u64,
    generation: u64,
    thinking_only: bool,
}
struct ActivationReview {
    profile_id: String,
    profile: Value,
    revision: u64,
    generation: u64,
    subject: String,
    activate: bool,
    from_composer: bool,
}
impl App {
    fn open_coordinator_picker(&mut self, thinking_only: bool) {
        self.open(Modal::Settings);
        self.provider_section = 0;
        self.provider_field = if thinking_only { 2 } else { 1 };
        let names = self.provider_names();
        let Some(state) = self.provider_edit.as_ref() else {
            self.notice = "Coordinator settings are still loading.".into();
            return;
        };
        let name = state["preferences"]["coordinator"].as_str().unwrap_or("").to_owned();
        let Some(index) = names.iter().position(|n| n == &name) else {
            self.notice = "Coordinator settings are still loading.".into();
            return;
        };
        self.provider_index = index;
        if self.simple_coordination_view() && self.development_view()["providers"]["preferences"]["schema_version"] == 3 {
            let generation = self.live.as_ref().and_then(|l| l.conversation.as_ref())
                .and_then(|c| c["binding"]["generation"].as_u64());
            if matches!(state["switch"]["status"].as_str(), Some("requested"|"waiting"|"blocked")) {
                self.close_coordinator_picker();
                self.notice = "A coordinator switch is pending. Open F3 → Switch for details.".into();
                return;
            }
            let (Some(revision),Some(generation)) = (state["revision"].as_u64(), generation) else {
                self.close_coordinator_picker();
                self.notice = "Waiting for the current coordinator settings.".into();
                return;
            };
            let active = &state["coordinator"]["profile"];
            let base = if active["transport"]["entry"].is_string() { active } else { &state["preferences"]["profiles"][&name] }.clone();
            if thinking_only && !self.model_metadata(&base)["thinking_levels"].as_array().is_some_and(|levels| !levels.is_empty()) {
                self.close_coordinator_picker();
                self.notice = "This model lists no thinking levels. F3 has its runtime options.".into();
                return;
            }
            self.provider_edit.as_mut().unwrap()["preferences"]["profiles"][&name] = base.clone();
            self.coordinator_choice = Some(CoordinatorChoice { base, revision, generation, thinking_only });
        }
        self.open_catalog(if thinking_only {CatalogScope::Thinking} else {CatalogScope::Models(None)});
    }

    fn close_coordinator_picker(&mut self) {
        self.coordinator_choice = None;
        self.provider_picker = None;
        self.provider_activation = None;
        self.modal = Modal::None;
        self.focus = Focus::Composer;
        self.mark();
    }

    fn coordinator_needs_provider_retry(&self) -> bool {
        self.selected_development_workflow().is_some_and(|w|w["provider_blocked"]["kind"]=="configuration"
            || w["capacity_refusal"]["refusal_kind"]=="quota") || self.queue_rows().iter().any(|r|
                r["subject_id"]==self.conversation_subject && r["provider_wait"]["refusal_kind"]=="quota")
    }

    fn review_coordinator_choice(&mut self, name: &str) {
        let choice = self.coordinator_choice.as_ref().unwrap();
        let draft = &self.provider_edit.as_ref().unwrap()["preferences"]["profiles"][name];
        match waywr_backend::provider_selection::coordinator_choice_profile(&choice.base,
            draft["provider"].as_str().unwrap_or(""), draft["model"].as_str().unwrap_or(""),
            draft["options"]["reasoning"].as_str()) {
            Ok(profile) => {
                let saved = &self.development_view()["providers"];
                if profile == saved["coordinator"]["profile"] && profile == saved["preferences"]["profiles"][name] && !self.coordinator_needs_provider_retry() {
                    self.close_coordinator_picker();
                    self.notice = "This coordinator model and thinking level are already active.".into();
                    return;
                }
                self.provider_activation = Some(ActivationReview {
                    profile_id: name.to_owned(), profile, revision: choice.revision, generation: choice.generation,
                    subject: self.conversation_subject.clone(), activate: true, from_composer: true,
                });
                self.provider_picker = None;
                self.modal_scroll = 0;
                self.notice.clear();
            }
            Err(reason) => { self.catalog_status = reason.clone(); self.notice = reason; }
        }
        self.mark();
    }

    fn model_setup_needed(&self)->bool {
        self.development_view()["providers"]["setup_required"]==true
    }
    fn open_model_setup(&mut self){
        self.open(Modal::Settings);self.provider_section=0;
        let state=self.provider_state();
        let names=self.provider_names();
        self.provider_index=names.iter().position(|name|Some(name.as_str())==state["preferences"]["coordinator"].as_str()).unwrap_or(0);
        if state["preferences"]["schema_version"]==3{
            self.review_profile_activation();
            if let Some(review)=self.provider_activation.as_mut(){review.from_composer=true;}
        }else{
            self.notice="Choose a model and thinking level, S saves, then A uses the saved model. Your message is still in the composer.".into();
        }
    }
    fn finish_activation_review(&mut self)->Option<ActivationReview>{
        let review=self.provider_activation.take()?;
        self.provider_follow=true;self.modal_scroll=0;
        if review.from_composer{self.modal=Modal::None;self.focus=Focus::Composer;}
        Some(review)
    }
    fn saved_activation(&mut self) -> Option<ActivationReview> {
        let saved = self.provider_state();
        let Some(edit) = self.provider_edit.as_ref() else {
            return None;
        };
        let names = self.provider_names();
        let Some(name) = names.get(self.provider_index % names.len().max(1)) else {
            return None;
        };
        if saved["preferences"]["schema_version"] != 3
            || edit["preferences"]["profiles"][name] != saved["preferences"]["profiles"][name]
        {
            self.notice = "Save this profile with S before using it for the coordinator.".into();
            return None;
        }
        if matches!(
            saved["switch"]["status"].as_str(),
            Some("requested" | "waiting" | "blocked")
        ) {
            self.notice =
                "A switch is already pending; section4 shows its status and cancellation controls"
                    .into();
            return None;
        }
        let prefs =
            match waywr_backend::provider_selection::Preferences::parse(&saved["preferences"]) {
                Ok(p) => p,
                Err(reason) => {
                    self.notice = reason;
                    return None;
                }
            };
        if !prefs.role_allowed("coordinator").contains(name) {
            self.notice =
                "This saved profile is not allowed for coordinator; review section2 Roles first"
                    .into();
            return None;
        }
        let profile = saved["preferences"]["profiles"][name].clone();
        if profile == saved["coordinator"]["profile"] && !self.coordinator_needs_provider_retry() {
            self.notice = "This saved model is already the current coordinator binding".into();
            return None;
        }
        let generation = self
            .live
            .as_ref()
            .and_then(|l| l.conversation.as_ref())
            .and_then(|c| c["binding"]["generation"].as_u64());
        let (Some(revision), Some(generation)) = (saved["revision"].as_u64(), generation) else {
            self.notice =
                "Coordinator state is still loading; wait for its verified snapshot".into();
            return None;
        };
        Some(ActivationReview {
            profile_id: name.clone(),
            profile,
            revision,
            generation,
            subject: self.conversation_subject.clone(),
            activate: false,
            from_composer: false,
        })
    }
    fn review_profile_activation(&mut self) {
        if let Some(review) = self.saved_activation() {
            self.provider_activation = Some(review);
            self.modal_scroll = 0;
            self.notice.clear();
        }
    }
    fn use_saved_profile(&mut self, interrupt: bool) {
        if let Some(target) = self.saved_activation() {
            self.request_profile_activation(target, interrupt);
        }
    }
    fn request_profile_activation(&mut self, target: ActivationReview, interrupt: bool) {
        self.notice = format!("Requesting coordinator switch to {}.", target.profile["model"].as_str().unwrap_or("selected model"));
        self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"providers.switch","payload":{
            "profile_id":target.profile_id,"expected_revision":target.revision,"expected_generation":target.generation,
            "subject_id":target.subject,"mode":if interrupt {"interrupt"} else {"after_current_turn"},"grant_context":true}})));
    }
    fn activation_review_current(&self, review: &ActivationReview) -> bool {
        let saved = &self.development_view()["providers"];
        saved["revision"].as_u64() == Some(review.revision)
            && (self.coordinator_choice.is_some() || saved["preferences"]["profiles"][&review.profile_id] == review.profile)
            && (self.coordinator_choice.is_none() || review.subject == self.conversation_subject && !matches!(saved["switch"]["status"].as_str(), Some("requested"|"waiting"|"blocked")))
            && self
                .live
                .as_ref()
                .and_then(|l| l.conversation.as_ref())
                .and_then(|c| c["binding"]["generation"].as_u64())
                == Some(review.generation)
    }
    fn activation_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        if key.code == KeyCode::Esc {
            if self.coordinator_choice.is_some() {
                self.provider_activation = None;
                self.open_catalog(if self.provider_field == 2 {CatalogScope::Thinking} else {CatalogScope::Models(None)});
                return;
            }
            self.finish_activation_review();
            self.mark();
            return;
        }
        if matches!(
            key.code,
            KeyCode::PageUp | KeyCode::PageDown | KeyCode::Home | KeyCode::End
        ) {
            let step = if key.modifiers.contains(KeyModifiers::ALT) {
                1
            } else {
                8
            };
            self.modal_scroll = match key.code {
                KeyCode::Home => 0,
                KeyCode::End => self.modal_scroll_limit,
                KeyCode::PageUp => self.modal_scroll.saturating_sub(step),
                _ => self
                    .modal_scroll
                    .saturating_add(step)
                    .min(self.modal_scroll_limit),
            };
        } else if matches!(
            key.code,
            KeyCode::Left
                | KeyCode::Right
                | KeyCode::Up
                | KeyCode::Down
                | KeyCode::Tab
                | KeyCode::BackTab
        ) {
            let review = self.provider_activation.as_mut().unwrap();
            review.activate = match key.code {
                KeyCode::Left | KeyCode::Up => false,
                KeyCode::Right | KeyCode::Down => true,
                _ => !review.activate,
            };
        } else if key.code == KeyCode::Enter && key.kind == KeyEventKind::Press {
            let review = self.provider_activation.as_ref().unwrap();
            if !review.activate {
                self.coordinator_choice = None;
                self.finish_activation_review();
                self.mark();
                return;
            }
            if !self.activation_review_current(review) {
                self.notice =
                    "Saved model or coordinator changed; Esc and reopen the activation review"
                        .into();
                self.mark();
                return;
            }
            let review = self.finish_activation_review().unwrap();
            if self.coordinator_choice.take().is_some() {
                self.notice = format!("Requested coordinator model {}.", review.profile["model"].as_str().unwrap_or(""));
                self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"providers.choose_model","payload":{
                    "profile":review.profile,"expected_revision":review.revision,"expected_generation":review.generation,
                    "subject_id":review.subject,"mode":"after_current_turn","grant_context":true}})));
            } else {
                self.request_profile_activation(review, false);
            }
            self.modal_scroll = 0;
            self.provider_follow = true;
        }
        self.mark();
    }
    fn render_activation_review(
        &mut self,
        frame: &mut Frame<'_>,
        area: Rect,
        base: Style,
        accent: Color,
    ) {
        let review = self.provider_activation.as_ref().unwrap();
        let current = self.activation_review_current(review);
        let profile = &review.profile;
        let destination = &profile["transport"]["destination"];
        let guided = self.coordinator_choice.is_some();
        let route = if destination["kind"] == "runtime_builtin" {
            "SDK provider route".into()
        } else if guided && destination["base_url"].is_string() {
            format!("{} ({})", destination["base_url"].as_str().unwrap(), destination["api"].as_str().unwrap_or("configured API"))
        } else {
            serde_json::to_string(destination).unwrap_or_default()
        };
        let body = if guided {
            format!("Use this model after the current coordinator turn. Share this project’s selected discussion and context with the provider.\n\nDestination: {route}")
        } else { format!(
            "Use this saved model for coordinator conversations after the current turn. It may receive this project's selected discussion and coordinator context.\n\nDestination: {}\nOptions: {}\n\nExisting requests keep their own policies. A restricted request needs its own policy amendment before this model can work on it; it does not block new discussions. Workers keep their assignments.\n\nYour message stays unsent. After activation, Enter sends it. Activation does not sign in, resume paused work or interrupt an uncertain call.{}",
            route,
            profile["options"],
            if current {
                ""
            } else {
                "\n\nSettings changed: Esc and reopen this review before activation."
            }
        ) };
        let confirm_label = if guided {"Use model and share project context"} else {"Activate and share project context"};
        let choices = format!(
            "{} Keep current   {} {confirm_label}\n←/→ or Tab/Shift-Tab chooses · Enter confirms · Esc back\nPgUp/PgDn reads details · Home/End start/end",
            if review.activate { " " } else { "›" },
            if review.activate { "›" } else { " " }
        );
        let footer = Paragraph::new(choices)
            .wrap(Wrap { trim: false })
            .style(base.fg(accent));
        let footer_h = (footer.line_count(area.width) as u16)
            .saturating_add(1)
            .min(area.height);
        let summary = Paragraph::new(Self::safe(&format!(
            "{}/{}\nThinking: {}{}",
            profile["provider"].as_str().unwrap_or("?"),
            profile["model"].as_str().unwrap_or("?"),
            self.thinking_label(profile),
            if guided {String::new()} else {format!(" · saved profile {}",profile_label(&self.development_view()["providers"]["preferences"], &review.profile_id))}
        )))
        .wrap(Wrap { trim: false })
        .style(base.fg(accent));
        let summary_h = (summary.line_count(area.width) as u16)
            .min(3)
            .min(area.height.saturating_sub(footer_h));
        frame.render_widget(summary, Rect::new(area.x, area.y, area.width, summary_h));
        let content = Rect::new(
            area.x,
            area.y + summary_h,
            area.width,
            area.height.saturating_sub(footer_h + summary_h),
        );
        let text = Paragraph::new(Self::safe(&body))
            .wrap(Wrap { trim: false })
            .style(base);
        self.modal_scroll_limit = text
            .line_count(content.width)
            .saturating_sub(content.height as usize)
            .min(u16::MAX as usize) as u16;
        self.modal_scroll = self.modal_scroll.min(self.modal_scroll_limit);
        frame.render_widget(text.scroll((self.modal_scroll, 0)), content);
        frame.render_widget(
            footer,
            Rect::new(
                area.x,
                content.y + content.height,
                area.width,
                footer_h.saturating_sub(1),
            ),
        );
        if area.height > 0 {
            frame.render_widget(
                Paragraph::new(Self::safe(if current {
                    &self.notice
                } else {
                    "Saved settings changed; Esc and reopen this review"
                }))
                .style(base.fg(accent)),
                Rect::new(area.x, area.y + area.height - 1, area.width, 1),
            );
        }
    }
}
