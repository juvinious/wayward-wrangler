#[derive(Clone, Copy, PartialEq, Eq)]
enum DeliveryStep {
    Action,
    Destination,
    Title,
    Body,
    Confirm,
    PullRequest,
}

const DELIVERY_ACTIONS: [(&str, &str); 4] = [
    ("merge", "Merge into…"),
    ("rebase", "Rebase onto…"),
    ("delete", "Delete working branch…"),
    ("pr", "Pull request…"),
];

struct DeliveryDraft {
    step: DeliveryStep,
    action: usize,
    destination: usize,
    branches: Vec<(String, String)>,
    work_id: String,
    branch: String,
    checked: String,
    source: String,
    title: String,
    body: String,
    pr: PrForm,
}

impl App {
    fn finished_delivery(&self) -> Option<&Value> {
        let workflows = self.development_view()["workflows"].as_array()?;
        self.selected_development_workflow()
            .or_else(|| {
                workflows
                    .iter()
                    .rev()
                    .find(|w| matches!(w["delivery"]["kind"].as_str(),Some("checked-local" | "review-pr")))
            })
            .filter(|w| w["status"] == "delivered" && matches!(w["delivery"]["kind"].as_str(),Some("checked-local" | "review-pr")))
    }

    fn delivery_unavailable(&self) -> Option<&'static str> {
        let dev = self.development_view();
        if dev["workflows"].as_array().is_some_and(|ws| {
            ws.iter()
                .any(|w| !matches!(w["status"].as_str(), Some("delivered" | "cancelled")))
        }) || self.chat().is_some_and(|c| c["status"] == "running")
            || dev["units"]
                .as_array()
                .is_some_and(|us| us.iter().any(|u| u["status"] == "running"))
        {
            return Some("Wait for the coordinator and assignments to finish");
        }
        let Some(work) = self.finished_delivery() else {
            return Some("Choose a completed local delivery");
        };
        if work["delivery"]["kind"] == "review-pr" || self.pr_record(&work["work_id"]).is_object() || self.development_view()["project_setup"]["observed"]["remotes"].as_str().is_some_and(|s|!s.is_empty()) {
            return None;
        }
        self.local_branch_unavailable(work)
    }

    fn local_branch_unavailable(&self, work: &Value) -> Option<&'static str> {
        let dev = self.development_view();
        let branch = work["delivery"]["target"].as_str()?;
        let previous = self.delivery_disposition(work);
        if previous["operation"] == "delete" {
            return Some("The working branch for this delivery was deleted");
        }
        let observed = &dev["project_setup"]["observed"]["branches"];
        if observed[branch].as_str()
            != previous["source_head"]
                .as_str()
                .or(work["delivery"]["commit"].as_str())
        {
            return Some("The working branch moved since this delivery. Open its latest delivery.");
        }
        if !observed
            .as_object()
            .is_some_and(|bs| bs.keys().any(|b| b != branch && !b.starts_with("waywr/")))
        {
            return Some("Create another local branch to use as a destination");
        }
        None
    }

    fn delivery_disposition(&self, work: &Value) -> &Value {
        self.development_view()["local_deliveries"]
            .as_array()
            .and_then(|rows| rows.iter().find(|r| r["work_id"] == work["work_id"]))
            .unwrap_or(&Value::Null)
    }

    fn open_deliverable(&mut self) {
        let Some(work) = self.finished_delivery() else {
            return;
        };
        let observed = &self.development_view()["project_setup"]["observed"];
        let direct = work["delivery"]["kind"] == "review-pr";
        let branch = work["delivery"]["target"].as_str().unwrap_or("");
        let Some(tips) = observed["branches"].as_object() else {
            return;
        };
        let branches: Vec<_> = tips
            .iter()
            .filter(|(b, _)| b.as_str() != branch && !b.starts_with("waywr/"))
            .filter_map(|(b, tip)| Some((b.clone(), tip.as_str()?.to_owned())))
            .collect();

        let configured = self.development_view()["project_setup"]["settings"]["merge_target"].as_str();
        let destination = [
            configured,
            observed["default_branch"].as_str(),
            Some("main"),
            Some("master"),
            observed["branch"].as_str(),
        ]
        .into_iter()
        .flatten()
        .find_map(|name| branches.iter().position(|(b, _)| b == name))
        .unwrap_or(0);
        let title = self
            .live
            .as_ref()
            .and_then(|live| live.tasks.iter().find(|t| t["task_id"] == work["work_id"]))
            .and_then(|t| t["title"].as_str())
            .unwrap_or("Integrate local delivery");
        let missing_target = configured.filter(|name| *name != branch && observed["branches"][*name].is_null()).map(str::to_owned);
        let pr = self.pr_form(work,title);
        let prefer_pr = branches.is_empty() || self.pr_record(&work["work_id"]).is_object() ||
            self.development_view()["project_setup"]["settings"]["pr_default"]=="draft";
        self.delivery_draft = Some(DeliveryDraft {
            step: if direct { DeliveryStep::PullRequest } else { DeliveryStep::Action },
            action: if prefer_pr {3} else {0},
            pr,
            destination,
            branches,
            work_id: work["work_id"].as_str().unwrap_or("").to_owned(),
            branch: branch.to_owned(),
            checked: work["delivery"]["commit"].as_str().unwrap_or("").to_owned(),
            source: observed["branches"][branch]
                .as_str()
                .unwrap_or("")
                .to_owned(),
            title: title
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(120)
                .collect(),
            body: work["summary"]["text"]
                .as_str()
                .unwrap_or("")
                .chars()
                .take(1600)
                .collect(),
        });
        self.open(Modal::Deliverable);
        if !direct && let Some(name) = missing_target {
            self.notice = format!("Target branch {name} is missing locally. Choose a destination or edit F3 → Project.");
        }
    }

    fn deliverable_body(&self) -> (String, String) {
        let Some(d) = &self.delivery_draft else {
            return ("Local delivery".into(), String::new());
        };
        if d.step == DeliveryStep::PullRequest { return self.pr_body(d); }
        let (dest, tip) = d.branches.get(d.destination).map(|(d,t)|(d.as_str(),t.as_str())).unwrap_or(("",""));
        let short = |s: &str| s.chars().take(12).collect::<String>();
        let title = match d.step {
            DeliveryStep::PullRequest => unreachable!(),
            DeliveryStep::Action => "Local delivery",
            DeliveryStep::Destination => "Choose local destination",
            DeliveryStep::Title => "Merge commit title",
            DeliveryStep::Body => "Merge commit body",
            DeliveryStep::Confirm => "Confirm branch action",
        };
        let body = match d.step {
            DeliveryStep::PullRequest => unreachable!(),
            DeliveryStep::Action => format!(
                "{} · {}\n{}\n\n{}\n\n{}",
                d.branch,
                short(&d.source),
                d.title,
                DELIVERY_ACTIONS
                    .iter()
                    .enumerate()
                    .map(|(i, (_, label))| format!(
                        "{} {label}",
                        if i == d.action { "›" } else { " " }
                    ))
                    .collect::<Vec<_>>()
                    .join("\n"),
                d.body
            ),
            DeliveryStep::Destination => format!(
                "{} {}\n\n› {}   ({}/{})\n{}",
                d.branch,
                DELIVERY_ACTIONS[d.action].1,
                dest,
                d.destination + 1,
                d.branches.len(),
                short(tip)
            ),
            DeliveryStep::Title | DeliveryStep::Body => String::new(),
            DeliveryStep::Confirm => match d.action {
                0 => format!(
                    "Merge {} ({}) into {} ({}).\n\n{}\n\n{}",
                    d.branch,
                    short(&d.source),
                    dest,
                    short(tip),
                    d.title,
                    d.body
                ),
                1 => format!(
                    "Rebase {} ({}) onto {} ({}).\n\nOnly {} will move. The original checks apply to {}.",
                    d.branch,
                    short(&d.source),
                    dest,
                    short(tip),
                    d.branch,
                    short(&d.checked)
                ),
                _ => format!(
                    "Delete local branch {} at {}?\n\nWaywr verifies that {} contains the delivery. The delivery record keeps the checked commit {}.",
                    d.branch,
                    short(&d.source),
                    dest,
                    short(&d.checked)
                ),
            },
        };
        (title.into(), body)
    }

    fn delivery_controls(&self) -> &'static str {
        match self.delivery_draft.as_ref().map(|d| d.step) {
            Some(DeliveryStep::Title | DeliveryStep::Body) => "Enter continue · Shift-Tab/Esc back",
            Some(DeliveryStep::PullRequest) => self.pr_controls(),
            Some(DeliveryStep::Confirm) => "Enter confirm · Esc back",
            _ => "↑/↓ or Tab/Shift-Tab choose · Enter continue · Esc back",
        }
    }

    fn deliverable_input(&mut self, event: Event) {
        self.mark();
        if self.delivery_draft.as_ref().is_some_and(|d|d.step==DeliveryStep::PullRequest){self.pr_input(event);return;}
        let local_reason=self.finished_delivery().and_then(|w|self.local_branch_unavailable(w));
        let Some(d) = self.delivery_draft.as_mut() else {
            return;
        };
        let editing = matches!(d.step, DeliveryStep::Title | DeliveryStep::Body);
        let Event::Key(k) = &event else {
            if editing && matches!(event, Event::Paste(_)) {
                self.scope_editor.input(event);
            }
            return;
        };
        if k.kind == KeyEventKind::Release {
            return;
        }
        match k.code {
            KeyCode::Esc | KeyCode::BackTab
                if k.code == KeyCode::Esc || editing || d.step == DeliveryStep::Confirm =>
            {
                d.step = match d.step {
                    DeliveryStep::Action => {
                        self.modal = Modal::None;
                        self.delivery_draft = None;
                        return;
                    }
                    DeliveryStep::Destination | DeliveryStep::PullRequest => DeliveryStep::Action,
                    DeliveryStep::Title => DeliveryStep::Destination,
                    DeliveryStep::Body => DeliveryStep::Title,
                    DeliveryStep::Confirm if d.action == 0 => DeliveryStep::Body,
                    DeliveryStep::Confirm => DeliveryStep::Destination,
                };
            }
            KeyCode::Enter | KeyCode::Tab if k.code == KeyCode::Enter || editing => {
                if k.kind != KeyEventKind::Press {
                    return;
                }
                d.step = match d.step {
                    DeliveryStep::PullRequest => unreachable!(),
                    DeliveryStep::Action if d.action==3 => DeliveryStep::PullRequest,
                    DeliveryStep::Action if local_reason.is_some() => {self.notice=local_reason.unwrap().into();return;}
                    DeliveryStep::Action => DeliveryStep::Destination,
                    DeliveryStep::Destination if d.action == 0 => DeliveryStep::Title,
                    DeliveryStep::Destination => DeliveryStep::Confirm,
                    DeliveryStep::Title => {
                        let title = self.scope_editor.text();
                        if title.trim().is_empty()
                            || title.len() > 512
                            || title.chars().any(char::is_control)
                        {
                            self.notice =
                                "Enter a single-line merge title (up to 512 bytes)".into();
                            return;
                        }
                        d.title = title;
                        DeliveryStep::Body
                    }
                    DeliveryStep::Body => {
                        d.body = self.scope_editor.text();
                        DeliveryStep::Confirm
                    }
                    DeliveryStep::Confirm => {
                        let (dest, head) = &d.branches[d.destination];
                        let payload = serde_json::json!({"work_id":d.work_id,"delivered_commit":d.checked,"source_head":d.source,"operation":DELIVERY_ACTIONS[d.action].0,"destination":dest,"destination_head":head,"title":d.title,"body":d.body});
                        if let Some(reason) = local_reason.or_else(||self.delivery_unavailable()) {
                            self.notice = reason.into();
                        } else {
                            self.intent(LiveIntent::Dialogue(
                                serde_json::json!({"action":"delivery.manage","payload":payload}),
                            ));
                            self.notice = "Applying local branch action…".into();
                        }
                        self.modal = Modal::None;
                        self.delivery_draft = None;
                        return;
                    }
                };
            }
            KeyCode::PageUp | KeyCode::PageDown if !editing => {
                self.modal_scroll = if k.code == KeyCode::PageUp {
                    self.modal_scroll.saturating_sub(6)
                } else {
                    self.modal_scroll
                        .saturating_add(6)
                        .min(self.modal_scroll_limit)
                };
                return;
            }
            _ if editing => {
                self.scope_editor.input(event);
                return;
            }
            KeyCode::Up
            | KeyCode::Left
            | KeyCode::BackTab
            | KeyCode::Down
            | KeyCode::Right
            | KeyCode::Tab => {
                let (index, count) = match d.step {
                    DeliveryStep::Action => (&mut d.action, DELIVERY_ACTIONS.len()),
                    DeliveryStep::Destination => (&mut d.destination, d.branches.len()),
                    _ => return,
                };
                let backward = matches!(k.code, KeyCode::Up | KeyCode::Left | KeyCode::BackTab);
                *index = (*index + if backward { count - 1 } else { 1 }) % count;
                return;
            }
            _ => return,
        }
        self.modal_scroll = 0;
        if matches!(d.step, DeliveryStep::Title | DeliveryStep::Body) {
            self.scope_editor = Composer::default();
            self.scope_editor
                .input(Event::Paste(if d.step == DeliveryStep::Title {
                    d.title.clone()
                } else {
                    d.body.clone()
                }));
        }
    }
}
