use serde::Serialize;

use super::first_media_url;
use crate::models::Course;
use crate::php;

/// The PHP app's `CourseResource`, over a course with its `media` loaded.
#[derive(Serialize)]
pub struct CourseResource {
    id: i64,
    name: String,
    lecturer_id: i64,
    description: Option<String>,
    logo: String,
    created_by: Option<i64>,
    created_at: Option<String>,
    created_at_iso: Option<String>,
    updated_at: Option<String>,
    updated_at_iso: Option<String>,
}

impl CourseResource {
    pub async fn new(course: &Course) -> laravel::Result<Self> {
        Ok(Self {
            id: course.id,
            name: course.name.clone(),
            lecturer_id: course.lecturer_id,
            description: course.description.clone(),
            logo: first_media_url(&course.media, "logo", "thumb").await?,
            created_by: course.created_by,
            created_at: course.created_at.as_ref().map(php::date::json),
            created_at_iso: course.created_at.as_ref().map(php::date::iso8601),
            updated_at: course.updated_at.as_ref().map(php::date::json),
            updated_at_iso: course.updated_at.as_ref().map(php::date::iso8601),
        })
    }
}
