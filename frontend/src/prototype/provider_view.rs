// Production F3 forms. No discovery or inference occurs merely by opening Settings.
use waywr_backend::provider_selection::profile_label;
const PROVIDER_FIELDS:[&str;8]=["provider","model","thinking","options","binary","transport","context_bytes","name"];
impl App {
    fn model_metadata(&self,profile:&Value)->Value {
        self.live.as_ref().and_then(|live|live.conversation.as_ref()).and_then(|c|c["development"]["providers"]["discovery"]["models"].as_array()).into_iter().flatten()
            .find(|m|m["provider"]==profile["provider"]&&m["model"]==profile["model"]).cloned().unwrap_or(Value::Null)
    }
    fn thinking_label(&self,profile:&Value)->String {
        if let Some(level)=profile["options"]["reasoning"].as_str(){return if self.model_metadata(profile)["thinking_levels"].is_array(){level.into()}else{format!("{level} (unverified)")}}
        if let Some(level)=self.model_metadata(profile)["thinking_default"].as_str(){return format!("default ({level})")}
        if let Some(effort)=profile["effort"].as_str().filter(|v|*v!="provider_default"){return format!("legacy {effort}")}
        "default (unreported)".into()
    }
    fn active_model_label(&self)->Option<String> {
        let profile=self.chat().map(|c|c["profile"].clone()).unwrap_or_else(||self.provider_state()["coordinator"]["profile"].clone());
        self.profile_model_label(&profile)
    }
    fn profile_model_label(&self,profile:&Value)->Option<String>{
        profile["model"].as_str().map(|model|format!("Model: {model} · thinking {} · {}",self.thinking_label(profile),profile["provider"].as_str().unwrap_or("unconfigured")))
    }
    fn model_header_label(&self)->Option<String>{
        if self.simple_coordination_view() {
            let providers = &self.development_view()["providers"];
            if let Some(active) = self.profile_model_label(&providers["coordinator"]["profile"]) {
                let mut label = format!("Active {active}");
                if matches!(providers["switch"]["status"].as_str(),Some("requested"|"waiting"|"blocked")) {
                    if let Some(target) = self.profile_model_label(&providers["switch"]["target"]["profile"]) {
                        let status = if providers["switch"]["status"] == "blocked" {"Switch blocked"} else {"Pending"};
                        label.push_str(&format!("\n{status} {target}"));
                    }
                }
                return Some(label);
            }
        }
        let saved=self.live.as_ref().and_then(|live|live.conversation.as_ref()).and_then(|c|{
            let prefs=&c["development"]["providers"]["preferences"];
            prefs["coordinator"].as_str().and_then(|name|prefs["profiles"].get(name))
        }).and_then(|profile|self.profile_model_label(profile));
        let active=self.active_model_label();
        match (saved,active){
            (Some(saved),Some(active)) if saved!=active=>Some(format!("Saved {saved}\nActive ({}): {active}",self.chat().and_then(|chat|chat["status"].as_str()).unwrap_or("unavailable"))),
            (Some(saved),_)=>Some(format!("Saved {saved}")),
            (None,active)=>active,
        }
    }
    fn provider_state(&self) -> Value {
        self.development_view()["providers"].clone()
    }
    fn provider_draft(&self) -> Value {
        let mut state = self.provider_state();
        if state["setup_preferences"].is_object() {
            state["preferences"] = state["setup_preferences"].clone();
        }
        state
    }
    fn provider_settings(&self) -> bool {
        self.modal == Modal::Settings && self.provider_state()["schema_version"] == 1
    }
    fn provider_units(&self) -> Vec<Value> {
        let Some(work) = self.development_workflow() else {
            return vec![];
        };
        self.development_view()["units"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|u| u["work_id"] == work["work_id"])
            .cloned()
            .collect()
    }
    fn provider_names(&self) -> Vec<String> {
        self.provider_edit
            .as_ref()
            .and_then(|v| v["preferences"]["profiles"].as_object())
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    }
    fn role_default<'a>(prefs: &'a Value, role: &str) -> Option<&'a str> {
        if prefs["roles"][role].is_object() {
            prefs["roles"][role]["default"].as_str().filter(|id| !id.is_empty())
        } else {
            prefs[if role == "coordinator" { "coordinator" } else { "worker_default" }].as_str()
        }
    }

    fn edit_role_membership(&mut self, role: &str, selected: &str, clear: bool) {
        let prefs = &mut self.provider_edit.as_mut().unwrap()["preferences"];
        let default = Self::role_default(prefs, role).map(Value::from);
        let mut allowed = prefs["roles"][role]["allowed"].as_array().cloned()
            .unwrap_or_else(|| default.clone().into_iter().collect());
        if clear {
            allowed.clear();
        } else if allowed.iter().any(|id| id == selected) {
            allowed.retain(|id| id != selected);
        } else {
            allowed.push(Value::from(selected));
        }
        let next = default.filter(|id| allowed.contains(id)).or_else(|| allowed.first().cloned());
        if role == "coordinator" && !allowed.contains(&prefs["coordinator"]) {
            if let Some(id) = &next { prefs["coordinator"] = id.clone(); }
        }
        if let Some(fallback) = prefs["fallback"].get_mut(role).and_then(Value::as_array_mut) {
            fallback.retain(|id| allowed.contains(id));
        }
        prefs["roles"][role] = serde_json::json!({"allowed":allowed,"default":next});
    }
    fn remove_profile(&mut self, name: &str) {
        let mut remaining = self.provider_names();
        remaining.retain(|id| id != name);
        if remaining.is_empty() {
            self.notice = "Keep at least one project profile. Use + to create another.".into();
            return;
        }
        let prefs = &self.provider_edit.as_ref().unwrap()["preferences"];
        let is_default = prefs["coordinator"] == name || prefs["worker_default"] == name
            || prefs["roles"].as_object().unwrap().values().any(|role| role["default"] == name);
        if is_default && remaining.len() > 1 {
            self.open_catalog(CatalogScope::ReplaceProfile(name.into()));
        } else {
            let next = self.provider_index.min(remaining.len() - 1);
            self.finish_profile_removal(name, &remaining[next]);
        }
    }
    fn finish_profile_removal(&mut self, name: &str, replacement: &str) {
        let prefs = &mut self.provider_edit.as_mut().unwrap()["preferences"];
        let coordinator_removed = prefs["coordinator"] == name;
        let mut reassigned = false;
        for field in ["coordinator", "worker_default"] {
            if prefs[field] == name {
                prefs[field] = Value::from(replacement);
                reassigned = true;
            }
        }
        for (id, role) in prefs["roles"].as_object_mut().unwrap() {
            let default_removed = role["default"] == name;
            if default_removed {
                role["default"] = Value::from(replacement);
                reassigned = true;
            }
            let allowed = role["allowed"].as_array_mut().unwrap();
            allowed.retain(|profile| profile != name);
            if (default_removed || (id == "coordinator" && coordinator_removed && !allowed.is_empty()))
                && !allowed.iter().any(|p| p == replacement) {
                allowed.push(Value::from(replacement));
            }
        }
        for list in prefs["fallback"].as_object_mut().unwrap().values_mut() {
            if let Some(alternatives) = list.as_array_mut() {
                alternatives.retain(|profile| profile != name);
            }
        }
        let removed_label = profile_label(prefs, name).to_owned();
        let replacement_label = profile_label(prefs, replacement).to_owned();
        prefs["profiles"].as_object_mut().unwrap().remove(name);
        if let Some(labels) = prefs.get_mut("profile_labels").and_then(Value::as_object_mut) { labels.remove(name); }
        self.provider_index = self.provider_names().iter().position(|id| id == replacement).unwrap_or(0);
        let defaults = if reassigned { format!(" Defaults moved to {replacement_label}.") } else { String::new() };
        self.notice = format!("Removed {removed_label} from draft.{defaults} S save · L undo edits");
    }
    fn provider_command(&mut self, action: &str, mut payload: Value) {
        payload["subject_id"] = serde_json::json!(self.conversation_subject);
        payload["expected_revision"] = self
            .provider_edit
            .as_ref()
            .map(|v| v["revision"].clone())
            .unwrap_or(Value::Null);
        self.intent(LiveIntent::Dialogue(
            serde_json::json!({"action":action,"payload":payload}),
        ));
        self.notice="Provider action pending durable acceptance; inspect the updated settings before continuing".into();
    }
    pub fn catalog_refresh_status(&mut self, message:String, reload:bool) {
        self.catalog_status=message;
        if reload { self.provider_command("providers.refresh",serde_json::json!({})); }
        self.mark();
    }
    pub fn provider_command_started(&mut self, action: &str, id: &str) {
        if action == "providers.save" {
            if let Some(edit) = &mut self.provider_edit {
                edit["pending_save_command"] = serde_json::json!(id);
            }
        }
    }
    pub fn provider_command_result(&mut self, id: &str, outcome: &Value) {
        if let Some(edit) = &mut self.provider_edit {
            if edit["pending_save_command"].as_str() == Some(id) {
                edit.as_object_mut().unwrap().remove("pending_save_command");
                if outcome["status"] == "accepted" {
                    edit["await_revision"] = outcome["preferences_revision"].clone();
                }
            }
        }
        self.provider_refresh_saved();
    }
    fn provider_refresh_saved(&mut self) {
        if let Some(revision) = self
            .provider_edit
            .as_ref()
            .and_then(|e| e["await_revision"].as_u64())
        {
            let saved = self.provider_state();
            if saved["revision"].as_u64().is_some_and(|r| r >= revision) {
                self.provider_edit = Some(saved);
                self.provider_typing = false;
                if self.provider_section == 1 {
                    self.notice = "Team saved. Worker changes apply at the next eligible assignment. /model switches after the current turn.".into();
                    return;
                }
                self.notice="Profiles saved. A switches the coordinator after the current turn. Worker changes apply at the next eligible assignment.".into();
            }
        }
    }
    fn provider_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        if self.provider_activation.is_some(){self.activation_key(key);return;}
        if self.provider_picker.is_some(){self.catalog_key(key);return;}
        if key.kind==KeyEventKind::Repeat&&(key.code==KeyCode::Enter||!self.provider_typing&&!matches!(key.code,KeyCode::Up|KeyCode::Down|KeyCode::Left|KeyCode::Right|KeyCode::Tab|KeyCode::BackTab|KeyCode::PageUp|KeyCode::PageDown|KeyCode::Home|KeyCode::End)){return;}
        if !self.provider_typing {
            if key.code==KeyCode::Esc {self.modal=Modal::None;self.mark();return;}
            if matches!(key.code,KeyCode::PageUp|KeyCode::PageDown|KeyCode::Home|KeyCode::End) {
                let step=if key.modifiers.contains(KeyModifiers::ALT){1}else{8};
                self.modal_scroll=match key.code{KeyCode::PageUp=>self.modal_scroll.saturating_sub(step),KeyCode::PageDown=>self.modal_scroll.saturating_add(step).min(self.modal_scroll_limit),KeyCode::Home=>0,_=>self.modal_scroll_limit};
                self.provider_follow=false;self.mark();return;
            }
            if let KeyCode::Char(c @ '1'..='7')=key.code {
                self.provider_section=(c as u8-b'1') as usize;self.provider_row=0;
                self.modal_scroll=0;self.provider_follow=true;self.mark();return;
            }
        }
        if self.provider_section==6{self.provider_follow=true;self.project_key(key);return}
        if self.provider_edit.is_none() {
            self.provider_edit = Some(self.provider_draft());
        }
        self.provider_refresh_saved();
        if self.provider_edit.as_ref().is_some_and(|e| {
            e["pending_save_command"].is_string() || e["await_revision"].is_number()
        }) && key.code != KeyCode::Char('l')
        {
            self.notice =
                "Preference save pending; the saved revision will refresh automatically".into();
            self.mark();
            return;
        }
        let names = self.provider_names();
        if names.is_empty() {
            return;
        }
        let name = names[self.provider_index % names.len()].clone();
        if self.provider_typing {
            if key.code == KeyCode::Esc {
                self.provider_typing = false;
                self.mark();
                return;
            }
            if matches!(key.code,KeyCode::Enter|KeyCode::Tab|KeyCode::BackTab) {
                let field = PROVIDER_FIELDS[self.provider_field % PROVIDER_FIELDS.len()];
                let text = self.scope_editor.text();
                if field=="thinking" {
                    let profile=&self.provider_edit.as_ref().unwrap()["preferences"]["profiles"][&name];
                    let levels=self.model_metadata(profile)["thinking_levels"].clone();
                    if levels.as_array().is_some_and(|levels|!levels.contains(&Value::String(text.clone()))){self.notice="Choose a runtime-advertised thinking level for this model".into();self.mark();return;}
                }
                if field == "name" {
                    let prefs = &mut self.provider_edit.as_mut().unwrap()["preferences"];
                    let label = text.trim();
                    if let Err(reason) = waywr_backend::provider_selection::validate_profile_label(prefs, &name, label) {
                        self.notice = reason;
                        self.mark();
                        return;
                    }
                    if label == name {
                        if let Some(labels) = prefs.get_mut("profile_labels").and_then(Value::as_object_mut) {
                            labels.remove(&name);
                        }
                    } else {
                        prefs["profile_labels"][&name] = Value::from(label);
                    }
                    self.notice = "Profile name updated in draft. S saves.".into();
                } else if let Some(edit) = &mut self.provider_edit {
                    let value = if matches!(field,"transport"|"options"){match serde_json::from_str(&text){Ok(v)=>v,Err(_)=>{self.notice="Enter valid JSON before accepting this field".into();return;}}}else if field == "context_bytes" {
                        text.parse::<u64>().map(Value::from).unwrap_or(Value::Null)
                    } else {
                        Value::from(text)
                    };
                    if field=="options"&&!value.is_object(){self.notice="Model options must be a JSON object".into();self.mark();return;}
                    if field=="thinking"{edit["preferences"]["profiles"][&name]["options"]["reasoning"]=value;}else{edit["preferences"]["profiles"][&name][field]=value;}
                    if field == "binary" {
                        edit["preferences"]["profiles"][&name]["binary_sha256"] = Value::Null;
                    }
                }
                self.provider_typing = false;
                if key.code!=KeyCode::Enter{self.provider_field=(self.provider_field+if key.code==KeyCode::Tab{1}else{PROVIDER_FIELDS.len()-1})%PROVIDER_FIELDS.len();}
                self.provider_follow=true;
                self.mark();
                return;
            }
            self.scope_editor.input(Event::Key(key));
            self.mark();
            return;
        }
        let roles = waywr_backend::provider_selection::ROLES;
        let limit_row = self.provider_section == 1 && self.provider_row == roles.len();
        match key.code {
            KeyCode::Left | KeyCode::Right if limit_row => {
                let limit = &mut self.provider_edit.as_mut().unwrap()["preferences"]["concurrency"];
                let max = waywr_backend::provider_selection::WorkerLimit::MAX_FINITE;
                // Zero is only the picker position for the explicit "No limit" choice.
                let index = limit.as_u64().unwrap_or(0);
                let next = if key.code == KeyCode::Right { (index + 1).min(max) } else { index.saturating_sub(1) };
                *limit = if next == 0 { Value::from("unlimited") } else { Value::from(next) };
            }
            KeyCode::Char('a' | 'A') if self.provider_section == 0 && (key.modifiers - KeyModifiers::SHIFT).is_empty() => self.use_saved_profile(false),
            KeyCode::Char('l') => {
                self.provider_edit = Some(self.provider_draft());
                self.notice = "Reloaded saved preferences; unsaved edits discarded".into();
            }
            KeyCode::Char('r') => {
                let profile=&self.provider_edit.as_ref().unwrap()["preferences"]["profiles"][&name];
                if let Some(provider)=profile["provider"].as_str() {
                    let config=profile["transport"]["config"].as_str().map(str::to_owned);
                    self.intent(LiveIntent::CatalogRefresh{provider:provider.to_owned(), config});
                }
            },
            KeyCode::Char('s') => {
                let p = self.provider_edit.as_ref().unwrap()["preferences"].clone();
                if let Some(row) = roles.iter().position(|role|
                    p["roles"][role]["allowed"].as_array().is_some_and(Vec::is_empty)) {
                    self.provider_section = 1;
                    self.provider_row = row;
                    self.provider_follow = true;
                    self.notice = format!("Select at least one profile for {} before saving.", Self::role_label(roles[row]));
                    self.mark();
                    return;
                }
                for profile in p["profiles"].as_object().into_iter().flat_map(|profiles|profiles.values()){
                    let requested=&profile["options"]["reasoning"];
                    if !requested.is_null()&&(!requested.is_string()||self.model_metadata(profile)["thinking_levels"].as_array().is_some_and(|levels|!levels.contains(requested))){self.notice="Unsupported thinking level: choose one advertised for the selected model".into();self.mark();return;}
                }
                match waywr_backend::provider_selection::Preferences::parse(&p) {
                    Ok(_) => self
                        .provider_command("providers.save", serde_json::json!({"preferences":p})),
                    Err(e) => self.notice = e,
                }
            }
            KeyCode::Left | KeyCode::Right => {
                self.provider_index = if key.code == KeyCode::Right {
                    (self.provider_index + 1) % names.len()
                } else {
                    (self.provider_index + names.len() - 1) % names.len()
                };
            }
            KeyCode::Up | KeyCode::Down => {
                if self.provider_section == 0 {
                    self.provider_field=if key.code==KeyCode::Down{(self.provider_field+1).min(PROVIDER_FIELDS.len()-1)}else{self.provider_field.saturating_sub(1)};
                }else if self.provider_section == 3 {
                    self.provider_index = if key.code == KeyCode::Down {
                        (self.provider_index + 1) % names.len()
                    } else {
                        (self.provider_index + names.len() - 1) % names.len()
                    };
                } else {
                    let count = if self.provider_section == 4 {
                        self.provider_units().len().max(1)
                    } else if self.provider_section == 1 {
                        roles.len() + 1
                    } else {
                        roles.len()
                    };
                    self.provider_row = if key.code == KeyCode::Down {
                        (self.provider_row + 1) % count
                    } else {
                        (self.provider_row + count - 1) % count
                    };
                }
            }
            KeyCode::Tab | KeyCode::BackTab => {
                if self.provider_section==0{self.provider_field=(self.provider_field+if key.code==KeyCode::Tab{1}else{PROVIDER_FIELDS.len()-1})%PROVIDER_FIELDS.len();}
                else{let code=if key.code==KeyCode::Tab{KeyCode::Down}else{KeyCode::Up};self.provider_key(KeyEvent::new(code,KeyModifiers::NONE));return;}
            }
            KeyCode::Char('n' | 'N') if self.provider_section == 0 => {
                self.provider_field = PROVIDER_FIELDS.len() - 1;
                self.provider_edit_field(&name);
            }
            KeyCode::Delete if self.provider_section == 0 => self.remove_profile(&name),
            KeyCode::Char('+') if self.provider_section == 0 => {
                let edit = self.provider_edit.as_mut().unwrap();
                let mut copy = edit["preferences"]["profiles"][&name].clone();
                copy["effort"] = serde_json::json!("provider_default");
                let id = (1..)
                    .map(|n| format!("profile_{n}"))
                    .find(|id| !names.iter().any(|existing| existing == id || profile_label(&edit["preferences"], existing) == id))
                    .unwrap();
                edit["preferences"]["profiles"][&id] = copy;
                self.provider_index = self
                    .provider_names()
                    .iter()
                    .position(|n| n == &id)
                    .unwrap_or(0);
            }
            KeyCode::Char('g') if self.provider_section==0=>{let provider=self.provider_edit.as_ref().unwrap()["preferences"]["profiles"][&name]["provider"].as_str().map(str::to_owned);self.open_login(provider);}
            KeyCode::Char('c') if self.provider_section==0=>{let provider=self.provider_edit.as_ref().unwrap()["preferences"]["profiles"][&name]["provider"].as_str().map(str::to_owned);self.open_catalog(CatalogScope::Models(provider));}
            KeyCode::Char('f'|'/') if self.provider_section==0=>self.open_catalog(CatalogScope::Models(None)),
            KeyCode::Char('v') if self.provider_section==0=>self.open_catalog(CatalogScope::Providers),
            KeyCode::Char('e') if self.provider_section==0=>self.provider_edit_field(&name),
            KeyCode::Char('i') if self.provider_section == 1 && !limit_row && self.provider_row > 0 => {
                let role = roles[self.provider_row];
                self.provider_edit.as_mut().unwrap()["preferences"]["roles"]
                    .as_object_mut()
                    .unwrap()
                    .remove(role);
            }
            KeyCode::Char('w') if self.provider_section == 1 && !limit_row => {
                self.provider_edit.as_mut().unwrap()["preferences"]["worker_default"] =
                    serde_json::json!(name);
            }
            KeyCode::Char(' ') | KeyCode::Delete if self.provider_section == 1 && !limit_row => {
                self.edit_role_membership(roles[self.provider_row], &name, key.code == KeyCode::Delete);
            }
            KeyCode::Char(' ') if self.provider_section == 2 => {
                let values = &mut self.provider_edit.as_mut().unwrap()["preferences"]["fallback"][roles[self.provider_row]];
                let mut list = values.as_array().cloned().unwrap_or_default();
                if list.iter().any(|id| id == &name) {
                    list.retain(|id| id != &name);
                } else {
                    list.push(Value::from(name));
                }
                *values = Value::Array(list);
            }
            KeyCode::Char('i') if self.provider_section == 3 => {
                self.provider_interrupt = !self.provider_interrupt;
            }
            KeyCode::Char('c') if self.provider_section == 3 => {
                self.provider_command("providers.cancel_switch", serde_json::json!({}))
            }
            KeyCode::Char(c @ ('i' | 'p' | 'a')) if self.provider_section == 4 => {
                let units = self.provider_units();
                if let Some(unit) = units.get(self.provider_row) {
                    let mut override_ = unit["profile_override"].clone();
                    if c == 'i' {
                        override_ = serde_json::json!({"mode":"inherit"});
                    }
                    if c == 'p' {
                        override_ = serde_json::json!({"mode":"pin","profiles":[name]});
                    }
                    if c == 'a' {
                        let mut profiles = if override_["mode"] == "allow" {
                            override_["profiles"]
                                .as_array()
                                .cloned()
                                .unwrap_or_default()
                        } else {
                            vec![]
                        };
                        if let Some(i) = profiles.iter().position(|v| *v == name) {
                            profiles.remove(i);
                        } else {
                            profiles.push(serde_json::json!(name));
                        }
                        override_ = serde_json::json!({"mode":"allow","profiles":profiles});
                    }
                    self.provider_command("providers.task_override",serde_json::json!({"unit_id":unit["unit_id"],"attempt_revision":unit["attempt_revision"],"override":override_}));
                }
            }
            KeyCode::Enter => match self.provider_section {
                0 => {
                    match self.provider_field {
                        0=>self.open_catalog(CatalogScope::Providers),
                        1=>{let provider=self.provider_edit.as_ref().unwrap()["preferences"]["profiles"][&name]["provider"].as_str().map(str::to_owned);self.open_catalog(CatalogScope::Models(provider));},
                        2=>self.open_catalog(CatalogScope::Thinking),
                        _=>self.provider_edit_field(&name),
                    }
                }
                1 if limit_row => { self.notice = "←/→ changes the maximum. S saves.".into(); }
                1 => {
                    let role = roles[self.provider_row];
                    let edit = self.provider_edit.as_mut().unwrap();
                    if !edit["preferences"]["roles"][role].is_object() {
                        let inherited = &edit["preferences"][if role == "coordinator" {"coordinator"} else {"worker_default"}];
                        edit["preferences"]["roles"][role] = serde_json::json!({"allowed":[inherited]});
                    }
                    let allowed = edit["preferences"]["roles"][role]["allowed"].as_array_mut().unwrap();
                    if !allowed.iter().any(|id| *id == name) { allowed.push(Value::from(name.clone())); }
                    edit["preferences"]["roles"][role]["default"] = serde_json::json!(name);
                    if role == "coordinator" {
                        edit["preferences"]["coordinator"] = serde_json::json!(name);
                    }
                }
                3 if key.modifiers.is_empty() => self.use_saved_profile(self.provider_interrupt),
                5 => {
                    if let Some(work) = self.development_workflow() {
                        match waywr_backend::provider_selection::Preferences::parse(&self.provider_state()["preferences"]).and_then(|p|p.allowed_policy()){
                            Ok(routing)=>self.provider_command("providers.approve_policy",serde_json::json!({"work_id":work["work_id"],"policy_sha256":waywr_backend::provider_selection::digest(&work["policy"]).unwrap_or_default(),"routing_sha256":waywr_backend::provider_selection::digest(&routing).unwrap_or_default()})),Err(e)=>self.notice=e
                        }
                    } else {
                        self.notice =
                            "Approve a new request's scope and operating policy through /plan"
                                .into();
                    }
                }
                _ => {}
            },
            _ => {}
        }
        self.provider_follow=true;self.mark();
    }
    fn provider_edit_field(&mut self,name:&str) {
        let field=PROVIDER_FIELDS[self.provider_field%PROVIDER_FIELDS.len()];
        let profile=&self.provider_edit.as_ref().unwrap()["preferences"]["profiles"][name];
        let value = match field {
            "name" => Value::from(profile_label(&self.provider_edit.as_ref().unwrap()["preferences"], name)),
            "thinking" => profile["options"]["reasoning"].as_str().map(Value::from)
                .unwrap_or_else(|| self.model_metadata(profile)["thinking_default"].clone()),
            _ => profile[field].clone(),
        };
        self.scope_editor=Composer::default();
        self.scope_editor.input(Event::Paste(value.as_str().map(str::to_owned).unwrap_or_else(||value.to_string())));
        if field == "name" { self.scope_editor.area.select_all(); }
        self.provider_typing=true;
    }
    fn provider_body(&self) -> (String, String) {
        if self.provider_section==6{return self.project_body()}
        let saved = self.provider_state();
        let edit = self.provider_edit.as_ref().unwrap_or(&saved);
        let p = &edit["preferences"];
        let names = self.provider_names();
        let name = names
            .get(self.provider_index % names.len().max(1))
            .map(String::as_str)
            .unwrap_or("default");
        let mut text = String::new();
        if matches!(self.provider_section, 0 | 3) {
            let switch = &saved["switch"];
            let target = switch["target"]["profile"]["model"].as_str().unwrap_or("selected model");
            match switch["status"].as_str() {
                Some("requested") => text.push_str(&format!("Switching to {target}…\n")),
                Some("waiting") => text.push_str(&format!("Waiting for the current turn to finish before using {target}.\n")),
                Some("blocked") => text.push_str(&format!("Switch to {target} is blocked. {}\n", switch["reason"].as_str().unwrap_or("Inspect the current turn."))),
                _ => {}
            }
        }
        if self.provider_section == 0 && !self.catalog_status.is_empty() {
            text.push_str(&self.catalog_status);
            text.push('\n');
        }
        if saved["setup_required"] == true {
            text.push_str("Provider setup required. Choose provider/model and thinking, S save, then A uses the model and shares project context. Sending a draft also opens that review directly.\nExisting requests keep their own policies; they do not block new discussions. Opening this form changes no settings.\n\n");
        }
        match self.provider_section {
            0 => {
                for id in p["profiles"].as_object().into_iter().flat_map(|o| o.keys()) {
                    let v = &p["profiles"][id];
                    text.push_str(&format!(
                        "{} {}: {}/{} · {}\n",
                        if id == name { "•" } else { " " },
                        profile_label(p, id),
                        v["provider"].as_str().unwrap_or("?"),
                        v["model"].as_str().unwrap_or("?"),
                        self.thinking_label(v)
                    ));
                }
                text.push_str("\n←/→ profile · + duplicate · N rename · Del remove · G sign in · V providers · C provider models · F all models\n");
                for (i, field) in PROVIDER_FIELDS
                    .iter()
                    .enumerate()
                {
                    text.push_str(&format!(
                        "{} {}: {}\n",
                        if i == self.provider_field { "›" } else { " " },
                        if *field=="context_bytes"{"working target bytes (optional; soft)"}else{field},
                        if self.provider_typing && i == self.provider_field {
                            self.scope_editor.text()
                        } else if *field=="name"{profile_label(p, name).to_owned()}else if *field=="thinking"{self.thinking_label(&p["profiles"][name])}else {
                            p["profiles"][name][*field]
                                .as_str()
                                .map(str::to_owned)
                                .unwrap_or_else(|| p["profiles"][name][*field].to_string())
                        }
                    ));
                }
                let state=self.provider_state();let models=state["discovery"]["models"].as_array().cloned().unwrap_or_default();
                let mut providers=models.iter().filter_map(|m|m["provider"].as_str()).collect::<Vec<_>>();providers.sort();providers.dedup();
                text.push_str(&format!("\n{} providers · {} catalog models · authentication not checked\n",state["discovery"]["providers"].as_array().map_or(providers.len(),Vec::len),models.len()));
                if let Some(reason)=state["discovery"]["reason"].as_str(){text.push_str(&format!("Catalog unavailable: {reason}\n"));}
                text.push_str("Exact provider/model IDs and runtime JSON options are editable. Catalogs are suggestions, not core allowlists. Configure endpoints/models in the runtime configuration; credentials stay outside project state.\n");

            }
            1 => {
                for (i,role) in waywr_backend::provider_selection::ROLES.iter().enumerate() {
                    let Some(default) = Self::role_default(p, role) else {
                        text.push_str(&format!("{} {} · No profiles selected\n", if self.provider_row == i {"›"} else {" "}, Self::role_label(role)));
                        continue;
                    };
                    let profile = &p["profiles"][default];
                    let allowed = p["roles"][role]["allowed"].as_array().map(|ids|
                        ids.iter().filter_map(Value::as_str).map(|id|profile_label(p,id)).collect::<Vec<_>>().join(", ")).unwrap_or_else(||profile_label(p,default).to_owned());
                    text.push_str(&format!("{} {} · {} ({}/{})\n  Available: {}\n",
                        if self.provider_row == i {"›"} else {" "},Self::role_label(role),profile_label(p,default),
                        profile["provider"].as_str().unwrap_or("?"),profile["model"].as_str().unwrap_or("?"),allowed));
                }
                text.push_str(&format!("{} Max workers · {}\n",if self.provider_row == waywr_backend::provider_selection::ROLES.len() {"›"} else {" "}, Self::worker_limit_label(&p["concurrency"])));
                if p["concurrency"] == "unlimited" {
                    text.push_str("Concurrent calls can quickly use credits. Best for local models or a large budget.\n");
                }
                text.push_str("Workers, reviewers and testers share the limit across this project.");
                text.push_str("\nSaved roles apply to the next eligible assignment. /model switches the coordinator after the current turn.");
                if let Some(work) = self.selected_development_workflow().filter(|w|matches!(w["status"].as_str(),Some("initializing"|"running"|"attention"))) {
                    if let Some(role) = waywr_backend::provider_selection::ROLES.get(self.provider_row) {
                        let policy = &work["policy"];
                        if let Some(pin) = policy["request_roles"][role]["profile_id"].as_str() {
                            let pin = profile_label(p,pin);
                            text.push_str(&format!("\nThis request pins {} to {pin}. Changed defaults apply to other requests.",Self::role_label(role)));
                        } else if let Some(default) = Self::role_default(p,role) {
                            let selected_allowed = p["roles"][role]["allowed"].as_array()
                                .is_some_and(|ids|ids.iter().any(|id|id==name));
                            let candidate = if selected_allowed {name} else {default};
                            let approved=policy["routing"]["roles"][role].as_array().is_some_and(|hashes|
                                hashes.iter().filter_map(Value::as_str).any(|h|
                                    policy["routing"]["profiles"][h]["profile"]==p["profiles"][candidate]));
                            if !approved {let candidate = profile_label(p,candidate); text.push_str(&format!("\nThis request needs approval for {candidate}. S saves, then 6 opens Policy."));}
                        }
                    }
                }
            }
            2 => {
                text.push_str("Ordered fallback profiles by role\n");
                for (i,role) in waywr_backend::provider_selection::ROLES.iter().enumerate() {
                    let names = p["fallback"][role].as_array().into_iter().flatten().filter_map(Value::as_str).map(|id|profile_label(p,id)).collect::<Vec<_>>();
                    text.push_str(&format!("{} {} · {}\n", if self.provider_row == i {"›"} else {" "},
                        Self::role_label(role), if names.is_empty() {"Wait".into()} else {names.join(", ")}));
                }
            }
            3 => {
                let selected = &saved["preferences"]["profiles"][name];
                if let Some(label) = self.profile_model_label(selected) {
                    text.push_str(&format!("Selected {label}\n"));
                    if let Some(url) = selected["transport"]["destination"]["base_url"].as_str() {
                        text.push_str(&format!("Endpoint: {url}\n"));
                    }
                    if selected == &saved["coordinator"]["profile"] {
                        text.push_str("This profile is active.\n");
                    } else {
                        let when = if self.provider_interrupt { "Interrupt the current turn and switch" } else { "Switch after the current turn" };
                        text.push_str(&format!("{when}. Enter uses this model and shares the selected project context.\n"));
                    }
                } else {
                    text.push_str("Save this profile in Profiles before using it.\n");
                }
            }
            4 => {
                text.push_str("↑/↓ task · ←/→ profile · P pin · A toggle allowed set · I inherit\nOnly unreserved attempts change. Running attempt selections stay frozen.\n");
                let units = self.provider_units();
                {
                    for (i, u) in units.iter().enumerate() {
                        text.push_str(&format!(
                            "{} {} · {} · role {}\n  Override {}\n  Frozen selection {}\n",
                            if i == self.provider_row { "›" } else { " " },
                            u["title"].as_str().unwrap_or("Task"),
                            u["status"],
                            u["role"],
                            u["profile_override"],
                            u["selection"]
                        ));
                    }
                }
            }
            5 => {
                text.push_str("Enter explicitly approves this additive provider policy for the active request. Existing scope approval, attempts and work are retained. This grants the named exact profiles access/execution for the listed roles; no new project or expanded task scope.\n\n");
                if let Some(work) = self.development_workflow() {
                    text.push_str(&format!(
                        "Request: {}\nCurrent policy:\n{}\n",
                        work["work_id"],
                        serde_json::to_string_pretty(&work["policy"]).unwrap_or_default()
                    ));
                }
                text.push_str(&format!(
                    "Saved proposed routing (unsaved form edits are excluded):\n{}\nFallback: {}",
                    waywr_backend::provider_selection::Preferences::parse(&saved["preferences"])
                        .and_then(|p| p.allowed_policy())
                        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
                        .unwrap_or_default(),
                    saved["preferences"]["fallback"]
                ));
            }
            _ => {}
        }
        ("Project providers and roles".into(), text)
    }
}

