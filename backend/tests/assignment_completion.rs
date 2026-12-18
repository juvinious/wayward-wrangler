//! Real host runner, private operation and synthetic runtime. No account or user service.
use serde_json::json;
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use waywr_backend::{
    execution::{read, write},
    host_attempt::Attempt,
    operation, provider_selection,
    systemd_host::HostStatus,
};

#[test]
fn delegated_result_survives_a_lingering_child_in_each_role() {
    for role in ["worker", "review", "qa"] {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("project");
        let tree = root.path().join("tree");
        fs::create_dir(&project).unwrap();
        let git = |args: &[&str]| {
            assert!(
                Command::new("git")
                    .current_dir(&project)
                    .args([
                        "-c",
                        "user.name=Fixture",
                        "-c",
                        "user.email=fixture@example.invalid",
                        "-c",
                        "core.hooksPath=/dev/null"
                    ])
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "base"]);
        let branch = "waywr/request/tasks/job/work";
        git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            branch,
            tree.to_str().unwrap(),
            "HEAD",
        ]);
        let entry = root.path().join("fixture.mjs");
        fs::write(
            &entry,
            r#"
import {spawn} from 'node:child_process';
import {readFileSync, writeFileSync} from 'node:fs';
const {packet, directory} = JSON.parse(readFileSync(0, 'utf8'));
const child = spawn('/bin/sh', ['-c', packet.role === 'qa' ? "trap '' TERM; exec sleep 20" : "exec sleep 20"], {
  detached: packet.role === 'qa', stdio: packet.role === 'review' ? 'inherit' : 'ignore'
});
writeFileSync(directory + '/fixture-helper', String(child.pid));
child.unref();
console.log(JSON.stringify({type:'runtime.completed', outcome:'completed', provider:packet.provider,
  model:packet.model, result:packet.fixture_result, runtime:{}}));
"#,
        )
        .unwrap();
        let state = root.path().join("state");
        let dir = state.join("session/development/request/job");
        fs::create_dir_all(&dir).unwrap();
        write(
            &state.join("supervision/owner.json"),
            &json!({"generation":7}),
            true,
        )
        .unwrap();
        write(
            &state.join("session/dispatch-gate.json"),
            &json!({"phase":"running","owner_generation":7}),
            true,
        )
        .unwrap();
        let mut transport = json!({"entry":entry,"config":null});
        transport["destination"] =
            waywr_backend::model_runtime::destination("fixture", &transport).unwrap();
        let execution = provider_selection::with_client(
            json!({"profile":"development-profiles-v1",
            "provider":"fixture","model":"model","binary":waywr_backend::model_runtime::node().unwrap(),
            "effort":"provider_default","options":{},"transport":transport}),
        );
        let commit = "a".repeat(40);
        let result = match role {
            "worker" => {
                json!({"schema_version":1,"summary":"Draft saved","commit":"","checks":[],"remaining_obligations":["finish"]})
            }
            "review" => {
                json!({"schema_version":1,"summary":"Found a defect","reviewed_commits":[commit],"requires_changes":true,"findings":["incorrect result"]})
            }
            _ => {
                json!({"schema_version":1,"checked_commit":commit,"checks":[],"needs":"a desktop"})
            }
        };
        let packet = json!({"schema_version":1,"development":true,"operation_kind":format!("development-{role}"),
            "operation_id":"job","stage":"job","role":role,"run_id":"request","model":"model","provider":"fixture",
            "execution":execution,"assignment":{"name":"job","branch":branch},"checked_commit":commit,
            "review_targets":[{"result_commit":commit}],"worktree":tree,"git_common_dir":project.join(".git"),"fixture_result":result});
        let runner = Path::new(env!("CARGO_BIN_EXE_waywr-runner"));
        let key = "a".repeat(32);
        operation::prepare_host(&state, &dir, &packet, &key).unwrap();
        let attempt = Attempt::create(&state, &dir, &key, runner, "fixture", 7).unwrap();
        attempt.mark_maybe_sent().unwrap();
        let mut neighbor = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let mut child = Command::new(runner)
            .args(["host-run", "--operation-dir"])
            .arg(&dir)
            .arg("--state-dir")
            .arg(&state)
            .arg("--attempt-id")
            .arg(&attempt.id)
            .env("INVOCATION_ID", "b".repeat(32))
            .env("HOME", root.path())
            .stdin(Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        while !attempt.directory.join("claim.json").exists() {
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(10));
        }
        let groups = fs::read_to_string(format!("/proc/{}/cgroup", child.id())).unwrap();
        let cgroup = groups.lines().find_map(|s| s.strip_prefix("0::")).unwrap();
        attempt
            .permit(
                &HostStatus {
                    name: attempt.unit.clone(),
                    active: "active".into(),
                    sub: "running".into(),
                    invocation_id: "b".repeat(32),
                    control_group: cgroup.into(),
                    main_pid: child.id(),
                    result: "success".into(),
                    restart: "no".into(),
                    exit_type: "cgroup".into(),
                    remain_after_exit: true,
                    collect_mode: "inactive".into(),
                },
                7,
            )
            .unwrap();
        assert!(child.wait().unwrap().success());
        assert!(
            neighbor.try_wait().unwrap().is_none(),
            "Sibling process was stopped"
        );
        neighbor.kill().unwrap();
        neighbor.wait().unwrap();
        let receipt = attempt.validated_receipt().unwrap().unwrap();
        assert_eq!(receipt["status"], "completed", "{role}: {receipt}");
        assert_eq!(
            read(&attempt.directory.join("result.json")).unwrap(),
            result
        );
        let pid = fs::read_to_string(attempt.directory.join("fixture-helper")).unwrap();
        assert!(
            !Path::new(&format!("/proc/{pid}")).exists(),
            "{role} helper still present"
        );
        assert!(
            start.elapsed() < Duration::from_secs(18),
            "{role} waited for helper timeout"
        );
    }
}
