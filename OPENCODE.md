<!-- BEGIN SHARED SKILLS INSTRUCTIONS -->
# OpenCode workspace rules

OpenCode automatically discovers the workspace-root AGENTS.md and applicable nested AGENTS.md files. This file is a dedicated supplement; the root AGENTS.md remains the canonical bootstrap.

Before any substantive task:
1. Read AGENTS.md and this file.
2. Read agent-self-awareness/SKILL.md and skill-router/SKILL.md from the synchronized shared skills repository.
3. Inventory all skills and record USE or SKIP with task-specific reasons. Read complete SKILL.md files and mandatory references for every USE skill.
4. Inspect git status, branch, remotes, recent commits, progress notes, and handoffs before editing.
5. Preserve all uncommitted work. Do not reset, clean, force-pull, or overwrite unrelated files.
6. Verify unfamiliar OpenCode features and configuration against https://opencode.ai/docs/ before using them.

OpenCode agent profiles belong in .opencode/agents/*.md. Do not confuse those executable agent definitions with this project-instruction supplement. Do not invent or change model/provider settings unless explicitly requested.

When the OpenCode Agent Skills Sync plugin is installed, treat its
[SHARED SKILLS UPDATE REQUIRED] prompt as an immediate instruction update.
Stop the stale plan, inspect and preserve local skills-repository changes,
synchronize from GitHub dev, refresh installed skills, rerun skill-router,
update skill-recall, and resume the original task. Do not dismiss the notice
or ask whether to perform routine synchronization.

The plugin checks the local shared skills clone against GitHub dev. It
interrupts active sessions after detecting missing remote commits and sends
an update prompt. Idle sessions receive the notice with their next user
prompt. The plugin never changes the skills checkout itself. Configure its
repositoryPath to the local clone as described in opencode-plugin/README.md.
<!-- END SHARED SKILLS INSTRUCTIONS -->
