"""Run one task through its explicitly selected provider and model."""

import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


CATALOG_TIMEOUT = 30
TASK_TIMEOUT = 900


def _executable(provider: str) -> str:
    command = "codex" if provider == "codex" else "agy"
    executable = shutil.which(command)
    if not executable and provider == "antigravity":
        executable = shutil.which(str(Path.home() / ".local" / "bin" / command))
    if not executable:
        raise RuntimeError(f"{command} komutu bulunamadı.")
    return str(Path(executable).absolute())


def _invoke(
    args: list[str],
    *,
    cwd: Path | None = None,
    prompt: str | None = None,
    timeout: int = TASK_TIMEOUT,
) -> subprocess.CompletedProcess[str]:
    stdin = {"input": prompt} if prompt is not None else {"stdin": subprocess.DEVNULL}
    command = Path(args[0]).name
    try:
        return subprocess.run(
            args,
            cwd=cwd,
            capture_output=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
            **stdin,
        )
    except subprocess.TimeoutExpired as error:
        raise RuntimeError(f"{command} {timeout} saniye içinde yanıt vermedi.") from error
    except OSError as error:
        raise RuntimeError(f"{command} başlatılamadı: {error}") from error


def _process_error(result: subprocess.CompletedProcess[str], detail: str = "") -> RuntimeError:
    command = Path(result.args[0]).name
    details = detail or result.stderr.strip() or result.stdout.strip()
    return RuntimeError(f"{command} çalıştırma hatası ({result.returncode}): {details[-1200:]}")


