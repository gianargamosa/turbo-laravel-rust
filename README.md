# turbo-laravel-rust

[Hotwire Turbo](https://turbo.hotwired.dev) for [Laravel for Rust](https://laravel.com/rust).

Build fast, live-updating pages from server-rendered Jinja templates, without writing a single-page app. `turbo-laravel-rust` gives your handlers Turbo Stream responses, your templates Turbo Frame and Stream macros, and your models live broadcasts over Laravel Reverb. It is a port of the ideas in [turbo-rails](https://github.com/hotwired/turbo-rails) and [turbo-laravel](https://github.com/hotwired-laravel/turbo-laravel) to Laravel for Rust.

```rust
pub async fn store(post: Post, request: Request) -> laravel::Result<Response> {
    let comment = create!(Comment { post: &post, ..form }).await?;

    if turbo::wants_stream(&request) {
        return Ok(TurboStream::append("comments")
            .view("posts.comments._comment", data! { post, comment })
            .into_response());
    }

    Ok(redirect!(super::show, &post).into_response())
}
```

- [What you get](#what-you-get)
- [Requirements](#requirements)
- [Installation](#installation)
- [Turbo Drive](#turbo-drive)
- [Turbo Frames](#turbo-frames)
- [Turbo Streams](#turbo-streams)
- [Broadcasting](#broadcasting)
- [Example: posts with live comments](#example-posts-with-live-comments)
- [Testing](#testing)
- [Reference](#reference)
- [Troubleshooting](#troubleshooting)
- [Differences from turbo-rails and turbo-laravel](#differences-from-turbo-rails-and-turbo-laravel)
- [License](#license)

## What you get

| Feature | Provided by |
| --- | --- |
| `303` redirects after Turbo form submissions, so `PUT`/`PATCH`/`DELETE` redirects work | `handle_turbo_requests` middleware |
| `turbo_frame` view variable, for lighter frame responses | `handle_turbo_requests` middleware |
| `TurboStream` builder: `append`, `prepend`, `before`, `after`, `update`, `replace`, `remove`, `refresh`, custom actions, `morph`, CSS-selector targets | `turbo::TurboStream` |
| Several streams in one response | `turbo::streams([...])` |
| Detecting Turbo requests | `turbo::wants_stream`, `turbo::frame`, `turbo::submitted_from_frame` |
| Rails-style DOM ids (`post_7`, `edit_post_7`, `new_post`) in Rust and templates | `turbo::dom_id`, `dom_id(...)` template function |
| Template macros for frames, streams, stream sources, and Turbo `<meta>` tags | `turbo::macros` |
| Live updates over Reverb, skipping the tab that made the change | `TurboStream::broadcast_to_others` + `<turbo-echo-stream-source>` |
| Test helpers | `turbo::testing::TurboRequests` |

## Requirements

- Laravel for Rust `0.1` with Jinja views (the `minijinja` feature, on by default in new applications).
- Node and Vite for your frontend assets, with `@hotwired/turbo` `^8`.
- For broadcasting only: the `reverb` feature, a running Reverb server, `laravel-echo` `^2`, and `pusher-js`.

## Installation

### 1. Add the crate

```shell
cargo add turbo-laravel-rust
```

The package is named `turbo-laravel-rust` and its library is named `turbo`, so you write `use turbo::TurboStream;`.

### 2. Register the service provider

```rust
// src/app.rs
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(turbo::TurboServiceProvider);
        })
        // ...
}
```

The provider registers:

- the `turbo::` view namespace (`turbo::macros`, `turbo::stream`),
- the `dom_id` template function,
- the `handle_turbo_requests` middleware at the end of the `web` group.

### 3. Install the JavaScript

```shell
npm install @hotwired/turbo github:gianargamosa/turbo-laravel-rust
```

The browser companion installs straight from this repository; pin a release with `github:gianargamosa/turbo-laravel-rust#v0.1.4`.

Import Turbo once, from the entry point your layout loads:

```js
// resources/js/app.js
import '@hotwired/turbo';
import { connectEcho } from 'turbo-laravel-rust';

import { echo } from './echo';

connectEcho(echo);
```

If you don't need live broadcasts, `import '@hotwired/turbo'` is all you need, and you can skip `connectEcho` and Echo entirely.

### 4. Configure Echo (broadcasting only)

```shell
npm install laravel-echo pusher-js
```

```js
// resources/js/echo.js
import Echo from 'laravel-echo';
import Pusher from 'pusher-js';

const env = import.meta.env;

export const echo = env.VITE_REVERB_APP_KEY
    ? new Echo({
          broadcaster: 'reverb',
          Pusher,
          key: env.VITE_REVERB_APP_KEY,
          wsHost: env.VITE_REVERB_HOST,
          wsPort: env.VITE_REVERB_PORT ?? 80,
          wssPort: env.VITE_REVERB_PORT ?? 443,
          forceTLS: (env.VITE_REVERB_SCHEME ?? 'https') === 'https',
          enabledTransports: ['ws', 'wss'],
          namespace: false,
          withoutInterceptors: true,
      })
    : null;
```

`withoutInterceptors: true` is required. Echo's built-in Turbo interceptor sends `X-Socket-ID: undefined` until the socket connects, and the server rejects that header. `connectEcho` sends the header itself, and only once Echo has a socket id. See [Troubleshooting](#content-missing-after-submitting-a-form).

### 5. Update your layout

Turbo reads the CSRF token from a `<meta>` tag for every form it submits. The `handle_turbo_requests` middleware shares `turbo_frame` with your views, so the layout can skip assets for frame requests, where Turbo only uses the matching `<turbo-frame>`:

```html
<!-- resources/views/layouts/app.html -->
{%- set frame_request = turbo_frame is defined and turbo_frame -%}
<!DOCTYPE html>
<html lang="en">
    <head>
        <meta charset="utf-8">
        {% if turbo_frame is defined %}
            <meta name="csrf-token" content="{{ csrf_token() }}">
        {% endif %}
        {% if not frame_request %}
            <meta name="viewport" content="width=device-width, initial-scale=1">
            <title>{% block title %}{{ app_name }}{% endblock %}</title>
            {{ vite(["resources/css/app.css", "resources/js/app.js"]) }}
        {% endif %}
        {% block head %}{% endblock %}
    </head>
    <body>
        {% block content %}{% endblock %}
    </body>
</html>
```

`turbo_frame is defined` is only true when the middleware ran. That means the request went through the `web` group and has a session, so `csrf_token()` is safe to call. Error pages rendered before the session starts skip the tag instead of failing.

## Turbo Drive

With Turbo imported, every link click and form submission becomes a `fetch` request, and Turbo swaps in the new `<body>` without a full page load. Your handlers don't change, apart from a few conventions:

- **Redirect after successful form submissions.** Turbo requires it. The middleware turns `302` into `303` for Turbo form submissions, so `fetch` follows a redirect after `PATCH` or `DELETE` with `GET`.
- **Return `422` when a form fails validation and you render it again.** Turbo only renders an HTML response to a form submission when it has an error status. See [Validation errors](#validation-errors). The framework's default "redirect back with errors" also works for full-page forms.
- **Use `_method` for `PUT`, `PATCH`, and `DELETE`**, as usual with Laravel forms.
- **Run page JavaScript on `turbo:load`**, not once on script load. Turbo keeps the same JavaScript context between visits:

```js
addEventListener('turbo:load', () => {
    const canvas = document.getElementById('terrain');

    if (!canvas) return;

    // ...
});
```

Opt pages out of caching, previews, or Turbo itself with the [`<meta>` macros](#template-macros):

```html
{% import "turbo::macros" as turbo %}

{% block head %}
    {{ turbo.exempts_page_from_cache() }}
    {{ turbo.refreshes_with(method="morph", scroll="preserve") }}
{% endblock %}
```

## Turbo Frames

A `<turbo-frame>` scopes navigation to one region of the page. Links and forms inside a frame load their response into that frame only, by finding the `<turbo-frame>` with the same id in the response.

```html
{% import "turbo::macros" as turbo %}

{% call turbo.frame(dom_id("post", post)) %}
    <h2>{{ post.title }}</h2>
    <a href="{{ route("posts::edit", post) }}">Edit</a>
{% endcall %}
```

The edit page wraps its form in a frame with the same id, so clicking **Edit** swaps the post for its form in place:

```html
{% call turbo.frame(dom_id("post", post)) %}
    <form action="{{ route("posts::update", post) }}" method="POST">...</form>
{% endcall %}
```

Some useful variations:

```html
{# An empty frame for a link elsewhere on the page to load into... #}
<a href="{{ route("posts::create") }}" data-turbo-frame="new_post">New post</a>
{{ turbo.frame("new_post") }}

{# Load lazily when the frame scrolls into view... #}
{{ turbo.frame("stats", src=route("stats::show"), loading="lazy") }}

{# A link inside a frame that navigates the whole page... #}
<a href="{{ route("posts::show", post) }}" data-turbo-frame="_top">{{ post.title }}</a>

{# Extra attributes... #}
{% call turbo.frame("new_post", attrs={"class": "mb-8 block"}) %}...{% endcall %}
```

### DOM ids

`dom_id` follows Rails' conventions, in both templates and Rust:

| Call | Result |
| --- | --- |
| `dom_id("post", post)` | `post_7` (any value with an `id`) |
| `dom_id("post", 7)` | `post_7` |
| `dom_id("post", post, "edit")` | `edit_post_7` |
| `dom_id("post")` | `new_post` |
| `turbo::dom_id("post", post.id)` in Rust | `post_7` |

### Detecting frame requests

```rust
turbo::frame(&request)                // Some("post_7") inside a frame
turbo::submitted_from_frame(&request) // a form submitted from inside a frame
```

In templates, `turbo_frame` holds the requesting frame's id or `none`.

## Turbo Streams

A Turbo Stream response changes several parts of the page at once: append a comment, reset a form, remove a row. Turbo asks for streams on every non-`GET` form submission, so a handler can choose streams or a redirect.

### Building streams

```rust
use turbo::{Selector, TurboStream};

TurboStream::append("comments").view("posts.comments._comment", data! { post, comment })
TurboStream::prepend("posts").view("posts._post", data! { post })
TurboStream::replace(turbo::dom_id("post", post.id)).view("posts._post", data! { post })
TurboStream::update("new_post").html(Html::raw(""))
TurboStream::remove(turbo::dom_id("comment", comment.id))
TurboStream::before("comment_7").view(...)
TurboStream::after("comment_7").view(...)
TurboStream::update(Selector::new(".unread-count")).html(Html::raw("0"))
TurboStream::refresh()
```

The target is an element id: a `&str`, a `String`, or a `dom_id(..)`. To act on every element matching a CSS selector, pass a `Selector` instead.

- `.view(name, data)` renders a view as the stream's content.
- `.html(Html)` uses markup you already have. Escape anything untrusted first.
- `.morph()` morphs instead of replacing, for `replace` and `update`.
- `.attribute(name, value)` adds any other attribute to the `<turbo-stream>` element.
- `TurboStream::action("highlight", "post_7")` builds a [custom action](https://turbo.hotwired.dev/handbook/streams#custom-actions).

### Responding with streams

A `TurboStream` is a response. Several streams combine with `turbo::streams`:

```rust
if turbo::wants_stream(&request) {
    return Ok(turbo::streams([
        TurboStream::append("comments").view("posts.comments._comment", data! { post, comment }),
        TurboStream::replace("new_comment").view("posts.comments._form", data! { post }),
    ])
    .into_response());
}

Ok(redirect!(super::show, &post).into_response())
```

`TurboStreams` also collects from an iterator, so you can build streams in a loop:

```rust
let streams: TurboStreams = removed.iter()
    .map(|comment| TurboStream::remove(turbo::dom_id("comment", comment.id)))
    .collect();
```

Both set `Content-Type: text/vnd.turbo-stream.html`. Keep the redirect as the fallback, so the page also works without JavaScript.

Choose the check that fits where the form lives:

- `turbo::wants_stream(&request)` is true for any Turbo form submission. Use it when the stream's targets exist wherever the form appears, such as a comment form on the post page.
- `turbo::submitted_from_frame(&request)` is true only for forms inside a `<turbo-frame>`. Use it when the same form is also served as a standalone page whose redirect should still happen, such as `/posts/create` versus an inline "New post" frame.

### Validation errors

When validation fails, render the form again with status `422`. Turbo then renders it in place: in the frame for frame forms, or as the page otherwise. Take the `Request` and call `validate` instead of using `Valid<T>`, so you decide the response:

```rust
use laravel::validation::ValidationError;

pub async fn store(request: Request) -> laravel::Result<Response> {
    let form = match request.validate::<PostForm>().await {
        Ok(form) => form,
        Err(ValidationError::Invalid(errors)) => {
            return Ok(view("posts.create", ())
                .with_errors(&errors)
                .with_input(&request)
                .with_status(StatusCode::UNPROCESSABLE_ENTITY)
                .into_response());
        }
        Err(ValidationError::Failed(error)) => return Err(error),
    };

    // ...
}
```

The form template shows the errors with the framework's `error(..)` and `old(..)` helpers.

### Streams in templates

The `stream` macro renders the same markup inside a template, for example in a view you return with the stream content type yourself:

```html
{% import "turbo::macros" as turbo %}

{% call turbo.stream("append", target="comments") %}
    {% include "posts.comments._comment" %}
{% endcall %}
{{ turbo.stream("remove", target=dom_id("comment", comment)) }}
{{ turbo.stream("update", targets=".flash", attrs={"method": "morph"}) }}
```

### Performance

`TurboStream` builds the `<turbo-stream>` element in Rust, so a stream costs about what its content does. A stream with a view is about as fast as rendering that view on its own. This matters most when you send many small streams, such as an AI reply that streams in one piece of text at a time.

| Benchmark | Time |
|---|---|
| `remove`, no content | 0.29 µs |
| `append` with `Html` content | 0.33 µs |
| `replace` a `Selector` with morphing | 0.48 µs |
| `append` with a one-line view | 30.7 µs |
| The same view rendered alone, without a stream | 29.1 µs |
| 10 streams with views | 0.30 ms |
| 100 streams with views | 3.0 ms |

These are Criterion's estimates from `cargo bench --bench streams` on a desktop machine, in release mode. Absolute times depend on your hardware; the comparisons between rows hold. Before 0.1.4 the element was rendered through a Jinja view, which added about 80 µs to every stream.

To measure on your own machine, run the benchmarks from a checkout of this repository:

```shell
cargo bench --bench streams              # every benchmark
cargo bench --bench streams -- render/   # only single streams
```

Criterion keeps each run's results in `target/criterion` and reports the change from the previous run, so you can benchmark a change against `main`.

## Broadcasting

Broadcasting sends the same streams to every other browser viewing a page, over [Laravel Reverb](https://laravel.com/rust/docs/broadcasting). When one person comments, everyone else sees it appear.

### Setup

1. Enable Reverb in `Cargo.toml`:

    ```toml
    laravel-rust = { version = "0.1", features = ["database-postgres", "reverb"] }
    ```

2. Set credentials in `.env`. The `VITE_` variables expose only the public key to the browser:

    ```ini
    BROADCAST_CONNECTION=reverb
    REVERB_APP_ID=my-app
    REVERB_APP_KEY=my-key
    REVERB_APP_SECRET=my-secret
    REVERB_HOST=localhost
    REVERB_PORT=8080
    REVERB_SCHEME=http

    VITE_REVERB_APP_KEY="${REVERB_APP_KEY}"
    VITE_REVERB_HOST="${REVERB_HOST}"
    VITE_REVERB_PORT="${REVERB_PORT}"
    VITE_REVERB_SCHEME="${REVERB_SCHEME}"
    ```

3. Run Reverb and a queue worker alongside your server. Broadcasts go through the queue:

    ```shell
    laravel reverb:start
    laravel queue:work
    ```

4. Configure Echo and call `connectEcho` as shown in [Installation](#4-configure-echo-broadcasting-only).

### Subscribing a page

`stream_from` renders a `<turbo-echo-stream-source>` element. Turbo applies every stream it receives while the element is on the page:

```html
{{ turbo.stream_from("posts." ~ post.id) }}                   {# private (default) #}
{{ turbo.stream_from("posts", type="public") }}               {# anyone may listen #}
{{ turbo.stream_from("rooms." ~ room.id, type="presence") }}  {# presence channel #}
```

Authorize private and presence channels in `src/routes/channels.rs`, like any other channel:

```rust
// src/routes/channels.rs
use laravel::broadcast::Channels;
use laravel::prelude::*;

use crate::models::{Post, User};

pub fn routes(channel: &mut Channels) {
    channel.private("posts.{post}", post);
}

async fn post(post: Post, user: Authenticated<User>) -> bool {
    post.user_id == user.id
}
```

### Sending broadcasts

```rust
// Queued, to everyone except the tab that made the request; failures are reported, not returned.
TurboStream::append("comments")
    .view("posts.comments._comment", data! { post, comment })
    .broadcast_to_others(broadcast::private(format!("posts.{}", post.id)))
    .await;

// Queued, with every broadcast option available, and errors returned to you.
TurboStream::remove("comment_7")
    .broadcast_to(broadcast::private("posts.1"))?
    .to_others()
    .on_queue("broadcasts")
    .await?;

// Published immediately instead of queued.
TurboStream::refresh().broadcast_now_to(broadcast::public("dashboard"))?.await?;
```

Prefer `broadcast_to_others` in model event listeners. A broadcast runs after the database write has succeeded, so it should never turn that request into an error page.

### Broadcasting model changes

Listen to the framework's model events and broadcast the matching stream. Here is the example app's listeners for comments:

```rust
// src/listeners/mod.rs
use laravel::broadcast;
use laravel::event::{Event, listener};
use laravel::model::{Created, Deleted};
use laravel::view::data;
use turbo::{TurboStream, dom_id};

use crate::models::{Comment, Post};

#[listener]
pub async fn broadcast_created_comment(event: Event<Created<Comment>>) -> laravel::Result<()> {
    let comment = &event.model;
    let post = Post::find_or_fail(comment.post_id).await?;

    TurboStream::append("comments")
        .view("posts.comments._comment", data! { post, comment })
        .broadcast_to_others(broadcast::public(format!("posts.{}", comment.post_id)))
        .await;

    Ok(())
}

#[listener]
pub async fn broadcast_deleted_comment(event: Event<Deleted<Comment>>) {
    TurboStream::remove(dom_id("comment", event.model.id))
        .broadcast_to_others(broadcast::public(format!("posts.{}", event.model.post_id)))
        .await;
}
```

### Page refreshes

Instead of targeted streams, you can broadcast `TurboStream::refresh()` and let each page fetch itself again. Opt the page into morphing, so Turbo updates only what changed and keeps the scroll position:

```html
{% block head %}{{ turbo.refreshes_with(method="morph", scroll="preserve") }}{% endblock %}
```

Inside a request, `refresh()` carries Turbo's request id, so the tab that caused the change skips its own refresh.

### Excluding the current tab

`broadcast_to_others` and `.to_others()` skip the browser tab whose request triggered the broadcast. `connectEcho` sends that tab's socket id on every Turbo request as `X-Socket-ID`. If a tab does receive its own `append` or `prepend`, Turbo replaces the element with the same id instead of adding a duplicate, so it's harmless.

### Never broadcast session data

A broadcast partial is rendered once, during one user's request, and the same markup goes to everyone on the channel. Keep `csrf_field()`, `csrf_token()`, `session(..)`, and anything user-specific out of partials you broadcast. Forms in those partials still work under Turbo, because Turbo sends the token from the layout's `csrf-token` meta tag as an `X-CSRF-Token` header.

## Example: posts with live comments

This is the complete comments feature from the application this package was extracted from. Comments are added and deleted in place, and every other viewer of the post sees the change live.

### Routes

```rust
// src/routes/web.rs
resource!(posts);
resource!(posts::comments).scope_bindings();
```

`scope_bindings` makes `/posts/{post}/comments/{comment}` return `404` when the comment belongs to another post.

### Handlers

```rust
// src/http/handlers/posts/comments.rs
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidationError;
use turbo::TurboStream;

use crate::models::{Comment, Post};

#[laravel::input(fills = Comment)]
#[validate(anyone)]
pub struct CommentForm {
    #[validate(required, max_length(2000))]
    pub body: String,
}

pub async fn store(post: Post, request: Request) -> laravel::Result<Response> {
    let form = match request.validate::<CommentForm>().await {
        Ok(form) => form,
        Err(ValidationError::Invalid(errors)) => {
            return Ok(super::show(post)
                .await?
                .with_errors(&errors)
                .with_input(&request)
                .with_status(StatusCode::UNPROCESSABLE_ENTITY)
                .into_response());
        }
        Err(ValidationError::Failed(error)) => return Err(error),
    };

    let comment = create!(Comment { post: &post, ..form }).await?;

    if turbo::wants_stream(&request) {
        return Ok(turbo::streams([
            TurboStream::append("comments").view("posts.comments._comment", data! { post, comment }),
            TurboStream::replace("new_comment").view("posts.comments._form", data! { post }),
        ])
        .into_response());
    }

    Ok(redirect!(super::show, &post).into_response())
}

pub async fn destroy(post: Post, comment: Comment, request: Request) -> laravel::Result<Response> {
    let target = turbo::dom_id("comment", comment.id);

    comment.delete().await?;

    if turbo::wants_stream(&request) {
        return Ok(TurboStream::remove(target).into_response());
    }

    Ok(redirect!(super::show, &post).into_response())
}
```

On success, the comment is appended and the form is replaced with a fresh, empty one. On a blank comment, the post page is rendered with `422`, and Turbo swaps only the `new_comment` frame, now showing the error.

The posts handler uses `submitted_from_frame`, because its form is served both inline and as `/posts/create`:

```rust
// src/http/handlers/posts.rs
let post = create!(Post { ..form }).await?;

if turbo::submitted_from_frame(&request) {
    return Ok(turbo::streams([
        TurboStream::prepend("posts").view("posts._post", data! { post }),
        TurboStream::update("new_post").html(Html::raw("")),
    ])
    .into_response());
}

Ok(redirect!(show, &post).into_response())
```

### Views

The post page subscribes to the post's channel, lists the comments in `#comments`, and includes the form:

```html
<!-- resources/views/posts/show.html -->
{% extends "layouts.app" %}
{% import "turbo::macros" as turbo %}

{% block content %}
    {{ turbo.stream_from("posts." ~ post.id, type="public") }}

    {% include "posts._post" %}

    <section>
        <h2>Comments</h2>

        <div id="comments">
            {% for comment in comments %}
                {% include "posts.comments._comment" %}
            {% endfor %}
        </div>

        {% include "posts.comments._form" %}
    </section>
{% endblock %}
```

Each comment has a DOM id for `remove` streams to target. This partial is broadcast, so it has no `csrf_field()`:

```html
<!-- resources/views/posts/comments/_comment.html -->
<div id="{{ dom_id("comment", comment) }}">
    <p>{{ comment.body }}</p>
    <form action="{{ route("posts::comments::destroy", post, comment) }}" method="POST" data-turbo-confirm="Delete this comment?">
        <input type="hidden" name="_method" value="DELETE">
        <button type="submit">Delete</button>
    </form>
</div>
```

The form lives in a frame, so a `422` response replaces only the form:

```html
<!-- resources/views/posts/comments/_form.html -->
{% import "turbo::macros" as turbo %}
{% call turbo.frame("new_comment") %}
    <form action="{{ route("posts::comments::store", post) }}" method="POST">
        {{ csrf_field() }}
        <textarea name="body" placeholder="Write a comment...">{{ old("body", "") }}</textarea>
        {% if error("body") %}<p class="error">{{ error("body") }}</p>{% endif %}
        <button type="submit">Comment</button>
    </form>
{% endcall %}
```

On the posts index, each post is its own frame, so **Edit** works inline, and **New post** loads its form into an empty frame:

```html
<!-- resources/views/posts/_post.html -->
{% import "turbo::macros" as turbo %}
{% call turbo.frame(dom_id("post", post)) %}
    <article>
        <h2><a href="{{ route("posts::show", post) }}" data-turbo-frame="_top">{{ post.title }}</a></h2>
        <p>{{ post.body }}</p>
        <a href="{{ route("posts::edit", post) }}">Edit</a>
    </article>
{% endcall %}
```

```html
<!-- resources/views/posts/index.html -->
{{ turbo.stream_from("posts", type="public") }}

<a href="{{ route("posts::create") }}" data-turbo-frame="new_post">New post</a>
{{ turbo.frame("new_post") }}

<div id="posts">
    {% for post in posts %}
        {% include "posts._post" %}
    {% endfor %}
</div>
```

### Live updates

The listeners in [Broadcasting model changes](#broadcasting-model-changes) complete the feature. Every comment created or deleted, through any route, job, or console command, reaches everyone else on the post's page.

## Testing

`turbo::testing::TurboRequests` makes test requests look like Turbo's:

```rust
use laravel::testing::prelude::*;
use turbo::testing::TurboRequests;

#[laravel::test]
async fn commenting_appends_the_comment_and_resets_the_form(app: Application) -> laravel::Result<()> {
    let post = Post::factory().create().await?;

    let response = app
        .post(&route!(posts::comments::store, &post)?)
        .turbo()
        .in_turbo_frame("new_comment")
        .form([("body", "First!")])
        .await;

    let comment = Comment::query().first_or_fail().await?;

    response
        .assert_ok()
        .assert_header("content-type", turbo::STREAM_FORMAT)
        .assert_see_html(r#"<turbo-stream action="append" target="comments">"#)
        .assert_see_html(&format!(r#"<div id="comment_{}""#, comment.id))
        .assert_see_html(r#"<turbo-stream action="replace" target="new_comment">"#);

    Ok(())
}
```

- `.turbo()` sends `Accept: text/vnd.turbo-stream.html, text/html, application/xhtml+xml`.
- `.in_turbo_frame("id")` sends the `Turbo-Frame` header.

Test validation by asserting the `422` and the frame:

```rust
app.post(&route!(posts::comments::store, &post)?)
    .turbo()
    .in_turbo_frame("new_comment")
    .form([("body", "")])
    .await
    .assert_status(422)
    .assert_see_html(r#"<turbo-frame id="new_comment">"#);
```

Test broadcasts with the framework's broadcast fake. Stream broadcasts use the `turbo::BROADCAST_EVENT` name and carry the markup in `message`:

```rust
use laravel::broadcast;

let broadcasts = broadcast::fake();

let comment = Comment::factory().for_(Comment::post, &post).create().await?;

let records = broadcasts.broadcast_named(turbo::BROADCAST_EVENT);
let message = records.last().unwrap();

assert_eq!(message.channels, [format!("posts.{}", post.id)]);
assert!(message.payload["message"].as_str().unwrap().contains(&format!(r#"id="comment_{}""#, comment.id)));
```

## Reference

### Rust API

| Item | Description |
| --- | --- |
| `TurboServiceProvider` | Registers views, the `dom_id` function, and the middleware. |
| `handle_turbo_requests` | `web` middleware: `303` redirects, the `turbo_frame` view variable, request-id tracking. |
| `TurboStream::{append, prepend, before, after, update, replace, remove}(target)` | A stream action on the element with that id, or on every element matching a `Selector`. |
| `TurboStream::refresh()` | A page refresh, tagged with the current Turbo request id. |
| `TurboStream::action(action, target)` | Any action, including custom ones. |
| `.view(name, data)` / `.html(Html)` | The stream's content. |
| `.morph()` / `.attribute(name, value)` | Morph instead of replacing, or add attributes. |
| `.render()` | The stream's markup as `Html`. |
| `.broadcast_to(channel)` | Queue a broadcast; returns the framework's `PendingSend` to configure and await. |
| `.broadcast_now_to(channel)` | Publish immediately. |
| `.broadcast_to_others(channel)` | Queue to everyone except the current tab; failures are reported. |
| `streams([...])` / `TurboStreams` | Several streams in one response. `TurboStreams` also implements `FromIterator` and `Extend`. |
| `Selector::new(css)` | A CSS-selector target, for streams that act on every matching element. |
| `Target` | What a stream acts on. Built from an id string or a `Selector`; you rarely name it. |
| `wants_stream(&request)` | The client accepts Turbo Streams. |
| `frame(&request)` | The requesting frame's id. |
| `submitted_from_frame(&request)` | A Turbo form submitted from inside a frame. |
| `dom_id(name, id)` | `name_id`. |
| `STREAM_FORMAT` | `text/vnd.turbo-stream.html`. |
| `BROADCAST_EVENT` | `turbo-stream`, the broadcast event name. |
| `testing::TurboRequests` | `.turbo()` and `.in_turbo_frame(id)` for test requests. |

### Template macros

Import them with `{% import "turbo::macros" as turbo %}`.

| Macro | Renders |
| --- | --- |
| `frame(id, src=none, loading=none, target=none, attrs={})` | `<turbo-frame>`; use with `{% call %}` for content. |
| `stream(action, target=none, targets=none, attrs={})` | `<turbo-stream>`; use with `{% call %}` for content. |
| `stream_from(channel, type="private", attrs={})` | `<turbo-echo-stream-source>` subscribing to a channel. |
| `refreshes_with(method="replace", scroll="reset")` | `turbo-refresh-method` and `turbo-refresh-scroll` meta tags. |
| `exempts_page_from_cache()` | `<meta name="turbo-cache-control" content="no-cache">` |
| `exempts_page_from_preview()` | `<meta name="turbo-cache-control" content="no-preview">` |
| `page_requires_reload()` | `<meta name="turbo-visit-control" content="reload">` |
| `page_view_transition()` | `<meta name="view-transition" content="same-origin">` |

The `dom_id(name, record=none, prefix=none)` function is available in every template, and the `turbo_frame` variable in every view rendered for a `web` route.

### JavaScript

| Export | Description |
| --- | --- |
| `connectEcho(echo)` | Use this Echo instance for stream sources and send `X-Socket-ID` on Turbo requests. Does nothing when passed `null`. |
| `TurboEchoStreamSourceElement` | The `<turbo-echo-stream-source>` element, registered on import. Attributes: `channel`, `type` (`private`, `public`, or `presence`). |

## Troubleshooting

### "Content missing" after submitting a form

Turbo shows this when a frame's response has no `<turbo-frame>` with the same id. Check, in order:

1. **The response is an error page.** Look at the status in your server log. An error page never contains your frame.
2. **Echo sends `X-Socket-ID: undefined`.** If your log shows `400` for form posts, create Echo with `withoutInterceptors: true` and use `connectEcho`.
3. **A successful frame submission redirects to a page without that frame.** Respond with streams when `turbo::submitted_from_frame(&request)` is true, or give the destination page a frame with the same id.
4. **A failed validation redirects instead of rendering `422`.** See [Validation errors](#validation-errors).

### Broadcasts never arrive

- Is `laravel reverb:start` running, and is `BROADCAST_CONNECTION=reverb` set?
- Is a queue worker running? Your log shows `couldn't send the broadcast to Reverb` when Reverb is down. Queued broadcasts retry, then fail.
- Does the browser console show Echo connecting? Without `VITE_REVERB_APP_KEY`, Echo is never created.
- Is the private channel authorized in `src/routes/channels.rs`?
- Does the page include `{{ turbo.stream_from(...) }}` for the exact channel you broadcast to?

### A formatter breaks the templates

HTML formatters don't understand Jinja and rewrite expressions such as `merge(id=id)`. Exclude every `resources/views` folder, including this package's, from your formatter. For Vite+:

```ts
fmt: { ignorePatterns: ['**/*.md', '**/resources/views/**'] },
```

### Broadcasts arrive but nothing changes on the page

Your bundle may contain two copies of Turbo, so the stream source is connected to one that isn't driving the page. This happens when you link a local checkout of this package that has its own `node_modules`. Tell Vite to use a single copy:

```ts
resolve: { dedupe: ['@hotwired/turbo', 'laravel-echo'] },
```

### Page scripts stop working after navigation

Turbo doesn't reload scripts between visits. Move setup code into a `turbo:load` listener, and clean up in `turbo:before-render`.

## Differences from turbo-rails and turbo-laravel

- **Transport.** Broadcasts use Laravel Reverb through Echo and private channels (like turbo-laravel), not ActionCable with signed stream names (like turbo-rails).
- **Model broadcasting.** There is no `Broadcasts` trait yet. Write listeners for `Created`, `Updated`, and `Deleted` model events, as in the example. Rust models have no runtime class names to derive partial and channel names from, so being explicit is the cost.
- **Validation redirects.** turbo-laravel re-renders `*.create`/`*.edit` routes with `422` by guessing route names. Here you render the form with `422` yourself, which the framework's `request.validate()` makes short.
- **Not included:** Hotwire Native navigation helpers, refresh debouncing, and an install command.

## Contributing

```shell
cargo test                              # Rust tests
cargo clippy --all-targets -- -D warnings
npm install && npm test                 # JavaScript tests (Vitest + happy-dom)
cargo bench --bench streams             # rendering benchmarks (see Performance)
```

CI runs both suites, plus `cargo fmt --check`, docs and a publish dry run, on every push and pull request.

## License

MIT. See [LICENSE.md](LICENSE.md). This package adapts code and ideas from [turbo-laravel](https://github.com/hotwired-laravel/turbo-laravel) by Tony Messias and [turbo-rails](https://github.com/hotwired/turbo-rails) by Basecamp, both MIT licensed.