#[cfg(test)]
mod provider_ui_tests {
    use super::*;
    fn capture(app:&mut App,width:u16,height:u16,label:&str)->String {
        let mut terminal=ratatui::Terminal::new(ratatui::backend::TestBackend::new(width,height)).unwrap();
        terminal.draw(|frame|app.render(frame,Duration::ZERO)).unwrap();
        let screen=terminal.backend().buffer().content().chunks(width as usize)
            .map(|row|row.iter().map(|c|c.symbol()).collect::<String>()).collect::<Vec<_>>().join("\n");
        if let Some(root)=std::env::var_os("WAYWR_UI_SNAPSHOT_DIR") {
            let root=std::path::PathBuf::from(root);std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join(format!("{label}-{width}x{height}.txt")),&screen).unwrap();
        }
        screen
    }
    fn navigation_app() -> App {
        let mut app=App::new_live("project".into(),Draft::default());
        let prefs=serde_json::json!({"schema_version":3,"profile":"development-profiles-v1",
            "profiles":{"default":{"provider":"provider-a","model":"model-00","binary":"/missing/node",
                "transport":{"entry":"bundled"},"effort":"provider_default","options":{},"context_bytes":98304}},
            "coordinator":"default","worker_default":"default","roles":{},"fallback":{},"concurrency":2,
            "dependency_network":true,"main_policy":"checked-fast-forward","quality_preference":""});
        let models=(0..60).map(|i|serde_json::json!({"provider":if i<30{"provider-a"}else{"provider-b"},
            "model":format!("model-{i:02}"),"name":format!("Model {i:02}"),"context_window":32768})).collect::<Vec<_>>();
        app.live.as_mut().unwrap().conversation=Some(serde_json::json!({"development":{"providers":{
            "schema_version":1,"revision":1,"preferences":prefs,"coordinator":{"profile_id":"default"},
            "discovery":{"providers":[{"id":"provider-a"},{"id":"provider-b"},{"id":"provider-empty"}],"models":models}}}}));
        app.input(Event::Key(KeyEvent::new(KeyCode::F(3),KeyModifiers::NONE)));
        app
    }
    #[test]
    fn coordinator_continuity_explains_role_timing_on_the_roles_screen() {
        let mut app = navigation_app();
        app.command("roles");
        let screen = app.provider_body().1;
        assert!(screen.contains("next eligible assignment"));
        assert!(screen.contains("after the current turn"));
    }

    #[test]
    fn role_draft_can_remove_readded_defaults_and_recover_from_empty() {
        let mut app = navigation_app();
        let press = |app: &mut App, code| app.input(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
        let space = KeyCode::Char(' ');
        for key in [KeyCode::Char('+'), KeyCode::Char('2'), KeyCode::Down, space,
            KeyCode::Left, space] { press(&mut app, key); }
        let worker = &app.provider_edit.as_ref().unwrap()["preferences"]["roles"]["implementation"];
        assert_eq!(worker, &serde_json::json!({"allowed":["profile_1"],"default":"profile_1"}));
        for key in [space, KeyCode::Right, space] { press(&mut app, key); }
        let worker = &app.provider_edit.as_ref().unwrap()["preferences"]["roles"]["implementation"];
        assert_eq!(worker, &serde_json::json!({"allowed":["default"],"default":"default"}));
        for key in [KeyCode::Left, space, KeyCode::Char('s')] { press(&mut app, key); }
        assert!(app.take_intent().is_none(), "An empty role must stay in the draft");
        assert!(app.notice.contains("at least one profile") && app.notice.contains("Worker"), "{}", app.notice);
        assert!(app.provider_body().1.contains("Worker · No profiles selected"));
        for key in [KeyCode::Right, space, KeyCode::Char('s')] { press(&mut app, key); }
        let original = app.provider_state()["preferences"].clone();
        let saved = persist_profile_save(&mut app, &original);
        assert_eq!(saved["roles"]["implementation"], serde_json::json!({"allowed":["profile_1"],"default":"profile_1"}));
        assert_eq!(saved["worker_default"], "default");
    }

    #[test]
    fn clearing_coordinator_only_clears_its_own_fallback_and_can_be_saved_after_refill() {
        let mut app = navigation_app();
        let original = app.provider_state()["preferences"].clone();
        let key = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        for code in [KeyCode::Char('3'), KeyCode::Char(' '), KeyCode::Down, KeyCode::Char(' '),
            KeyCode::Char('1'), KeyCode::Char('+'), KeyCode::Char('2'), KeyCode::Delete,
            KeyCode::Char('1'), KeyCode::Char('s')] { app.input(key(code)); }
        assert!(app.take_intent().is_none());
        assert_eq!(app.provider_section, 1);
        assert!(app.notice.contains("Coordinator"));
        for code in [KeyCode::Char(' '), KeyCode::Char('s')] { app.input(key(code)); }
        let saved = persist_profile_save(&mut app, &original);
        assert_eq!(saved["coordinator"], "profile_1");
        assert_eq!(saved["roles"]["coordinator"]["allowed"], serde_json::json!(["profile_1"]));
        assert_eq!(saved["fallback"]["coordinator"], serde_json::json!([]));
        assert_eq!(saved["fallback"]["implementation"], serde_json::json!(["default"]));
    }

    #[test]
    fn role_draft_profile_rename_persists_without_changing_routing() {
        use waywr_backend::provider_selection::Preferences;
        let mut app = navigation_app();
        let key = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        for code in [KeyCode::Char('+'), KeyCode::Char('2'), KeyCode::Down, KeyCode::Enter,
            KeyCode::Char('3'), KeyCode::Down, KeyCode::Char(' '), KeyCode::Char('1')] { app.input(key(code)); }
        let before = app.provider_edit.as_ref().unwrap()["preferences"].clone();
        app.input(key(KeyCode::Char('n')));
        assert!(app.provider_typing, "N should open the profile name editor");
        app.input(Event::Paste("default".into()));
        app.input(key(KeyCode::Enter));
        assert!(app.provider_typing && app.notice.contains("already exists"));
        app.input(key(KeyCode::Esc));
        assert!(app.provider_body().1.contains("profile_1"));
        app.input(key(KeyCode::Char('n')));
        app.input(Event::Paste("Build tester".into()));
        app.input(key(KeyCode::Enter));
        assert!(app.provider_body().1.contains("Build tester"));
        app.input(key(KeyCode::Char('2')));
        assert!(app.provider_body().1.contains("Worker · Build tester"));
        app.input(key(KeyCode::Char('3')));
        assert!(app.provider_body().1.contains("Worker · Build tester"));
        app.input(key(KeyCode::Char('s')));
        let original = app.provider_state()["preferences"].clone();
        let saved = persist_profile_save(&mut app, &original);
        assert_eq!(saved["profile_labels"]["profile_1"], "Build tester");
        assert_eq!(saved["roles"], before["roles"]);
        // Saving can also resolve the transport destination and binary digest.
        let mut without_labels = saved.clone();
        without_labels.as_object_mut().unwrap().remove("profile_labels");
        let routing = |p: &Value| Preferences::parse(p).unwrap().allowed_policy().unwrap();
        assert_eq!(routing(&saved), routing(&without_labels));
    }

    #[test]
    fn roles_footer_explains_selected_profile_membership() {
        let mut app = navigation_app();
        let press = |app: &mut App, code| app.input(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
        press(&mut app, KeyCode::Char('2'));
        assert!(capture(&mut app, 80, 24, "roles-one-profile").contains("Space removes from Coordinator"));
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('+'));
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Down);
        for (key, hint) in [
            (None, "Space adds to Worker"),
            (Some(KeyCode::Char(' ')), "Space removes from Worker"),
            (Some(KeyCode::Char(' ')), "Space adds to Worker"),
            (Some(KeyCode::Left), "Space removes from Worker"),
        ] {
            if let Some(key) = key { press(&mut app, key); }
            let screen = capture(&mut app, 80, 24, "role-membership");
            assert!(screen.contains(hint), "Missing role hint: {hint}");
        }
    }

    #[test]
    fn roles_form_saves_mixed_team_and_explicit_worker_limit() {
        let mut app = navigation_app();
        let key = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        app.input(key(KeyCode::Char('+')));
        app.input(key(KeyCode::Char('s')));
        let Some(LiveIntent::Dialogue(setup)) = app.take_intent() else { panic!("Missing profile setup") };
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["development"]["providers"]["preferences"] = setup["payload"]["preferences"].clone();
        app.command("roles");
        for code in [KeyCode::Down, KeyCode::Char(' '),
            KeyCode::Down, KeyCode::Enter, KeyCode::Down] { app.input(key(code)); }
        let screen = capture(&mut app,80,24,"role-qa-tester");
        assert!(screen.contains("QA / Tester"), "QA needs its own selectable role");
        app.input(key(KeyCode::Enter));
        app.input(key(KeyCode::Down));
        let screen = capture(&mut app,80,24,"role-worker-limit");
        assert!(screen.contains("Max workers") && screen.contains("2"), "Roles has no worker limit control");
        app.input(key(KeyCode::Left));
        app.input(key(KeyCode::Left));
        let screen = capture(&mut app,80,24,"role-worker-unlimited");
        assert!(screen.contains("No limit") && screen.contains("credits"));
        app.input(key(KeyCode::Char('s')));
        let Some(LiveIntent::Dialogue(command)) = app.take_intent() else {panic!("Missing role preferences save")};
        let p = &command["payload"]["preferences"];
        assert_eq!(p["concurrency"],"unlimited");
        assert_eq!(p["roles"]["review"]["default"],"profile_1");
        assert_eq!(p["roles"]["qa"]["default"],"profile_1");
        assert_eq!(p["roles"]["implementation"]["allowed"],serde_json::json!(["default","profile_1"]));
        assert_eq!(p["coordinator"],"default");
    }
    #[test]
    fn remove_profile_can_reload_or_save_the_selected_duplicate() {
        let mut app = navigation_app();
        let key = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        let mut prefs = app.provider_state()["preferences"].clone();
        prefs["profiles"]["extra"] = prefs["profiles"]["default"].clone();
        prefs["roles"]["review"] = serde_json::json!({"default":"default","allowed":["default","extra"]});
        prefs["fallback"]["review"] = serde_json::json!(["extra"]);
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["development"]["providers"]["preferences"] = prefs.clone();

        app.input(key(KeyCode::Char('l')));
        app.input(key(KeyCode::Right));
        app.input(key(KeyCode::Delete));
        assert_eq!(app.provider_names(), ["default"], "Delete should remove the selected profile from the draft");
        assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Char('l')));
        assert_eq!(app.provider_names(), ["default","extra"]);
        app.input(key(KeyCode::Right));
        app.input(key(KeyCode::Delete));
        app.input(key(KeyCode::Char('s')));
        let saved = persist_profile_save(&mut app, &prefs);
        assert_eq!(saved["profiles"].as_object().unwrap().len(), 1);
        assert_eq!(saved["roles"]["review"]["allowed"], serde_json::json!(["default"]));
        assert_eq!(saved["fallback"]["review"], serde_json::json!([]));
    }

    fn persist_profile_save(app: &mut App, original: &Value) -> Value {
        use waywr_backend::{execution, provider_selection, session_store::Session};
        let Some(LiveIntent::Dialogue(mut command)) = app.take_intent() else { panic!("Expected preference save"); };
        command["command_id"] = serde_json::json!("remove-profile");
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join(".waywr/state");
        std::fs::create_dir_all(&state).unwrap();
        execution::write(&state.join("state-contract.json"), &serde_json::json!({
            "schema_version":1,"state_schema":9,"execution_host":"systemd-user-v1","project_key":"profiles"
        }), true).unwrap();
        let file = root.path().join(".waywr/coordinator.json");
        execution::write(&file, original, true).unwrap();
        let session = Session::open(root.path(), &state, "profiles", "fixture").unwrap();
        let active = provider_selection::current(&session).unwrap();
        assert_eq!(provider_selection::command(&session, &command).unwrap()["status"], "accepted");
        let saved = execution::read(&file).unwrap();
        assert_eq!(provider_selection::current(&session).unwrap(), active);
        saved
    }

    #[test]
    fn remove_profile_reassigns_defaults_before_the_first_save() {
        let mut app = navigation_app();
        let key = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        app.input(key(KeyCode::Delete));
        assert_eq!(app.provider_names(), ["default"]);
        assert!(app.notice.contains("at least one"));
        let prefs = &mut app.live.as_mut().unwrap().conversation.as_mut().unwrap()["development"]["providers"]["preferences"];
        prefs["roles"]["review"] = serde_json::json!({"default":"default","allowed":["default"]});
        prefs["fallback"]["review"] = serde_json::json!(["default"]);
        app.input(key(KeyCode::Char('l')));
        for code in [KeyCode::Char('+'), KeyCode::Left, KeyCode::Delete] {
            app.input(key(code));
        }
        assert_eq!(app.provider_names(), ["profile_1"]);
        assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Char('s')));
        let original = app.provider_state()["preferences"].clone();
        let prefs = persist_profile_save(&mut app, &original);
        assert_eq!(prefs["profiles"].as_object().unwrap().len(), 1);
        assert_eq!(prefs["coordinator"], "profile_1");
        assert_eq!(prefs["worker_default"], "profile_1");
        assert_eq!(prefs["roles"]["review"], serde_json::json!({"default":"profile_1","allowed":["profile_1"]}));
        assert_eq!(prefs["fallback"]["review"], serde_json::json!([]));
    }

    #[test]
    fn remove_profile_offers_a_draft_replacement_when_several_remain() {
        let mut app = navigation_app();
        let key = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        for code in [KeyCode::Char('+'), KeyCode::Char('+'), KeyCode::Right, KeyCode::Delete] {
            app.input(key(code));
        }
        assert!(capture(&mut app,80,24,"replacement").contains("Replace default"));
        app.input(key(KeyCode::Esc));
        assert_eq!(app.provider_names(), ["default","profile_1","profile_2"]);
        for code in [KeyCode::Delete, KeyCode::Down, KeyCode::Enter] {app.input(key(code));}
        assert_eq!(app.provider_names(), ["profile_1","profile_2"]);
        assert_eq!(app.provider_edit.as_ref().unwrap()["preferences"]["coordinator"], "profile_2");
        assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Char('l')));
        assert_eq!(app.provider_names(), ["default"]);
    }

    #[test]
    fn refresh_from_model_picker_targets_visible_provider_and_keeps_draft() {
        let mut app=navigation_app();
        app.open_catalog(CatalogScope::Models(Some("provider-b".into())));
        let draft=app.provider_edit.clone();
        app.input(Event::Key(KeyEvent::new(KeyCode::Char('r'),KeyModifiers::CONTROL)));
        assert_eq!(app.take_intent(),Some(LiveIntent::CatalogRefresh{provider:"provider-b".into(),config:None}));
        assert_eq!(app.provider_edit,draft);
        app.catalog_refresh_status("Refreshed provider-b".into(),true);
        assert!(matches!(app.take_intent(),Some(LiveIntent::Dialogue(v)) if v["action"]=="providers.refresh"));
        assert!(app.provider_picker.is_some());
    }
    #[test]
    fn mouse_wheel_moves_the_model_list_without_applying_or_saving_a_selection(){
        let mut app=navigation_app();app.open_catalog(CatalogScope::Models(None));capture(&mut app,96,30,"mouse-picker");
        let saved=app.provider_edit.clone();let query=app.provider_picker.as_ref().unwrap().query.text();
        app.input(Event::Mouse(crossterm::event::MouseEvent{kind:crossterm::event::MouseEventKind::ScrollDown,column:10,row:8,modifiers:KeyModifiers::NONE}));
        assert_eq!(app.provider_picker.as_ref().unwrap().index,3);assert_eq!(app.provider_picker.as_ref().unwrap().query.text(),query);assert_eq!(app.provider_edit,saved);assert!(app.take_intent().is_none());
    }
    #[test]
    fn provider_login_from_settings_uses_sdk_methods_and_keeps_the_draft(){
        let mut app=navigation_app();app.composer.area.insert_str("Unsent work");
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["development"]["providers"]["discovery"]["providers"][0]["login_methods"]=serde_json::json!(["oauth","apiKey"]);
        app.provider_key(KeyEvent::new(KeyCode::Char('g'),KeyModifiers::NONE));
        assert!(app.modal_body().0.contains("Sign in"),"Settings offers no provider sign-in");assert!(app.take_intent().is_none());
        app.input(Event::Key(KeyEvent::new(KeyCode::Enter,KeyModifiers::NONE)));
        assert!(app.modal_body().1.contains("oauth"));app.input(Event::Key(KeyEvent::new(KeyCode::Enter,KeyModifiers::NONE)));
        let intent=app.take_intent().expect("Explicit method did not start login");assert!(format!("{intent:?}").contains("provider-a"));
        assert_eq!(app.composer.text(),"Unsent work");
        app.auth_update(serde_json::json!({"type":"auth.prompt","id":"private-prompt","prompt":{"type":"secret","message":"Enter key"}}));
        app.input(Event::Paste("fixture-private-value".into()));
        app.input(Event::Key(KeyEvent::new(KeyCode::Home,KeyModifiers::NONE)));app.input(Event::Key(KeyEvent::new(KeyCode::Char('x'),KeyModifiers::NONE)));
        assert!(!app.modal_body().1.contains("fixture-private-value"));assert!(!app.conversation_ui_state().to_string().contains("fixture-private-value"));
        app.input(Event::Key(KeyEvent::new(KeyCode::Enter,KeyModifiers::NONE)));
        assert!(matches!(app.take_intent(),Some(LiveIntent::AuthAnswer{id,value}) if id=="private-prompt"&&value=="xfixture-private-value"));
        app.auth_update(serde_json::json!({"type":"auth.event","event":{"type":"auth_url","url":"https://example.invalid/authorize"}}));
        assert_eq!(app.take_intent(),Some(LiveIntent::AuthBrowser("https://example.invalid/authorize".into())));
        app.input(Event::Key(KeyEvent::new(KeyCode::Esc,KeyModifiers::NONE)));assert_eq!(app.take_intent(),Some(LiveIntent::AuthCancel));assert_eq!(app.composer.text(),"Unsent work");
    }
    #[test]
    fn provider_login_callback_returns_without_replay_and_repeated_enter_cannot_start_it(){
        let mut app=navigation_app();app.live.as_mut().unwrap().conversation.as_mut().unwrap()["development"]["providers"]["discovery"]["providers"][0]["login_methods"]=serde_json::json!(["oauth"]);
        app.open_login(Some("provider-a".into()));app.input(Event::Key(KeyEvent::new(KeyCode::Enter,KeyModifiers::NONE)));
        app.input(Event::Key(KeyEvent::new_with_kind(KeyCode::Enter,KeyModifiers::NONE,KeyEventKind::Repeat)));assert!(app.take_intent().is_none());
        app.input(Event::Key(KeyEvent::new(KeyCode::Enter,KeyModifiers::NONE)));assert!(matches!(app.take_intent(),Some(LiveIntent::ProviderLogin{..})));
        app.auth_update(serde_json::json!({"type":"auth.prompt","id":"redirect","prompt":{"type":"manual_code","message":"Optional redirect"}}));app.input(Event::Paste("private-redirect".into()));
        app.auth_update(serde_json::json!({"type":"auth.prompt_cancelled","id":"redirect"}));assert!(!app.modal_body().1.contains("Optional redirect"));
        app.auth_update(serde_json::json!({"type":"auth.completed","status":"authenticated"}));assert!(app.modal_body().1.contains("held messages will not retry"));assert!(app.take_intent().is_none());
        app.input(Event::Key(KeyEvent::new(KeyCode::Enter,KeyModifiers::NONE)));assert_eq!(app.modal,Modal::Settings);
    }
    #[test]
    fn direct_model_thinking_and_status_commands_open_their_controls_without_execution(){
        let mut app=navigation_app();app.modal=Modal::None;
        app.command("model");assert_eq!(app.modal,Modal::Settings);assert!(app.provider_picker.is_some());assert!(app.take_intent().is_none());
        app.input(Event::Key(KeyEvent::new(KeyCode::Esc,KeyModifiers::NONE)));app.input(Event::Key(KeyEvent::new(KeyCode::Esc,KeyModifiers::NONE)));
        app.command("thinking");assert_eq!(app.modal,Modal::Settings);assert_eq!(app.provider_field,2);assert!(app.provider_picker.is_some());assert!(app.take_intent().is_none());
        app.input(Event::Key(KeyEvent::new(KeyCode::Esc,KeyModifiers::NONE)));app.input(Event::Key(KeyEvent::new(KeyCode::Esc,KeyModifiers::NONE)));
        app.command("status");let(title,body)=app.modal_body();assert!(title.contains("Status"));assert!(body.contains("Connection"));assert!(body.contains("Model"));assert!(app.take_intent().is_none());
    }
    #[test]
    fn blocked_send_opens_saved_model_setup_with_the_draft_intact(){
        let mut app=navigation_app();app.modal=Modal::None;app.focus=Focus::Composer;
        let c=app.live.as_mut().unwrap().conversation.as_mut().unwrap();
        c["binding"]=serde_json::json!({"generation":7});
        c["chat"]=serde_json::json!({"status":"blocked","reason":"Provider setup required",
            "profile":{"provider":"retired","model":"old-model","mode":"native"}});
        c["development"]["providers"]["setup_required"]=serde_json::json!(true);
        c["development"]["providers"]["coordinator"]["profile"]=serde_json::json!({"provider":"retired","model":"old-model"});
        app.input(Event::Paste("Please document the app".into()));
        let key=|code|Event::Key(KeyEvent::new(code,KeyModifiers::NONE));
        app.input(key(KeyCode::Enter));
        assert_eq!(app.modal,Modal::Settings,"Blocked Send must offer the next usable action directly");
        assert!(app.provider_activation.is_some(),"A saved model needs a direct activation review");
        assert_eq!(app.composer.text(),"Please document the app");
        assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Esc));assert_eq!(app.composer.text(),"Please document the app");
        assert_eq!(app.modal,Modal::None);app.input(key(KeyCode::Enter));
        app.input(key(KeyCode::Right));app.input(key(KeyCode::Enter));
        assert!(matches!(app.take_intent(),Some(LiveIntent::Dialogue(v))if v["action"]=="providers.switch"&&v["payload"]["profile_id"]=="default"));
        assert_eq!(app.composer.text(),"Please document the app");
    }
    #[test]
    fn simple_thinking_edits_the_active_model_and_escape_discards_the_choice() {
        let mut app = navigation_app();
        let chat = app.live.as_mut().unwrap().conversation.as_mut().unwrap();
        chat["coordination"] = serde_json::json!({"version":1});
        chat["binding"] = serde_json::json!({"generation":2});
        let state = &mut chat["development"]["providers"];
        let mut active = state["preferences"]["profiles"]["default"].clone();
        active["model"] = serde_json::json!("model-01");
        active["options"]["reasoning"] = serde_json::json!("low");
        state["coordinator"]["profile"] = active;
        state["discovery"]["models"][1]["thinking_levels"] = serde_json::json!(["low","high"]);
        let key = |code| Event::Key(KeyEvent::new(code,KeyModifiers::NONE));
        app.command("thinking");
        app.input(key(KeyCode::End));
        app.input(key(KeyCode::Enter));
        assert!(capture(&mut app,60,18,"thinking-review").contains("provider-a/model-01"));
        app.input(key(KeyCode::Esc));
        assert!(capture(&mut app,60,18,"thinking-back").contains("Choose thinking level"));
        app.input(key(KeyCode::Esc));
        assert_eq!(app.modal,Modal::None);
        assert!(app.take_intent().is_none());
        assert_eq!(app.provider_state()["coordinator"]["profile"]["options"]["reasoning"],"low");
    }
    #[test]
    fn simple_coordinator_choice_runs_from_picker_to_durable_binding() {
        use waywr_backend::{execution, provider_selection as routing, session_store::Session};
        let mut app = navigation_app();
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join(".waywr/state");
        std::fs::create_dir_all(&state).unwrap();
        execution::write(&state.join("state-contract.json"), &serde_json::json!({
            "schema_version":1,"state_schema":9,"execution_host":"systemd-user-v1","project_key":"choose"}),true).unwrap();
        let prefs = app.provider_state()["preferences"].clone();
        execution::write(&root.path().join(".waywr/coordinator.json"), &prefs,true).unwrap();
        let session = Session::open(root.path(), &state,"choose","fixture").unwrap();
        let catalog = app.provider_state()["discovery"].clone();
        let chat = app.live.as_mut().unwrap().conversation.as_mut().unwrap();
        chat["coordination"] = serde_json::json!({"version":1});
        chat["binding"] = serde_json::json!({"generation":1});
        chat["development"]["providers"] = routing::snapshot(&session).unwrap();
        chat["development"]["providers"]["discovery"] = catalog;
        let last = &mut chat["development"]["providers"]["discovery"]["models"][59];
        last["thinking_levels"] = serde_json::json!(["off","thorough"]);
        last["thinking_default"] = serde_json::json!("off");
        let key = |code| Event::Key(KeyEvent::new(code,KeyModifiers::NONE));
        app.command("model");
        app.input(key(KeyCode::End));
        app.input(key(KeyCode::Enter));
        assert!(capture(&mut app,80,24,"choose-level").contains("thorough"), "The model picker returned to the settings form");
        app.input(key(KeyCode::End));
        app.input(key(KeyCode::Enter));
        let review = capture(&mut app,80,24,"confirm-choice");
        assert!(review.contains("model-59") && review.contains("thorough") && review.contains("project context"));
        assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Enter));
        let Some(LiveIntent::Dialogue(mut command)) = app.take_intent() else {panic!("Confirmed choice did not reach service")};
        assert_eq!(app.modal, Modal::None);
        command["command_id"] = serde_json::json!("chosen-model");
        let mut stale = command.clone();
        stale["payload"]["expected_generation"] = serde_json::json!(0);
        assert!(routing::command(&session,&stale).is_err());
        assert_eq!(routing::preferences(&session).unwrap().1,1);
        let mut changed_destination = command.clone();
        changed_destination["payload"]["profile"]["transport"]["destination"]["provider"] = serde_json::json!("other-route");
        assert!(routing::command(&session,&changed_destination).is_err());
        assert_eq!(routing::preferences(&session).unwrap().1,1);
        let accepted = routing::command(&session,&command).unwrap();
        assert_eq!(routing::command(&session,&command).unwrap(),accepted);
        assert_eq!(routing::current(&session).unwrap()["profile"]["model"],"model-00");
        let pending = routing::snapshot(&session).unwrap();
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["development"]["providers"] = pending;
        let header = app.model_header_label().unwrap();
        assert!(header.contains("Active") && header.contains("model-00") && header.contains("Pending") && header.contains("model-59"));
        routing::advance_switch(&session).unwrap();
        let reopened = Session::open_existing(root.path(), &state,"choose","fixture").unwrap();
        let active = routing::current(&reopened).unwrap();
        assert_eq!(active["profile"]["model"],"model-59");
        assert_eq!(active["profile"]["options"]["reasoning"],"thorough");
        let (prefs, _) = routing::preferences(&reopened).unwrap();
        assert_eq!(prefs.profile_value(&prefs.worker_default).unwrap()["model"],"model-00");
        assert_eq!(prefs.profile_value(&prefs.coordinator).unwrap(),active["profile"]);
        let policy = routing::discussion_policy(&reopened).unwrap();
        let (_, next) = routing::execution(&reopened,"coordinator",&Value::Null,None,&policy,"next discussion").unwrap();
        assert_eq!(next["profile"],active["profile"]);
        assert_eq!(routing::switch(&reopened).unwrap()["status"],"applied");
    }
    #[test]
    fn switch_enter_applies_saved_model_under_the_same_profile_name() {
        use waywr_backend::{execution, provider_selection, session_store::Session};
        let mut app = navigation_app();
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join(".waywr/state");
        std::fs::create_dir_all(&state).unwrap();
        execution::write(&state.join("state-contract.json"), &serde_json::json!({
            "schema_version":1,"state_schema":9,"execution_host":"systemd-user-v1","project_key":"switch"
        }), true).unwrap();
        let mut prefs = app.provider_state()["preferences"].clone();
        execution::write(&root.path().join(".waywr/coordinator.json"), &prefs, true).unwrap();
        let session = Session::open(root.path(), &state, "switch", "fixture").unwrap();
        prefs["profiles"]["default"]["provider"] = serde_json::json!("provider-b");
        prefs["profiles"]["default"]["model"] = serde_json::json!("model-59");
        provider_selection::save(&session, &serde_json::json!({"command_id":"save-model","action":"providers.save",
            "payload":{"preferences":prefs,"expected_revision":1}})).unwrap();
        let c = app.live.as_mut().unwrap().conversation.as_mut().unwrap();
        c["binding"] = serde_json::json!({"generation":1});
        c["development"]["providers"] = provider_selection::snapshot(&session).unwrap();
        let key = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        app.open(Modal::Settings);
        app.input(key(KeyCode::Char('4')));
        let screen = capture(&mut app,100,24,"choose-coordinator");
        assert!(screen.contains("model-00") && screen.contains("model-59") && screen.contains("share project context"));
        assert!(!screen.contains("binary_sha256") && !screen.contains("null"));
        assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Enter));
        let Some(LiveIntent::Dialogue(mut command)) = app.take_intent() else { panic!("Expected switch"); };
        command["command_id"] = serde_json::json!("apply-model");
        provider_selection::command(&session,&command).expect("Enter must submit a complete switch");
        provider_selection::advance_switch(&session).unwrap();
        assert_eq!(provider_selection::current(&session).unwrap()["profile"]["model"], "model-59");
        assert_eq!(provider_selection::switch(&session).unwrap()["status"], "applied");
        let snapshot = session.conversation_snapshot().unwrap();
        app.apply_snapshot(&serde_json::json!({"conversation":snapshot,"tasks":[],"session":{"phase":"running"}}));
        assert!(capture(&mut app,100,24,"coordinator-applied").contains("Active Model: model-59"));
    }

    #[test]
    fn use_saved_profile_shares_selected_context_with_one_explicit_keypress(){
        let mut app=navigation_app();
        let c=app.live.as_mut().unwrap().conversation.as_mut().unwrap();
        c["binding"]=serde_json::json!({"generation":7});
        c["development"]["providers"]["coordinator"]["profile"]=serde_json::json!({"provider":"retired","model":"old-model"});
        let key=|code|Event::Key(KeyEvent::new(code,KeyModifiers::NONE));
        let screen=capture(&mut app,110,26,"apply-saved-model");
        assert!(screen.contains("A use saved model & share project context"));
        assert!(app.take_intent().is_none());
        let mut repeated = KeyEvent::new(KeyCode::Char('a'),KeyModifiers::NONE);
        repeated.kind=KeyEventKind::Repeat;
        app.input(Event::Key(repeated));
        app.input(Event::Key(KeyEvent::new(KeyCode::Char('a'),KeyModifiers::CONTROL)));
        assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Char('a')));
        assert!(matches!(app.take_intent(),Some(LiveIntent::Dialogue(v)) if v["action"]=="providers.switch"&&v["payload"]["profile_id"]=="default"&&v["payload"]["expected_revision"]==1&&v["payload"]["expected_generation"]==7&&v["payload"]["grant_context"]==true&&v["payload"]["mode"]=="after_current_turn"));
    }
    #[test]
    fn activation_cannot_apply_unsaved_edits_or_a_changed_review_target(){
        let mut app=navigation_app();
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["binding"]=serde_json::json!({"generation":1});
        let key=|code|Event::Key(KeyEvent::new(code,KeyModifiers::NONE));
        app.provider_edit.as_mut().unwrap()["preferences"]["profiles"]["default"]["options"]["reasoning"]=serde_json::json!("high");
        app.input(key(KeyCode::Char('a')));
        assert!(app.notice.contains("Save"));assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Char('l')));app.review_profile_activation();
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["development"]["providers"]["revision"]=serde_json::json!(2);
        app.input(key(KeyCode::Right));app.input(key(KeyCode::Enter));
        assert!(app.take_intent().is_none(),"A reviewed profile must not redirect after its saved revision changes");
        assert!(app.notice.contains("changed"));
        app.input(key(KeyCode::Esc));assert_eq!(app.modal,Modal::Settings);
        app.input(key(KeyCode::Char('l')));app.review_profile_activation();
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["binding"]["generation"]=serde_json::json!(2);
        app.input(key(KeyCode::Right));app.input(key(KeyCode::Enter));
        assert!(app.take_intent().is_none(),"A changed binding generation invalidates the review too");
    }
    #[test]
    fn main_header_reflects_saved_model_level_and_labels_a_different_blocked_binding(){
        let mut app=navigation_app();app.modal=Modal::None;
        let c=app.live.as_mut().unwrap().conversation.as_mut().unwrap();
        c["development"]["providers"]["preferences"]["profiles"]["default"]["options"]["reasoning"]=serde_json::json!("high");
        c["development"]["providers"]["discovery"]["models"][0]["thinking_levels"]=serde_json::json!(["off","high"]);
        c["chat"]=serde_json::json!({"status":"blocked","profile":{"provider":"retired-provider","model":"old-model","effort":"medium"}});
        let screen=capture(&mut app,100,28,"saved-versus-active-header");
        let rows=screen.lines().collect::<Vec<_>>();
        assert!(rows[1].contains("Saved Model: model-00")&&rows[1].contains("thinking high"),"The primary model header must reflect the saved selection");
        assert!(screen.contains("Active (blocked): Model: old-model"));
        assert!(screen.contains("legacy medium"));
        assert!(app.take_intent().is_none());
        // A subsequent authoritative save revision updates the primary label.
        let mut c=app.live.as_ref().unwrap().conversation.clone().unwrap();
        c["development"]["providers"]["revision"]=serde_json::json!(2);
        c["development"]["providers"]["preferences"]["profiles"]["default"]["options"]["reasoning"]=serde_json::json!("off");
        app.apply_snapshot(&serde_json::json!({"conversation":c,"session":{"phase":"paused"},"tasks":[],"recent_events":[]}));
        let screen=capture(&mut app,100,28,"saved-header-refresh");
        assert!(screen.lines().nth(1).unwrap().contains("thinking off"));
        assert!(screen.contains("legacy medium"));
        assert!(app.take_intent().is_none());
    }
    #[test]
    fn thinking_selection_uses_runtime_choices_and_shows_draft_and_active_levels() {
        let mut app=navigation_app();
        let live=app.live.as_mut().unwrap().conversation.as_mut().unwrap();
        live["development"]["providers"]["discovery"]["models"][0]["thinking_levels"]=serde_json::json!(["off","high","runtime-defined-level"]);
        live["development"]["providers"]["discovery"]["models"][0]["thinking_default"]=serde_json::json!("off");
        live["chat"]=serde_json::json!({"status":"available","profile":{"provider":"provider-a","model":"model-00","options":{"reasoning":"high"}}});
        let key=|code|Event::Key(KeyEvent::new(code,KeyModifiers::NONE));
        app.input(key(KeyCode::Down));app.input(key(KeyCode::Down));app.input(key(KeyCode::Enter));app.input(key(KeyCode::End));
        let screen=capture(&mut app,80,24,"thinking-picker");
        assert!(screen.contains("runtime-defined-level"),"The chooser must use runtime metadata, not a Rust effort enum");
        app.input(key(KeyCode::Enter));
        assert_eq!(app.provider_edit.as_ref().unwrap()["preferences"]["profiles"]["default"]["options"]["reasoning"],"runtime-defined-level");
        let screen=capture(&mut app,80,24,"thinking-draft");
        assert!(screen.contains("model-00")&&screen.contains("runtime-defined-level"));
        assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Char('s')));
        assert!(matches!(app.take_intent(),Some(LiveIntent::Dialogue(v)) if v["action"]=="providers.save"&&v["payload"]["preferences"]["profiles"]["default"]["options"]["reasoning"]=="runtime-defined-level"));
        app.input(key(KeyCode::Esc));
        let screen=capture(&mut app,80,24,"active-thinking");
        assert!(screen.contains("model-00")&&screen.contains("thinking high"),"The main view must show the active model and thinking level");
    }
    #[test]
    fn settings_arrows_and_reverse_tab_move_fields_and_escape_cancels_only_the_edit() {
        let mut app=navigation_app();
        let key=|code|Event::Key(KeyEvent::new(code,KeyModifiers::NONE));
        app.input(key(KeyCode::Down));
        assert!(app.provider_body().1.contains("› model:"),"Down must move to the next form field, even with one profile");
        app.input(key(KeyCode::BackTab));
        assert!(app.provider_body().1.contains("› provider:"));
        for _ in 0..6 {app.input(key(KeyCode::Tab));}
        app.input(key(KeyCode::Enter));
        assert!(app.provider_typing);
        app.input(key(KeyCode::Esc));
        assert_eq!(app.modal,Modal::Settings,"Escape cancels an edit before closing its form");
        assert!(!app.provider_typing);
        assert_eq!(app.provider_edit.as_ref().unwrap()["preferences"]["profiles"]["default"]["context_bytes"],98304);
        assert!(app.take_intent().is_none());
        app.input(key(KeyCode::Enter));
        app.input(key(KeyCode::Tab));
        assert!(!app.provider_typing,"Tab accepts the field and returns to form navigation");
        assert!(app.provider_body().1.contains("› name:"));
        app.input(key(KeyCode::Tab));
        assert!(app.provider_body().1.contains("› provider:"));
    }
    #[test]
    fn catalog_navigation_reaches_the_last_model_and_applies_only_an_explicit_selection() {
        let mut app=navigation_app();
        let key=|code|Event::Key(KeyEvent::new(code,KeyModifiers::NONE));
        app.input(key(KeyCode::Char('f')));
        app.input(key(KeyCode::End));
        let screen=capture(&mut app,80,24,"model-picker");
        assert!(screen.contains("model-59"),"End must reach and show a model beyond the old preview and initial provider");
        assert!(screen.contains("Esc"),"Back controls remain visible");
        assert_eq!(app.provider_edit.as_ref().unwrap()["preferences"]["profiles"]["default"]["model"],"model-00");
        app.input(key(KeyCode::PageUp));
        app.input(key(KeyCode::PageDown));
        app.input(key(KeyCode::Up));
        app.input(key(KeyCode::Enter));
        assert_eq!(app.provider_edit.as_ref().unwrap()["preferences"]["profiles"]["default"]["model"],"model-58");
        assert!(app.take_intent().is_none(),"Browsing/selecting does not save, switch or authorize");
        app.input(key(KeyCode::Char('f')));
        app.input(Event::Paste("MODEL-42".into()));
        app.input(key(KeyCode::Enter));
        assert_eq!(app.provider_edit.as_ref().unwrap()["preferences"]["profiles"]["default"]["model"],"model-42");
    }
    #[test]
    fn settings_focus_and_controls_stay_visible_and_manual_ids_remain_possible() {
        for (width,height) in [(60,18),(80,24),(120,40)] {
            let mut app=navigation_app();let key=|code|Event::Key(KeyEvent::new(code,KeyModifiers::NONE));
            for _ in 0..6{app.input(key(KeyCode::Down));}
            let screen=capture(&mut app,width,height,"settings");
            assert!(screen.contains("› working target"),"Selected field must stay visible at {width}x{height}");
            assert!(screen.contains("Esc back"),"Controls must stay visible");
            app.input(key(KeyCode::PageDown));
            assert!(capture(&mut app,width,height,"settings-scrolled").contains("Esc back"));
            for _ in 0..6{app.input(key(KeyCode::Up));}
            app.input(key(KeyCode::Char('e')));
            app.input(Event::Key(KeyEvent::new(KeyCode::Char('a'),KeyModifiers::CONTROL)));
            app.input(Event::Paste("provider-not-in-catalog".into()));
            app.input(key(KeyCode::Enter));
            assert_eq!(app.provider_edit.as_ref().unwrap()["preferences"]["profiles"]["default"]["provider"],"provider-not-in-catalog");
            app.input(key(KeyCode::Char('f')));
            app.input(Event::Paste("no matching model".into()));
            let screen=capture(&mut app,width,height,"empty-picker");
            assert!(screen.contains("No catalog matches"));
            app.input(key(KeyCode::Enter));app.input(key(KeyCode::Esc));
            assert_eq!(app.modal,Modal::Settings);
            assert_eq!(app.provider_edit.as_ref().unwrap()["preferences"]["profiles"]["default"]["provider"],"provider-not-in-catalog");
            assert!(app.take_intent().is_none());
        }
    }
    #[test]
    fn provider_picker_includes_empty_catalogs_and_escape_returns_one_level() {
        let mut app=navigation_app();
        let key=|code|Event::Key(KeyEvent::new(code,KeyModifiers::NONE));
        app.input(key(KeyCode::Char('v')));
        app.input(Event::Paste("provider-empty".into()));
        assert_eq!(app.catalog_entries().len(),1,"Providers with no catalog models remain visible");
        app.input(key(KeyCode::Enter));
        assert!(app.catalog_entries().is_empty());
        app.input(key(KeyCode::Esc));
        assert!(app.provider_picker.is_some(),"Escape returns to the provider list");
        app.input(key(KeyCode::Esc));
        assert_eq!(app.modal,Modal::Settings);
        assert!(app.provider_picker.is_none());
        assert!(app.take_intent().is_none());
    }
    #[test]
    fn retired_profiles_offer_an_unsaved_setup_form() {
        let mut app = App::new_live("project".into(), Draft::default());
        app.live.as_mut().unwrap().conversation = Some(serde_json::json!({"development":{"providers":{
            "schema_version":1,"revision":7,"setup_required":true,
            "preferences":{"schema_version":2,"profiles":{"retired":{"provider":"retired"}}},
            "setup_preferences":{"schema_version":3,"profile":"development-profiles-v1",
                "profiles":{"default":{"provider":"new-provider","model":"new-model","binary":"/missing/node",
                    "transport":{"entry":"bundled"},"effort":"provider_default","options":{},"context_bytes":98304}},
                "coordinator":"default","worker_default":"default","roles":{},"fallback":{},"concurrency":2,
                "dependency_network":true,"main_policy":"checked-fast-forward","quality_preference":""},
            "coordinator":{"profile_id":"retired"}}}}));
        app.open(Modal::Settings);
        assert_eq!(app.provider_edit.as_ref().unwrap()["preferences"]["schema_version"], 3);
        assert_eq!(app.provider_state()["preferences"]["schema_version"], 2);
        assert!(app.provider_body().1.contains("Provider setup required"));
        capture(&mut app,80,24,"retired-settings");
        app.input(Event::Key(KeyEvent::new(KeyCode::End,KeyModifiers::NONE)));
        assert!(capture(&mut app,80,24,"retired-settings-scrolled").contains("Provider setup required"),"Setup status stays visible when the form scrolls");
        assert!(app.take_intent().is_none(), "Opening settings does not save or authorize execution");
        app.handle_modal(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
        assert!(matches!(app.take_intent(),Some(LiveIntent::Dialogue(v)) if v["action"]=="providers.save" && v["payload"]["preferences"]["schema_version"]==3 && v["payload"]["expected_revision"]==7));
    }
    #[test]
    fn provider_forms_edit_save_roles_and_switch_without_sending_a_request() {
        let mut app = App::new_live("project".into(), Draft::default());
        let prefs = serde_json::json!({"schema_version":3,"profile":"development-profiles-v1","profiles":{"codex":{"provider":"codex","binary":"/missing/node","options":{},"transport":{"entry":"/unused/runtime.mjs"},"model":"gpt-6.1-sol","effort":"medium","binary_sha256":null,"context_bytes":98304},"claude":{"provider":"claude","binary":"/missing/node","options":{},"transport":{"entry":"/unused/runtime.mjs"},"model":"claude-sonnet-5-5","effort":"medium","binary_sha256":null,"context_bytes":98304}},"coordinator":"codex","worker_default":"codex","roles":{"coordinator":{"default":"codex","allowed":["codex"]},"review":{"default":"codex","allowed":["codex"]},"implementation":{"default":"codex","allowed":["codex"]}},"fallback":{"coordinator":[],"implementation":[],"review":[]},"concurrency":2,"dependency_network":true,"main_policy":"checked-fast-forward","quality_preference":""});
        app.live.as_mut().unwrap().conversation = Some(
            serde_json::json!({"binding":{"generation":1},"development":{"providers":{"schema_version":1,"revision":1,"preferences":prefs,"coordinator":{"profile_id":"codex"},"switch":null},"units":[],"workflows":[],"requests":[]}}),
        );
        app.open(Modal::Settings);
        assert!(app.provider_settings());
        assert!(app.take_intent().is_none());
        app.live.as_mut().unwrap().conversation.as_mut().unwrap()["development"]["providers"]["discovery"]=serde_json::json!({"models":[
            {"provider":"brand-outside-core","model":"custom-model","name":"Searchable model","context_window":32768}]});
        app.handle_modal(KeyEvent::new(KeyCode::Char('f'),KeyModifiers::NONE));
        app.input(Event::Paste("Searchable".into()));
        app.handle_modal(KeyEvent::new(KeyCode::Enter,KeyModifiers::NONE));
        let selected=app.provider_names()[app.provider_index].clone();
        assert_eq!(app.provider_edit.as_ref().unwrap()["preferences"]["profiles"][&selected]["provider"],"brand-outside-core");
        assert!(app.provider_body().1.contains("custom-model"));
        let key = |c| KeyEvent::new(c, KeyModifiers::NONE);
        app.handle_modal(key(KeyCode::Down));
        assert_eq!(app.provider_field, 2); // arrows navigate fields; horizontal arrows choose profiles
        app.handle_modal(key(KeyCode::Right));
        assert_eq!(app.provider_index, 1);
        app.handle_modal(key(KeyCode::Left));
        app.handle_modal(key(KeyCode::Char('2')));
        app.handle_modal(key(KeyCode::Char(' ')));
        app.handle_modal(key(KeyCode::Char('s')));
        assert!(
            matches!(app.take_intent(),Some(LiveIntent::Dialogue(v))if v["action"]=="providers.save")
        );
        // The saved server revision refreshes the form before a subsequent switch.
        app.provider_command_started("providers.save", "save-form");
        app.provider_command_result(
            "save-form",
            &serde_json::json!({"status":"accepted","preferences_revision":2}),
        );
        let mut saved = app.provider_edit.as_ref().unwrap().clone();
        saved["revision"] = serde_json::json!(2);
        saved.as_object_mut().unwrap().remove("await_revision");
        let conversation = app.live.as_ref().unwrap().conversation.clone().unwrap();
        let mut snapshot = serde_json::json!({"tasks":[],"session":{"phase":"running"},"conversation":conversation,"recent_events":[]});
        snapshot["conversation"]["development"]["providers"] = saved;
        app.apply_snapshot(&snapshot);
        assert_eq!(app.provider_edit.as_ref().unwrap()["revision"], 2);
        assert!(app.provider_edit.as_ref().unwrap()["await_revision"].is_null());
        app.handle_modal(key(KeyCode::Char('4')));
        assert!(!app.provider_interrupt);
        app.handle_modal(key(KeyCode::Enter));
        assert!(
            matches!(app.take_intent(),Some(LiveIntent::Dialogue(v))if v["action"]=="providers.switch"&&v["payload"]["expected_revision"]==2&&v["payload"]["mode"]=="after_current_turn"&&v["payload"]["grant_context"]==true)
        );
        app.handle_modal(key(KeyCode::Char('i')));
        app.handle_modal(key(KeyCode::Enter));
        assert!(
            matches!(app.take_intent(),Some(LiveIntent::Dialogue(v))if v["payload"]["mode"]=="interrupt"&&v["payload"]["grant_context"]==true)
        );
        assert!(app.take_intent().is_none());
        assert!(app.provider_body().1.contains("Interrupt the current turn"));
    }
}
