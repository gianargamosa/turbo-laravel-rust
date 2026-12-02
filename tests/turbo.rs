use laravel::broadcast;
use laravel::container::Registrar;
use laravel::foundation::{ApplicationBuilder, ServiceProvider};
use laravel::testing::prelude::*;
use laravel::view::{Html, data, view};
use serde::Serialize;
use turbo::testing::TurboRequests;
use turbo::{Selector, Target, TurboServiceProvider, TurboStream, TurboStreams};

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

fn message(body: &str) -> Message {
    Message {
        id: 1,
        body: body.into(),
    }
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("SESSION_DRIVER", "memory"), ("QUEUE_CONNECTION", "sync")])
        .with_providers(|providers| {
            providers.add(TurboServiceProvider);
            providers.add(Fixtures);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/redirect", async || Redirect::to("/"));
                route.post("/redirect/permanent", async || Redirect::to("/").permanent());
                route.post("/redirect/temporary", async || {
                    Redirect::to("/").status(StatusCode::TEMPORARY_REDIRECT)
                });
                route.post("/streams", async || {
                    turbo::streams([
                        TurboStream::append("messages").html(Html::raw("<p>Hello</p>")),
                        TurboStream::remove(turbo::dom_id("message", 1)),
                        TurboStream::replace(Selector::new(".notice")).morph(),
                    ])
                });
                route.post("/streams/view", async || {
                    TurboStream::append("messages").view(
                        "fixtures::message",
                        data! { message => message("<script>alert(1)</script>") },
                    )
                });
                route.post("/streams/broken", async || {
                    turbo::streams([
                        TurboStream::remove("ok"),
                        TurboStream::append("messages").view("fixtures::missing", ()),
                    ])
                });
                route.post("/refresh", async || TurboStream::refresh());
                route.post("/frame", async |request: Request| {
                    turbo::submitted_from_frame(&request).to_string()
                });
                route.get("/frame/shared", async || view("fixtures::frame", ()));
                route.get("/macros", async || view("fixtures::macros", ()));
                route.post("/broadcast/others", async || {
                    TurboStream::remove("message_1")
                        .broadcast_to_others(broadcast::private("rooms.1"))
                        .await;
                    "saved"
                });
                route.post("/broadcast/broken", async || {
                    TurboStream::append("messages")
                        .view("fixtures::missing", ())
                        .broadcast_to_others(broadcast::private("rooms.1"))
                        .await;
                    "saved"
                });
            });
        })
}

fn create() -> Application {
    configure().create()
}

#[laravel::test(app = create)]
async fn turbo_form_redirects_become_see_other(app: Application) {
    app.post("/redirect")
        .turbo()
        .await
        .assert_status(303)
        .assert_redirect_to("/");
}

#[laravel::test(app = create)]
async fn other_redirects_are_unchanged(app: Application) {
    app.post("/redirect").await.assert_status(302);
    app.post("/redirect/permanent").turbo().await.assert_status(301);
    app.post("/redirect/temporary").turbo().await.assert_status(307);
}

