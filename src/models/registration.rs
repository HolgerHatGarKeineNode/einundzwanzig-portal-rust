use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::CourseEvent;

#[model]
pub struct Participant {
    pub id: i64,
    pub first_name: String,
    pub last_name: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model]
pub struct Registration {
    pub id: i64,
    pub course_event_id: i64,
    pub participant_id: i64,
    #[default]
    pub active: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub course_event: BelongsTo<CourseEvent>,
    #[belongs_to]
    pub participant: BelongsTo<Participant>,
}

#[factory(Participant)]
pub struct ParticipantFactory;

impl ParticipantFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Participant> {
        create!(Participant {
            first_name: fake.first_name(),
            last_name: fake.last_name(),
        })
    }
}

#[factory(Registration)]
pub struct RegistrationFactory;

impl RegistrationFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Registration> {
        create!(Registration {
            course_event: CourseEvent::factory(),
            participant: Participant::factory(),
        })
    }
}
