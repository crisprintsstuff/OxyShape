# Working on OxyShape

OxyShape is a local SDF modeling companion to OxyBrush. Start with the
[contribution guide](CONTRIBUTING.md), [roadmap](docs/ROADMAP.md), and
[design guide](docs/DESIGN.md).

- Work on a focused branch, sign off each commit with `git commit -s`, and
  open a pull request against `main`. A maintainer merges, tags, and publishes.
- Document substantial modeling, interchange, or workflow changes in
  [RFCs](docs/rfcs/). Take established Oxy suite tools and behavior as the
  reference for native menus, window controls, and releases.
- Share the SDF engine and renderer through compatible OxyBrush crates.
  Keep recipe evaluation, project I/O, and baking independent of the desktop
  window. Compare CPU, ray-marched, and baked results when changing fields or
  Boolean semantics.
- Keep the editable recipe authoritative. Make edits undoable and write
  projects atomically. Verify that older recipes reopen, and use explicit
  actions to bake or hand off geometry.
- Keep editor data local. Use original artwork and fixtures, compatible
  dependencies, and documented public references. Follow the
  [clean-room guide](docs/CLEAN_ROOM.md).
- Run the locked checks and package rehearsals in
  [CONTRIBUTING.md](CONTRIBUTING.md). Exercise desktop changes on a display.
  Report which platforms, file round trips, and performance cases ran.
- Update the README and changelog for user-facing changes. Keep package
  names, release notes, versions, and checksums aligned.
- After verifying a published release, include the copy-ready Discord
  post in your reply as described in the [release checklist](CONTRIBUTING.md#releases).
  The maintainer posts it.
