//! `CreateLecturerTool`, `UpdateLecturerTool`, `ListMyLecturersTool` and `ShowMyLecturerTool`.

use super::resolve;
use super::{Args, Outcome, ToolError, error};
use crate::http::handlers::lecturers;
use crate::http::requests::lecturer::{self as requests, Rules};
use crate::http::resources::LecturerResource;
use crate::models::{Lecturer, LecturerPolicy, User};

pub async fn create(args: Args, user: &User) -> Result<Outcome, ToolError> {
    if !LecturerPolicy::create(user) {
        return error("Nicht berechtigt, einen Referenten anzulegen.");
    }
    let fields = requests::validate(&args, Rules::ApiStore, None).await?;
    let lecturer = lecturers::create(&fields, user).await?;

    super::json(lecturers::fresh_resource(lecturer.id).await?)
}

pub async fn update(args: Args, user: &User) -> Result<Outcome, ToolError> {
    let id = match resolve::owned_by_name(&args, "lecturers", user, "Referenten", "lecturer").await? {
        Ok(id) => id,
        Err(message) => return error(message),
    };
    let mut lecturer = Lecturer::find(id).await?.ok_or(ToolError::Internal)?;
    if !LecturerPolicy::update(user, &lecturer).await? {
        return error("Nur der Ersteller oder ein Super-Admin darf diesen Referenten ändern.");
    }
    // `(new UpdateLecturerRequest)->rules()`, without the request's `messages()`.
    let fields = super::without_custom_messages(
        requests::validate(&args, Rules::ApiUpdate, None).await,
        &[("team_id", "Das angegebene Team existiert nicht.", "exists")],
    )
    .await?;
    lecturers::save(&mut lecturer, &fields, user).await?;

    super::json(lecturers::fresh_resource(lecturer.id).await?)
}

pub async fn list_mine(user: &User) -> Result<Outcome, ToolError> {
    if !LecturerPolicy::view_any(user) {
        return error("Nicht authentifiziert.");
    }
    let lecturers = Lecturer::query()
        .filter(Lecturer::created_by.eq(user.id))
        .with(Lecturer::media)
        .order_by(Lecturer::name)
        .get()
        .await?;
    let mut data = Vec::with_capacity(lecturers.len());
    for lecturer in &lecturers {
        data.push(LecturerResource::new(lecturer).await?);
    }

    super::json(data)
}

pub async fn show_mine(args: Args, user: &User) -> Result<Outcome, ToolError> {
    let id = match resolve::owned_by_name(&args, "lecturers", user, "Referenten", "lecturer").await? {
        Ok(id) => id,
        Err(message) => return error(message),
    };
    let lecturer = Lecturer::find(id).await?.ok_or(ToolError::Internal)?;
    if !LecturerPolicy::view(user, &lecturer).await? {
        return error("Nur der Ersteller oder ein Super-Admin darf diesen Referenten sehen.");
    }

    super::json(lecturers::fresh_resource(id).await?)
}
