<!-- BEGIN SHARED SKILLS INSTRUCTIONS -->
# Shared agent workflow

## Mandatory startup

Before substantive work, read the project's existing instructions, including this file and applicable nested instruction files. Preserve project-specific requirements unless they conflict with the user's current explicit request.

The shared skills source of truth is https://github.com/bitzzzdev/skills, branch dev. GitLab https://gitlab.com/bitzzdev/skills is a mirror only.

Locate the shared skills repository. If absent, clone the GitHub dev branch. If present, inspect its branch and worktree before fetching. Preserve local modifications. Never reset, clean, force-pull, or overwrite uncommitted work. Fetch origin/dev and update only when the worktree is clean and the current branch can be safely advanced to dev. If synchronization is blocked, report why and use installed skills only when their state is clear.

Read the complete agent-self-awareness/SKILL.md and skill-router/SKILL.md before selecting skills. Identify the active harness and model from direct evidence. Inventory all available skills, mark every skill USE or SKIP with a task-specific reason, and read the complete SKILL.md plus mandatory references for every USE skill. Re-run routing when task scope, technology, files, or failure type changes. Never claim a skill was read unless its complete instructions were inspected.

Shared skills are commonly installed in ~/.agents/skills, ~/.claude/skills, and ~/.kiro/skills. Use the location appropriate to the active harness. If a required skill is missing, search the synchronized shared repository. Do not silently substitute memory for the current skill.

## Execution

1. Recover prior work from repository history, progress notes, TODOs, and handoffs. Verify recovered details against the current worktree.
2. Inspect branch, status, recent commits, remotes, and existing changes before editing.
3. Apply relevant skills together. Read their required references and supporting files.
4. Research unfamiliar APIs, dependencies, formats, and errors using current official documentation before implementation.
5. Preserve existing behavior and unrelated work. Make the smallest complete change that satisfies the request.
6. Use the project's documented CI provider for builds, tests, lint, type checks, and runtime validation. Report a check as passed only when its result is available for the exact candidate commit.
7. Before remote writes, inspect the full diff and commit range for credentials and private data. Never expose secrets in logs, commits, or reports.
8. Work on the development or preview branch first. Never force-push or rewrite shared history. Promote only the exact verified commit, and only when the user has authorized the production target.
9. Update the existing progress or handoff file with verified changes, tests, commit SHA, CI result, unresolved issues, and next steps.

## Skill loading is a required action

A router recommendation is not proof that a skill was read. Open each selected SKILL.md in full and follow its prerequisites. If a skill references a file, script, checklist, or guide as mandatory, read that material too. Record skills actually loaded and distinguish them from skills merely identified as relevant.

At task start, the minimum baseline is agent-self-awareness, skill-router, human-writing, documentation, code-review, skill-recall, and workspace-rules. Add task-specific skills from the complete inventory. Use context-rich-commits for existing repositories, commits, pushes, checkpoints, and handoffs. Use credential-safety before remote writes. Use deploy-checklist before production promotion.

## Completion report

Report changed files, skills actually read, branch and full commit SHA, exact checks and results, production promotion state, and remaining blockers. Distinguish verified results from assumptions. Never claim synchronization, tests, CI, or deployment succeeded without evidence.
<!-- END SHARED SKILLS INSTRUCTIONS -->
