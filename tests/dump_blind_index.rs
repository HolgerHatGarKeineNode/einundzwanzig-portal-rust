//! Against a copy of the production dump, not the test database: run it on a parity clone with
//! OLD's `CIPHERSWEET_KEY` in the environment, e.g.
//! `DB_DATABASE=<clone> CIPHERSWEET_KEY=... cargo test --test dump_blind_index -- --ignored`.
//! It prints counts and user ids only.

use app::models::User;
use laravel::Application;

fn dump() -> Application {
    app::testing::environment().create()
}

#[laravel::test(app = dump)]
#[ignore = "needs a parity clone of the dump and OLD's CIPHERSWEET_KEY"]
async fn the_lnurl_blind_index_finds_the_dumps_users(_app: Application) -> laravel::Result<()> {
    let users = User::query()
        .filter(User::public_key.is_not_null())
        .order_by(User::id.asc())
        .limit(25)
        .get()
        .await?;
    assert!(!users.is_empty(), "the clone has users with a linking key");

    // The dump has users sharing one linking key; OLD's `->first()` has no `ORDER BY` either, so
    // the lookup only has to return a user holding the searched key.
    let mut others = 0;
    for user in &users {
        let key = user
            .public_key_plaintext()
            .await?
            .expect("a stored linking key decrypts");
        let found = User::find_by_public_key(&key)
            .await?
            .expect("the blind index finds a user");
        println!("user {}: blind index lookup -> {}", user.id, found.id);
        assert_eq!(found.public_key_plaintext().await?.as_deref(), Some(key.as_str()));
        others += usize::from(found.id != user.id);
    }
    println!(
        "{} dump users found by their blind index, {others} via another user with the same key",
        users.len()
    );

    Ok(())
}
