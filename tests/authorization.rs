use app::models::{City, CityPolicy, Meetup, MeetupPolicy, Role, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn user_with_role(name: &str) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    user.roles().attach(&create!(Role::factory() { name }).await?).await?;

    Ok(user)
}

#[laravel::test]
async fn roles_are_checked_by_name(_app: Application) -> laravel::Result<()> {
    let steward = user_with_role(Role::MEETUP_STEWARD).await?;

    assert!(steward.has_role(Role::MEETUP_STEWARD).await?);
    assert!(!steward.has_role(Role::SUPER_ADMIN).await?);
    assert!(steward.manages_all_meetups().await?);
    assert!(!steward.manages_all_cities().await?);

    Ok(())
}

#[laravel::test]
async fn anyone_enriches_a_city_but_only_its_creator_or_a_steward_changes_its_identity(
    _app: Application,
) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let city = create!(City::factory() { created_by: creator.id }).await?;
    let stranger = User::factory().create().await?;
    let steward = user_with_role(Role::CITY_STEWARD).await?;

    assert!(stranger.can(CityPolicy::update, &city).await?);
    assert!(!stranger.can(CityPolicy::update_identity, &city).await?);
    assert!(creator.can(CityPolicy::update_identity, &city).await?);
    assert!(steward.can(CityPolicy::update_identity, &city).await?);

    Ok(())
}

#[laravel::test]
async fn leaders_and_stewards_edit_a_meetup_but_strangers_do_not(_app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let leader = User::factory().create().await?;
    meetup.leaders().attach(&leader).await?;
    let member = User::factory().create().await?;
    meetup.users().attach(&member).await?;

    assert!(leader.can(MeetupPolicy::update, &meetup).await?);
    assert!(
        user_with_role(Role::MEETUP_STEWARD)
            .await?
            .can(MeetupPolicy::update, &meetup)
            .await?
    );
    assert!(!member.can(MeetupPolicy::update, &meetup).await?);
    assert!(member.can(MeetupPolicy::view_mine, &meetup).await?);

    Ok(())
}

#[laravel::test]
async fn a_steward_appoints_others_but_not_themselves(_app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let steward = user_with_role(Role::MEETUP_STEWARD).await?;
    let leader = User::factory().create().await?;
    meetup.leaders().attach(&leader).await?;
    let member = User::factory().create().await?;

    assert!(steward.can(MeetupPolicy::appoint_leader, (&meetup, &member)).await?);
    assert!(!steward.can(MeetupPolicy::appoint_leader, (&meetup, &steward)).await?);
    assert!(leader.can(MeetupPolicy::appoint_leader, (&meetup, &leader)).await?);
    assert!(!member.can(MeetupPolicy::appoint_leader, (&meetup, &member)).await?);

    Ok(())
}
