struct PrForm {
    fields: Value,
    editing: Option<&'static str>,
    edited: bool,
    pending_preview: Option<String>,
    handoff_confirmation: Option<Value>,
    diff: Option<Value>,
}

impl PrForm {
    fn phase<'a>(&self, record: &'a Value) -> &'a str {
        if self.edited
            || self
                .pending_preview
                .as_deref()
                .is_some_and(|v| Some(v) != record["preview_token"].as_str())
        {
            ""
        } else {
            record["phase"].as_str().unwrap_or("")
        }
    }
}
fn published_open_pr(r: &Value) -> bool {
    matches!(r["phase"].as_str(), Some("passed" | "failed" | "waiting"))
        && r["head"].is_string() && r["observed_head"] == r["head"]
}

fn local_fast_forward_available(r: &Value) -> bool {
    published_open_pr(r) && r["local_branch"]["ahead"] == 0
        && r["local_branch"]["behind"].as_u64().is_some_and(|behind| behind > 0)
}

impl App {
    fn pr_record(&self, id: &Value) -> &Value {
        self.development_view()["pull_requests"]
            .as_array()
            .and_then(|rows| rows.iter().find(|r| &r["work_id"] == id))
            .unwrap_or(&Value::Null)
    }

    fn pr_form(&self, work: &Value, title: &str) -> PrForm {
        let setup = &self.development_view()["project_setup"];
        let cfg = &setup["settings"];
        let existing = self.pr_record(&work["work_id"]);
        let prior = self.development_view()["pull_requests"]
            .as_array()
            .and_then(|rs| {
                rs.iter().find(|r| {
                    r["number"].is_u64()
                        && r["phase"] == "failed"
                        && r["checked"].is_string()
                        && r["checked"].as_str()
                            == waywr_backend::pull_request::delivery_baseline(work)
                })
            });
        let remotes: Vec<_> = setup["observed"]["remotes"]
            .as_str()
            .unwrap_or("")
            .lines()
            .collect();
        let remote = cfg["remote"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| remotes.contains(&"origin").then_some("origin"))
            .or_else(|| remotes.first().copied())
            .unwrap_or("");
        let upstream = cfg["pr_base_remote"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if remotes.contains(&"upstream") {
                    "upstream"
                } else {
                    remote
                }
            });
        let slug = title
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-")
            .to_ascii_lowercase();
        let topic = format!(
            "feat/{}",
            if slug.is_empty() {
                "delivery"
            } else {
                &slug[..slug.len().min(70)]
            }
        );
        let base = cfg["merge_target"].as_str().unwrap_or_else(|| {
            waywr_backend::project_workflow::suggested_merge_target(
                &setup["observed"],
                work["delivery"]["target"].as_str().unwrap_or(""),
            )
        });
        let mut fields = serde_json::json!({"topic":topic,"remote":remote,"base_remote":upstream,
            "base":base,"title":title.lines().next().unwrap_or("Delivery"),
            "body":work["summary"]["text"].as_str().unwrap_or("").chars().take(1600).collect::<String>(),"include_earlier":false,"match_baseline_pr":true});
        if let Some(record) = prior {
            for k in ["topic", "remote", "base_remote", "base"] {
                fields[k] = record[k].clone();
            }
        }
        for k in [
            "topic",
            "remote",
            "base_remote",
            "base",
            "title",
            "body",
            "include_earlier",
            "match_baseline_pr",
        ] {
            if let Some(value) = existing.get(k) {
                fields[k] = value.clone();
            }
        }
        if work["delivery"]["kind"] == "review-pr" {
            let dest = &work["delivery"]["destination"];
            for k in ["number","repository","head_repository","base","remote","base_remote"] {
                fields[k] = dest[k].clone();
            }
        }
        PrForm {
            fields,
            editing: None,
            edited: false,
            pending_preview: None,
            handoff_confirmation: None,
            diff: None,
        }
    }

    fn pr_body(&self, d: &DeliveryDraft) -> (String, String) {
        let r = self.pr_record(&serde_json::json!(d.work_id));
        if let Some(action) = &d.pr.handoff_confirmation {
            let topic = r["topic"].as_str().unwrap_or("");
            let number = r["number"].as_u64().unwrap_or(0);
            let head = action["observed_head"].as_str().unwrap_or("");
            return if action["operation"] == "sync" {
                ("Fast-forward local branch".into(), format!("Update local {topic} to PR #{number} at {head}?"))
            } else {
                ("Mark PR ready for review".into(), format!("Mark PR #{number} ready for review on GitHub?\nReviewed head {head}"))
            };
        }
        let f = if !d.pr.phase(r).is_empty() {
            r
        } else {
            &d.pr.fields
        };
        if let Some(page) = &d.pr.diff {
            return (
                "PR diff".into(),
                page["text"].as_str().unwrap_or("Loading diff…").into(),
            );
        }
        if let Some(field) = d.pr.editing {
            return (format!("Edit PR {field}"), String::new());
        }
        let direct = d.pr.fields["number"].is_u64();
        let mut text = String::new();
        if direct {
            text.push_str(&format!("Update {} #{}\n",d.pr.fields["repository"].as_str().unwrap_or(""),d.pr.fields["number"]));
        }
        if !direct || r["topic"].is_string() {
            text.push_str(&format!("PR branch  {}\n",f["topic"].as_str().unwrap_or("")));
        }
        let remote = f["remote"].as_str().unwrap_or("");
        let push = f["head_repository"].as_str().map(|repo| format!("{remote} ({repo})")).unwrap_or_else(||remote.to_owned());
        text.push_str(&format!("Push remote  {push}\nBase branch  {} in {}\n\n{}\n{}",f["base"].as_str().unwrap_or(""),
            f["repository"].as_str().or(f["base_remote"].as_str()).unwrap_or(""),
            f["title"].as_str().unwrap_or(""), f["body"].as_str().unwrap_or("")));
        let phase = d.pr.phase(r);
        if phase.is_empty() {
            text.push_str(if direct {"\n\nPreview the checked repair against the current PR head."} else {"\n\nPreview the upstream changes before creating the branch."});
            if f["include_earlier"] == true {
                text.push_str("\nIncludes earlier unpublished work.");
            }
        } else if matches!(phase, "preview" | "prepared" | "publishing") {
            text.push_str(&format!(
                "\n\nChecked delivery {} · PR head {}\n{}\n\n{}",
                d.checked,
                r["head"].as_str().unwrap_or(""),
                if phase == "prepared" && direct { "Awaiting explicit PR update" } else if phase == "prepared" {
                    "Topic branch prepared locally"
                } else if phase == "publishing" {
                    "Publication pending · Enter to reconcile and continue"
                } else {
                    "Review these changes before publishing"
                },
                r["changes"].as_str().unwrap_or("")
            ));
            if r["previous_work"].is_string() || r["baseline_pr"] == true {
                text.push_str(&format!(
                    "\nUpdates PR #{} on its existing branch.",
                    r["number"]
                ));
            }
            if r["needs_pr_lookup"] == true {
                text.push_str("\nGitHub PR lookup was unavailable. Press P to preview again before publishing.");
            }
            if phase != "publishing" && !direct {
                text.push_str("\n\nN edit topic · T edit title · B edit body");
            }
            if let Some(earlier) = r["earlier"].as_str().filter(|v| !v.is_empty()) {
                text.push_str(if f["include_earlier"] == true {
                    "\n\nEarlier commits included\n"
                } else {
                    "\n\nEarlier commits excluded (I to include and preview again)\n"
                });
                text.push_str(earlier);
            }
        } else {
            text.push_str(&format!(
                "\n\nPR #{} · {}\n{}\nHead: {}",
                r["number"],
                match phase {
                    "waiting" => "Awaiting CI results",
                    "passed" => "CI passed",
                    "failed" => "CI failed",
                    "head-changed" => "PR head changed",
                    other => other,
                },
                r["url"].as_str().unwrap_or(""),
                r["observed_head"]
                    .as_str()
                    .or(r["head"].as_str())
                    .unwrap_or("")
            ));
            if !matches!(phase, "merged" | "closed") {
                match r["draft"].as_bool() {
                    Some(true) => text.push_str("\nDraft · mark ready before merging"),
                    Some(false) => text.push_str("\nReady for review"),
                    None => text.push_str("\nDraft status unknown · R refresh"),
                }
            }
            let local = &r["local_branch"];
            match (local["ahead"].as_u64(), local["behind"].as_u64()) {
                (Some(0), Some(0)) => text.push_str("\nLocal topic matches the PR head"),
                (Some(a), Some(b)) => text.push_str(&format!("\nLocal topic: {a} ahead, {b} behind the PR head")),
                _ if local["exists"] == false => text.push_str("\nNo local branch with this topic name"),
                _ => text.push_str("\nLocal topic comparison unavailable"),
            }
            if local_fast_forward_available(r) {
                text.push_str("\nF  Fast-forward local branch…");
            }
            if published_open_pr(r) && r["draft"] == true {
                text.push_str("\nM  Mark PR ready for review…");
            }
            for c in r["checks"].as_array().into_iter().flatten() {
                text.push_str(&format!(
                    "\n{} · {}",
                    c["state"].as_str().unwrap_or("pending"),
                    c["name"].as_str().unwrap_or("Check")
                ));
            }
            if let Some(e) = r["refresh_error"].as_str() {
                text.push_str(&format!("\nLast refresh failed: {e}"));
            }
            if phase == "failed" {
                text.push_str("\n\nEnter to ask the coordinator to fix failed CI.");
            }
        }
        if let Some(job) = self.development_view()["pr_jobs"]
            .as_array()
            .and_then(|rows| rows.iter().find(|j| j["work_id"] == d.work_id))
        {
            if let Some(reason) = job["error"].as_str() {
                text = format!("{reason}\n\n{text}");
            } else if job["status"] == "queued" {
                text = format!("Working on the PR action…\n\n{text}");
            }
        }
        ("Pull request".into(), text)
    }
    fn pr_controls(&self) -> &'static str {
        let Some(d) = &self.delivery_draft else {
            return "Esc back";
        };
        if d.pr.handoff_confirmation.is_some() {
            return "Enter confirm · Esc cancel";
        }
        if d.pr.diff.is_some() {
            return "PgUp/PgDn scroll · ←/→ previous/next section · Esc PR";
        }
        if d.pr.editing.is_some() {
            return "Enter save · Esc cancel";
        }
        let record = self.pr_record(&serde_json::json!(d.work_id));
        match d.pr.phase(record) {
            "failed" => "Enter draft CI repair · R refresh · PgUp/PgDn read · Esc back",
            "preview" | "prepared"
                if record["previous_work"].is_string() || record["baseline_pr"] == true =>
            {
                "Enter update existing PR · D diff · P preview · Esc back"
            }
            "preview" => "Enter publish draft · L local only · D diff · P preview · Esc back",
            "prepared" => "Enter publish draft · D diff · P preview · Esc back",
            "publishing" => "Enter resume publication · Esc back",
            "" if d.pr.fields["number"].is_u64() => "Enter preview · T title · B body · Esc back",
            "" => "Enter preview · N topic · T title · B body · I earlier commits · Esc back",
            _ => "R refresh checks · PgUp/PgDn read · Esc back",
        }
    }

    pub fn receive_pr_diff(&mut self, page: &Value) {
        if let Some(d) = self.delivery_draft.as_mut()
            && d.step == DeliveryStep::PullRequest
            && let Some(request) = &d.pr.diff
            && request["preview_id"] == page["preview_id"]
            && request["offset"] == page["offset"]
            && page["work_id"] == d.work_id
        {
            d.pr.diff = Some(page.clone());
            self.modal_scroll = 0;
            self.mark();
        }
    }

    fn pr_input(&mut self, event: Event) {
        let Some(d) = &self.delivery_draft else {
            return;
        };
        let r = self.pr_record(&serde_json::json!(d.work_id)).clone();
        let d = self.delivery_draft.as_mut().unwrap();
        if let Some(field) = d.pr.editing {
            match &event {
                Event::Key(k) if k.kind == KeyEventKind::Release => return,
                Event::Key(k) if k.code == KeyCode::Esc => d.pr.editing = None,
                Event::Key(k) if k.code == KeyCode::Enter => {
                    if field == "topic" {
                        d.pr.fields["match_baseline_pr"] = serde_json::json!(false);
                    }
                    d.pr.fields[field] = serde_json::json!(self.scope_editor.text());
                    d.pr.edited = true;
                    d.pr.editing = None;
                }
                _ => {
                    self.scope_editor.input(event);
                }
            }
            return;
        }
        let Event::Key(k) = event else { return };
        if k.kind != KeyEventKind::Press {
            return;
        }
        if let Some(action) = &d.pr.handoff_confirmation {
            match k.code {
                KeyCode::Esc => d.pr.handoff_confirmation = None,
                KeyCode::Enter => {
                    let payload = action.clone();
                    d.pr.handoff_confirmation = None;
                    self.intent(LiveIntent::Dialogue(serde_json::json!({"action":"delivery.pr","payload":payload})));
                }
                _ => {}
            }
            return;
        }
        let phase = d.pr.phase(&r);
        let editable = matches!(phase, "" | "preview" | "prepared");
        if d.pr.diff.is_some()
            || (k.code == KeyCode::Char('d') && !phase.is_empty() && r["preview_id"].is_string())
        {
            let offset = match (&d.pr.diff, k.code) {
                (None, _) => 0,
                (Some(_), KeyCode::Esc) => {
                    d.pr.diff = None;
                    self.modal_scroll = 0;
                    return;
                }
                (Some(page), KeyCode::Right) if page["more"] == true => {
                    page["next"].as_u64().unwrap_or(0)
                }
                (Some(page), KeyCode::Left) => page["offset"]
                    .as_u64()
                    .unwrap_or(0)
                    .saturating_sub(12 * 1024),
                (Some(_), KeyCode::PageDown) => {
                    self.modal_scroll = self
                        .modal_scroll
                        .saturating_add(6)
                        .min(self.modal_scroll_limit);
                    return;
                }
                (Some(_), KeyCode::PageUp) => {
                    self.modal_scroll = self.modal_scroll.saturating_sub(6);
                    return;
                }
                _ => return,
            };
            let payload = serde_json::json!({"operation":"diff","preview_id":r["preview_id"],"work_id":d.work_id,"offset":offset});
            d.pr.diff = Some(payload.clone());
            self.intent(LiveIntent::Dialogue(
                serde_json::json!({"action":"delivery.pr","payload":payload}),
            ));
            return;
        }
        let op = match k.code {
            KeyCode::Esc => {
                if d.pr.fields["number"].is_u64() {
                    self.delivery_draft = None;
                    self.modal = Modal::None;
                    return;
                }
                d.step = DeliveryStep::Action;
                return;
            }
            KeyCode::PageDown => {
                self.modal_scroll = self
                    .modal_scroll
                    .saturating_add(6)
                    .min(self.modal_scroll_limit);
                return;
            }
            KeyCode::PageUp => {
                self.modal_scroll = self.modal_scroll.saturating_sub(6);
                return;
            }
            KeyCode::Char('n' | 't' | 'b') if editable && (k.code != KeyCode::Char('n') || !d.pr.fields["number"].is_u64()) => {
                let field = match k.code {
                    KeyCode::Char('n') => "topic",
                    KeyCode::Char('t') => "title",
                    _ => "body",
                };
                if !phase.is_empty() && r["topic"].is_string() {
                    d.pr.fields["topic"] = r["topic"].clone();
                }
                self.scope_editor = Composer::default();
                self.scope_editor
                    .insert_paste(d.pr.fields[field].as_str().unwrap_or(""));
                d.pr.editing = Some(field);
                return;
            }
            KeyCode::Char('i') if editable && !d.pr.fields["number"].is_u64() => {
                d.pr.fields["include_earlier"] =
                    serde_json::json!(d.pr.fields["include_earlier"] != true);
                d.pr.edited = true;
                return;
            }
            KeyCode::Char('f' | 'm') if !phase.is_empty() && published_open_pr(&r) => {
                let sync = k.code == KeyCode::Char('f');
                if (sync && local_fast_forward_available(&r)) || (!sync && r["draft"] == true) {
                    d.pr.handoff_confirmation = Some(serde_json::json!({
                        "operation": if sync {"sync"} else {"ready"},
                        "work_id": d.work_id, "checked": d.checked, "preview_id": r["preview_id"],
                        "local_head": r["local_branch"]["head"], "observed_head": r["observed_head"]
                    }));
                    self.modal_scroll = 0;
                }
                return;
            }
            KeyCode::Enter if phase == "failed" => {
                let failures = r["checks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|c| c["state"] == "failed")
                    .map(|c| {
                        let steps = c["failed_steps"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!(
                            "- {} {} {}",
                            c["name"].as_str().unwrap_or("Check"),
                            steps,
                            c["url"].as_str().unwrap_or("")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                let draft = format!(
                    "Fix CI for {repo} PR #{n} on {topic}, tested at {head}.\n{failures}\nReproduce the failures, repair the cause, and run the relevant checks. Prepare the checked repair for the same PR.",
                    repo = r["repository"].as_str().unwrap_or(""),
                    n = r["number"],
                    topic = r["topic"].as_str().unwrap_or(""),
                    head = r["head"].as_str().unwrap_or("")
                );
                self.set_target(Target::NewTask);
                if let EditResult::Refused(reason) = self.composer.insert_paste(&draft) {
                    self.notice = reason.into();
                    return;
                }
                self.freeze_unbound_draft();
                self.delivery_draft = None;
                self.modal = Modal::None;
                self.notice = "Review and send the CI repair request".into();
                return;
            }
            KeyCode::Enter if phase.is_empty() => "preview",
            KeyCode::Char('p') if editable => "preview",
            KeyCode::Enter if matches!(phase, "preview" | "prepared" | "publishing") => "publish",
            KeyCode::Char('l') if phase == "preview" && !d.pr.fields["number"].is_u64() => "prepare",
            KeyCode::Enter | KeyCode::Char('r') if r["number"].is_u64() => "refresh",
            _ => return,
        };
        let mut payload = d.pr.fields.clone();
        payload["operation"] = serde_json::json!(op);
        payload["work_id"] = serde_json::json!(d.work_id);
        payload["checked"] = serde_json::json!(d.checked);
        payload["preview_id"] = r["preview_id"].clone();
        if op == "preview" {
            let pending =
                d.pr.pending_preview
                    .as_ref()
                    .filter(|t| !d.pr.edited && r["preview_token"].as_str() != Some(t.as_str()));
            let Ok(token) = pending
                .cloned()
                .map(Ok)
                .unwrap_or_else(waywr_backend::execution::random_token)
            else {
                self.notice = "Could not start PR preview".into();
                return;
            };
            payload["preview_token"] = serde_json::json!(token);
            d.pr.pending_preview = Some(token);
            d.pr.edited = false;
        }
        self.intent(LiveIntent::Dialogue(
            serde_json::json!({"action":"delivery.pr","payload":payload}),
        ));
    }
}
