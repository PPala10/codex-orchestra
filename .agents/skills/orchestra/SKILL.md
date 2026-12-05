---
name: orchestra
description: Use when the user explicitly selects Orchestra to assign providers, models, or reasoning effort to tasks, or when the terminal supplies saved Orkestra role assignments.
---

# Orchestra

Apply model assignments to tasks in the current conversation. Keep the original request and its scope. For a standalone assignment request, report the assignments and stop. For saved assignments attached to a work request, pass them to the session's normal delegation tools when that work calls for delegation. This skill never creates or previews a plan or launches the Orkestra plan runner.

| Role | Work |
| --- | --- |
| `reasoning` | Analysis, ideation, and evaluating options |
| `execution` | Implementation, editing, and other hands-on work |
| `debugging` | Diagnosing bugs and failures |
| `testing` | Running tests and verifying behavior |
| `research` | Finding, checking, and synthesizing sources |
| `image_generation` | Creating or editing images with an image-generation tool |

Use only the roles relevant to the request. A task-specific selection overrides its saved role selection. Honor the specified provider, exact model, and effort. For unassigned roles, follow the session's model conventions. If the terminal indicates low Codex quota, prefer Antigravity only for compatible unassigned review tasks.

Check that the selected provider has the tools the task requires. Research that needs external sources requires source access, and image generation requires an image-generation tool. Keep project edits on Codex. If the selected provider, model, effort, or tool is unavailable, report the limitation and keep the recorded assignment.

When the user explicitly asks to change model assignments in an existing file, edit only the requested assignments. When the user asks to see available models, resolve this skill's real path and use the checkout's `orkestra models codex` or `orkestra models antigravity`. If the skill opens without a request or saved assignments, ask which task or role they want to assign.