def _codex_catalog() -> tuple[str, list[dict]]:
    home = Path(os.environ.get("CODEX_HOME") or (Path.home() / ".codex"))
    try:
        catalogue = json.loads((home / "models_cache.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        catalogue = {}

    models = _visible_codex_models(catalogue)
    if models:
        return "Codex yerel model kataloğu", models

    result = _invoke([_executable("codex"), "debug", "models", "--bundled"], timeout=CATALOG_TIMEOUT)
    if result.returncode:
        raise _process_error(result)
    try:
        models = _visible_codex_models(json.loads(result.stdout))
    except ValueError as error:
        raise RuntimeError("Codex model kataloğu okunamadı.") from error
    if not models:
        raise RuntimeError("Codex model kataloğunda görünür model yok.")
    return "Codex ile gelen modeller (hesap erişimi doğrulanmadı)", models


def _visible_codex_models(catalogue: object) -> list[dict]:
    if not isinstance(catalogue, dict) or not isinstance(catalogue.get("models"), list):
        return []
    rows = []
    for model in catalogue["models"]:
        if not isinstance(model, dict) or model.get("visibility") != "list":
            continue
        slug = model.get("slug")
        if not isinstance(slug, str) or not slug:
            continue
        levels = model.get("supported_reasoning_levels")
        efforts = []
        if isinstance(levels, list):
            efforts = [
                level["effort"] for level in levels
                if isinstance(level, dict) and isinstance(level.get("effort"), str)
            ]
        rows.append({"model": slug, "efforts": efforts})
    return rows


def _antigravity_models(executable: str, directory: Path) -> str:
    result = _invoke([executable, "models"], cwd=directory, timeout=CATALOG_TIMEOUT)
    if result.returncode:
        raise _process_error(result)
    models = result.stdout.strip()
    if not models:
        raise RuntimeError("Antigravity model kataloğu boş döndü.")
    return models


def list_models(provider: str) -> str:
    if provider == "codex":
        title, models = _codex_catalog()
        lines = [title]
        for option in models:
            slug = option["model"]
            efforts = option["efforts"]
            lines.append(f"{slug} ({', '.join(efforts)})" if efforts else slug)
        return "\n".join(lines)
    if provider == "antigravity":
        with tempfile.TemporaryDirectory(prefix="orchestra-agy-models-") as temporary:
            return _antigravity_models(_executable(provider), Path(temporary))
    raise RuntimeError(f"Bilinmeyen sağlayıcı: {provider}")


def model_options(provider: str) -> list[dict]:
    if provider == "codex":
        return _codex_catalog()[1]
    if provider == "antigravity":
        models = []
        for line in list_models(provider).splitlines():
            match = re.search(r"\s\(([^\s()]+)\)$", line.strip())
            if match:
                models.append({"model": match[1], "efforts": ["low", "medium", "high", "xhigh", "max"]})
        if not models:
            raise RuntimeError("Antigravity model kataloğunda model kimliği bulunamadı.")
        return models
    raise RuntimeError(f"Bilinmeyen sağlayıcı: {provider}")


def run_task(task: dict, workspace: Path, prompt: str) -> str:
    provider = task["provider"]
    if provider == "codex":
        return _run_codex(task, workspace, prompt)
    if provider == "antigravity":
        return _run_antigravity(task, workspace, prompt)
    raise RuntimeError(f"Bilinmeyen sağlayıcı: {provider}")


def _run_codex(task: dict, workspace: Path, prompt: str) -> str:
    with tempfile.TemporaryDirectory(prefix="orchestra-codex-") as temporary:
        final_message = Path(temporary) / "response.txt"
        sandbox = "workspace-write" if task.get("write", False) else "read-only"
        args = [
            _executable("codex"), "exec", "-c", 'approval_policy="never"', "--skip-git-repo-check",
            "--disable", "multi_agent", "--disable", "multi_agent_v2",
            "--model", task["model"], "--sandbox", sandbox,
            "--output-last-message", str(final_message),
        ]
        if task.get("effort"):
            args.extend(["-c", f'model_reasoning_effort={json.dumps(task["effort"])}'])
        result = _invoke([*args, "-"], cwd=workspace, prompt=prompt)
        if result.returncode:
            raise _process_error(result)
        try:
            response = final_message.read_text(encoding="utf-8").strip()
        except OSError as error:
            raise RuntimeError("Codex sonuç dosyası okunamadı.") from error
        if not response:
            raise RuntimeError("Codex boş sonuç döndürdü.")
        return response


def _copy_selected_files(files: list[str], workspace: Path, directory: Path) -> None:
    workspace = workspace.resolve()
    for filename in files:
        relative = Path(filename)
        try:
            if relative.is_absolute() or ".." in relative.parts:
                raise ValueError("invalid relative path")
            source = (workspace / relative).resolve(strict=True)
            if not source.is_relative_to(workspace) or not source.is_file():
                raise ValueError("expected a workspace file")
            destination = directory / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, destination)
        except (OSError, ValueError, RuntimeError) as error:
            raise RuntimeError(f"Antigravity için dosya kopyalanamadı: {filename}") from error


def _run_antigravity(task: dict, workspace: Path, prompt: str) -> str:
    if task.get("write", False):
        raise RuntimeError("Antigravity görevleri inceleme modunda çalışır.")
    with tempfile.TemporaryDirectory(prefix="orchestra-agy-") as temporary:
        directory = Path(temporary)
        _copy_selected_files(task.get("files", []), workspace, directory)
        executable = _executable("antigravity")
        model = task["model"]
        models = _antigravity_models(executable, directory)
        if not re.search(rf"(?<![\w.-]){re.escape(model)}(?![\w.-])", models):
            raise RuntimeError(f"Antigravity model kataloğunda bulunamadı: {model}")
        args = [
            executable, "--model", model, "--mode", "plan", "--sandbox",
            "--output-format", "json", "--print-timeout", "14m",
        ]
        if task.get("effort"):
            args.extend(["--effort", task["effort"]])
        result = _invoke([*args, "-p", prompt], cwd=directory)
        try:
            payload = json.loads(result.stdout)
        except ValueError as error:
            if result.returncode:
                raise _process_error(result) from error
            raise RuntimeError("Antigravity çıktısı JSON olarak okunamadı.") from error
        if not isinstance(payload, dict):
            raise RuntimeError("Antigravity JSON çıktısı beklenen yapıda değil.")
        status = payload.get("status")
        if result.returncode or status != "SUCCESS":
            detail = payload.get("error") or (status if status != "SUCCESS" else "")
            raise _process_error(result, str(detail) if detail else "")
        response = payload.get("response")
        if not isinstance(response, str) or not response.strip():
            raise RuntimeError("Antigravity boş sonuç döndürdü.")
        return response.strip()
