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

#[cfg(test)]
mod tests {
    use super::*;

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
