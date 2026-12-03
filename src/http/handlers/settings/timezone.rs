use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ChooseTimezone {
    #[validate(required)]
    timezone: String,
}

/// `timezone.chooser`'s `updatedSelectedTimezone`. Unlike the PHP property, which stored any
/// string, only an identifier PHP lists is accepted.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ChooseTimezone>,
) -> laravel::Result<Redirect> {
    if crate::ics::php_timezone(&form.timezone).is_none() {
        invalid!(timezone => crate::localization::trans_with("validation.timezone", &[("attribute", "timezone")]).await?);
    }
    update!(user {
        timezone: form.timezone
    })
    .await?;
    inertia::flash(
        "toast",
        crate::localization::trans("Zeitzone erfolgreich aktualisiert").await?,
    )?;

    Ok(Redirect::back())
}
