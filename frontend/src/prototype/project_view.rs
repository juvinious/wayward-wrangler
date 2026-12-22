const PROJECT_FIELDS: [(&str, &str); 15] = [
    ("baseline", "Starting commit"),
    ("baseline_input", "Starting files"),
    ("target", "Working branch (receives checked work)"),
    ("merge_target", "Target branch (confirmed merge)"),
    ("completion", "Finish work via"),
    ("human_validation", "Human review"),
    ("retention", "Worker checkouts"),
    ("generated_outputs", "Generated output folders"),
    ("remote", "Git push remote"),
    ("repository", "GitHub repository"),
    ("merge_method", "PR merge method"),
    ("command_recipes", "Project commands"),
    ("pr_default", "After local delivery"),
    ("pr_base_remote", "PR base remote"),
    ("pr_number", "Existing PR number"),
];

impl App {
    fn proposal_needs_setup(&self) -> bool {
        self.live.as_ref().is_some_and(|live| live.phase == "running")
            && self.coordination_request().is_some_and(|r| r["card"]["setup_required"] == true)
    }

    fn suggested_initial_settings(&self) -> Option<Value> {
        let setup = &self.development_view()["project_setup"];
        let mut settings = setup["settings"].clone();
        let policy = &self.coordination_request()?["card"]["policy"]["project_workflow"];
        if !self.proposal_needs_setup()
            || settings["revision"].as_u64()? != policy["revision"].as_u64()?
            || setup["observed"].get("head") != Some(&Value::Null)
            || settings["baseline"] != "HEAD"
            || settings["completion"] != "checked-local"
        {
            return None;
        }
        if settings["target"].is_null() {
            settings["target"] = serde_json::json!(setup["observed"]["recommended_target"].as_str().unwrap_or(waywr_backend::project_workflow::DEFAULT_WORK_BRANCH));
        }
        settings["baseline_input"] = serde_json::json!("initialize-files");
        Some(settings)
    }

