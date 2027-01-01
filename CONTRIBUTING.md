# Contributing

Read [AGENTS.md](AGENTS.md) first. Its safety rules apply to every change, whether a person or an AI
assistant wrote it. Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).

- **Catalog entries:** follow the [catalog guide](catalog/README.md).
- **Code:** keep changes small, add tests for new behavior, and run the commands in the
  [README](README.md#test).
- **New kinds of system change:** open an issue first. Describe the supported Windows API, the
  affected versions and the way back.

ReWin does not accept changes that:

- run scripts or commands from the catalog
- act without a new confirmation from the user
- add telemetry, accounts or background tasks
- weaken Windows security features

Changes to `planner`, `executor`, `winget` or `platform` need an extra security review.