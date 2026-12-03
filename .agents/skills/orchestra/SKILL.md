---
name: orchestra
description: Use when the user explicitly asks to plan, assign models to, preview, or run a Codex and Antigravity orchestration workflow.
---

# Orchestra

Resolve the path of this `SKILL.md`, following symlinks. The launcher is `orkestra` in the checkout root, three directories above the skill directory. Use the quoted absolute launcher path in the commands below and run them from the user's working directory. The README beside the launcher documents the plan schema. Pass the plan path as one quoted argument.

- **Draft.** Use the current Codex conversation to split the goal into tasks and write a new `orchestra-plan.json` in the current directory unless the user gives a different destination. Choose a fresh name if the file exists. Set `workspace` to the requested project, defaulting to the current directory. Give each task a stable ID, concrete scope, expected output, and any dependencies. Apply the user's model selections. For unassigned tasks, use Codex and the user's model conventions. Run `orkestra run PLAN --dry-run` and show the task IDs, assigned models, and the plan path so the user can change individual assignments.
- **Assign.** Update the requested tasks in the existing plan, keeping their IDs, scope, and dependency order. Accept provider and exact model slug. Use `orkestra models codex` or `orkestra models antigravity` when the user requests choices or the slug needs resolving. Antigravity handles review and analysis. Keep project edits on Codex, using `write: true` for an edit task. Antigravity receives the files named in its task and the responses of its dependencies. Include only inputs scoped for that handoff. Preview the updated plan.
- **Run.** When the user asks to execute, preview with `orkestra run PLAN --dry-run`, then run the selected plan with `orkestra run PLAN`. Report task outcomes and the printed results directory. If a provider is unavailable, report its error and preserve the chosen model. If the CLI cannot run under the session's permissions, give the exact terminal command for the saved plan.

A request to draft or assign models ends with the preview. If the user opens the skill without a goal or plan, ask whether to draft a plan or open an existing one.
