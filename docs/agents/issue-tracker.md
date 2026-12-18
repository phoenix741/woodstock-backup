# Issue tracker: Gitea

Issues and specs for this repo live as issues on https://gogs.shadoware.org (a Gitea instance).
Use the `mcp__gitea__*` tools with `owner: ShadowareOrg`, `repo: woodstock-backup`.
Do not use `gh` or `tea`. The GitHub repository linked from the website is not the tracker.

## Conventions

- **Create**: `issue_write` (`method: create`, `title`, `body`, `labels`).
- **Read**: `issue_read` with `method: get`, then `get_comments`.
- **List**: `list_issues` (`type: issues`, `state: open`, optional `labels`); paginate with `page`.
- **Comment**: `issue_write` (`method: add_comment`).
- **Labels**: `issue_write` (`method: add_labels` with `labels` / `remove_label` with `label_id`).
- **Close**: comment first if needed, then `issue_write` (`method: update`, `state: closed`).
- **Titles**: written in French, usually prefixed `[FEATURE]`, `[PERF]` or `[BUG]`.
- **Category labels**: `bug`, `enhancement`.

## Pull requests as a triage surface

**PRs as a request surface: no.**

## When a skill says "publish to the issue tracker"

Create a Gitea issue.

## When a skill says "fetch the relevant ticket"

Read it as in **Read** above.

## Wayfinding operations

Used by `/wayfinder`. The map is one issue; its tickets are child issues.

- **Map**: an issue labelled `wayfinder:map` holding Notes / Decisions-so-far / Fog.
- **Child ticket**: no sub-issues here. Add it to a task list in the map body and put
  `Part of #<map>` at the top of its body. Label `wayfinder:<type>`
  (`research` / `prototype` / `grilling` / `task`). Create missing labels with `label_write` (`method: create_repo_label`, `color` required).
- **Blocking**: native dependencies, `issue_write` (`method: add_dependency`,
  `dependency_type: blocked_by`, `related_issue_number`). Read with `issue_read`
  (`method: get_blocked_by`).
- **Frontier**: open children of the map with no open blocker and no assignee; first in map order wins.
- **Claim**: `issue_write` (`method: update`, `assignees`), the session's first write.
- **Resolve**: comment the answer, close the issue, then add a pointer to the map's Decisions-so-far.
