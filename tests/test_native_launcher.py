import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


LAUNCHER = Path(__file__).resolve().parents[1] / "codex-orchestra"


class NativeLauncherTests(unittest.TestCase):
    def test_build_refreshes_release_lockfile_before_locked_build(self):
        build = runpy.run_path(str(LAUNCHER))["build"]
        with tempfile.TemporaryDirectory() as directory:
            native = Path(directory)
            workspace = native / "source" / "codex-rs"
            workspace.mkdir(parents=True)
            lockfile = workspace / "Cargo.lock"
            lockfile.write_text('version = "0.0.0"\n')
            binary = native / "codex"

            def run_cargo(command, *, cwd, check, env=None):
                self.assertEqual(cwd, workspace)
                self.assertTrue(check)
                self.assertEqual((env or {}).get("CARGO_NET_GIT_FETCH_WITH_CLI"), "true")
                if command[1:] == ["update", "--workspace"]:
                    lockfile.write_text('version = "0.173.0"\n')
                    return
                self.assertEqual(command[1], "build")
                self.assertIn("--locked", command)
                self.assertEqual(
                    lockfile.read_text(), 'version = "0.173.0"\n',
                    "The launcher attempted a locked build with the stale release lockfile.",
                )
                target = command[command.index("--target-dir") + 1]
                executable = Path(target) / "release" / "codex"
                executable.parent.mkdir(parents=True)
                executable.write_bytes(b"built codex")

            with (
                patch.dict(
                    build.__globals__,
                    BUILD=native,
                    BINARY=binary,
                    rust_cargo=lambda: "cargo",
                    apply_patch=lambda source: None,
                ),
                patch("shutil.which", return_value="git"),
                patch.dict(os.environ, {}, clear=True),
                patch("subprocess.check_output", return_value="release-commit\n"),
                patch("subprocess.run", side_effect=run_cargo),
            ):
                build()
            self.assertEqual(binary.read_bytes(), b"built codex")

    def test_build_diagnostic_identifies_missing_rust(self):
        with tempfile.TemporaryDirectory() as directory:
            result = subprocess.run(
                [sys.executable, LAUNCHER, "--build"],
                env=dict(os.environ, PATH="/usr/bin:/bin", HOME=directory),
                capture_output=True, text=True,
            )
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("rustup", result.stderr)

    def test_forwarding_preserves_explicit_workspace_and_inline_arguments(self):
        launcher = runpy.run_path(str(LAUNCHER))
        with patch("os.execv") as execute, patch.object(Path, "is_file", return_value=True):
            launcher["launch"](["-C", "/path with spaces", "--no-alt-screen"])
        binary, arguments = execute.call_args.args
        self.assertEqual(arguments, [str(binary), "-C", "/path with spaces", "--no-alt-screen"])

    def test_unknown_source_layout_is_rejected_before_patching(self):
        launcher = runpy.run_path(str(LAUNCHER))
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory)
            first, second = launcher["PATCHES"]
            first_path = source / first
            first_path.parent.mkdir(parents=True)
            original = "\n".join(before for before, _ in launcher["PATCHES"][first])
            first_path.write_text(original)
            (source / second).parent.mkdir(parents=True)
            (source / second).write_text("unexpected upstream file")
            with self.assertRaises(RuntimeError):
                launcher["apply_patch"](source)
            self.assertEqual(first_path.read_text(), original)
