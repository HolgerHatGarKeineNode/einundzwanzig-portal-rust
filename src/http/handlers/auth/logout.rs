use laravel::auth::Auth;
use laravel::http::Redirect;

use crate::http::redirect;
use crate::models::User;

/// The PHP app's `Logout` action: signed out, the session invalidated and a new CSRF token, then
/// home. Like there, a guest may post it too.
pub async fn store(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    redirect::on_site(crate::http::url::to("/"))
}
