//! A tester selects checks. Only a settled local check operation supplies observations.
use super::*;

pub(super) const COORDINATION: &str = "Delegate QA when independent execution will help verify a named behavior. Give the qa assignment concrete acceptance criteria in instructions, no write paths, and zero review_targets for the current integration head or one implementation task name for its submitted commit. The tester runs available checks and identifies remaining prerequisites. A review may name QA in start_after to inspect a failed or blocked verdict on the same submitted commit. Keep failed checks open for repair and rerun. Read qa_result for the tested commit, criteria and observations; retrieve QA check-output evidence before asking the user for results. Arrange missing repeatable coverage through an in-scope implementation task or approved recipe, then delegate QA on the candidate. Ask the user only for outstanding human observations, unavailable access, a scope decision or final acceptance. Summarize the evidence with the candidate for approval. Delegate repairs to implementation, then verify the repaired revision with a fresh QA assignment. Required combined delivery checks still apply.";
pub(super) const INSTRUCTION: &str = "Select project checks for the assignment's acceptance criteria on checked_commit. Use the supplied candidate paths and approved recipes. Return checked_commit, checks (one criterion and argv per command), and needs. Choose a tracked shell or Python check script, a worktree executable, supported cargo command or approved recipe. Select relevant privacy and security checks for shipped artifacts, personal data, permissions and sensitive logging. Report missing coverage in needs and omit sensitive values. Pass the script directly, for example [\"sh\",\"scripts/check.sh\"]. The runner sets PYTHONDONTWRITEBYTECODE=1. An env wrapper requires its own exact approved recipe. Keep each criterion within 512 UTF-8 bytes. Return every relevant runnable check. In needs, name only the outstanding criteria and what would enable their verification. Leave needs empty when the selected checks cover the criteria; Waywr schedules execution after submission. Leave checks empty only when none can run. For a walkthrough, select a browser check when available; an HTTP smoke check covers only the behaviors it exercises. Waywr runs the commands and records the results.";

