//! Pause new dispatch after a settled assignment sign-in refusal.
use super::*;
use crate::provider_selection as profiles;

pub(super) fn refused(completion: &Value) -> bool {
    completion["provider_selection_v1"] == true
        && completion["category"] == "authentication"
        && completion["known_completion"] == true
        && completion["settled"] == true
        && completion["action_valid"] == false
}

// The coordinator's profile can take the assignment only under the ordinary
// role policy and task pin. A matching provider would hit the same sign-in.
fn alternate(s: &Session, w: &Value, u: &Value) -> Result<Option<String>, String> {
    let role = strv(u, "role")?;
    let coordinator = profiles::current(s)?;
    let configured = profiles::fallback_choice(
        s,
        role,
        &u["selection"],
        &u["profile_override"],
        &w["policy"],
    )?;
    for name in [coordinator["profile_id"].as_str(), configured.as_deref()]
        .into_iter()
        .flatten()
    {
        if let Ok((_, selection)) = profiles::execution(
            s,
            role,
            &u["profile_override"],
            Some(name),
            &w["policy"],
            "Assignment sign-in fallback",
        ) && selection["profile_id"] == name
            && selection["profile"]["provider"] != u["provider"]
        {
            return Ok(Some(name.to_owned()));
        }
    }
    Ok(None)
}

pub(super) fn ask(s: &Session, w: &mut Value, all: &[Value]) -> Result<bool, String> {
    let refreshing = w["status"] == "attention"
        && w["question"]["kind"] == "assignment_sign_in"
        && w["question"]["policy_sha256"] != hash(&w["policy"])?;
    if !refreshing && (w["status"] != "running" || !w["question"].is_null()) {
        return Ok(false);
    }
    let Some(first) = all.iter().find(|u| u["status"] == "awaiting-sign-in") else {
        return Ok(false);
    };
    let provider = strv(first, "provider")?;
    let mut assignments = Vec::new();
    let mut alternatives = std::collections::BTreeSet::new();
    let mut can_fallback = true;
    for u in all
        .iter()
        .filter(|u| u["status"] == "awaiting-sign-in" && u["provider"] == provider)
    {
        let fallback = alternate(s, w, u)?;
        if let Some(name) = &fallback {
            alternatives.insert(name.clone());
        } else {
            can_fallback = false;
        }
        assignments.push(json!({"unit_id":u["unit_id"],"operation_id":u["operation_id"],"attempt_id":u["attempt_id"],
            "profile":u["selection"]["profile_id"],"profile_sha256":u["selection"]["profile_sha256"],"fallback":fallback}));
    }
    let names = assignments
        .iter()
        .filter_map(|u| u["profile"].as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ");
    let fallback = alternatives.into_iter().collect::<Vec<_>>().join(", ");
    let prompt = format!("Sign in to {provider} for {names}. New work on this request is paused.");
    let reason = if can_fallback {
        format!("If sign-in fails, continue with {fallback}.")
    } else {
        "Sign in and retry. An alternate profile needs approval for these assignments.".into()
    };
    w["question"] = json!({"kind":"assignment_sign_in","prompt":prompt,"reason":reason,"provider":provider,"assignments":assignments,
        "policy_sha256":hash(&w["policy"])?,"fallback_available":can_fallback,"fallback_names":fallback,"generation":w["requirement_generation"]});
    w["attention"] = json!(prompt);
    w["status"] = json!("attention");
    bump(w);
    s.development_save("workflow", strv(w, "work_id")?, w, "development.attention")?;
    Ok(true)
}

pub(super) fn answer(
    s: &Session,
    tx: &rusqlite::Transaction<'_>,
    w: &Value,
    answer: &str,
) -> Result<(), String> {
    let fallback = match answer.trim().to_ascii_lowercase().as_str() {
        "retry" => false,
        "fallback" => true,
        _ => {
            return Err(
                "Open F9 to sign in, retry the assignment, or choose an approved fallback.".into(),
            );
        }
    };
    let question = &w["question"];
    if !authority(s, w)? || question["generation"] != w["requirement_generation"] {
        return Err("This sign-in request changed. Reopen F9.".into());
    }
    for item in question["assignments"]
        .as_array()
        .ok_or("Missing sign-in assignments")?
    {
        let id = strv(item, "unit_id")?;
        let mut u = row(&s.project, tx, "unit", id)?.ok_or("Assignment no longer exists")?;
        if u["work_id"] != w["work_id"]
            || u["status"] != "awaiting-sign-in"
            || u["attempt_id"] != item["attempt_id"]
            || u["operation_id"] != item["operation_id"]
            || u["selection"]["profile_sha256"] != item["profile_sha256"]
        {
            return Err("The assignment changed. Reopen F9.".into());
        }
        let name = if fallback {
            let selected =
                alternate(s, w, &u)?.ok_or("No approved alternate profile for this assignment")?;
            if item["fallback"].is_string() && item["fallback"] != selected {
                return Err("The alternate profile changed. Review the role settings.".into());
            }
            selected
        } else {
            strv(item, "profile")?.to_owned()
        };
        let reason = if fallback {
            "Operator selected an approved sign-in fallback"
        } else {
            "Operator requested a retry after sign-in"
        };
        let (_, selection) = profiles::execution(
            s,
            strv(&u, "role")?,
            &u["profile_override"],
            Some(&name),
            &w["policy"],
            reason,
        )?;
        if selection["profile_id"] != name
            || (!fallback && selection["profile_sha256"] != item["profile_sha256"])
        {
            return Err("Assignment routing changed. Review role settings before retrying.".into());
        }
        u["sign_in_retry"] = if !fallback && question["fallback_available"] == true {
            json!({"profile_sha256":item["profile_sha256"],"fallback":item["fallback"]})
        } else {
            Value::Null
        };
        u["status"] = json!("ready");
        u["attempt_revision"] = json!(u["attempt_revision"].as_u64().unwrap_or(1) + 1);
        u["requested_profile"] = json!(name);
        u["routing_reason"] = json!(reason);
        u["fallback_profile"] = Value::Null;
        save(&s.project, tx, "unit", id, &u)?;
        event(
            tx,
            "development.assignment_sign_in_resolved",
            w["work_id"].as_str(),
            &json!({"work_id":w["work_id"],"unit_id":id,"previous_operation":item["operation_id"],"profile":name}),
        )?;
    }
    Ok(())
}

// A retry after sign-in can still receive a 401. The operator has already
// seen the fallback option. Revalidate it before starting a fresh attempt.
pub(super) fn fallback_after_retry(s: &Session, w: &Value, u: &mut Value) -> Result<bool, String> {
    let retry = &u["sign_in_retry"];
    let Some(expected) = retry["fallback"].as_str() else {
        return Ok(false);
    };
    if retry["profile_sha256"] != u["selection"]["profile_sha256"]
        || alternate(s, w, u)?.as_deref() != Some(expected)
    {
        return Ok(false);
    }
    u["requested_profile"] = json!(expected);
    u["routing_reason"] = json!("Sign-in retry failed. Continuing with the approved fallback.");
    u["fallback_profile"] = Value::Null;
    u["sign_in_retry"] = Value::Null;
    u["attempt_revision"] = json!(u["attempt_revision"].as_u64().unwrap_or(1) + 1);
    u["status"] = json!("ready");
    Ok(true)
}