#[laravel::test(app = create)]
async fn streams_render_with_the_turbo_stream_content_type(app: Application) {
    app.post("/streams")
        .turbo()
        .await
        .assert_ok()
        .assert_header("content-type", turbo::STREAM_FORMAT)
        .assert_see_html(
            r#"<turbo-stream action="append" target="messages"><template><p>Hello</p></template></turbo-stream>"#,
        )
        .assert_see_html(r#"<turbo-stream action="remove" target="message_1"></turbo-stream>"#)
        .assert_see_html(
            r#"<turbo-stream action="replace" targets=".notice" method="morph"><template></template></turbo-stream>"#,
        );
}

#[laravel::test(app = create)]
async fn every_action_renders_its_markup(_app: Application) -> laravel::Result<()> {
    let cases = [
        (TurboStream::prepend("list"), "prepend"),
        (TurboStream::before("item_1"), "before"),
        (TurboStream::after("item_1"), "after"),
        (TurboStream::update("item_1"), "update"),
        (TurboStream::action("highlight", "item_1"), "highlight"),
    ];

    for (stream, action) in cases {
        let html = stream.html(Html::raw("<b>x</b>")).render()?;

        assert!(
            html.as_str()
                .starts_with(&format!(r#"<turbo-stream action="{action}" target="#)),
            "{html}"
        );
        assert!(
            html.as_str().ends_with("<template><b>x</b></template></turbo-stream>"),
            "{html}"
        );
    }

    let custom = TurboStream::update("item_1").attribute("data-delay", "200").render()?;
    assert_eq!(
        custom.as_str(),
        r#"<turbo-stream action="update" target="item_1" data-delay="200"><template></template></turbo-stream>"#
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn view_content_is_rendered_and_escaped(app: Application) {
    app.post("/streams/view")
        .turbo()
        .await
        .assert_ok()
        .assert_see_html(r#"<turbo-stream action="append" target="messages"><template><p id="message_1">"#)
        .assert_see_html("&lt;script&gt;alert(1)&lt;/script&gt;</p>")
        .assert_dont_see_html("<script>");
}

#[laravel::test(app = create)]
async fn targets_and_attributes_are_escaped(_app: Application) -> laravel::Result<()> {
    let html = TurboStream::remove(r#"x" onclick="alert(1)"#)
        .attribute("data-note", r#""><script>"#)
        .render()?
        .into_string();

    assert!(!html.contains(r#"" onclick=""#), "{html}");
    assert!(!html.contains("<script>"), "{html}");
    assert!(html.contains("&quot;"), "{html}");

    Ok(())
}

#[laravel::test(app = create)]
async fn a_stream_that_fails_to_render_becomes_an_error_response(app: Application) {
    let response = app.post("/streams/broken").turbo().await;

    response.assert_status(500).assert_dont_see_html("<turbo-stream");
    assert_ne!(response.header("content-type"), Some(turbo::STREAM_FORMAT));
}

#[laravel::test(app = create)]
async fn refreshes_carry_the_turbo_request_id(app: Application) -> laravel::Result<()> {
    app.post("/refresh")
        .turbo()
        .header("x-turbo-request-id", "abc-123")
        .await
        .assert_see_html(r#"<turbo-stream action="refresh" request-id="abc-123"></turbo-stream>"#);

    app.post("/refresh")
        .turbo()
        .await
        .assert_see_html(r#"<turbo-stream action="refresh"></turbo-stream>"#);

    assert_eq!(
        TurboStream::refresh().render()?.as_str(),
        r#"<turbo-stream action="refresh"></turbo-stream>"#
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn frame_submissions_are_detected(app: Application) {
    app.post("/frame")
        .turbo()
        .in_turbo_frame("new_post")
        .await
        .assert_see("true");
    app.post("/frame").turbo().await.assert_see("false");
    app.post("/frame").in_turbo_frame("new_post").await.assert_see("false");
}

#[laravel::test(app = create)]
async fn views_know_the_requesting_frame(app: Application) {
    app.get("/frame/shared")
        .in_turbo_frame("post_7")
        .await
        .assert_see("frame:post_7");
    app.get("/frame/shared").await.assert_see("no frame");
}

#[laravel::test(app = create)]
async fn template_macros_render_turbo_markup(app: Application) {
    app.get("/macros")
        .await
        .assert_ok()
        .assert_see_html(r#"<turbo-frame id="post_1" class="card"><p>Post</p></turbo-frame>"#)
        .assert_see_html(r#"<turbo-frame id="stats" src="/stats" loading="lazy" target="_top"></turbo-frame>"#)
        .assert_see_html(
            r#"<turbo-stream action="append" target="comments"><template><p>Hi</p></template></turbo-stream>"#,
        )
        .assert_see_html(r#"<turbo-stream action="remove" target="comment_1"></turbo-stream>"#)
        .assert_see_html(r#"<turbo-stream action="update" targets=".flash" method="morph"></turbo-stream>"#)
        .assert_see_html(r#"<turbo-echo-stream-source channel="posts.1" type="private"></turbo-echo-stream-source>"#)
        .assert_see_html(r#"<turbo-echo-stream-source channel="posts" type="public"></turbo-echo-stream-source>"#)
        .assert_see_html(r#"<meta name="turbo-refresh-method" content="morph">"#)
        .assert_see_html(r#"<meta name="turbo-refresh-scroll" content="preserve">"#)
        .assert_see_html(r#"<meta name="turbo-cache-control" content="no-cache">"#)
        .assert_see_html(r#"<meta name="turbo-cache-control" content="no-preview">"#)
        .assert_see_html(r#"<meta name="turbo-visit-control" content="reload">"#)
        .assert_see_html(r#"<meta name="view-transition" content="same-origin">"#)
        .assert_see("new_post edit_post_4");
}

#[laravel::test(app = create)]
async fn streams_broadcast_their_markup(_app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();

    TurboStream::update("counter")
        .html(Html::raw("<span>2</span>"))
        .broadcast_to(broadcast::private("rooms.1"))?
        .await?;

    TurboStream::remove("counter")
        .broadcast_to_others(broadcast::public("rooms"))
        .await;

    TurboStream::refresh()
        .broadcast_now_to(broadcast::presence("lobby"))?
        .await?;

    let records = broadcasts.broadcast_named(turbo::BROADCAST_EVENT);

    assert_eq!(records[0].channels, ["private-rooms.1"]);
    assert_eq!(
        records[0].payload["message"],
        r#"<turbo-stream action="update" target="counter"><template><span>2</span></template></turbo-stream>"#
    );
    assert!(records[0].queued);
    assert_eq!(records[1].channels, ["rooms"]);
    assert_eq!(records[2].channels, ["presence-lobby"]);
    assert_eq!(
        records[2].payload["message"],
        r#"<turbo-stream action="refresh"></turbo-stream>"#
    );
    assert!(!records[2].queued);

    Ok(())
}

#[laravel::test(app = create)]
async fn broadcasts_to_others_skip_the_requesting_socket(app: Application) {
    let broadcasts = broadcast::fake();

    app.post("/broadcast/others")
        .turbo()
        .header("x-socket-id", "123.456")
        .await
        .assert_ok();

    let records = broadcasts.broadcast_named(turbo::BROADCAST_EVENT);

    assert_eq!(records[0].socket.as_deref(), Some("123.456"));
}

#[laravel::test(app = create)]
async fn a_failed_broadcast_is_reported_without_failing_the_request(app: Application) {
    let broadcasts = broadcast::fake();

    app.post("/broadcast/broken")
        .turbo()
        .await
        .assert_ok()
        .assert_see("saved")
        .assert_reported::<laravel::view::ViewError>();

    assert!(broadcasts.broadcast_named(turbo::BROADCAST_EVENT).is_empty());
}

#[test]
fn dom_ids_follow_rails_conventions() {
    use laravel::view::minijinja::Value;

    #[derive(Serialize)]
    struct Post {
        id: i64,
    }

    let post = Value::from_serialize(Post { id: 7 });

    assert_eq!(turbo::dom_id("post", 7), "post_7");
    assert_eq!(turbo::dom_id("post", "a-b"), "post_a-b");
    assert_eq!(
        turbo::template_dom_id("post".into(), Some(post.clone()), None),
        "post_7"
    );
    assert_eq!(
        turbo::template_dom_id("post".into(), Some(post), Some("edit".into())),
        "edit_post_7"
    );
    assert_eq!(
        turbo::template_dom_id("post".into(), Some(Value::from(3)), None),
        "post_3"
    );
    assert_eq!(turbo::template_dom_id("post".into(), None, None), "new_post");
    assert_eq!(
        turbo::template_dom_id("post".into(), Some(Value::from(())), None),
        "new_post"
    );
    assert_eq!(
        turbo::template_dom_id("post".into(), None, Some("draft".into())),
        "draft_post"
    );
}

#[laravel::test(app = create)]
async fn targets_accept_ids_and_selectors(_app: Application) -> laravel::Result<()> {
    use std::borrow::Cow;

    let id = String::from("comment_7");

    for target in [
        Target::from("comment_7"),
        Target::from(id.clone()),
        Target::from(&id),
        Target::from(Box::<str>::from("comment_7")),
        Target::from(Cow::Borrowed("comment_7")),
        Target::from(turbo::dom_id("comment", 7)),
    ] {
        assert_eq!(
            TurboStream::remove(target).render()?.as_str(),
            r#"<turbo-stream action="remove" target="comment_7"></turbo-stream>"#
        );
    }

    assert_eq!(
        TurboStream::remove(Selector::new(".flash")).render()?.as_str(),
        r#"<turbo-stream action="remove" targets=".flash"></turbo-stream>"#
    );
    assert_eq!(Selector::new(".flash").as_str(), ".flash");

    Ok(())
}

#[laravel::test(app = create)]
async fn the_deprecated_targets_builder_still_works(_app: Application) -> laravel::Result<()> {
    #[allow(deprecated)]
    let stream = TurboStream::remove("unused").targets(".flash");

    assert_eq!(
        stream.render()?.as_str(),
        r#"<turbo-stream action="remove" targets=".flash"></turbo-stream>"#
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn streams_collect_and_extend_from_iterators(_app: Application) -> laravel::Result<()> {
    let mut streams: TurboStreams = [1, 2]
        .into_iter()
        .map(|id| TurboStream::remove(turbo::dom_id("comment", id)))
        .collect();

    streams.extend([TurboStream::remove("comment_3")]);

    assert_eq!(
        streams.render()?.as_str(),
        concat!(
            r#"<turbo-stream action="remove" target="comment_1"></turbo-stream>"#,
            r#"<turbo-stream action="remove" target="comment_2"></turbo-stream>"#,
            r#"<turbo-stream action="remove" target="comment_3"></turbo-stream>"#,
        )
    );
    assert_eq!(TurboStreams::default().render()?.as_str(), "");

    Ok(())
}

#[laravel::test(app = create)]
async fn streams_can_be_cloned_and_debugged(_app: Application) -> laravel::Result<()> {
    let stream = TurboStream::append("messages").html(Html::raw("<p>Hi</p>"));
    let copy = stream.clone();

    assert_eq!(stream.render()?.as_str(), copy.render()?.as_str());

    let debug = format!("{stream:?}");
    assert!(
        debug.contains("TurboStream") && debug.contains("append") && debug.contains("messages"),
        "{debug}"
    );

    Ok(())
}
