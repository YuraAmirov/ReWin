---
name: Catalog entry
about: Add or change an app in the catalog
labels: catalog
---

Read [catalog/README.md](../../catalog/README.md) first.

**App and feature**

**Checklist**

- [ ] `package_id` checked with `winget show --id <id> --exact --source winget`
- [ ] `license_spdx` and `license_note` checked in the project's own license file
- [ ] `software_type` checked (a public repository is not automatically open source)
- [ ] `elevation` checked in the winget manifest
- [ ] `notes` read from the installer script or package files (startup entries, menus, shortcuts, PATH)
- [ ] `install_options` each have a fixed argument in `src/install_options.rs`
- [ ] `last_reviewed` set to the day I checked
- [ ] `cargo test` passes

**Sources**

Links to the project, license, and winget manifest.
