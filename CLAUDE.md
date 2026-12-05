# spectra

## Agent skills

### Issue tracker

Issues tracked in GitHub Issues (`prismicstudio/spectra`) via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: root `GLOSSARY.md` + `docs/adr/`. See `docs/agents/domain.md`.

### Pull requests

PR titles follow Conventional Commits, like the commit messages: `type(scope)!: summary` (e.g. `feat(core): …`, `fix: …`). Use the dominant type of the branch, and `!` when any commit is breaking. Write the summary in lowercase, glossary terms included (`period returns`, not `Period Returns`); capitalize only abbreviations and product or brand names (`EODHD`, `Yahoo`).
