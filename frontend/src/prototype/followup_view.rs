struct FollowupPicker {
    work_id: String,
    revision: Value,
    items: Vec<Value>,
    filter: String,
    selected: usize,
}

impl FollowupPicker {
    fn matches(&self) -> impl Iterator<Item = &Value> {
        let filter = self.filter.to_lowercase();
        self.items.iter().filter(move |item| {
            item["name"]
                .as_str()
                .is_some_and(|name| name.to_lowercase().contains(&filter))
        })
    }
}

impl App {
    fn deferrable_items(&self) -> Option<&Vec<Value>> {
        self.selected_development_workflow()?["deferrable_followups"]
            .as_array()
            .filter(|v| !v.is_empty())
    }

    fn open_followups(&mut self) {
        let Some(work) = self.selected_development_workflow() else {
            return;
        };
        let Some(items) = self.deferrable_items() else {
            return;
        };
        self.followup_picker = Some(FollowupPicker {
            work_id: work["work_id"].as_str().unwrap_or_default().into(),
            revision: work["revision"].clone(),
            items: items.clone(),
            filter: String::new(),
            selected: 0,
        });
        self.open(Modal::Followups);
    }

    fn followup_body(&self) -> (String, String) {
        let Some(picker) = &self.followup_picker else {
            return ("Worker follow-ups".into(), String::new());
        };
        let total = picker.matches().count();
        let item = picker.matches().nth(picker.selected);
        let text = match item {
            Some(item) => format!(
                "Item {} of {total}\n\n› {}\n\nEnter records this item for later and resumes closeout. It stays in request history as deferred.",
                picker.selected + 1,
                item["name"].as_str().unwrap_or_default()
            ),
            None => "No matching worker follow-ups. Backspace edits the filter.".into(),
        };
        (
            "Defer a worker follow-up".into(),
            format!("Filter: {}\n\n{text}", picker.filter),
        )
    }

    fn followup_input(&mut self, event: Event) {
        let Event::Key(key) = event else { return };
        if key.kind == KeyEventKind::Release {
            return;
        }
        let Some(picker) = &mut self.followup_picker else {
            return;
        };
        match key.code {
            KeyCode::Esc => {
                self.followup_picker = None;
                self.modal = Modal::None;
            }
            KeyCode::Enter if key.kind == KeyEventKind::Press => {
                let Some(item) = picker.matches().nth(picker.selected) else {
                    return;
                };
                let body = serde_json::json!({"action":"development.defer_followup","payload":{
                    "work_id":picker.work_id,"revision":picker.revision,"obligation_sha256":item["obligation_sha256"]}});
                if self.journal.connection != "connected" {
                    self.notice = "Reconnect before deferring a follow-up".into();
                } else {
                    self.followup_picker = None;
                    self.modal = Modal::None;
                    self.intent(LiveIntent::Dialogue(body));
                }
            }
            KeyCode::Up | KeyCode::BackTab => picker.selected = picker.selected.saturating_sub(1),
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
            KeyCode::PageDown => {
                self.modal_scroll = self
                    .modal_scroll
                    .saturating_add(8)
                    .min(self.modal_scroll_limit);
                self.dirty = true;
                return;
            }
            KeyCode::PageUp => {
                self.modal_scroll = self.modal_scroll.saturating_sub(8);
                self.dirty = true;
                return;
            }
            _ => return,
        }
        self.modal_scroll = 0;
        self.dirty = true;
    }
}
