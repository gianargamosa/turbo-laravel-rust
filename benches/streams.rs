//! Rendering benchmarks: `cargo bench`, or `cargo bench -- render/view` for one.
//!
//! Each stream renders through the `turbo::stream` view, so `baseline/format` builds the same
//! markup with `format!` to show what the view layer costs on top.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::IntoResponse;
use laravel::testing::prelude::*;
use laravel::view::{Html, data};
use serde::Serialize;
use turbo::{Selector, TurboServiceProvider, TurboStream};

struct Fixtures;

impl ServiceProvider for Fixtures {
    fn register(&self, app: &mut Registrar) {
        app.views().namespace("fixtures", laravel::embed!("tests/views"));
    }
}

#[derive(Serialize)]
struct Message {
    id: i64,
    body: String,
}

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("SESSION_DRIVER", "memory"), ("QUEUE_CONNECTION", "sync")])
        .with_providers(|providers| {
            providers.add(TurboServiceProvider);
            providers.add(Fixtures);
        })
        .create()
}

fn message(id: i64) -> Message {
    Message {
        id,
        body: "A message of about the length people usually write in a chat.".into(),
    }
}

fn appended(id: i64) -> TurboStream {
    TurboStream::append("messages").view("fixtures::message", data! { message => message(id) })
}

fn single(c: &mut Criterion) {
    let mut group = c.benchmark_group("render");

    group.bench_function("remove", |b| {
        b.iter(|| black_box(TurboStream::remove("message_1")).render().unwrap())
    });
    group.bench_function("html", |b| {
        b.iter(|| {
            black_box(TurboStream::append("messages").html(Html::raw("<p id=\"message_1\">Hello</p>")))
                .render()
                .unwrap()
        })
    });
    group.bench_function("view", |b| b.iter(|| black_box(appended(1)).render().unwrap()));
    group.bench_function("morph_selector", |b| {
        b.iter(|| {
            black_box(
                TurboStream::replace(Selector::new(".notice"))
                    .html(Html::raw("<p class=\"notice\">Saved</p>"))
                    .morph(),
            )
            .render()
            .unwrap()
        })
    });

    group.finish();
}

fn batches(c: &mut Criterion) {
    let mut group = c.benchmark_group("streams");

    for size in [1, 10, 100] {
        group.throughput(Throughput::Elements(size));
        group.bench_with_input(BenchmarkId::new("render", size), &size, |b, &size| {
            b.iter(|| turbo::streams((0..size as i64).map(appended)).render().unwrap())
        });
        group.bench_with_input(BenchmarkId::new("response", size), &size, |b, &size| {
            b.iter(|| turbo::streams((0..size as i64).map(appended)).into_response())
        });
    }

    group.finish();
}

fn baseline(c: &mut Criterion) {
    c.bench_function("baseline/plain_view", |b| {
        b.iter(|| {
            laravel::view::view("fixtures::message", data! { message => message(1) })
                .render()
                .unwrap()
        })
    });
    c.bench_function("baseline/format", |b| {
        b.iter(|| {
            let content = black_box("<p id=\"message_1\">Hello</p>");
            format!(r#"<turbo-stream action="append" target="messages"><template>{content}</template></turbo-stream>"#)
        })
    });
}

fn benches(c: &mut Criterion) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    // Views render only inside an application's scope, as they do in a request or a test.
    runtime.block_on(app().scope(async || {
        single(c);
        batches(c);
        baseline(c);
    }));
}

criterion_group!(streams, benches);
criterion_main!(streams);
