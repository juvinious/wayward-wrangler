use waywr_backend::development::FOLLOWUP_CATEGORIES;

struct FollowupRow {
    item: Value,
    request: String,
    work_id: String,
    task: String,
    revision: Value,
}

impl FollowupRow {
    fn name(&self) -> &str {
        self.item["name"].as_str().unwrap_or_default()
    }

    fn category(&self) -> &str {
        self.item["category"]
            .as_str()
            .unwrap_or(FOLLOWUP_CATEGORIES[0])
    }
}

struct FollowupPicker {
    open: Vec<FollowupRow>,
    saved: Vec<FollowupRow>,
    browsing_saved: bool,
    question: String,
    filter: String,
    selected: usize,
    choosing_category: Option<usize>,
}

impl FollowupPicker {
    fn matches(&self) -> impl Iterator<Item = &FollowupRow> {
        let rows = if self.browsing_saved {
            &self.saved
        } else {
            &self.open
        };
        let filter = self.filter.to_lowercase();
        rows.iter().filter(move |row| {
            [row.name(), &row.request, &row.task, row.category()]
                .iter()
                .any(|s| s.to_lowercase().contains(&filter))
        })
    }

    fn selected(&self) -> Option<&FollowupRow> {
        self.matches().nth(self.selected)
    }
}

impl App {
    fn deferrable_items(&self) -> Option<&Vec<Value>> {
        self.selected_development_workflow()?["deferrable_followups"]
            .as_array()
            .filter(|v| !v.is_empty())
    }

    fn has_saved_followups(&self) -> bool {
        self.development_view()["workflows"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|work| {
                work["deferred_followups"]
                    .as_array()
                    .is_some_and(|v| !v.is_empty())
            })
    }

    fn followup_row(&self, work: &Value, item: &Value) -> FollowupRow {
        let work_id = work["work_id"].as_str().unwrap_or_default();
        let request = self
            .live
            .as_ref()
            .and_then(|live| live.tasks.iter().find(|t| t["task_id"] == work_id))
            .and_then(|t| t["title"].as_str())
            .or_else(|| {
                self.development_view()["requests"]
                    .as_array()?
                    .iter()
                    .find(|r| {
                        r["request_id"].is_string() && r["request_id"] == work["request_id"]
                    })?["initial_name"]
                    .as_str()
            })
            .unwrap_or(work_id);
        let owner = item["owner"].as_str().unwrap_or("Worker");
        let task = self.development_view()["units"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|u| u["unit_id"] == owner)
            .and_then(|u| u["title"].as_str())
            .unwrap_or(owner);
        FollowupRow {
            item: item.clone(),
            request: request.into(),
            work_id: work_id.into(),
            task: task.into(),
            revision: work["revision"].clone(),
        }
    }

