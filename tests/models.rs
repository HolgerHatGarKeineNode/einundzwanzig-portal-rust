use app::models::{
    ApiChange, Category, City, Course, CourseEvent, Episode, Lecturer, Library, LibraryItem, LoginKey, Media,
    MeetupEvent, Participant, Podcast, ProjectProposal, Region, Registration, Role, SelfHostedService, Tag, User, Vote,
    WebhookDelivery,
};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

/// The type column of a polymorphic table, sorted.
async fn morph_types(table: &str, column: &str) -> laravel::Result<Vec<String>> {
    db::table(table).order_by(column).pluck(column).await
}

#[laravel::test]
async fn every_factory_creates_a_row_that_reads_back(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let region = Region::factory().create().await?;
    let city = create!(City::factory() { country_id: region.country_id, region: &region, created_by: user.id }).await?;
    let course_event = create!(CourseEvent::factory() { city: &city }).await?;
    let registration = create!(Registration::factory() { course_event: &course_event }).await?;
    let item = create!(LibraryItem::factory() { episode: Episode::factory() }).await?;
    let library = Library::factory().create().await?;
    item.libraries().attach(&library).await?;
    let vote = Vote::factory().create().await?;
    let delivery = WebhookDelivery::factory().create().await?;
    ApiChange::factory().create().await?;
    create!(LoginKey::factory() { user_id: user.id }).await?;
    SelfHostedService::factory().create().await?;
    let course = Course::find(course_event.course_id).await?.unwrap();
    course.categories().attach(&Category::factory().create().await?).await?;

    let city = City::query()
        .with((City::creator, City::region, City::country))
        .find(city.id)
        .await?
        .unwrap();
    assert_eq!(city.creator.as_ref().map(|creator| creator.id), Some(user.id));
    assert_eq!(city.region.as_ref().map(|region| region.id), Some(region.id));

    let registration = Registration::query()
        .with((Registration::participant, Registration::course_event))
        .find(registration.id)
        .await?
        .unwrap();
    assert_eq!(registration.course_event.id, course_event.id);
    assert_eq!(
        Participant::find(registration.participant_id).await?.unwrap().id,
        registration.participant.id
    );

    let course = Course::query()
        .with((Course::categories, Course::lecturer))
        .find(course.id)
        .await?
        .unwrap();
    assert_eq!(course.categories.len(), 1);
    assert!(Lecturer::find(course.lecturer.id).await?.is_some());

    let item = LibraryItem::query()
        .with((LibraryItem::libraries, LibraryItem::episode))
        .find(item.id)
        .await?
        .unwrap();
    assert_eq!(item.libraries.len(), 1);
    let episode = Episode::query()
        .with(Episode::podcast)
        .find(item.episode_id.unwrap())
        .await?
        .unwrap();
    assert_eq!(item.episode.as_ref().map(|episode| episode.id), Some(episode.id));
    assert!(Podcast::find(episode.podcast.id).await?.is_some());

    let vote = Vote::query()
        .with((Vote::project_proposal, Vote::user))
        .find(vote.id)
        .await?
        .unwrap();
    assert!(ProjectProposal::find(vote.project_proposal.id).await?.is_some());
    assert!(
        WebhookDelivery::query()
            .with(WebhookDelivery::subscription)
            .find(delivery.id)
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn media_and_tags_store_the_php_morph_names(_app: Application) -> laravel::Result<()> {
    let course = Course::factory().create().await?;
    let service = SelfHostedService::factory().create().await?;
    create!(Media::factory() { model: &course }).await?;
    create!(Media::factory() { model: &service, collection_name: "images" }).await?;
    let event = MeetupEvent::factory().create().await?;
    let tag = Tag::factory().create().await?;
    event.tags().attach(&tag).await?;

    assert_eq!(
        morph_types("media", "model_type").await?,
        ["App\\Models\\Course", "App\\Models\\SelfHostedService"]
    );
    assert_eq!(
        morph_types("taggables", "taggable_type").await?,
        ["App\\Models\\MeetupEvent"]
    );

    let course = Course::query().with(Course::logo).find(course.id).await?.unwrap();
    assert!(course.logo.is_some());
    let service = SelfHostedService::query()
        .with(SelfHostedService::logo)
        .find(service.id)
        .await?
        .unwrap();
    assert!(service.logo.is_none(), "an `images` file is not the logo");
    let event = MeetupEvent::query()
        .with(MeetupEvent::tags)
        .find(event.id)
        .await?
        .unwrap();
    assert_eq!(event.tags.iter().map(|tag| tag.id).collect::<Vec<_>>(), [tag.id]);

    Ok(())
}

#[laravel::test]
async fn roles_are_assigned_to_the_php_user_morph_name(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    user.roles()
        .attach(&create!(Role::factory() { name: Role::SUPER_ADMIN }).await?)
        .await?;

    assert_eq!(
        morph_types("model_has_roles", "model_type").await?,
        ["App\\Models\\User"]
    );

    Ok(())
}
