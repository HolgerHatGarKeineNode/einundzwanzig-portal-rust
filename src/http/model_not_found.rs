/// Eloquent's `ModelNotFoundException` as route-model binding throws it: its message names the PHP
/// model, and because binding fails before `SetApiLocale` runs, an error page is in the app locale.
pub fn model_not_found(model: &str, id: impl std::fmt::Display) -> laravel::Error {
    crate::localization::set_translator_locale(&crate::localization::locale());

    laravel::abort_with(404, format!("No query results for model [App\\Models\\{model}] {id}"))
}
