//! The runtime can return a blocker in place of the ordinary role submission.
//! This report is evidence for replanning and grants no execution authority.
use super::*;

pub(crate) fn enabled(packet: &Value) -> bool {
    packet["assignment_reporting"] == 1
        && matches!(
            packet["operation_kind"].as_str(),
            Some("development-worker" | "development-review" | "development-qa")
        )
}

pub(crate) fn schema() -> Value {
    obj(
        json!({"outcome":{"type":"string","enum":["PARTIAL","UNABLE","DEFERRED"]},
        "reason":string(),"saved_work":string(),"resume_when":string()}),
    )
}

pub(super) fn validate(report: &Value, packet: &Value) -> Result<(), String> {
    if !enabled(packet)
        || report.as_object().is_none_or(|r| r.len() != 4)
        || !matches!(
            report["outcome"].as_str(),
            Some("PARTIAL" | "UNABLE" | "DEFERRED")
        )
        || ["reason", "saved_work", "resume_when"]
            .iter()
            .any(|k| report[k].as_str().is_none_or(|s| s.len() > 2000))
        || report["reason"].as_str().unwrap().trim().is_empty()
        || (report["outcome"] == "PARTIAL"
            && report["saved_work"].as_str().unwrap().trim().is_empty())
        || (report["outcome"] == "DEFERRED"
            && report["resume_when"].as_str().unwrap().trim().is_empty())
    {
        return Err("Incomplete assignment needs a reason, saved work for PARTIAL and a wake condition for DEFERRED".into());
    }
    Ok(())
}

