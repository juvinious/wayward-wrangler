"""Open a renamed project through the paired TUI. Uses one disposable user unit."""
import argparse
import json
import os
from pathlib import Path
import pty
import select
import shutil
import sqlite3
import subprocess
import tempfile
import termios
import time


def git(project, *args):
    return subprocess.check_output(["git", "-C", project, *args], text=True).strip()


def launch(exe, project, registry, ipc, on_ready=None):
    master, slave = pty.openpty()
    termios.tcsetwinsize(slave, (40, 150))
    env = {k: os.environ[k] for k in ("PATH", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS", "HOME") if k in os.environ}
    env.update(TERM="xterm", XDG_CONFIG_HOME=str(registry.parent / "config"))
    proc = subprocess.Popen([exe, "--registry-dir", registry, "--ipc-dir", ipc, "--project", project, "--yes"],
                            stdin=slave, stdout=slave, stderr=slave, env=env, start_new_session=True)
    os.close(slave)
    buf = bytearray()
    try:
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            if select.select([master], [], [], .1)[0]:
                try:
                    buf.extend(os.read(master, 65536))
                except OSError:
                    break
            if b"Wayward Wrangler" in buf and b"settings" in buf.lower():
                if on_ready:
                    on_ready(master)
                return True, ""
            if proc.poll() is not None:
                break
        return False, buf.decode(errors="replace")[-1300:]
    finally:
        if proc.poll() is None:
            proc.terminate()
        proc.wait(timeout=10)
        os.close(master)


def exercise(exe, original):
    with tempfile.TemporaryDirectory(prefix="waywr-move-") as tmp:
        root = Path(tmp)
        project = root / "before"
        project.mkdir()
        git(project, "init", "-q")
        git(project, "-c", "user.name=Test", "-c", "user.email=test@example.org",
            "commit", "--allow-empty", "-qm", "initial")
        registry, ipc = root / "registry", root / "ipc"
        # Init gives this test an exact unit to clean up, even on attach failure.
        subprocess.run([original, "init", str(project)], check=True, capture_output=True)
        marker = Path(".waywr/state/project-identity.json")
        key = json.loads((project / marker).read_text())["project_key"]
        try:
            ok, reason = launch(original, project, registry, ipc)
            assert ok, reason
            tree = Path(".waywr/worktrees/example/worker")
            git(project, "worktree", "add", "-qb", "worker", str(project / tree))
            (project / tree / "draft").write_text("keep this work")
            history = Path(".waywr/history/example.log")
            with sqlite3.connect(project / ".waywr/state/state.sqlite") as db:
                db.execute("INSERT INTO request_history_requests(request_id,subject_id,record_json) VALUES(?,?,?)",
                           ("example", "example", json.dumps({"request_id":"example", "initial_name":"Example",
                            "log_path":str(project / history), "summary_path":str((project / history).with_suffix(".summary.md"))})))
            copy = root / "copy"
            shutil.copytree(project / ".waywr", copy / ".waywr")
            ok, reason = launch(exe, copy, registry, ipc)
            assert not ok and "location" in reason.lower(), reason
            moved = root / "after"
            if exe == original:
                def move_while_attached(master):
                    project.rename(moved)
                    os.write(master, b"unfinished draft")
                    draft = moved / ".waywr/state/session/draft.json"
                    deadline = time.monotonic() + 5
                    while time.monotonic() < deadline:
                        assert not project.exists(), "Late write recreated the former project folder"
                        if draft.exists() and json.loads(draft.read_text())["draft"]["text"] == "unfinished draft":
                            return
                        time.sleep(.05)
                    raise AssertionError("The attached view did not save its draft in the moved session")

                ok, reason = launch(original, project, registry, ipc, move_while_attached)
                assert ok, reason
            else:
                project.rename(moved)
            # An undelivered client command is a concrete blocker to a restart.
            delivery = moved / ".waywr/state/session/outbox/test-pending.json"
            delivery.parent.mkdir(exist_ok=True)
            delivery.write_text("{}")
            ok, reason = launch(exe, moved, registry, ipc)
            assert not ok and "Pending client delivery" in reason, reason
            assert json.loads((registry / "locations.json").read_text())["projects"][key]["project"] == str(project)
            delivery.unlink()
            ok, reason = launch(exe, moved, registry, ipc)
            assert ok, reason
            assert json.loads((registry / "locations.json").read_text())["projects"][key]["project"] == str(moved)
            assert git(moved / tree, "status", "--porcelain") == "?? draft"
            assert (moved / tree / "draft").read_text() == "keep this work"
            with sqlite3.connect(moved / ".waywr/state/state.sqlite") as db:
                log, = db.execute("SELECT json_extract(record_json,'$.log_path') FROM request_history_requests WHERE request_id='example'").fetchone()
                assert Path(log) == history
            deadline = time.monotonic() + 5
            summary = (moved / history).with_suffix(".summary.md")
            while time.monotonic() < deadline and (not summary.exists() or str(moved / history) not in summary.read_text()):
                time.sleep(.1)
            assert str(moved / history) in summary.read_text()
            ok, reason = launch(exe, moved, registry, ipc)
            assert ok, reason
            subprocess.run(["systemctl", "--user", "stop", f"waywr-{key}.service"], check=True)
            reorganized = root / "projects" / "tools"
            reorganized.mkdir(parents=True)
            last = moved.rename(reorganized / moved.name)
            ok, reason = launch(exe, last, registry, ipc)
            assert ok, reason
            assert git(last / tree, "status", "--porcelain") == "?? draft"
            with sqlite3.connect(last / ".waywr/state/state.sqlite") as db:
                log, = db.execute("SELECT json_extract(record_json,'$.log_path') FROM request_history_requests WHERE request_id='example'").fetchone()
                assert Path(log) == history and (last / log).exists()
            assert not project.exists() and not moved.exists(), "A previous project folder reappeared"
            if original == exe:
                draft = last / ".waywr/state/session/draft.json"
                assert json.loads(draft.read_text())["draft"]["text"] == "unfinished draft"
            print("Verified two moves, reopen under a different parent, copy refusal, dirty worktree and history.")
        finally:
            subprocess.run(["systemctl", "--user", "stop", f"waywr-{key}.service"], capture_output=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("--original", type=Path)
    args = parser.parse_args()
    exercise(args.exe.resolve(), (args.original or args.exe).resolve())
