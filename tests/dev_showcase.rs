use laravel::testing::prelude::*;

#[laravel::test]
async fn the_design_showcase_is_hidden_outside_the_local_environment(app: Application) {
    app.get("/dev/showcase").await.assert_not_found();
}
