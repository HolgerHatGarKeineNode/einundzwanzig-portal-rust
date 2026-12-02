use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("meetups", |table| {
            table.id();
            table
                .big_integer("city_id")
                .references("cities")
                .cascade_on_update()
                .cascade_on_delete();
            table.string("name").unique();
            table.text("telegram_link").nullable();
            table.timestamps().precision(0);
            table
                .big_integer("created_by")
                .nullable()
                .references("users")
                .cascade_on_update()
                .null_on_delete();
            table.string("slug").nullable().unique();
            table.text("intro").nullable();
            table.text("webpage").nullable();
            table.string("twitter_username").nullable();
            table.json("github_data").nullable();
            table.string("matrix_group").nullable();
            table.string("community").nullable();
            table.text("nostr").nullable();
            table.text("nostr_status").nullable();
            table.boolean("visible_on_map").default(true);
            table.text("simplex").nullable();
            table.string("signal").length(510).nullable();
            table.boolean("is_active").default(false);
            table.timestamp("last_event_at").precision(0).nullable();
            table.json("restore_point").nullable();
            table.boolean("rsvp_enabled").default(true);
            table.boolean("attendees_public").default(true);
            table.text("nostr_coordinate").nullable();
            table.boolean("nostr_publishing_enabled").default(true);
            table.string("nostr_payload_hash").length(64).nullable();
            table.small_integer("nostr_publish_attempts").default("0");
            table.string("nostr_publish_failed_hash").length(64).nullable();
        })
        .await?;

    // The PHP schema also has this expression index, which the blueprint cannot declare.
    tx.query("CREATE UNIQUE INDEX meetups_lower_name_unique ON meetups (lower(name))")
        .statement()
        .await?;

    tx.schema()
        .create("meetup_user", |table| {
            table
                .big_integer("meetup_id")
                .references("meetups")
                .cascade_on_update()
                .cascade_on_delete();
            table
                .big_integer("user_id")
                .references("users")
                .cascade_on_update()
                .cascade_on_delete();
            table.boolean("is_leader").default(false);
        })
        .await?;

    tx.schema()
        .create("meetup_events", |table| {
            table.id();
            table
                .big_integer("meetup_id")
                .references("meetups")
                .cascade_on_update()
                .cascade_on_delete();
            table.timestamp("start").precision(0);
            table.string("location").nullable();
            table.text("description").nullable();
            table.text("link").nullable();
            table.timestamps().precision(0);
            table
                .big_integer("created_by")
                .nullable()
                .references("users")
                .cascade_on_update()
                .null_on_delete();
            table.json("attendees").nullable();
            table.json("might_attendees").nullable();
            table.text("nostr_status").nullable();
            table.string("recurrence_type").nullable();
            table.string("recurrence_day_of_week").nullable();
            table.string("recurrence_day_position").nullable();
            table.integer("recurrence_interval").nullable().default(1);
            table.timestamp("recurrence_end_date").precision(0).nullable();
            table.string("title").nullable();
            table.timestamp("end").precision(0).nullable();
            table.string("osm_type").length(16).nullable();
            table.big_integer("osm_id").nullable();
            table.string("osm_name").nullable();
            table.string("osm_address").nullable();
            table.decimal("osm_lat", 10, 7).nullable();
            table.decimal("osm_lon", 10, 7).nullable();
            table.uuid("recurrence_group").nullable().index();
            table.text("nostr_coordinate").nullable();
            table.timestamp("cancelled_at").precision(0).nullable();
            table.json("links").nullable();
            table.string("nostr_payload_hash").length(64).nullable();
            table.integer("calendar_sequence_offset").default(0);
            table.small_integer("nostr_publish_attempts").default("0");
            table.string("nostr_publish_failed_hash").length(64).nullable();

            table.index(["osm_type", "osm_id"]);
        })
        .await
}
