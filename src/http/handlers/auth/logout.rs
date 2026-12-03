use laravel::auth::Auth;

use crate::http::redirect_page::RedirectPage;
use crate::models::User;

/// The PHP app's `Logout` action: signed out, the session invalidated and a new CSRF token, then
/// home. Like there, a guest may post it too.
pub async fn store(auth: Auth<User>) -> laravel::Result<RedirectPage> {
    auth.logout().await?;

    Ok(RedirectPage::to(crate::http::url::to("/")))
}
