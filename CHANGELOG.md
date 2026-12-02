# Changelog

## 0.1.1 - 2026-12-02

### Fixed

- The published crate could include stray `README.md` and `LICENSE.md` files from nested folders, such as `node_modules`. The `include` patterns now match the package root only.

### Added

- Tests for stream escaping, view content, render failures, every stream action, redirects other than `302`, the `turbo_frame` view variable, all template macros, `broadcast_now_to`, and `broadcast_to_others` excluding the sender and reporting failures.
- JavaScript tests (Vitest and happy-dom) for `connectEcho` and `<turbo-echo-stream-source>`.
- A GitHub Actions workflow running formatting, Clippy, the tests, docs, and a publish dry run.
- README notes on running the tests and on bundles that contain two copies of Turbo.

## 0.1.0 - 2026-12-02

- Initial release.