pub(super) fn schema() -> Value {
    obj(
        json!({"schema_version":{"type":"integer","enum":[1]}, "checked_commit":string(),
        "checks":{"type":"array","maxItems":16,"items":obj(json!({
            "criterion":{"type":"string","minLength":1,"maxLength":512,"description":"One observable criterion, up to 512 UTF-8 bytes."},
            "argv":{"type":"array","minItems":1,"maxItems":100,"items":{"type":"string","maxLength":8192,"description":"Up to 8192 UTF-8 bytes."}}}))},
        "needs":{"type":"string","maxLength":2000,"description":"Missing coverage or prerequisites, up to 2000 UTF-8 bytes."}}),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    schema_version: u32,
    checked_commit: String,
    checks: Vec<Check>,
    needs: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    criterion: String,
    argv: Vec<String>,
}

pub(super) fn validate_plan(result: &Value, packet: &Value) -> Result<(), String> {
    let plan: Plan = serde_json::from_value(result.clone()).map_err(|e| e.to_string())?;
    if plan.schema_version != 1 { return Err("QA schema_version must be 1".into()); }
    if packet["checked_commit"] != plan.checked_commit { return Err("Use the assigned checked_commit".into()); }
    if plan.checks.is_empty() && plan.needs.trim().is_empty() {
        return Err("Provide a check or describe its missing prerequisite in needs".into());
    }
    if plan.needs.len() > 2000 { return Err("needs exceeds 2000 UTF-8 bytes".into()); }
    if plan.checks.len() > 16 { return Err("checks exceeds 16 entries".into()); }
    for (index, check) in plan.checks.iter().enumerate() {
        if check.criterion.trim().is_empty() || check.criterion.len() > 512 {
            return Err(format!("checks[{index}].criterion must contain text within 512 UTF-8 bytes (received {})",check.criterion.len()));
        }
        if check.argv.len() > 100 || check.argv.first().is_none_or(|p| p.trim().is_empty()) {
            return Err(format!("checks[{index}].argv needs a program and at most 100 entries"));
        }
        for (arg, value) in check.argv.iter().enumerate() {
            if value.len() > 8192 || value.contains('\0') {
                return Err(format!("checks[{index}].argv[{arg}] must fit 8192 UTF-8 bytes and contain no NUL"));
            }
        }
        if check.argv[0] == "env" && !crate::project_knowledge::recipe_allowed(&packet["policy"], &check.argv) {
            return Err(format!("checks[{index}].argv uses an unapproved env wrapper. Select the tracked script directly or use an exact approved recipe"));
        }
    }
    Ok(())
}

/// A negative QA verdict is input to a review of the tested submission.
pub(super) fn review_can_inspect(reviewer: &Value, tester: &Value, all: &[Value]) -> bool {
    let verdict = &tester["qa_result"];
    let Some(commit) = verdict["checked_commit"].as_str() else { return false };
    let current = |peer: &Value| {
        peer["work_id"] == reviewer["work_id"] && peer["request_id"] == reviewer["request_id"]
            && peer["requirement_base"] == reviewer["requirement_base"]
            && peer["requirement_generation"] == reviewer["requirement_generation"]
            && peer["supersede_pending"] != true
    };
    reviewer["role"] == "review" && current(tester) && tester["role"] == "qa"
        && tester["status"] == "failed" && matches!(verdict["status"].as_str(), Some("failed" | "blocked"))
        && tester["base_commit"] == commit && tester["receipt"]["status"] == "completed"
        && tester["operation_id"].is_string() && tester["receipt"]["operation_id"] == tester["operation_id"]
        && (verdict["operation_id"] == tester["operation_id"]
            || verdict["operation_id"].is_null() && verdict["status"] == "blocked" && verdict["checks"].is_null())
        && reviewer["review_target_names"].as_array().is_some_and(|names| all.iter().any(|target| {
            names.contains(&target["name"]) && current(target)
                && matches!(target["status"].as_str(), Some("submitted" | "integrated"))
                && target["result_commit"] == commit
        }))
}

pub(super) fn prepare(
    s: &Session,
    w: &Value,
    u: &mut Value,
    execution: &Value,
    tree: &Path,
    assignments: &[Value],
) -> Result<(), String> {
    let key = strv(w, "work_id")?;
    let commit = strv(u, "base_commit")?;
    let files = git(tree, &["ls-tree", "-r", "--name-only", commit])?;
    let paths: Vec<_> = files.lines().take(256).collect();
    let mut packet = json!({
        "schema_version":1,"development":true,"assignment_reporting":1,"operation_kind":"development-qa",
        "run_id":key,"project_key":s.key,"request_id":w["request_id"],"stage":u["name"],"role":"qa",
        "execution":execution,"provider":execution["provider"],"model":execution["model"],
        "scope_base":w["scope_base"],"requirement_generation":w["requirement_generation"],
        "policy":w["policy"],"checked_commit":commit,"assignment":{"name":u["name"],
            "title":u["title"],"instructions":u["instructions"],"obligations":u["obligations"]},
        "tracked_paths":paths,"total_tracked_paths":files.lines().count(),
        "attempt_revision":u["attempt_revision"],"preparation_revision":u["preparation_revision"]
    });
    team_directory(&mut packet, assignments)?;
    let op = format!("qa-{}-{}", strv(u, "name")?, &hash(&packet)?[..16]);
    packet["operation_id"] = json!(op);
    fit_development_packet(&mut packet)?;
    operation::prepare_host(&s.workflow.state, &op_dir(s, key, &op), &packet, &s.key)
        .map_err(|e| e.detail)?;
    u["status"] = json!("running");
    u["operation_id"] = json!(op);
    u["started_at"] = json!(now());
    Ok(())
}

pub(super) fn adopt(
    s: &Session,
    w: &Value,
    u: &mut Value,
    directory: &Path,
    result: &Value,
) -> Result<&'static str, String> {
    let packet = read(&directory.join("packet.json"))?;
    if packet["operation_id"] != u["operation_id"]
        || hash(&packet)? != u["receipt"]["packet_sha256"]
        || packet["checked_commit"] != u["base_commit"]
    {
        return Err("QA result does not match the reserved revision and operation".into());
    }
    if u["supersede_pending"] == true
        || packet["requirement_generation"] != w["requirement_generation"]
        || packet["scope_base"] != w["scope_base"]
        || matches!(
            w["status"].as_str(),
            Some("cancelled" | "cancelling" | "delivered")
        )
    {
        u["status"] = json!("superseded");
        return Ok("development.obsolete_result");
    }
    let tree = PathBuf::from(strv(u, "worktree")?);
    if git(&tree, &["rev-parse", "HEAD"])? != strv(u, "base_commit")?
        || git(&tree, &["branch", "--show-current"])? != strv(u, "branch")?
        || !git(&tree, &["status", "--porcelain", "--untracked-files=no"])?.is_empty()
    {
        return Err(
            "The tester checkout changed during verification. Its evidence and files are retained."
                .into(),
        );
    }

    match packet["operation_kind"].as_str() {
        Some("development-qa") => {
            validate_plan(result, &packet)?;
            u["qa_plan_operation"] = packet["operation_id"].clone();
            let checks = result["checks"].as_array().unwrap();
            if checks.is_empty() {
                u["qa_result"] = json!({"checked_commit":packet["checked_commit"],"status":"blocked","needs":result["needs"]});
                u["status"] = json!("failed");
                return Ok("development.qa_outcome");
            }
            let op = format!("{}-checks", strv(&packet, "operation_id")?);
            let dir = op_dir(s, strv(w, "work_id")?, &op);
            let mut local = json!({
                "schema_version":1,"development":true,"operation_kind":"development-check",
                "operation_id":op,"stage":u["name"],"role":"checks","provider":"local","model":"local",
                "worktree":tree,"qa_plan_operation":packet["operation_id"],
                "output_operation":crate::project_layout::references::stored(&s.project,&dir),
                "checks":checks.iter().map(|c| &c["argv"]).collect::<Vec<_>>(),
                "needs":result["needs"],
                "criteria":checks.iter().map(|c| &c["criterion"]).collect::<Vec<_>>()
            });
            for field in [
                "policy",
                "scope_base",
                "requirement_generation",
                "request_id",
                "run_id",
                "project_key",
                "checked_commit",
            ] {
                local[field] = packet[field].clone();
            }
            operation::prepare_host(&s.workflow.state, &dir, &local, &s.key)
                .map_err(|e| e.detail)?;
            u["qa_plan_attempt"] = u["attempt_id"].clone();
            u["qa_plan_usage"] = u["runtime_usage"].take();
            u["attempt_id"] = Value::Null;
            u["receipt"] = Value::Null;
            u["evidence"] = Value::Null;
            u["operation_id"] = json!(op);
            Ok("development.qa_checks_queued")
        }
        Some("development-check") => {
            let rows = result["checks"]
                .as_array()
                .ok_or("Missing QA check observations")?;
            let commands = packet["checks"]
                .as_array()
                .ok_or("Missing frozen QA commands")?;
            if packet["qa_plan_operation"] != u["qa_plan_operation"]
                || rows.is_empty()
                || result["checked_commit"] != packet["checked_commit"]
                || rows.len() != commands.len()
                || rows
                    .iter()
                    .zip(commands)
                    .any(|(row, cmd)| row["argv"] != *cmd || !row["success"].is_boolean())
                || result["passed"] != rows.iter().all(|row| row["success"] == true)
            {
                return Err("QA observations do not match the selected checks".into());
            }
            let mut observations = Vec::with_capacity(rows.len());
            for (i, row) in rows.iter().enumerate() {
                let mut observation = json!({
                    "criterion":packet["criteria"][i],"argv":row["argv"],"success":row["success"],
                    "exit_code":row["exit_code"],"missing_dependency":row["missing_dependency"],
                    "refused_before_execution":row["refused_before_execution"],"reason":row["reason"],"stderr":row["stderr"]
                });
                for stream in ["stdout", "stderr"] {
                    if let Some(meta) = crate::development_context::check_stream(s, row, stream)? {
                        observation["output"][stream] = meta;
                    }
                }
                observations.push(observation);
            }
            let passed = result["passed"] == true;
            let blocked = rows.iter().any(|row| {
                row["missing_dependency"].is_object() || row["refused_before_execution"] == true
            });
            let needs = packet["needs"].as_str().filter(|v| !v.trim().is_empty());
            let outcome = if passed && needs.is_some() {
                "blocked"
            } else if passed {
                "passed"
            } else if blocked {
                "blocked"
            } else {
                "failed"
            };
            u["qa_result"] = json!({"checked_commit":result["checked_commit"],"checks":observations,
                "status":outcome, "operation_id":packet["operation_id"]});
            if let Some(needs) = needs { u["qa_result"]["needs"] = json!(needs); }
            u["status"] = json!(if outcome == "passed" { "verified" } else { "failed" });
            let generated = operation::result_path(directory)
                .map_err(|e| e.detail)?
                .with_file_name("generated-after.json");
            if generated.exists() {
                u["generated_resources"] = json!({"path":crate::project_layout::references::stored(&s.project,&generated),
                    "sha256":execution::hash_file(&generated)?});
            }
            Ok("development.qa_outcome")
        }
        _ => Err("Unexpected QA operation kind".into()),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::provider_selection as providers;

    // Use the real scheduler and command executor. Stand in only for the tester's
    // model response and the systemd host that publishes its receipt.
    pub(in crate::development) fn settle(service: &Service, work: &mut Value, unit: &Value, proposal: Option<Value>) {
        let s = &service.session;
        let op = strv(unit, "operation_id").unwrap();
        let dir = op_dir(s, strv(work, "work_id").unwrap(), op);
        let packet = read(&dir.join("packet.json")).unwrap();
        let attempt = Attempt::create(
            &s.workflow.state,
            &dir,
            &s.key,
            &service.config.runner,
            &s.release,
            service.generation,
        )
        .unwrap();
        let path = attempt.directory.join("packet.json");
        write(&path, &packet, true).unwrap();
        let result = proposal.unwrap_or_else(|| execute_checks(&path).unwrap());
        crate::output::validate(&result, &packet).unwrap();
        if result.get("outcome").is_some() {
            write(&attempt.directory.join("completion.json"),&json!({"category":"completed","known_completion":true,"provider_selection_v1":true,"capabilities_valid":true,
                "action_valid":true,"settled":true}),true).unwrap();
        }
        let result_path = attempt.directory.join("result.json");
        write(&result_path, &result, true).unwrap();
        write(
            &dir.join("invocation-reservation.json"),
            &json!({"attempt_id":attempt.id}),
            true,
        )
        .unwrap();
        write(
            &attempt.directory.join("spawn-committed.json"),
            &json!({"attempt_id":attempt.id}),
            true,
        )
        .unwrap();
        write(
            &attempt.directory.join("claim.json"),
            &json!({"runner":{"fixture":true},"invocation_id":"fixture"}),
            true,
        )
        .unwrap();
        write(
            &attempt.directory.join("receipt.json"),
            &json!({"schema_version":2,"operation_id":op,
            "attempt_id":attempt.id,"unit":attempt.unit,"packet_sha256":hash(&packet).unwrap(),
            "runner":{"fixture":true},"invocation_id":"fixture","status":"completed",
            "result_sha256":execution::hash_file(&result_path).unwrap()}),
            true,
        )
        .unwrap();
        service.tick_development_work(work).unwrap();
    }

    #[test]
    fn qa_plan_reports_the_field_and_byte_limit() {
        let packet = json!({"checked_commit":"abc"});
        let plan = json!({"schema_version":1,"checked_commit":"abc","needs":"",
            "checks":[{"criterion":"é".repeat(257),"argv":["sh","scripts/check.sh"]}]});
        let error = validate_plan(&plan, &packet).unwrap_err();
        assert!(error.contains("checks[0].criterion") && error.contains("514") && error.contains("512"), "{error}");
        assert_eq!(schema()["properties"]["checks"]["items"]["properties"]["criterion"]["maxLength"], 512);
    }

    #[test]
    fn qa_env_wrapper_requires_the_exact_approved_recipe() {
        let args=json!(["env","PYTHONDONTWRITEBYTECODE=1","sh","scripts/check.sh"]);
        let plan=json!({"schema_version":1,"checked_commit":"abc","needs":"",
            "checks":[{"criterion":"CLI tests pass","argv":args}]});
        let mut packet=json!({"checked_commit":"abc"});
        assert!(validate_plan(&plan,&packet).unwrap_err().contains("checks[0].argv"));
        packet["policy"]["project_workflow"]["command_recipes"]=json!([{"kind":"check","argv":args}]);
        validate_plan(&plan,&packet).unwrap();
    }

    #[test]
    fn delegated_qa_runs_the_check_against_each_revision() {
        let (_root, service, mut work) = super::super::coordinator_recovery_tests::fixture();
        let s = &service.session;
        let key = strv(&work, "work_id").unwrap().to_owned();
        let (prefs, rev) = providers::preferences(s).unwrap();
        let mut settings = prefs.value();
        settings["roles"]["qa"] = json!({"default":"claude","allowed":["claude"]});
        providers::save(
            s,
            &json!({"command_id":"save-qa","action":"providers.save","payload":{
            "expected_revision":rev,"preferences":settings}}),
        )
        .unwrap();
        let (prefs, rev) = providers::preferences(s).unwrap();
        assert_ne!(prefs.role_default("qa"), prefs.role_default("review"));
        providers::command(
            s,
            &json!({"command_id":"allow-qa","action":"providers.approve_policy","payload":{
            "work_id":key,"expected_revision":rev,"policy_sha256":hash(&work["policy"]).unwrap(),
            "routing_sha256":hash(&prefs.allowed_policy().unwrap()).unwrap()}}),
        )
        .unwrap();
        work = s.development_record("workflow", &key).unwrap().unwrap();
        // Only poll receipts we have explicitly published. An idle scheduler must
        // not launch any coordinator or provider in the operator environment.
        s.workflow.connection().unwrap().execute("UPDATE session_metadata SET value=json_set(value,'$.phase','paused') WHERE name='lifecycle_v1'",[]).unwrap();
        let criterion = "Division by zero produces an error message";
        let mut base = strv(&work, "head").unwrap().to_owned();
        let mut assignments: Vec<Value> = vec![];
        for (target, source, expected) in [
            ("initial", "def divide(a,b): return a/b", "failed"),
            ("partial", "def divide(a,b): return a/b if b else 'division by zero' # needs UI check", "blocked"),
            (
                "repair",
                "def divide(a,b): return a/b if b else 'division by zero'",
                "passed",
            ),
        ] {
            let candidate = super::super::tests::submission(
                s,
                &work,
                target,
                &base,
                &[
                    ("calc.py", source),
                    (
                        "test_calc.py",
                        "from calc import divide\nassert divide(1,0) == 'division by zero'\nprint('id,result\\n1,verified')",
                    ),
                ],
                json!([]),
            );
            base = strv(&candidate, "result_commit").unwrap().to_owned();
            let review_name = format!("review-{target}");
            let review_id = format!("{key}-{review_name}");
            let review = json!({"unit_id":review_id,"name":review_name,"role":"review","work_id":key,
                "status":"reviewed","requirement_base":work["scope_base"],"requirement_generation":work["requirement_generation"],
                "review":{"summary":"Check zero division","reviewed_commits":[base],"requires_changes":true,
                    "findings":["Verify the zero-divisor path"]}});
            s.development_save("unit",&review_id,&review,"fixture").unwrap();
            let name = format!("verify-{target}");
            let id = format!("{key}-{name}");
            s.workflow.connection().unwrap().execute("UPDATE session_metadata SET value=json_set(value,'$.phase','running') WHERE name='lifecycle_v1'",[]).unwrap();
            assert!(work["pending"].is_null());
            service.tick_development_work(&mut work).unwrap();
            let pending = work["pending"].clone();
            let coordinator =
                read(&op_dir(s, &key, strv(&pending, "operation_id").unwrap()).join("packet.json"))
                    .unwrap();
            assert!(result_schema(&coordinator)["properties"]["tasks"]["items"]["properties"]["role"]["enum"]
                .as_array().unwrap().contains(&json!("qa")));
            if let Some(previous) = assignments.last() {
                let (stream, expected_output) = if target == "partial" {
                    ("stderr", "ZeroDivisionError")
                } else {
                    ("stdout", "id,result\n1,verified")
                };
                let entries = coordinator["evidence_index"]["entries"].as_array().unwrap();
                let entry = entries.iter().find(|entry| {
                    entry["kind"] == "check-output" && entry["unit_id"] == previous["unit_id"]
                        && entry["stream"] == stream && entry["commit"] == previous["qa_result"]["checked_commit"]
                }).expect("The coordinator should receive QA output for the assigned revision");
                let request = crate::development_context::Request {
                    evidence_id: strv(entry, "id").unwrap().into(),
                    path: String::new(), cursor: String::new(),
                };
                let page = crate::development_context::page(s, &coordinator["evidence_index"], &request).unwrap();
                assert!(strv(&page, "data").unwrap().contains(expected_output));
            }
            if target == "repair" {
                assert!(
                    coordinator["units"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|u| u["qa_result"]["status"] == "failed" && u["assignment_outcome"]["outcome"] == "COMPLETED")
                );
            }
            let decision = json!({"schema_version":1,"assistant_text":"Verify division by zero on the submitted revision.",
                "action":"assign","await_assignment_outcome":true,"reason":"Test the acceptance criterion","units":[],"resolved_obligations":[],"checks":[],
                "evidence_requests":[],"context_summary":"Calculator submitted for verification","release_evidence":[],
                "tasks":[{"id":name,"title":criterion,"instructions":criterion,"role":"qa","profile":"",
                    "routing_reason":"QA default","review_targets":[target],"paths":[],"obligations":[],
                    "start_after":[target,review_name],"accept_after":[],"resolution_targets":[]}]});
            settle(&service, &mut work, &pending, Some(decision));
            // This tick dispatches the planned QA unit. Pause before its first host poll.
            service.tick_development_work(&mut work).unwrap();
            assert!(work["pending"].is_null(), "Coordinator should await the delegated QA outcome");
            s.workflow.connection().unwrap().execute("UPDATE session_metadata SET value=json_set(value,'$.phase','paused') WHERE name='lifecycle_v1'",[]).unwrap();
            let load = || s.development_record("unit", &id).unwrap().unwrap();
            let running = load();
            assert_eq!(running["status"], "running", "{:?}", running["recovery"]);
            let packet =
                read(&op_dir(s, &key, strv(&running, "operation_id").unwrap()).join("packet.json"))
                    .unwrap();
            assert_eq!(packet["operation_kind"], "development-qa");
            assert_eq!(packet["team"]["actor"], name);
            assert_eq!(packet["team"]["dependencies"][target]["commit"], base);
            let handoff = &packet["team"]["dependencies"][&review_name]["review"];
            assert_eq!(handoff["reviewed_commits"], json!([base]));
            assert_eq!(handoff["requires_changes"], true);
            assert_eq!(handoff["blocking_findings"], json!(["Verify the zero-divisor path"]));
            assert_eq!(packet["checked_commit"], base);
            assert_eq!(packet["execution"]["selection"]["profile_id"], "claude");
            assert!(providers::packet_authorized(s, &work, &packet).unwrap());
            let mut plan = json!({"schema_version":1,"checked_commit":base,"checks":[
                {"criterion":criterion,"argv":["python3","test_calc.py"]}],"needs":""});
            if target == "partial" { plan["needs"] = json!("Browser preview required"); }
            plan["passed"] = json!(true);
            assert!(crate::output::validate(&plan, &packet).is_err());
            plan.as_object_mut().unwrap().remove("passed");
            settle(&service, &mut work, &running, Some(plan));
            let pending = load();
            assert_eq!(pending["status"], "running");
            assert_ne!(pending["operation_id"], running["operation_id"]);
            assert!(pending["qa_result"].is_null());
            settle(&service, &mut work, &pending, None);
            let finished = load();
            assert_eq!(
                finished["qa_result"]["status"], expected,
                "{:?}",
                finished["recovery"]
            );
            assert_eq!(finished["qa_result"]["checked_commit"], base);
            let check = &finished["qa_result"]["checks"][0];
            assert_eq!(check["criterion"], criterion);
            assert_eq!(check["argv"], json!(["python3", "test_calc.py"]));
            assert_eq!(check["exit_code"], if expected == "failed" { 1 } else { 0 });
            if target == "partial" {
                assert_eq!(finished["qa_result"]["needs"], "Browser preview required");
                assert_ne!(finished["status"], "verified");
            }
            assignments.push(finished);
        }
        // A reviewer can diagnose each observed verdict on its exact submission.
        for (target, qa) in ["initial", "partial"].iter().zip(&assignments) {
            let name = format!("diagnose-{target}");
            let id = format!("{key}-{name}");
            let reviewer = json!({"unit_id":id,"work_id":key,"request_id":work["request_id"],
                "name":name,"title":name,"role":"review","instructions":"Review the QA observation",
                "status":"planned","requirement_generation":work["requirement_generation"],
                "requirement_base":work["scope_base"],"review_target_names":[target],
                "start_after":[qa["name"]],"accept_after":[],"paths":[],"attempt_revision":1});
            let submitted=units(s,&work).unwrap().into_iter().find(|unit| unit["name"]==*target).unwrap();
            let ready=|review: &Value, result: &Value, source: &Value| {
                start_dependencies_ready(review,&[result.clone(),source.clone()])
            };
            for (field,value) in [("qa_result",Value::Null),("receipt",Value::Null),
                ("supersede_pending",json!(true)),("requirement_generation",json!(-1))] {
                let mut interrupted=qa.clone();
                interrupted[field]=value;
                assert!(!ready(&reviewer,&interrupted,&submitted),"{field}");
            }
            let mut newer=submitted.clone();
            newer["result_commit"]=json!("newer-revision");
            assert!(!ready(&reviewer,qa,&newer));
            let mut implementation=reviewer.clone();
            implementation["role"]=json!("implementation");
            assert!(!ready(&implementation,qa,&submitted));
            assert!(!available(std::slice::from_ref(qa),&reviewer["start_after"]));
            s.development_save("unit",&id,&reviewer,"fixture.planned").unwrap();
            service.start_development_units(&work).unwrap();
            let saved=s.development_record("unit",&id).unwrap().unwrap();
            assert_eq!(saved["status"],"running","reviewer should receive the recorded QA verdict: {}",qa["qa_result"]["status"]);
            let directory=op_dir(s,&key,strv(&saved,"operation_id").unwrap());
            let packet=read(&directory.join("packet.json")).unwrap();
            let handoff=&packet["team"]["dependencies"][strv(qa,"name").unwrap()];
            assert_eq!(handoff["qa"]["status"],qa["qa_result"]["status"]);
            assert_eq!(handoff["commit"],packet["review_targets"][0]["result_commit"]);
            assert_eq!(handoff["qa"]["checks"][0]["criterion"],criterion);
            assert_eq!(handoff["qa"]["checks"][0]["exit_code"],qa["qa_result"]["checks"][0]["exit_code"]);
            assert!(!directory.join("active-host-attempt.json").exists());
        }
        let mut approval = work.clone();
        approval["policy"]["request_roles"]["qa"] = assignments[2]["selection"].clone();
        approval["head"] = json!(base);
        assert!(crate::request_routing::require_pinned_qa(&approval, &assignments).is_ok());
        approval["head"] = assignments[1]["qa_result"]["checked_commit"].clone();
        assert!(crate::request_routing::require_pinned_qa(&approval, &assignments).is_err());
        approval["head"] = assignments[0]["qa_result"]["checked_commit"].clone();
        assert!(crate::request_routing::require_pinned_qa(&approval, &assignments).is_err());
        assert!(work["checks"]["result"]["passed"].is_null());
    }
}
