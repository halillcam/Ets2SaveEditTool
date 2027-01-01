# Contributing to ETS2 3D Save Editing Tool

Thank you for your interest in contributing. This project is licensed under **GPL-3.0**.

## Legal & Asset Rules

- Never commit SCS Software game files (`.scs`, `.pmd`, `.pmg`, `.dds`, `.mat`, `.tobj`, or game `.sii` assets).
- Never commit personal save files or credentials.
- Unit tests must use synthetic fixtures generated in code or test data you created yourself.

## Architecture Guidelines

### Flutter (`app/`)

- Separate business logic from UI strictly:
  - Widgets must not contain file IO, FFI calls, or complex state logic.
  - Use `flutter_bloc` (**Cubit**) with immutable `Equatable` state classes.
- Place all colors, padding, spacing, sizes, and user-facing strings under `app/lib/core/constants/`:
  - `app_colors.dart` (no raw `Color(0x...)` inside widgets)
  - `app_padding.dart`
  - `app_spacing.dart`
  - `app_sizes.dart`
  - `app_strings.dart`
- Split complex widget trees into small, named `StatelessWidget` components with `const` constructors wherever possible.

### Rust (`rust/`)

- Keep domain logic isolated inside dedicated workspace crates (`scs_archive`, `sii_codec`, `scs_model`, `renderer_wgpu`, `bridge_api`).
- Use `thiserror` / `anyhow` for typed error handling in production code instead of `unwrap()` or `expect()`.
- Avoid unnecessary clones and CPU-side texture copies. Prefer zero-copy GPU paths and streaming reads.
- Any critical file write (such as save files) must write atomically (temp file → verify → rename) after creating a backup.

## Pull Request Checklist

Before opening a pull request, ensure the following commands pass cleanly:

```powershell
# Rust workspace tests
cd rust
cargo test --workspace

# Flutter static analysis and tests
cd ../app
flutter analyze
flutter test
```
