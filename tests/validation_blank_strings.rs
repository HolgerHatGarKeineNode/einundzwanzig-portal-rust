use app::php::validate::{Rule, Validator};
use laravel::testing::prelude::*;

const NAME_RULES: &[Rule<'static>] = &[Rule::Nullable, Rule::String, Rule::Min(2), Rule::Max(60)];

#[laravel::test]
async fn a_blank_string_runs_only_implicit_rules(_app: Application) -> laravel::Result<()> {
    let input = json!({ "names": { "de": "Neu", "en": "", "cs": " \t\n" }, "title": "  " });
    let input = input.as_object().expect("an object");
    let mut validator = Validator::new(input);

    assert!(validator.check("names.en", NAME_RULES).await?);
    assert!(validator.check("names.cs", NAME_RULES).await?);
    assert!(!validator.check("title", &[Rule::Required, Rule::String]).await?);

    Ok(())
}

#[laravel::test]
async fn a_short_filled_string_still_fails_min(_app: Application) -> laravel::Result<()> {
    let input = json!({ "names": { "de": "x" } });
    let input = input.as_object().expect("an object");
    let mut validator = Validator::new(input);

    assert!(!validator.check("names.de", NAME_RULES).await?);

    Ok(())
}
