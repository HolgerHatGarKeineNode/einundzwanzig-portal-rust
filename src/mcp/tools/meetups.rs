//! `CreateMeetupTool`, `UpdateMeetupTool`, `AddMeetupToMineTool`, `ListMyMeetupsTool` and
//! `ShowMyMeetupTool`.

use serde_json::json;

use super::resolve::{self, Scope};
use super::{Args, Outcome, ToolError, error, present};
use crate::http::handlers::meetups;
use crate::http::requests::meetup::{self as requests, Rules};
use crate::models::{Meetup, MeetupPolicy, User};

pub async fn create(mut args: Args, user: &User) -> Result<Outcome, ToolError> {
    if !MeetupPolicy::create(user) {
        return error("Nicht berechtigt, ein Meetup anzulegen.");
    }
    if let Some(message) =
        resolve::merge_foreign_key(&mut args, "city", "city_id", &Scope::all("cities"), "Stadt", true).await?
    {
        return error(message);
    }
    let fields = requests::validate(&args, Rules::ApiStore, None).await?;
    let meetup = meetups::create(&fields, user).await?;

    super::json(meetups::fresh_resource(meetup.id).await?)
}

pub async fn update(mut args: Args, user: &User) -> Result<Outcome, ToolError> {
    let id = match resolve::owned_by_name(&args, "meetups", user, "Meetups", "meetup").await? {
        Ok(id) => id,
        Err(message) => return error(message),
    };
    let mut meetup = Meetup::find(id).await?.ok_or(ToolError::Internal)?;
    if !MeetupPolicy::update(user, &meetup).await? {
        return error("Nur der Ersteller oder ein Super-Admin darf dieses Meetup ändern.");
    }
    if let Some(message) =
        resolve::merge_foreign_key(&mut args, "city", "city_id", &Scope::all("cities"), "Stadt", false).await?
    {
        return error(message);
    }
    // `(new UpdateMeetupRequest)->rules($id)`, without the request's `messages()`.
    let fields = super::without_custom_messages(
        requests::validate(&args, Rules::ApiUpdate(meetup.id), None).await,
        &[("city_id", "Die angegebene Stadt existiert nicht.", "exists")],
    )
    .await?;
    meetups::save(&mut meetup, &fields, user).await?;

    super::json(meetups::fresh_resource(meetup.id).await?)
}

pub async fn add_to_mine(args: Args, user: &User) -> Result<Outcome, ToolError> {
    let meetup = if present(args.get("meetup_id")) {
        let found = match super::key(args.get("meetup_id"))? {
            Some(id) => Meetup::find(id).await?,
            None => None,
        };
        match found {
            Some(meetup) => meetup,
            None => return error("Meetup nicht gefunden."),
        }
    } else {
        match resolve::global_by_name(&Scope::all("meetups"), args.get("meetup"), "Meetups").await? {
            Ok(id) => Meetup::find(id).await?.ok_or(ToolError::Internal)?,
            Err(message) => return error(message),
        }
    };
    let added = meetup.add_member(user).await?;
    let message = if added {
        format!("„{}\" wurde zu deinen Meetups hinzugefügt.", meetup.name)
    } else {
        format!("„{}\" war bereits Teil deiner Meetups.", meetup.name)
    };

    super::json(json!({
        "meetup": meetups::fresh_resource(meetup.id).await?,
        "message": message,
    }))
}

pub async fn list_mine(user: &User) -> Result<Outcome, ToolError> {
    if !MeetupPolicy::view_any(user) {
        return error("Nicht authentifiziert.");
    }
    let ids = resolve::rows(
        format!(
            "SELECT id FROM meetups WHERE {} ORDER BY name",
            Scope::meetups_associated_with(user).condition()
        ),
        &[],
    )
    .await?;
    let mut data = Vec::with_capacity(ids.len());
    for row in ids {
        let id = row
            .get("id")
            .and_then(serde_json::Value::as_i64)
            .ok_or(ToolError::Internal)?;
        data.push(meetups::fresh_resource(id).await?);
    }

    super::json(data)
}

pub async fn show_mine(args: Args, user: &User) -> Result<Outcome, ToolError> {
    match resolve::in_scope(&Scope::meetups_associated_with(user), &args, "Meetups", "meetup").await? {
        Ok(id) => super::json(meetups::fresh_resource(id).await?),
        Err(message) => error(message),
    }
}