// Project completed role results and runtime failures into coordinator context.
// The role-specific findings, QA verdict and service receipts remain authoritative.
pub(crate) fn summary(unit: &Value) -> Option<Value> {
    let status = unit["status"].as_str()?;
    if !matches!(
        status,
        "failed"
            | "submitted"
            | "accepted"
            | "integrated"
            | "reviewed"
            | "verified"
            | "capacity-waiting"
            | "awaiting-sign-in"
    ) {
        return None;
    }
    if let Some(report) = unit.get("assignment_outcome") {
        return Some(report.clone());
    }
    let (code, reason) = match (status, unit["qa_result"]["status"].as_str()) {
        (_, Some("blocked")) => (
            "DEFERRED",
            unit["qa_result"]["needs"]
                .as_str()
                .unwrap_or("A required check has a missing prerequisite. See qa_result.checks."),
        ),
        (_, Some("failed" | "passed")) => (
            "COMPLETED",
            "Read the observed checks and verdict in qa_result.",
        ),
        ("awaiting-sign-in", _) => ("DEFERRED", "Waiting for the saved sign-in decision."),
        ("capacity-waiting", _) => (
            "DEFERRED",
            "Waiting for the provider capacity window or an approved fallback.",
        ),
        ("failed", _)
            if unit["retained_input_snapshot"]["status"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
                || unit["retained_input_snapshot"]["head"].is_string()
                    && unit["retained_input_snapshot"]["head"] != unit["base_commit"] =>
        {
            (
                "PARTIAL",
                "The stopped assignment left changes in its checkout.",
            )
        }
        ("failed", _) => (
            "UNABLE",
            unit["attention"]
                .as_str()
                .or(unit["worker_report"]["summary"].as_str())
                .or(unit["receipt"]["error"].as_str())
                .unwrap_or("The assignment did not produce an eligible result."),
        ),
        _ => ("COMPLETED", "Read the role result and its revision."),
    };
    Some(json!({"outcome":code,"reason":reason,"source":"service"}))
}

fn excerpt(text: &str) -> String {
    let mut chars = text.chars();
    let mut value: String = chars.by_ref().take(320).collect();
    if chars.next().is_some() {
        value.push('…');
    }
    value
}

/// A short, advisory handoff for a named dependency. Full records and output
/// remain available to the coordinator through the existing evidence reader.
pub(super) fn handoff(peer: &Value, assignments: &[Value], packet: &Value) -> Value {
    let status = &peer["status"];
    let mut result = json!({"status":status});
    if status == "superseded"
        || peer["supersede_pending"] == true
        || peer["review_stale"] == true
        || peer["requirement_generation"] != packet["requirement_generation"]
        || peer["requirement_base"] != packet["scope_base"]
    {
        return result;
    }

    let qa = &peer["qa_result"];
    let review = &peer["review"];
    let summary = peer["submission"]["summary"]
        .as_str()
        .or(peer["worker_report"]["summary"].as_str())
        .or(review["summary"].as_str())
        .or(qa["needs"].as_str())
        .unwrap_or("");
    result["reported_summary"] = json!(excerpt(summary));
    result["commit"] = json!(
        peer["result_commit"]
            .as_str()
            .or(qa["checked_commit"].as_str())
    );

    if peer["role"] == "review" && status == "reviewed" {
        let attributed = crate::review_findings::attributed_blocking_findings(peer, assignments);
        let (requires_changes, findings): (bool, Vec<&str>) = match &attributed {
            Some(open) => (
                !open.is_empty(),
                open.iter().filter_map(|f| f["text"].as_str()).collect(),
            ),
            None => (
                review["requires_changes"] != false,
                review["findings"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect(),
            ),
        };
        let blocking = if requires_changes {
            findings.as_slice()
        } else {
            &[]
        };
        result["review"] = json!({
            "reviewed_commits":review["reviewed_commits"], "requires_changes":requires_changes,
            "blocking_findings":blocking.iter().take(4).map(|text| excerpt(text)).collect::<Vec<_>>(),
            "blocking_count":blocking.len()
        });
    } else if peer["role"] == "qa"
        && matches!(status.as_str(), Some("verified" | "failed"))
        && qa["checked_commit"].is_string()
        && qa["status"].is_string()
    {
        let checks = qa["checks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|check| {
                let mut row = json!({"criterion":excerpt(check["criterion"].as_str().unwrap_or("")),
                "success":check["success"], "exit_code":check["exit_code"]});
                if check["refused_before_execution"] == true
                    || check["missing_dependency"].is_object()
                {
                    row["blocked"] = json!(true);
                }
                row
            })
            .collect::<Vec<_>>();
        result["qa"] = json!({"status":qa["status"],"checks":checks});
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_keeps_the_submitted_summary_and_withholds_obsolete_results() {
        let packet = json!({"requirement_generation":2,"scope_base":"scope"});
        let mut peer = json!({"requirement_generation":2,"requirement_base":"scope","role":"implementation",
            "status":"submitted","result_commit":"candidate","submission":{"summary":"Added the CSV header"}});
        assert_eq!(
            handoff(&peer, &[], &packet)["reported_summary"],
            "Added the CSV header"
        );
        for (field, obsolete) in [
            ("supersede_pending", json!(true)),
            ("requirement_generation", json!(1)),
            ("requirement_base", json!("earlier")),
            ("review_stale", json!(true)),
        ] {
            let mut prior = peer.clone();
            prior[field] = obsolete;
            assert_eq!(handoff(&prior, &[], &packet), json!({"status":"submitted"}));
        }
        peer["role"] = json!("qa");
        peer["status"] = json!("failed");
        peer["result_commit"] = Value::Null;
        peer.as_object_mut().unwrap().remove("submission");
        peer["qa_result"] =
            json!({"status":"blocked","checked_commit":"candidate","needs":"Desktop required"});
        let blocked = handoff(&peer, &[], &packet);
        assert_eq!(blocked["qa"], json!({"status":"blocked","checks":[]}));
        assert_eq!(blocked["reported_summary"], "Desktop required");
    }

    #[test]
    fn incomplete_report_cannot_submit_or_decide_a_role_verdict() {
        for kind in ["development-worker", "development-review", "development-qa"] {
            let packet = json!({"operation_kind":kind,"assignment_reporting":1});
            let report = json!({"outcome":"UNABLE","reason":"Tool unavailable","saved_work":"","resume_when":""});
            assert!(validate_result(&report, &packet).is_ok());
            for (field, value) in [
                ("outcome", "PARTIAL"),
                ("outcome", "DEFERRED"),
                ("outcome", "COMPLETED"),
                ("reason", " "),
                ("commit", "abc"),
                ("requires_changes", "false"),
            ] {
                let mut invalid = report.clone();
                invalid[field] = json!(value);
                assert!(validate_result(&invalid, &packet).is_err());
            }
            assert!(validate_result(&report, &json!({"operation_kind":kind})).is_err());
        }
    }
}
