import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


CLI = Path(__file__).resolve().parents[1] / "orkestra"
FAKE = '''#!/usr/bin/env python3
import json, pathlib, sys
args = sys.argv[1:]
if args == ["models"]:
    print("Gemini (gemini-test)")
    sys.exit(0)
model = args[args.index("--model") + 1]
if pathlib.Path(sys.argv[0]).name == "codex":
    prompt = sys.stdin.read()
    if "hazir_gorevler" in prompt:
        output = json.dumps({"tasks": [{"id": "incele", "prompt": "Dosyaları incele"}]})
    elif "fail-me" in prompt:
        sys.exit(42)
    else:
        output = model + " cevap"
    pathlib.Path(args[args.index("--output-last-message") + 1]).write_text(output)
else:
    assert "--sandbox" in args and args[args.index("--mode") + 1] == "plan"
    assert not pathlib.Path("private.txt").exists()
    assert pathlib.Path("allowed.txt").read_text() == "authorized"
    assert "astra-test cevap" in args[args.index("-p") + 1]
    print(json.dumps({"status": "SUCCESS", "response": model + " cevap"}))
'''


class TerminalFlow(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.workspace = Path(directory.name)
        self.plan = self.workspace / "task.json"
        self.env = dict(
            os.environ, PATH=f"{self.workspace}{os.pathsep}{os.environ['PATH']}",
            PYTHONDONTWRITEBYTECODE="1",
        )
        for name in ("codex", "agy"):
            executable = self.workspace / name
            executable.write_text(FAKE)
            executable.chmod(0o755)
        (self.workspace / "allowed.txt").write_text("authorized")
        (self.workspace / "private.txt").write_text("private")

    def invoke(self, *args, inputs=None):
        return subprocess.run(
            [sys.executable, str(CLI), *args], cwd=self.workspace, env=self.env,
            input=inputs, text=True, capture_output=True, timeout=15,
        )

    def save(self, tasks):
        self.plan.write_text(json.dumps({"tasks": tasks}))

    def summary(self):
        path, = self.workspace.glob(".orkestra/runs/*/summary.json")
        return json.loads(path.read_text())

    def test_selected_models_and_cross_provider_dependency(self):
        self.save([
            {"id": "review", "provider": "antigravity", "model": "gemini-test",
             "prompt": "Review", "depends_on": ["analysis"], "files": ["allowed.txt"]},
            {"id": "analysis", "provider": "codex", "model": "astra-test", "prompt": "Analyze"},
        ])
        result = self.invoke("run", str(self.plan))
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        self.assertEqual(self.summary()["tasks"]["review"]["status"], "success")
        path, = self.workspace.glob(".orkestra/runs/*/review.txt")
        self.assertEqual(path.read_text().strip(), "gemini-test cevap")

    def test_unavailable_gemini_model_fails_without_running_another_model(self):
        self.save([
            {"id": "review", "provider": "antigravity", "model": "gemini-test-extra",
             "prompt": "Review"},
        ])
        result = self.invoke("run", str(self.plan))
        self.assertEqual(result.returncode, 1, result.stderr + result.stdout)
        self.assertIn("kataloğunda bulunamadı", self.summary()["tasks"]["review"]["detail"])
        self.assertFalse(list(self.workspace.glob(".orkestra/runs/*/review.txt")))

    def test_failed_dependency_blocks_only_its_dependents(self):
        self.save([
            {"id": "failed", "provider": "codex", "model": "astra-test", "prompt": "fail-me"},
            {"id": "blocked", "provider": "codex", "model": "astra-test", "prompt": "Review",
             "depends_on": ["failed"]},
            {"id": "independent", "provider": "codex", "model": "sol-test", "prompt": "Write"},
        ])
        result = self.invoke("run", str(self.plan))
        self.assertEqual(result.returncode, 1, result.stderr + result.stdout)
        self.assertEqual(
            {key: task["status"] for key, task in self.summary()["tasks"].items()},
            {"failed": "failed", "blocked": "blocked", "independent": "success"},
        )

    def test_dry_run_rejects_cycles_without_creating_a_run(self):
        self.save([
            {"id": "first", "provider": "codex", "model": "astra-test", "prompt": "Analyze",
             "depends_on": ["second"]},
            {"id": "second", "provider": "codex", "model": "sol-test", "prompt": "Write",
             "depends_on": ["first"]},
        ])
        result = self.invoke("run", str(self.plan), "--dry-run")
        self.assertEqual(result.returncode, 2, result.stderr + result.stdout)
        self.assertIn("döngü", result.stderr.lower())
        self.assertFalse((self.workspace / ".orkestra").exists())

    def test_codex_plans_then_terminal_configures_a_gemini_task(self):
        result = self.invoke("plan", str(self.plan), "Repo incele")
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        result = self.invoke("configure", str(self.plan), inputs="antigravity\ngemini-test\n")
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        task, = json.loads(self.plan.read_text())["tasks"]
        self.assertEqual((task["id"], task["provider"], task["model"]),
                         ("incele", "antigravity", "gemini-test"))
        dry_run = self.invoke("run", str(self.plan), "--dry-run")
        self.assertEqual(dry_run.returncode, 0, dry_run.stderr)
        self.assertIn("gemini-test", dry_run.stdout)
        self.assertFalse((self.workspace / ".orkestra").exists())
