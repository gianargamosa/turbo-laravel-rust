# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). The Rust crate and the JavaScript companion share
version numbers.

## [Unreleased]

## [0.1.4] - 2026-12-05

### Changed

- `TurboStream::render` builds the `<turbo-stream>` element in Rust instead of rendering the `turbo::stream` view, with the same markup and escaping. A stream without view content renders in under half a microsecond rather than about 80, so a stream with view content costs about what its view does. The `turbo::stream` view and the `turbo::macros` macros still render the same markup for templates that include them.

### Added

- Rendering benchmarks (`cargo bench --bench streams`) and a Performance section in the README.

## [0.1.3] - 2026-12-04

### Fixed

- `<turbo-echo-stream-source>` elements on a freshly loaded page now subscribe. Importing the module defined the element before `connectEcho` ran, so a page's sources connected without Echo and never subscribed; only sources added by a later Turbo visit did. `connectEcho` now subscribes the sources already on the page.

## [0.1.2] - 2026-12-02

### Added

- `Selector`, a CSS-selector target: `TurboStream::update(Selector::new(".flash"))`.
- `Target`, the type stream constructors now accept as `impl Into<Target>`. It's built from `&str`, `String`, `&String`, `&mut str`, `Box<str>`, `Cow<str>`, `char`, or a `Selector`.
- `Debug` and `Clone` for `TurboStream` and `TurboStreams`, and `Default` for `TurboStreams`.
- `FromIterator<TurboStream>` and `Extend<TurboStream>` for `TurboStreams`, so streams can be collected from an iterator.

### Changed

- Stream constructors take `impl Into<Target>` instead of `impl Into<String>`. Every standard-library string type still works. If you pass your own type that converts into `String`, convert it first: `TurboStream::remove(String::from(id))`.

### Deprecated

- `TurboStream::targets`, which replaced a placeholder id with a selector. Pass `Selector::new(..)` as the target instead.

## [0.1.1] - 2026-12-02

### Fixed

- The published crate no longer picks up `README.md` or `LICENSE.md` files from nested folders such as
  `node_modules`. The crate's `include` patterns now match the package root only.

### Added

- `CHANGELOG.md`, published with the crate and the JavaScript package.
- Tests for the parts of the crate that had none:
  - escaping of stream targets, attributes, and view content;
  - every stream action and custom attributes;
  - a stream that fails to render becoming an error response;
  - `301` and `307` redirects being left unchanged;
  - the `turbo_frame` view variable;
  - every template macro and the `dom_id` template function;
  - `broadcast_now_to`;
  - `broadcast_to_others` excluding the sender's socket and reporting failures.
- JavaScript tests for `connectEcho` and `<turbo-echo-stream-source>`, using Vitest and happy-dom.
- A GitHub Actions workflow running formatting, Clippy, the tests, docs, and a publish dry run on Rust 1.99 and stable.
- README sections on running the tests and on bundles that contain two copies of Turbo.

### Changed

- The README's npm install instruction pins `#v0.1.1`.

## [0.1.0] - 2026-12-02

### Added

- `TurboStream` responses: `append`, `prepend`, `before`, `after`, `update`, `replace`, `remove`, `refresh`,
  custom actions, CSS-selector targets, and morphing.
- `turbo::streams` for several streams in one response.
- Broadcasting streams over Laravel Reverb with `broadcast_to`, `broadcast_now_to`, and `broadcast_to_others`.
- `wants_stream`, `frame`, and `submitted_from_frame` request helpers.
- Rails-style `dom_id`, in Rust and in templates.
- The `handle_turbo_requests` middleware: `303` redirects after Turbo form submissions, the `turbo_frame` view
  variable, and request-id tracking for refreshes.
- `turbo::macros` templates for frames, streams, stream sources, and Turbo `<meta>` tags.
- `TurboServiceProvider` to register the views, the template function, and the middleware.
- `turbo::testing::TurboRequests` test helpers.
- The JavaScript companion: `connectEcho` and the `<turbo-echo-stream-source>` element.

[Unreleased]: https://github.com/gianargamosa/turbo-laravel-rust/compare/v0.1.4...HEAD
[0.1.4]: https://github.com/gianargamosa/turbo-laravel-rust/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/gianargamosa/turbo-laravel-rust/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/gianargamosa/turbo-laravel-rust/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/gianargamosa/turbo-laravel-rust/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/gianargamosa/turbo-laravel-rust/releases/tag/v0.1.0
