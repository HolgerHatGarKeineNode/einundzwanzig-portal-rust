//! The PHP app's models over its shared schema.
//!
//! Each model declares its `belongs_to` side and only the reverse relations (`has_many`,
//! `morphed_by_many`, ...) that Rust code reads. Each relation field nests the related model, so
//! every reverse relation closes a cycle that rustc walks when it proves `Send` and `Sync` for the
//! models. With all of the PHP app's reverse relations, compiling this crate did not finish within
//! 20 minutes (rustc 1.100.1, measured 2026-12-02); without them it takes about 12 seconds. Add a
//! reverse relation together with the code that needs it.

mod account;
mod attendance;
mod category;
mod city;
mod country;
mod course;
mod course_event;
mod lecturer;
mod library;
mod media;
mod meetup;
mod meetup_event;
mod nostr_rsvp;
mod passport_client;
mod passport_token;
mod personal_access_token;
mod podcast;
mod project_proposal;
pub mod recurrence;
mod region;
mod registration;
pub mod role;
mod self_hosted_service;
mod tag;
mod user;
mod webhook;

pub use account::{LoginKey, LoginKeyFactory, MergeAudit, TwitterAccount};
pub use attendance::{Attendance, AttendanceCounts};
pub use category::{Category, CategoryFactory};
pub use city::{City, CityFactory, CityPolicy};
pub use country::{Country, CountryFactory};
pub use course::{Course, CourseFactory, CoursePolicy};
pub use course_event::{CourseEvent, CourseEventFactory, CourseEventPolicy};
pub use lecturer::{Lecturer, LecturerFactory, LecturerPolicy};
pub use library::{Library, LibraryFactory, LibraryItem, LibraryItemFactory};
pub use media::{Media, MediaFactory, MediaOwner};
pub use meetup::{Meetup, MeetupFactory, MeetupPolicy, MeetupSlugRedirect, MeetupUser};
pub use meetup_event::{
    EventLink, MeetupEvent, MeetupEventFactory, MeetupEventPolicy, RecurrenceType, RsvpStatus, normalise_links,
    with_first_link,
};
pub use nostr_rsvp::{MeetupEventNostrRsvp, MeetupEventNostrRsvpFactory, MeetupEventRsvpTime, NostrRsvpStatus};
pub use passport_client::{PassportClient, PassportClientFactory};
pub use passport_token::{
    PassportAuthCode, PassportDeviceCode, PassportRefreshToken, PassportToken, PassportTokenFactory,
};
pub use personal_access_token::{PersonalAccessToken, PersonalAccessTokenFactory, Tokenable};
pub use podcast::{Episode, EpisodeFactory, Podcast, PodcastFactory};
pub use project_proposal::{ProjectProposal, ProjectProposalFactory, Vote, VoteFactory};
pub use region::{Region, RegionFactory};
pub use registration::{Participant, ParticipantFactory, Registration, RegistrationFactory};
pub use role::{Permission, PermissionAssignment, PermissionFactory, Role, RoleAssignment, RoleFactory, RoleHolder};
pub use self_hosted_service::{
    SelfHostedService, SelfHostedServiceFactory, SelfHostedServicePolicy, SelfHostedServiceType,
};
pub use tag::{Tag, TagFactory, Taggable, Tagging};
pub use user::{User, UserFactory, display_name};
pub use webhook::{
    ApiChange, ApiChangeFactory, WebhookDelivery, WebhookDeliveryFactory, WebhookSubscription,
    WebhookSubscriptionFactory,
};
