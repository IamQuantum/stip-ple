# Start here

This folder is the starting point of the stip·ple repository: the approved design, the roadmap, a detailed plan for Milestone 1, the design references, and a `CLAUDE.md` that tells Claude Code the rules (including: no AI attribution anywhere, you make the commits). There is no app code yet; Milestone 1 creates it.

## 1. Put it in place

Extract the zip to a short path without spaces, for example `C:\dev\stip-ple`.

## 2. Install the tools (once)

Open PowerShell and run:

```
winget install Git.Git
winget install OpenJS.NodeJS.LTS
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Close and reopen PowerShell, then check: `git --version`, `node --version`, `rustc --version`. WebView2 already comes with Windows 11.

## 3. Make it your repository

```
cd C:\dev\stip-ple
git init -b main
git add -A
git commit -m "Design, roadmap and Milestone 1 plan"
```

Create an empty repository called `stip-ple` on GitHub (no README, no licence; they're already here), then:

```
git remote add origin https://github.com/<your-username>/stip-ple.git
git push -u origin main
```

`README.md` says MIT licence. If you keep MIT, add a `LICENSE` file from GitHub's "Add file → Create new file → LICENSE" template.

## 4. Open it in Claude Code

In PowerShell:

```
irm https://claude.ai/install.ps1 | iex
```

Open a new PowerShell window, check `claude --version`, then:

```
cd C:\dev\stip-ple
claude
```

Sign in with your Claude subscription when asked. The repository's `.claude/settings.json` already turns off Claude Code's commit and pull-request attribution lines and makes it ask before any `git commit` or `git push`. Optional but recommended: install the superpowers plugin inside Claude Code, which has the planning and plan-running skills these plans were written for.

Then say:

> Read CLAUDE.md, then carry out docs/superpowers/plans/2026-12-20-stip-ple-m1-foundation.md task by task. Stop after each task so I can review and commit.

## 5. Set up KDE Connect (needed from Milestone 7)

Steps are in `docs/kde-connect-setup.md`. Doing it now does no harm.

## After Milestone 1

Use the bar for a day. Then ask Claude Code: "Write the implementation plan for Milestone 2 of the roadmap, using the writing-plans skill." Repeat for each milestone.
