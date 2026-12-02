use laravel::broadcast;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel::view::Html;
use turbo::testing::TurboRequests;
use turbo::{TurboServiceProvider, TurboStream};

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("SESSION_DRIVER", "memory"), ("QUEUE_CONNECTION", "sync")])
        .with_providers(|providers| {
            providers.add(TurboServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/redirect", async || Redirect::to("/"));
                route.post("/streams", async || {
                    turbo::streams([
                        TurboStream::append("messages").html(Html::raw("<p>Hello</p>")),
                        TurboStream::remove(turbo::dom_id("message", 1)),
                        TurboStream::replace("unused").targets(".notice").morph(),
                    ])
                });
                route.post("/refresh", async || TurboStream::refresh());
                route.post("/frame", async |request: Request| {
                    turbo::submitted_from_frame(&request).to_string()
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
async fn refreshes_carry_the_turbo_request_id(app: Application) {
    app.post("/refresh")
        .turbo()
        .header("x-turbo-request-id", "abc-123")
        .await
        .assert_see_html(r#"<turbo-stream action="refresh" request-id="abc-123"></turbo-stream>"#);
}

#[laravel::test(app = create)]
async fn frame_submissions_are_detected(app: Application) {
    app.post("/frame")
        .turbo()
        .in_turbo_frame("new_post")
        .await
        .assert_see("true");
    app.post("/frame").turbo().await.assert_see("false");
    app.post("/frame")
        .in_turbo_frame("new_post")
        .await
        .assert_see("false");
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

    let records = broadcasts.broadcast_named(turbo::BROADCAST_EVENT);

    assert_eq!(records[0].channels, ["private-rooms.1"]);
    assert_eq!(
        records[0].payload["message"],
        r#"<turbo-stream action="update" target="counter"><template><span>2</span></template></turbo-stream>"#
    );
    assert_eq!(records[1].channels, ["rooms"]);

    Ok(())
}

#[test]
fn dom_ids_follow_rails_conventions() {
    use laravel::view::minijinja::Value;

    #[derive(serde::Serialize)]
    struct Post {
        id: i64,
    }

    let post = Value::from_serialize(Post { id: 7 });

    assert_eq!(turbo::dom_id("post", 7), "post_7");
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
}
