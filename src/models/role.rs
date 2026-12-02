use laravel::model::{BelongsToMany, Faker, IntoCreate, MorphKey, create, factory, join_row, model, morph};
use laravel::time::Timestamp;

use crate::models::User;

/// The guard spatie/laravel-permission stores for every role and permission of the PHP app.
const GUARD: &str = "web";

/// The models that may hold roles and permissions; in the PHP app only `User` uses `HasRoles`.
#[morph]
pub enum RoleHolder {
    User(User),
}

/// A spatie/laravel-permission role, such as `super-admin` or `meetup-steward`.
#[model]
pub struct Role {
    pub id: i64,
    pub name: String,
    pub guard_name: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to_many(table = "role_has_permissions")]
    pub permissions: BelongsToMany<Permission>,
}

impl Role {
    pub const SUPER_ADMIN: &str = "super-admin";
    pub const MEETUP_STEWARD: &str = "meetup-steward";
    pub const CITY_STEWARD: &str = "city-steward";
}

/// A spatie/laravel-permission permission; the PHP app grants them but checks only roles.
#[model]
pub struct Permission {
    pub id: i64,
    pub name: String,
    pub guard_name: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[join_row(table = "model_has_roles")]
pub struct RoleAssignment {
    pub model: MorphKey<RoleHolder>,
}

#[join_row(table = "model_has_permissions")]
pub struct PermissionAssignment {
    pub model: MorphKey<RoleHolder>,
}

#[factory(Role)]
pub struct RoleFactory;

impl RoleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Role> {
        create!(Role {
            name: fake.unique().slug(),
            guard_name: GUARD,
        })
    }
}

#[factory(Permission)]
pub struct PermissionFactory;

impl PermissionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Permission> {
        create!(Permission {
            name: fake.unique().slug(),
            guard_name: GUARD,
        })
    }
}
