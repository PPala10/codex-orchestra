# Orchestra

Create a task plan from the terminal, assign a provider and model to each role or subtask, and collect the results in one place. Tasks run across **Codex CLI**, **Antigravity (`agy`)**, and **OpenCode (`opencode`)**.

## Quick Start

Clone the repository and run the commands below from the repository root (Python 3.10+ required):

- **Codex** tasks use the `codex` CLI signed in with your ChatGPT account.
- **Antigravity** tasks use the `agy` CLI signed in with your Antigravity account.
- **OpenCode** tasks use the `opencode` CLI (dedicated to the `execution` role, using the models available in your local `opencode models` catalog).

```sh
./orkestra plan plan.json 'Inspect the project and suggest priority improvements'
./orkestra models codex
./orkestra models antigravity
./orkestra models opencode
./orkestra configure plan.json
./orkestra run plan.json --dry-run
./orkestra run plan.json -j 2
```

- `plan` inspects the workspace read-only while breaking your goal into subtasks. By default it targets the current directory; pass `--workspace DIR` to target another project. Planning defaults to `gpt-6.2-astra`, uses your saved `reasoning` Codex role when `--role-models` is supplied, and can always be overridden with `--model MODEL`. Use `./orkestra new sample.json` to generate a starter plan.
- `configure` interactively edits each task's provider and model (press Enter to keep the current value).
- `run --dry-run` previews task routing, read/write mode, dependencies, and Antigravity file inputs without invoking any model.
- `run` saves task outputs and a `summary.json` under `.orkestra/runs/` next to the plan file.

## Native `/orchestra` Command in Codex

Build the patched local Codex CLI (based on Codex `0.173.0`) to get a native `/orchestra` TUI panel. On macOS this requires Git, `rustup` (Rust 1.99.1), Xcode Command Line Tools, and internet access on the first build. The first build clones Codex upstream, syncs workspace lockfile versions, and installs the binary under `.orkestra/native/codex`.

```sh
./codex-orchestra --build
./codex-orchestra
```

Type `/orchestra` and press Enter inside Codex to open the role-model panel. Assign providers, models, and reasoning effort to **Reasoning**, **Execution**, **Debugging**, **Testing**, **Research**, and **Image Generation**. Navigate with arrow keys, press Enter to select, and Esc to close. Rust panel sources live in `native/`. `./codex-orchestra` opens the Orchestra directory by default; pass `-C DIR` to open another project.

### Persistent Role Models & Provider Scope

Choose a role, then pick a provider, model, and effort level. Model catalogs are read live from the installed `codex`, `agy`, and `opencode` CLIs:

| Provider | CLI | Supported Roles | Notes |
| --- | --- | --- | --- |
| **Codex CLI** (`codex`) | `codex exec` | All roles | Supports read-only and workspace-write tasks plus effort selection |
| **Antigravity CLI** (`agy`) | `agy -p` | All except `execution` | Plan/read-only mode; disabled for file-writing execution |
| **OpenCode CLI** (`opencode`) | `opencode run` | `execution` only | Lists models from `opencode models` with no effort prompt; supports file editing (`--auto`) |

Selecting **Kaydet** (Save) persists your role assignments to Codex user settings and applies them to future sessions. To clear a role, open it, choose **Atamayı kaldır**, and save. Any explicit model specified in a prompt overrides the saved role assignment.

### Auto-Pause on `/model`

On both Codex and Antigravity (`agy`), switching to a single model with `/model` after enabling Orchestra automatically pauses Orchestra so subsequent turns run purely on that selected model:

- **In Codex:** `/model` pauses Orchestra without erasing your saved roles. Open `/orchestra` and save again to resume.
- **In Antigravity (`agy`):** `agy` uses an independent profile (`~/.orkestra/agy-orchestra.json`) that is off by default. Switching models via `/model` pauses it until you invoke `/orchestra` again.

## Bidirectional Orchestra from Antigravity (`agy`)

