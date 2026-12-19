# OxyShape

OxyShape is a standalone signed distance field (SDF) modeling companion to
OxyBrush. Build models from editable primitive stacks and groups, refine the
silhouette in a live viewport, then bake a mesh for sculpting in OxyBrush.

## Development status

The repository currently builds a desktop development shell and rehearses
the installer and portable packages. The first modeling milestone is an
editable primitive stack with a ray-marched viewport, save and reopen, and
a mesh handoff to OxyBrush.

[OxyShape roadmap](docs/ROADMAP.md) · [Companion editor RFC](docs/rfcs/0001-companion-editor.md)

## Build and run

Install Rust through rustup, then run:

```bash
cargo run --locked -p oxyshape-app
```

`cargo run --locked -p oxyshape-app -- --version` checks the binary without
opening a window. See the contribution guide for Linux dependencies, CI,
and the release workflow. [Contributing](CONTRIBUTING.md)

Licensed under MIT or Apache-2.0 at your option.
