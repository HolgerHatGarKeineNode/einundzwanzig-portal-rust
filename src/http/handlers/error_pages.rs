use laravel::prelude::*;

/// `GET /error/{code}`: the PHP app's route that aborts with a three-digit status, or with `404`
/// outside 400 to 599. Like `abort($code)`, the JSON message is empty.
pub async fn show(Params(code): Params<String>) -> laravel::Result<()> {
    let status = (code.len() == 3)
        .then(|| code.parse::<u16>().ok())
        .flatten()
        .filter(|status| (400..=599).contains(status))
        .unwrap_or(404);

    Err(laravel::abort_with(status, ""))
}
