## Summary

What changed and why.

## Checklist

- [ ] `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, and `cargo test --all --locked` pass
- [ ] New behavior has tests
- [ ] No telemetry, accounts, or background tasks added
- [ ] Nothing runs without a new confirmation from the user ([AGENTS.md](../AGENTS.md))
- [ ] Catalog changes follow [catalog/README.md](../catalog/README.md)
- [ ] For changes to `planner`, `executor`, `winget`, or `platform`: I have asked for the extra security review