    fn choose_project_start(&mut self) {
        if let Some(settings) = self.suggested_initial_settings() {
            self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"project.setup","payload":{
                "subject_id":self.conversation_subject,"expected_revision":settings["revision"],"settings":settings
            }})));
            self.notice = "Saving project setup…".into();
        } else {
            self.open(Modal::Settings);
            self.provider_section = 6;
            self.provider_row = 0;
        }
        self.mark();
    }

    fn project_draft(&self) -> Value {
        self.project_edit.clone().unwrap_or_else(||{
            let state=&self.development_view()["project_setup"];
            if state["settings"].is_object(){state["settings"].clone()}else{
                serde_json::json!({"version":1,"revision":0,"baseline":"HEAD","baseline_input":"committed","target":state["observed"]["recommended_target"],"completion":"checked-local","human_validation":false,"retention":"retain","remote":null,"repository":null,"merge_method":"squash","command_recipes":[]})
            }
        })
    }
    fn project_key(&mut self, key: KeyEvent) {
        if self.project_edit.is_none() {
            self.project_edit = Some(self.project_draft());
        }
        let field = PROJECT_FIELDS[self.provider_row % PROJECT_FIELDS.len()].0;
        if self.provider_typing {
            match key.code {
                KeyCode::Esc => self.provider_typing = false,
                KeyCode::Enter | KeyCode::Tab | KeyCode::BackTab => {
                    let value = self.scope_editor.text();
                    self.project_edit.as_mut().unwrap()[field] = if matches!(field,"command_recipes"|"generated_outputs") {
                        match serde_json::from_str(&value) {
                            Ok(v) => v,
                            Err(e) => {
                                self.notice = e.to_string();
                                return;
                            }
                        }
                    } else if field == "merge_target" && value.trim().is_empty() {
                        Value::Null
                    } else {
                        serde_json::json!(value)
                    };
                    self.provider_typing = false;
                    if key.code!=KeyCode::Enter{self.provider_row=(self.provider_row+if key.code==KeyCode::Tab{1}else{PROJECT_FIELDS.len()-1})%PROJECT_FIELDS.len();}
                }
                _ => {
                    self.scope_editor.input(Event::Key(key));
                }
            }
            self.mark();
            return;
        }
        match key.code {
            KeyCode::Up | KeyCode::BackTab => {
                self.provider_row = (self.provider_row + PROJECT_FIELDS.len() - 1) % PROJECT_FIELDS.len()
            }
            KeyCode::Down | KeyCode::Tab => {
                self.provider_row = (self.provider_row + 1) % PROJECT_FIELDS.len()
            }
            KeyCode::Char('l') => self.project_edit = None,
            KeyCode::Char('s') => {
                let settings = self.project_draft();
                match waywr_backend::project_workflow::validate(&settings) {
                    Ok(()) => {
                        self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"project.setup","payload":{"expected_revision":settings["revision"],"settings":settings,"subject_id":self.conversation_subject}})));
                        self.project_edit = None;
                        self.notice="Project setup save pending; initial scope approval grants execution, this save does not".into();
                    }
                    Err(e) => self.notice = e,
                }
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') => {
                if field == "human_validation" && self.project_draft()["completion"] == "review-pr" {
                    self.notice = "Review the checked repair when you confirm the PR update in /deliverable.".into();
                    return;
                }
                if field == "human_validation" && self.project_draft()["completion"] == "checked-local" {
                    self.notice = "For local delivery, the working and target branches determine when review happens.".into();
                    self.mark();
                    return;
                }
                let v = &mut self.project_edit.as_mut().unwrap()[field];
                let options: &[&str] = match field {
                    "baseline_input" => &["committed", "initialize-files"],
                    "completion" => &["checked-local", "review-pr", "github-pr"],
                    "pr_default" => &["local","draft"],
                    "retention" => &["retain", "retire-clean-owned"],
                    "merge_method" => &["squash", "merge", "rebase"],
                    _ => &[],
                };
                if field == "human_validation" {
                    *v = serde_json::json!(!v.as_bool().unwrap_or(false));
                } else if !options.is_empty() {
                    let pos = options
                        .iter()
                        .position(|x| Some(*x) == v.as_str())
                        .unwrap_or(0);
                    let step = if key.code == KeyCode::Left {
                        options.len() - 1
                    } else {
                        1
                    };
                    *v = serde_json::json!(options[(pos + step) % options.len()]);
                }
            }
            KeyCode::Enter => {
                if matches!(
                    field,
                    "baseline_input"
                        | "pr_default"
                        | "completion"
                        | "human_validation"
                        | "retention"
                        | "merge_method"
                ) {
                    self.project_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
                    return;
                }
                self.scope_editor = Composer::default();
                let v = &self.project_draft()[field];
                self.scope_editor.input(Event::Paste(
                    v.as_str().map(str::to_owned).unwrap_or_else(|| {
                        if v.is_null() {
                            String::new()
                        } else {
                            v.to_string()
                        }
                    }),
                ));
                self.provider_typing = true;
            }
            KeyCode::Esc => self.modal = Modal::None,
            _ => {}
        }
        self.mark();
    }
    fn requires_target_review(&self, draft: &Value) -> bool {
        let observed = &self.development_view()["project_setup"]["observed"];
        waywr_backend::project_workflow::review_before_local_delivery(draft, observed["default_branch"].as_str())
    }

    fn project_body(&self) -> (String, String) {
        let draft = self.project_draft();
        let mut text = String::from("Choose how this project starts and where finished work goes.\n\n");
        if let Some(blockers) = self.development_view()["project_setup"]["effective"]["blockers"].as_array() {
            for blocker in blockers.iter().filter_map(Value::as_str) {
                text.push_str(&format!("• {blocker}\n"));
            }
        }
        if draft["target"].as_str().is_some_and(waywr_backend::project_workflow::primary_branch) {
            text.push_str("Warning: accepted deliveries will advance your primary branch directly.\n");
        }
        if draft["completion"] == "review-pr" { text.push_str("Use the PR head as the starting commit. Review and publish the checked repair in /deliverable.\n"); } else if draft["continue_on_target"] == true { text.push_str("Starting commit seeds a new branch. Later work continues from its tip.\n"); }
        for (i, (field, label)) in PROJECT_FIELDS.iter().enumerate() {
            let selected = self.provider_row == i;
            let value = &draft[*field];
            let display = if self.provider_typing && selected {
                self.scope_editor.text()
            } else if draft["completion"] == "review-pr" && *field == "target" {
                "Private integration checkout".into()
            } else if draft["completion"] == "review-pr" && *field == "human_validation" {
                "Before publishing the PR update".into()
            } else if *field == "human_validation" && draft["completion"] == "checked-local" {
                if self.requires_target_review(&draft) { "Before direct delivery".into() }
                else { "At merge into the target branch".into() }
            } else if *field == "merge_target" && value.is_null() {
                let observed = &self.development_view()["project_setup"]["observed"];
                format!("Auto ({})", waywr_backend::project_workflow::suggested_merge_target(observed, draft["target"].as_str().unwrap_or("")))
            } else if let Some(items) = value.as_array() {
                if items.is_empty() { "None".into() } else { format!("{} configured · Enter to edit", items.len()) }
            } else {
                match value.as_str() {
                    Some("committed") => "From a commit".into(),
                    Some("initialize-files") => "Files in this folder".into(),
                    Some("draft") => "Prepare draft pull request".into(),
                    _ if *field=="pr_default" => "Local branch actions".into(),
                    Some("checked-local") => "Local integration".into(),
                    Some("review-pr") => "Update existing PR after confirmation".into(),
                    Some("github-pr") => "Preapproved GitHub merge".into(),
                    Some("retire-clean-owned") => "Remove clean worker checkouts".into(),
                    Some("retain") => "Keep".into(),
                    Some(s) => s.to_owned(),
                    None if value == true => "Yes".into(),
                    None if value == false => "No".into(),
                    None => "Unset".into(),
                }
            };
            text.push_str(&format!("{} {label}: {display}\n", if selected { "›" } else { " " }));
        }
        text.push_str("\n↑/↓ choose · Enter change · S save · Esc back");
        ("Project settings".into(), text)
    }
}
