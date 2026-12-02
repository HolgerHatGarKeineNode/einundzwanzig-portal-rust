use laravel::db;

/// Creates the PHP app's tables that the API reads, as `pg_dump --schema-only` shows them, with
/// their sequences folded into `bigserial`. The Rust app has no migrations for them while both
/// apps share one database.
pub async fn create_php_tables() -> laravel::Result<()> {
    db::query!(
        "CREATE TABLE countries (
            id bigserial PRIMARY KEY,
            name character varying(255) NOT NULL,
            code character varying(255) NOT NULL,
            language_codes json DEFAULT '[]'::json NOT NULL,
            created_at timestamp(0) without time zone,
            updated_at timestamp(0) without time zone,
            english_name character varying(255),
            longitude double precision,
            latitude double precision,
            osm_type character varying(16),
            osm_id bigint,
            osm_name character varying(255),
            osm_address character varying(255),
            osm_lat numeric(10,7),
            osm_lon numeric(10,7),
            wikidata character varying(32),
            wikipedia character varying(255)
        );

        CREATE TABLE cities (
            id bigserial PRIMARY KEY,
            country_id bigint NOT NULL,
            name character varying(255) NOT NULL,
            slug character varying(255) NOT NULL,
            created_at timestamp(0) without time zone,
            updated_at timestamp(0) without time zone,
            longitude double precision NOT NULL,
            latitude double precision NOT NULL,
            created_by bigint,
            osm_relation json,
            simplified_geojson json,
            population bigint,
            population_date character varying(255),
            region_id bigint,
            osm_type character varying(16),
            osm_id bigint,
            osm_name character varying(255),
            osm_address character varying(255),
            osm_lat numeric(10,7),
            osm_lon numeric(10,7),
            wikidata character varying(32),
            wikipedia character varying(255)
        );

        CREATE TABLE meetups (
            id bigserial PRIMARY KEY,
            city_id bigint NOT NULL,
            name character varying(255) NOT NULL,
            telegram_link text,
            created_at timestamp(0) without time zone,
            updated_at timestamp(0) without time zone,
            created_by bigint,
            slug character varying(255),
            intro text,
            webpage text,
            twitter_username character varying(255),
            github_data json,
            matrix_group character varying(255),
            community character varying(255),
            nostr text,
            nostr_status text,
            visible_on_map boolean DEFAULT true NOT NULL,
            simplex text,
            signal character varying(510),
            is_active boolean DEFAULT false NOT NULL,
            last_event_at timestamp(0) without time zone,
            restore_point json,
            rsvp_enabled boolean DEFAULT true NOT NULL,
            attendees_public boolean DEFAULT true NOT NULL,
            nostr_coordinate text,
            nostr_publishing_enabled boolean DEFAULT true NOT NULL,
            nostr_payload_hash character varying(64),
            nostr_publish_attempts smallint DEFAULT '0'::smallint NOT NULL,
            nostr_publish_failed_hash character varying(64)
        );

        CREATE TABLE meetup_user (
            meetup_id bigint NOT NULL,
            user_id bigint NOT NULL,
            is_leader boolean DEFAULT false NOT NULL
        );

        CREATE TABLE meetup_events (
            id bigserial PRIMARY KEY,
            meetup_id bigint NOT NULL,
            start timestamp(0) without time zone NOT NULL,
            location character varying(255),
            description text,
            link text,
            created_at timestamp(0) without time zone,
            updated_at timestamp(0) without time zone,
            created_by bigint,
            attendees json,
            might_attendees json,
            nostr_status text,
            recurrence_type character varying(255),
            recurrence_day_of_week character varying(255),
            recurrence_day_position character varying(255),
            recurrence_interval integer DEFAULT 1,
            recurrence_end_date timestamp(0) without time zone,
            title character varying(255),
            \"end\" timestamp(0) without time zone,
            osm_type character varying(16),
            osm_id bigint,
            osm_name character varying(255),
            osm_address character varying(255),
            osm_lat numeric(10,7),
            osm_lon numeric(10,7),
            recurrence_group uuid,
            nostr_coordinate text,
            cancelled_at timestamp(0) without time zone,
            links json,
            nostr_payload_hash character varying(64),
            calendar_sequence_offset integer DEFAULT 0 NOT NULL,
            nostr_publish_attempts smallint DEFAULT '0'::smallint NOT NULL,
            nostr_publish_failed_hash character varying(64)
        );

        CREATE TABLE media (
            id bigserial PRIMARY KEY,
            model_type character varying(255) NOT NULL,
            model_id bigint NOT NULL,
            uuid uuid,
            collection_name character varying(255) NOT NULL,
            name character varying(255) NOT NULL,
            file_name character varying(255) NOT NULL,
            mime_type character varying(255),
            disk character varying(255) NOT NULL,
            conversions_disk character varying(255),
            size bigint NOT NULL,
            manipulations json NOT NULL,
            custom_properties json NOT NULL,
            generated_conversions json NOT NULL,
            responsive_images json NOT NULL,
            order_column integer,
            created_at timestamp(0) without time zone,
            updated_at timestamp(0) without time zone
        );

        CREATE TABLE personal_access_tokens (
            id bigserial PRIMARY KEY,
            tokenable_type character varying(255) NOT NULL,
            tokenable_id bigint NOT NULL,
            name character varying(255) NOT NULL,
            token character varying(64) NOT NULL,
            abilities text,
            last_used_at timestamp(0) without time zone,
            expires_at timestamp(0) without time zone,
            created_at timestamp(0) without time zone,
            updated_at timestamp(0) without time zone
        );"
    )
    .unprepared()
    .await?;

    Ok(())
}
