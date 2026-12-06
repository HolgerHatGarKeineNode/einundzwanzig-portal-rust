/// Eloquent's `ModelNotFoundException` as the API's route-model binding throws it, kept until API v3
/// (owner decision B1; web pages answer the framework's `ModelNotFound`): its message names the PHP
/// model, and because binding fails before `SetApiLocale` runs, an error page is in the app locale.
pub fn model_not_found(model: &str, id: impl std::fmt::Display) -> laravel::Error {
    crate::localization::set_translator_locale(&crate::localization::locale());

    laravel::abort_with(404, format!("No query results for model [App\\Models\\{model}] {id}"))
}

/// A route key as implicit binding reads it: one that isn't a number finds no row either. The PHP
/// app let Postgres reject such a key with a 500.
pub fn model_key(model: &str, id: &str) -> laravel::Result<i64> {
    id.parse().map_err(|_| model_not_found(model, id))
}
