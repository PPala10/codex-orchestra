---
name: antigravity-delegation
description: Use when running in Codex and the user or an active Orchestra assignment asks to consult Google Antigravity, get an Antigravity second opinion or code review, or delegate a scoped analysis to a particular Antigravity model through agy.
---

# Delegate analysis to Antigravity

Use the official Antigravity CLI as a subagent for a specific task. An explicit Antigravity request, invocation of this skill, or an active Orchestra role assignment targeting `antigravity` authorizes the stated delegation within the supplied scope. A generic second-opinion request does not authorize sending context to Antigravity. Use the unmodified CLI through its supported agent interface and keep account credentials in the native sign-in flow. [Google's supported use](https://antigravity.google/docs/faq#can-i-use-antigravity-cli-headless-mode-from-another-harness-or-share-accounts)

1. Define the question, authorized inputs, and expected response. Set `delegate_script` to the absolute path of `scripts/delegate.sh` next to this `SKILL.md` and invoke it from the workspace root. Pass only authorized workspace-relative files. Exclude credentials, secrets, and unrelated repository data. The runner requires Bash 3.2+, `jq`, and `realpath`. Ask for analysis, findings, or recommendations. Apply any requested changes in Codex after checking the findings.
2. The runner looks for `agy` on PATH and then at `~/.local/bin/agy`. Use `bash "$delegate_script" models` to inspect available model slugs. When the user asks for a particular model, pass its exact slug using `--model`. The CLI rejects unavailable models. When the user leaves the choice open, use the CLI default.
3. Run `bash "$delegate_script" run` with a timeout, optional conversation ID, explicit `--file` inputs and a prompt after `--`. The runner applies `--mode plan --sandbox --output-format json`, stages inputs in a fresh temporary working directory, and cleans it up on exit. Pass the prompt as a literal argument. Keep the session's permissions in force. [Headless mode](https://antigravity.google/docs/cli/headless/)
4. The runner succeeds only when the CLI exits successfully and emits one valid JSON object with `status` equal to `SUCCESS` and a nonblank `response` string. It preserves that JSON on stdout and surfaces CLI stderr or a JSON error on failure. Verify material claims against the available evidence, and attribute Antigravity's findings. Use `usage` for run token counts when requested. Google-account runs use the signed-in account's Antigravity quota, which `agy usage` reports. [Antigravity plans](https://antigravity.google/docs/plans)
5. For a scoped follow-up, resume with `--conversation` and the exact `conversation_id` from that task. Keep the same model selector when the user specified one. On failure, use stderr and the JSON `error` to distinguish sign-in, network, model, quota, and timeout issues. Report any blocker that remains within the session's permissions. For sign-in, direct the user to the interactive `agy` login flow.

## Example

Set `delegate_script` to this skill's `scripts/delegate.sh` path. Run from the workspace root containing the authorized `review.patch`. Populate `antigravity_model_slug` with the exact model slug from `bash "$delegate_script" models`. Omit `--model` when the user leaves the choice open.

```sh
bash "$delegate_script" run --model "$antigravity_model_slug" \
  --timeout 2m --file review.patch -- \
  'Review only review.patch for correctness regressions. Return findings with file and line references. Read only.'
```
