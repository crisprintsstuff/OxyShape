# Contributing to OxyShape

## Development

Install Rust through rustup. The repository pins the toolchain used for
development and CI. On Linux use a working X11 or Wayland session with
graphics drivers. Linux CI installs these native libraries:

```bash
sudo apt-get install libgl1-mesa-dev libwayland-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

Run the locked checks:

```bash
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo run --locked -p oxyshape-app
```

Exercise desktop changes on a display. For project changes, verify an
open, edit, save, and reopen round trip with an original fixture. For
field and bake changes, compare preview and mesh results on the same
recipe, including hard boundaries and blends. The [modeling checks](docs/MODELING_CHECKS.md)
explain how to run the offscreen comparisons and time redraws and bakes.

## Pull requests

Use a focused branch and open a pull request against `main`. Explain the
change and list the platforms and workflows you verified. Sign off each
commit under the [Developer Certificate of Origin](https://developercertificate.org/)
with `git commit -s`. Update the README and changelog for user-facing changes
and link the relevant RFC.

The **CI** workflow provides **fmt + clippy**, **test (ubuntu-latest)**,
**test (windows-latest)**, and **test (macos-latest)**. These are the suite
check names for the ruleset on `main`.

Contributions use MIT or Apache-2.0 at your option. Follow the
[clean-room guide](docs/CLEAN_ROOM.md) for interoperability and assets.

## Releases

1. Open a release PR with the version in `Cargo.toml` and `Cargo.lock`.
   Update the changelog and add `docs/releases/v<version>.md` with the
   package names, changes, and tester instructions.
2. Review **CI** and the **Release packages** rehearsal on that PR.
   For a manual rehearsal, run **Release packages** with the release branch
   selected. Review the `release-assets` artifact and `SHA256SUMS.txt`.
3. After checks pass, a maintainer merges the PR, tags the merged commit
   on `main` with the matching `v<version>`, and publishes its GitHub Release.
   Mark alpha and beta builds as prereleases.
4. Publishing starts **Release packages**. It builds and checks Windows
   Setup and ZIP, Linux tarball and Flatpak, and a universal macOS DMG.
   The workflow attaches the five packages and the checksum file to the
   release. Check that the published notes match the tag and verify all
   five public downloads against the published `SHA256SUMS.txt`.
5. Once verification passes, include a copy-ready Discord announcement
   in the release report. Put the entire post in one fenced Markdown
   block so the maintainer can copy it directly into the channel.
   Use the published notes to highlight the version, key changes and
   any project or OxyBrush compatibility requirements. Include the
   supported platforms, a link to the tagged GitHub Release and a
   request for feedback. Leave posting to the maintainer.

OxyStudio can list OxyShape under **Apps** once there is an installable
prerelease with matching packages and verified checksums.
