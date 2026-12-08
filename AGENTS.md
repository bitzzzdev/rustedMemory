<!-- BEGIN SHARED SKILLS INSTRUCTIONS -->
# Shared agent workflow

This file is the workspace-wide bootstrap for agents that discover AGENTS.md. Read it before substantive work. Read the dedicated root guide for the active harness when one is listed below.

## Mandatory startup

1. Read the project's existing instructions, including applicable nested instruction files and RULES.md. Preserve project-specific requirements unless they conflict with the user's current explicit request.
2. Identify the active harness and model from direct evidence. Never guess.
3. Synchronize the shared skills repository from GitHub https://github.com/bitzzzdev/skills, branch dev. GitLab https://gitlab.com/bitzzdev/skills is a mirror only. Preserve local changes and never reset or force-pull.
4. Read agent-self-awareness/SKILL.md and skill-router/SKILL.md completely. Inventory every available skill, mark each USE or SKIP with a task-specific reason, then read every selected SKILL.md and its mandatory references in full.
5. Inspect repository status, branch, remotes, recent commits, progress notes, TODOs, and prior-agent handoffs before editing.
6. Load the task-specific skills and follow their prerequisites. Re-run routing when task scope, technology, files, or failure type changes.

## Agent-specific root guides

Read the matching supplement as well as this file:
- OpenCode: OPENCODE.md
- Codex: CODEX.md
- GitHub Copilot: COPILOT.md
- Cursor: CURSOR.md
- Kiro: KIRO.md
- Claude Code: CLAUDE.md is loaded as its native project instruction file.
- Gemini CLI: GEMINI.md is loaded as its native context file.

Native discovery locations are installed separately where each agent expects them. A supplemental root file is not assumed to be auto-discovered unless the native instruction file tells the agent to read it.

## Execution

- Research unfamiliar APIs, dependencies, formats, and errors using current official documentation before implementation.
- Preserve existing behavior, user work, and unrelated changes. Make the smallest complete change.
- For every new or modified software project, ensure automated CI exists and covers the actual deliverable. Map every public command, exported function, API route, user-facing feature, and important state transition to automated functional tests.
- For CLI software, exercise every command, subcommand, flag, alias, invalid argument, exit code, output contract, and meaningful option combination. Add a safe read-only self-test or doctor command when it fits the product.
- For GUI, web, desktop, and mobile software, provide a non-interactive CLI test runner or headless harness using browser, API, emulator, simulator, or integration tooling. Do not add meaningless CLI flags to GUI-only software.
- Run builds, installs, tests, type checks, lint checks, and runtime checks through the project's configured CI. For this skills repository, GitHub Actions on dev is authoritative; never use GitLab pipeline status as validation evidence.
- Before remote writes, inspect the full diff and commit range for credentials and private data.
- Routine commits and pushes to the configured development branch are pre-authorized. Do not ask for confirmation before pushing completed work. For the shared skills repository, push GitHub dev first and mirror to GitLab after GitHub Actions passes.
- After every push, monitor GitHub Actions for the exact SHA, inspect every required job, and repair failures until checks pass or a genuine external blocker is established. Before every repair, read error-docs-lookup and search the web for the exact error, then open official versioned documentation.
- Never force-push or rewrite shared history. Promote only the exact verified commit after explicit user authorization.
- Update the progress or handoff file with verified changes, tests, full commit SHA, CI result, unresolved issues, and next steps.

## Skill loading is a required action

A router recommendation is not proof that a skill was read. Open each selected SKILL.md in full and follow its prerequisites. Read every mandatory reference, script, checklist, and guide. Never claim a skill was read unless its complete instructions were inspected.

## Completion report

Report changed files, skills actually read, branch and full commit SHA, exact checks and results, production promotion state, and remaining blockers. Separate verified results from assumptions. Never claim synchronization, tests, CI, or deployment succeeded without evidence.
<!-- END SHARED SKILLS INSTRUCTIONS -->