Antigravity sessions keep an independent Orchestra profile separate from Codex. To enable Orchestra and cross-provider delegation from both Codex and Antigravity (Antigravity delegation from Codex, Codex delegation from Antigravity, and OpenCode delegation from both), symlink the bundled skills into `~/.agents/skills`:

```sh
mkdir -p "$HOME/.agents/skills"
for skill in orchestra antigravity-delegation codex-delegation opencode-delegation; do
  target="$HOME/.agents/skills/$skill"
  if [[ ! -e "$target" && ! -L "$target" ]]; then
    ln -s "$(pwd -P)/.agents/skills/$skill" "$target"
  fi
done
```

Manage Antigravity's independent role profile from the terminal with `orkestra roles`:

```sh
./orkestra roles show
./orkestra roles set execution opencode opencode/big-pickle
./orkestra roles set execution codex gpt-5.4 --effort high
./orkestra roles set reasoning antigravity gemini-4-neon-high
./orkestra roles pause --reason model
./orkestra roles resume
./orkestra roles clear
```

## Using Orchestra in Codex

All four bundled skills live under `.agents/skills/`:

- `orchestra` (`.agents/skills/orchestra/SKILL.md`) applies provider, model, and effort assignments across roles.
- `antigravity-delegation` (`.agents/skills/antigravity-delegation/SKILL.md`) delegates scoped analysis to Antigravity through its isolated runner, `.agents/skills/antigravity-delegation/scripts/delegate.sh`.
- `codex-delegation` (`.agents/skills/codex-delegation/SKILL.md`) delegates scoped work to Codex from Antigravity.
- `opencode-delegation` (`.agents/skills/opencode-delegation/SKILL.md`) delegates implementation work to OpenCode.

In Codex, select `orchestra` from `/skills` or write `$orchestra ...` to apply task-specific overrides. Use `/orchestra` to save persistent role models. The delegation skills can also be invoked directly: `$antigravity-delegation ...` runs the standalone `scripts/delegate.sh` runner, which stages only the explicitly listed workspace-relative `--file` inputs in an isolated temporary working directory. Follow up on a task with `--conversation <conversation_id>` to resume the same Antigravity session.

## Using `/orchestra` in Any Project

After building `./codex-orchestra --build` and symlinking the skills above, install a global symlink so you can launch `codex-orchestra` from any project directory:

```zsh
mkdir -p "$HOME/.local/bin"
orchestra_command="$HOME/.local/bin/codex-orchestra"
if [[ ! -e "$orchestra_command" && ! -L "$orchestra_command" ]]; then
  ln -s "$(pwd -P)/.orkestra/native/codex" "$orchestra_command"
else
  printf '%s\n' "Target already exists: $orchestra_command"
fi
```

Ensure `~/.local/bin` is on your `PATH` (add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc` if needed). To invoke the Orchestra-enabled build with the plain `codex` command in interactive shells, add this function to `~/.zshrc`:

```zsh
codex() {
  "$HOME/.local/bin/codex-orchestra" "$@"
}
```

Reload with `source ~/.zshrc`, then run `codex` or `codex-orchestra` inside any repository and type `/orchestra`. Subprocesses spawned by Orchestra continue to use the `codex` executable resolved from `PATH`.

## Task Plan Reference

`workspace` is resolved relative to the plan file. Each entry in `tasks` contains `id`, `provider`, `model`, and `prompt`:

- `provider`: `codex`, `antigravity`, or `opencode`.
- `depends_on`: list of task IDs that must finish first. Dependency outputs are injected as context into downstream prompts, even across different providers.
- `effort`: optional reasoning effort supported by the selected provider and model (not supported for `opencode`; optional for Antigravity models whose display name already pins an effort).
- `write`: set `true` for tasks that edit workspace files (supported by `codex` and `opencode`; write tasks run exclusively without concurrent siblings).
- `files`: Antigravity-only list of workspace-relative files copied into an isolated temporary directory for read-only review.
- `role`: optional role tag (`reasoning`, `execution`, `debugging`, `testing`, `research`, `image_generation`). Tasks using `opencode` with a `role` must use `execution`.

Independent read-only tasks run up to 2 at a time by default; override concurrency with `-j N`.
