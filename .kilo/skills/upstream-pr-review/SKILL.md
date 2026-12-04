---
name: upstream-pr-review
description: Check upstream (lobomfz/VIctory-xmem) open PRs authored by cerealfordinner, read review comments and CI status, and address any actionable feedback (code fixes, PR description updates, response comments). Use when asked to check on our upstream PRs or triage review feedback.
---

# Upstream PR Review Skill

## When to use
- User asks to check on our open upstream PRs
- User asks to triage review feedback or comments on upstream PRs
- User asks to address reviewer comments on our upstream PRs

## Configuration
- **Upstream repo:** `lobomfz/VIctory-xmem`
- **Fork repo:** `cerealfordinner/victory-xmem-hw-rt`
- **Author:** `cerealfordinner`
- **Local repo:** `/home/cerealfordinner/Games/victory-xmem-cerealfordinner`

## Workflow

### Step 1: Fetch open PRs
```bash
gh pr list --repo lobomfz/VIctory-xmem --author cerealfordinner --state open --json number,title,headRefName,updatedAt,url
```

### Step 2: For each open PR, gather review context
For each PR number N:
```bash
gh api repos/lobomfz/VIctory-xmem/pulls/N/reviews --jq '.[].state'
gh api repos/lobomfz/VIctory-xmem/issues/N/comments --jq '.[] | {author: .user.login, created: .created_at, body: .body}'
gh pr checks N --repo lobomfz/VIctory-xmem
```

### Step 3: Triage and address

For each PR, examine the comments/reviews and determine if there is actionable feedback:

**Actionable items:**
- Code bugs reported by reviewers → fix in the branch, commit, push
- Reviewer asks for description/documentation changes → update PR body
- Reviewer asks a question → respond with a comment
- CI failures → investigate and fix
- Suggested code changes → apply if correct, otherwise respond explaining why not

**For each actionable item:**
1. Check out the PR branch: `git checkout <branch-name>`
2. Make the fix locally
3. Commit with a clear message
4. Push to origin: `git push origin <branch-name>`
5. Post a response comment on the PR summarizing what was addressed
6. If the description needs updating: `gh pr edit N --repo lobomfz/VIctory-xmem --body-file <file>`

### Step 4: Report
Summarize what was found and what was done for each PR. If nothing needs addressing, say so.

## Rules
- Never force-push or rewrite history on PR branches
- Always verify builds pass before pushing fixes
- Respond to reviewer comments with the human-writing skill style (specific, direct, no AI filler)
- If a reviewer's suggestion is incorrect, explain why rather than blindly applying it
- If a comment is purely informational (e.g., "looks good"), no action needed
- Leave PRs in a state where the reviewer can see the response (post a comment even if just acknowledging)
- Check that the branch is up to date with upstream/main before making changes; rebase if needed
