use laravel::testing::prelude::*;

#[laravel::test]
async fn the_design_showcase_is_hidden_outside_the_local_environment(app: Application) {
    app.get("/dev/showcase").await.assert_not_found();
}

fn local_app() -> Application {
    app::testing::environment().with_env("APP_ENV", "local").create()
}

#[laravel::test(app = local_app)]
async fn the_design_showcase_renders_in_the_local_environment(app: Application) {
    app.get("/dev/showcase")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dev/Showcase");
}
