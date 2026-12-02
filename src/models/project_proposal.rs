use laravel::model::{BelongsTo, Faker, IntoCreate, MorphOne, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Media, User};

#[model(morph = "App\\Models\\ProjectProposal")]
pub struct ProjectProposal {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub slug: String,
    pub support_in_sats: i64,
    pub description: String,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[morph_one(Media::model, oldest_of_many = Media::order_column, filter = Media::collection_name.eq("main"))]
    pub main_image: MorphOne<Option<Media>>,
}

#[model]
pub struct Vote {
    pub id: i64,
    pub user_id: i64,
    pub project_proposal_id: i64,
    /// An `integer` column that the PHP app casts to `bool`: any non-zero value is a yes vote.
    pub value: i32,
    pub reason: Option<String>,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub project_proposal: BelongsTo<ProjectProposal>,
}

#[factory(ProjectProposal)]
pub struct ProjectProposalFactory;

impl ProjectProposalFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProjectProposal> {
        create!(ProjectProposal {
            user: User::factory(),
            name: fake.sentence(),
            slug: fake.unique().slug(),
            support_in_sats: fake.number(1_000..=1_000_000),
            description: fake.paragraph(),
        })
    }
}

#[factory(Vote)]
pub struct VoteFactory;

impl VoteFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Vote> {
        create!(Vote {
            user: User::factory(),
            project_proposal: ProjectProposal::factory(),
            value: 1,
        })
    }
}