    fn open_followups(&mut self) {
        let mut open = Vec::new();
        let mut question = String::new();
        if let Some(work) = self.selected_development_workflow() {
            question = work["question"]["prompt"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            for item in work["deferrable_followups"]
                .as_array()
                .into_iter()
                .flatten()
            {
                open.push(self.followup_row(work, item));
            }
        }
        let mut saved = Vec::new();
        for work in self.development_view()["workflows"]
            .as_array()
            .into_iter()
            .flatten()
        {
            for item in work["deferred_followups"].as_array().into_iter().flatten() {
                saved.push(self.followup_row(work, item));
            }
        }
        let browsing_saved = open.is_empty();
        self.followup_picker = Some(FollowupPicker {
            open,
            saved,
            browsing_saved,
            question,
            filter: String::new(),
            selected: 0,
            choosing_category: None,
        });
        self.open(Modal::Followups);
    }

    fn followup_body(&self) -> (String, String) {
        let title = "Worker follow-ups".to_owned();
        let Some(picker) = &self.followup_picker else {
            return (title, String::new());
        };
        let mut body = format!(
            "{} Worker notes ({})    {} Deferred ({})\nType to filter: {}",
            if picker.browsing_saved { " " } else { "›" },
            picker.open.len(),
            if picker.browsing_saved { "›" } else { " " },
            picker.saved.len(),
            picker.filter
        );
        let Some(row) = picker.selected() else {
            body.push_str("\n\nNo matching items.");
            return (title, body);
        };
        if let Some(index) = picker.choosing_category {
            let mut choices = String::from("Choose a category\n");
            for (i, category) in FOLLOWUP_CATEGORIES.iter().enumerate() {
                choices.push_str(&format!(
                    "\n{} {category}",
                    if i == index { "›" } else { " " }
                ));
            }
            choices.push_str(&format!(
                "\n\n{} · {}\n{}",
                row.request,
                row.task,
                row.name()
            ));
            return (title, choices);
        }
        body.push_str(&format!(
            "\n\nItem {} of {}\nRequest: {}\nTask: {}\nCategory: {}\n\n{}",
            picker.selected + 1,
            picker.matches().count(),
            row.request,
            row.task,
            row.category(),
            row.name()
        ));
        if picker.browsing_saved {
            body.push_str("\n\nAlready deferred. Enter opens an editable new request.");
        } else {
            body.push_str("\n\nOptional. Enter saves this note for a later request.");
            if !picker.question.is_empty() {
                body.push_str(&format!("\n\nCoordinator asks: {}", picker.question));
            }
        }
        (title, body)
    }

    fn followup_controls(&self) -> &str {
        match &self.followup_picker {
            Some(picker) if picker.choosing_category.is_some() => {
                "↑/↓ category · Enter apply · Esc cancel"
            }
            Some(picker) if picker.browsing_saved => {
                "←/→ list · ↑/↓ item · Ctrl-G category · Enter draft · Esc back"
            }
            _ => "←/→ list · ↑/↓ item · Ctrl-G category · Enter save · Esc back",
        }
    }

    fn followup_input(&mut self, event: Event) {
        let Event::Key(key) = event else { return };
        if key.kind == KeyEventKind::Release {
            return;
        }
        let Some(picker) = &mut self.followup_picker else {
            return;
        };
        if let Some(index) = picker.choosing_category {
            match key.code {
                KeyCode::Esc => picker.choosing_category = None,
                KeyCode::Up | KeyCode::BackTab => {
                    picker.choosing_category = Some(index.saturating_sub(1))
                }
                KeyCode::Down | KeyCode::Tab => {
                    picker.choosing_category = Some((index + 1).min(FOLLOWUP_CATEGORIES.len() - 1))
                }
                KeyCode::Enter if key.kind == KeyEventKind::Press => {
                    let Some(row) = picker.selected() else { return };
                    let category = FOLLOWUP_CATEGORIES[index];
                    if picker.browsing_saved && row.category() != category {
                        let body = serde_json::json!({"action":"development.categorize_followup","payload":{
                            "work_id":row.work_id,"id":row.item["id"],"previous_category":row.category(),"category":category}});
                        if self.journal.connection != "connected" {
                            self.notice = "Reconnect to save the category".into();
                        } else {
                            self.followup_picker = None;
                            self.modal = Modal::None;
                            self.intent(LiveIntent::Dialogue(body));
                        }
                    } else {
                        if !picker.browsing_saved {
                            let digest = row.item["obligation_sha256"].clone();
                            if let Some(selected) = picker
                                .open
                                .iter_mut()
                                .find(|r| r.item["obligation_sha256"] == digest)
                            {
                                selected.item["category"] = serde_json::json!(category);
                            }
                            // A category filter may stop matching the item just labeled.
                            let position = picker.matches().position(|r| r.item["obligation_sha256"] == digest);
                            if let Some(index) = position {
                                picker.selected = index;
                            } else {
                                picker.filter.clear();
                                picker.selected = picker.open.iter().position(|r| r.item["obligation_sha256"] == digest).unwrap_or(0);
                            }
                        }
                        picker.choosing_category = None;
                    }
                }
                _ => return,
            }
        } else {
            match key.code {
                KeyCode::Esc => {
                    self.followup_picker = None;
                    self.modal = Modal::None;
                }
                KeyCode::Left | KeyCode::Right => {
                    picker.browsing_saved = !picker.browsing_saved;
                    picker.filter.clear();
                    picker.selected = 0;
                }
                KeyCode::Char('g') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    if let Some(row) = picker.selected() {
                        picker.choosing_category = Some(
                            FOLLOWUP_CATEGORIES
                                .iter()
                                .position(|&c| c == row.category())
                                .unwrap_or(0),
                        );
                    }
                }
                KeyCode::Enter if key.kind == KeyEventKind::Press => {
                    let Some(row) = picker.selected() else { return };
                    if picker.browsing_saved {
                        let draft = format!(
                            "Plan a follow-up to {}.\nSource task: {}\n\n{}",
                            row.request,
                            row.task,
                            row.name()
                        );
                        self.set_target(Target::NewTask);
                        if self.journal.target != Target::NewTask {
                            return;
                        }
                        match self.composer.insert_paste(&draft) {
                            EditResult::Refused(reason) => self.notice = reason.into(),
                            _ => {
                                self.freeze_unbound_draft();
                                self.modal = Modal::None;
                                self.followup_picker = None;
                                self.notice = "Follow-up draft ready to edit and send".into();
                            }
                        }
                    } else if self.journal.connection != "connected" {
                        self.notice = "Reconnect before deferring a follow-up".into();
                    } else {
                        let mut payload = serde_json::json!({"work_id":row.work_id,"revision":row.revision,
                            "obligation_sha256":row.item["obligation_sha256"]});
                        if let Some(category) = row.item.get("category") {
                            payload["category"] = category.clone();
                        }
                        self.followup_picker = None;
                        self.modal = Modal::None;
                        self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"development.defer_followup","payload":payload})));
                    }
                }
                KeyCode::Up | KeyCode::BackTab => {
                    picker.selected = picker.selected.saturating_sub(1)
                }
                KeyCode::Down | KeyCode::Tab => {
                    picker.selected =
                        (picker.selected + 1).min(picker.matches().count().saturating_sub(1))
                }
                KeyCode::Char(c)
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    picker.filter.push(c);
                    picker.selected = 0;
                }
                KeyCode::Backspace => {
                    picker.filter.pop();
                    picker.selected = 0;
                }
                KeyCode::PageDown | KeyCode::PageUp => {
                    self.modal_scroll = if key.code == KeyCode::PageDown {
                        self.modal_scroll
                            .saturating_add(8)
                            .min(self.modal_scroll_limit)
                    } else {
                        self.modal_scroll.saturating_sub(8)
                    };
                    self.dirty = true;
                    return;
                }
                _ => return,
            }
        }
        self.modal_scroll = 0;
        self.dirty = true;
    }
}
