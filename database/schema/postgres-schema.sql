--
-- PostgreSQL database dump
--

\restrict MDe8MzoYPIY0IvhT8UsoQA0IOoRwtq7xkprfWR3aVMVpwBIUggqO67o8BrEhPlW

-- Dumped from database version 18.7 (Debian 18.7-1.pgdg13+5)
-- Dumped by pg_dump version 18.7

SET statement_timeout = 0;
SET lock_timeout = 0;
SET idle_in_transaction_session_timeout = 0;
SET transaction_timeout = 0;
SET client_encoding = 'UTF8';
SET standard_conforming_strings = on;
SELECT pg_catalog.set_config('search_path', '', false);
SET check_function_bodies = false;
SET xmloption = content;
SET client_min_messages = warning;
SET row_security = off;

SET default_tablespace = '';

SET default_table_access_method = heap;

--
-- Name: action_events; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.action_events (
    id bigint NOT NULL,
    batch_id character(36) NOT NULL,
    user_id bigint NOT NULL,
    name character varying(255) NOT NULL,
    actionable_type character varying(255) NOT NULL,
    actionable_id bigint NOT NULL,
    target_type character varying(255) NOT NULL,
    target_id bigint NOT NULL,
    model_type character varying(255) NOT NULL,
    model_id bigint,
    fields text NOT NULL,
    status character varying(25) DEFAULT 'running'::character varying NOT NULL,
    exception text NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    original text,
    changes text
);


--
-- Name: action_events_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.action_events_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: action_events_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.action_events_id_seq OWNED BY public.action_events.id;


--
-- Name: api_changes; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.api_changes (
    id bigint NOT NULL,
    resource character varying(255) NOT NULL,
    resource_id bigint NOT NULL,
    action character varying(255) NOT NULL,
    country_code character varying(2),
    city_id bigint,
    payload json NOT NULL,
    occurred_at timestamp(0) without time zone NOT NULL,
    user_id bigint
);


--
-- Name: api_changes_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.api_changes_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: api_changes_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.api_changes_id_seq OWNED BY public.api_changes.id;


--
-- Name: badges; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.badges (
    id integer NOT NULL,
    name character varying(255) NOT NULL,
    description character varying(255),
    icon character varying(255),
    level smallint DEFAULT '1'::smallint NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: badges_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.badges_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: badges_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.badges_id_seq OWNED BY public.badges.id;


--
-- Name: blind_indexes; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.blind_indexes (
    indexable_type character varying(255) NOT NULL,
    indexable_id bigint NOT NULL,
    name character varying(255) NOT NULL,
    value character varying(255) NOT NULL
);


--
-- Name: categories; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.categories (
    id bigint NOT NULL,
    name character varying(255) NOT NULL,
    slug character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: categories_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.categories_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: categories_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.categories_id_seq OWNED BY public.categories.id;


--
-- Name: category_course; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.category_course (
    category_id bigint NOT NULL,
    course_id bigint NOT NULL
);


--
-- Name: cities; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.cities (
    id bigint NOT NULL,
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


--
-- Name: cities_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.cities_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: cities_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.cities_id_seq OWNED BY public.cities.id;


--
-- Name: comment_notification_subscriptions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.comment_notification_subscriptions (
    id bigint NOT NULL,
    commentable_type character varying(255) NOT NULL,
    commentable_id bigint NOT NULL,
    subscriber_type character varying(255) NOT NULL,
    subscriber_id bigint NOT NULL,
    type character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: comment_notification_subscriptions_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.comment_notification_subscriptions_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: comment_notification_subscriptions_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.comment_notification_subscriptions_id_seq OWNED BY public.comment_notification_subscriptions.id;


--
-- Name: comments; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.comments (
    id bigint NOT NULL,
    commentator_type character varying(255),
    commentator_id bigint,
    commentable_type character varying(255) NOT NULL,
    commentable_id bigint NOT NULL,
    parent_id bigint,
    original_text text NOT NULL,
    text text NOT NULL,
    extra json,
    approved_at timestamp(0) without time zone,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: comments_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.comments_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: comments_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.comments_id_seq OWNED BY public.comments.id;


--
-- Name: countries; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.countries (
    id bigint NOT NULL,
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


--
-- Name: countries_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.countries_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: countries_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.countries_id_seq OWNED BY public.countries.id;


--
-- Name: course_events; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.course_events (
    id bigint NOT NULL,
    course_id bigint NOT NULL,
    "from" timestamp(0) without time zone NOT NULL,
    "to" timestamp(0) without time zone NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    link text NOT NULL,
    created_by bigint,
    nostr_status text,
    osm_type character varying(16),
    osm_id bigint,
    osm_name character varying(255),
    osm_address character varying(255),
    osm_lat numeric(10,7),
    osm_lon numeric(10,7),
    city_id bigint,
    location character varying(255)
);


--
-- Name: course_events_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.course_events_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: course_events_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.course_events_id_seq OWNED BY public.course_events.id;


--
-- Name: courses; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.courses (
    id bigint NOT NULL,
    lecturer_id bigint NOT NULL,
    name character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    description text,
    created_by bigint,
    nostr_status text
);


--
-- Name: courses_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.courses_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: courses_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.courses_id_seq OWNED BY public.courses.id;


--
-- Name: episodes; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.episodes (
    id bigint NOT NULL,
    guid character varying(255) NOT NULL,
    podcast_id bigint NOT NULL,
    data json NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    created_by bigint
);


--
-- Name: episodes_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.episodes_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: episodes_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.episodes_id_seq OWNED BY public.episodes.id;


--
-- Name: failed_jobs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.failed_jobs (
    id bigint NOT NULL,
    uuid character varying(255) NOT NULL,
    connection text NOT NULL,
    queue text NOT NULL,
    payload text NOT NULL,
    exception text NOT NULL,
    failed_at timestamp(0) without time zone DEFAULT CURRENT_TIMESTAMP NOT NULL
);


--
-- Name: failed_jobs_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.failed_jobs_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: failed_jobs_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.failed_jobs_id_seq OWNED BY public.failed_jobs.id;


--
-- Name: features; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.features (
    id bigint NOT NULL,
    title character varying(255),
    feature character varying(255) NOT NULL,
    description text,
    active_at timestamp(0) without time zone
);


--
-- Name: features_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.features_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: features_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.features_id_seq OWNED BY public.features.id;


--
-- Name: highscores; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.highscores (
    id bigint NOT NULL,
    npub character varying(100) NOT NULL,
    name character varying(255),
    satoshis bigint NOT NULL,
    blocks integer NOT NULL,
    achieved_at timestamp(0) without time zone NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: highscores_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.highscores_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: highscores_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.highscores_id_seq OWNED BY public.highscores.id;


--
-- Name: jobs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.jobs (
    id bigint NOT NULL,
    queue character varying(255) NOT NULL,
    payload text NOT NULL,
    attempts smallint NOT NULL,
    reserved_at integer,
    available_at integer NOT NULL,
    created_at integer NOT NULL
);


--
-- Name: jobs_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.jobs_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: jobs_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.jobs_id_seq OWNED BY public.jobs.id;


--
-- Name: languages; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.languages (
    id integer NOT NULL,
    name character varying(255),
    language character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: languages_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.languages_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: languages_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.languages_id_seq OWNED BY public.languages.id;


--
-- Name: lc_countries; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.lc_countries (
    id integer NOT NULL,
    lc_region_id smallint NOT NULL,
    uid character(26) NOT NULL,
    official_name character varying(255) NOT NULL,
    capital character varying(255),
    iso_alpha_2 character varying(10) NOT NULL,
    iso_alpha_3 character varying(10) NOT NULL,
    iso_numeric smallint,
    international_phone character varying(150),
    geoname_id character varying(10),
    wmo character varying(10),
    independence_day date,
    population character varying(255),
    area character varying(255),
    gdp character varying(255),
    languages json,
    tld json,
    alternative_tld json,
    borders json,
    timezones json,
    currency json,
    flag_emoji json,
    flag_colors json,
    flag_colors_web json,
    flag_colors_contrast json,
    flag_colors_hex json,
    flag_colors_rgb json,
    flag_colors_cmyk json,
    flag_colors_hsl json,
    flag_colors_hsv json,
    flag_colors_pantone json,
    is_visible boolean DEFAULT true NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: COLUMN lc_countries.id; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.id IS 'Primary key: auto-incremented country ID.';


--
-- Name: COLUMN lc_countries.lc_region_id; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.lc_region_id IS 'Foreign key referencing the region this country belongs to.';


--
-- Name: COLUMN lc_countries.uid; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.uid IS 'Unique ULID for the country, sortable and lexicographically unique.';


--
-- Name: COLUMN lc_countries.official_name; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.official_name IS 'The official name of the country (e.g., "United States of America").';


--
-- Name: COLUMN lc_countries.capital; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.capital IS 'Capital city of the country.';


--
-- Name: COLUMN lc_countries.iso_alpha_2; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.iso_alpha_2 IS 'ISO 3166-1 alpha-2 code (e.g., "US" for the United States).';


--
-- Name: COLUMN lc_countries.iso_alpha_3; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.iso_alpha_3 IS 'ISO 3166-1 alpha-3 code (e.g., "USA" for the United States).';


--
-- Name: COLUMN lc_countries.iso_numeric; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.iso_numeric IS 'ISO 3166-1 numeric code for the country.';


--
-- Name: COLUMN lc_countries.international_phone; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.international_phone IS 'International dialing code (e.g., +1 for the United States).';


--
-- Name: COLUMN lc_countries.geoname_id; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.geoname_id IS 'Geonames ID for geographical reference.';


--
-- Name: COLUMN lc_countries.wmo; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.wmo IS 'World Meteorological Organization (WMO) abbreviation.';


--
-- Name: COLUMN lc_countries.independence_day; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.independence_day IS 'Year the country gained independence.';


--
-- Name: COLUMN lc_countries.population; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.population IS 'The country’s population.';


--
-- Name: COLUMN lc_countries.area; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.area IS 'Area of the country in square kilometers (km²).';


--
-- Name: COLUMN lc_countries.gdp; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.gdp IS 'Gross Domestic Product (GDP) in billions of US dollars.';


--
-- Name: COLUMN lc_countries.languages; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.languages IS 'List of official languages spoken in the country.';


--
-- Name: COLUMN lc_countries.tld; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.tld IS 'Top-level domain(s) used by the country (e.g., ".us" for the United States).';


--
-- Name: COLUMN lc_countries.alternative_tld; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.alternative_tld IS 'Alternative top-level domains the country may use.';


--
-- Name: COLUMN lc_countries.borders; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.borders IS 'List of neighboring countries sharing borders.';


--
-- Name: COLUMN lc_countries.timezones; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.timezones IS 'Main and other timezones used in the country.';


--
-- Name: COLUMN lc_countries.currency; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.currency IS 'Currency details including name, code, symbol, banknotes, coins, and unit conversions.';


--
-- Name: COLUMN lc_countries.flag_emoji; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.flag_emoji IS 'Emoji representation of the country’s flag.';


--
-- Name: COLUMN lc_countries.flag_colors; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.flag_colors IS 'Base colors of the country’s flag.';


--
-- Name: COLUMN lc_countries.flag_colors_web; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.flag_colors_web IS 'Web-safe color codes for the country’s flag.';


--
-- Name: COLUMN lc_countries.flag_colors_contrast; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.flag_colors_contrast IS 'Contrasting colors for use with flag colors for readability.';


--
-- Name: COLUMN lc_countries.flag_colors_hex; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.flag_colors_hex IS 'Hexadecimal color codes for the country’s flag.';


--
-- Name: COLUMN lc_countries.flag_colors_rgb; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.flag_colors_rgb IS 'RGB color values for the country’s flag.';


--
-- Name: COLUMN lc_countries.flag_colors_cmyk; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.flag_colors_cmyk IS 'CMYK color values for the country’s flag.';


--
-- Name: COLUMN lc_countries.flag_colors_hsl; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.flag_colors_hsl IS 'HSL (Hue, Saturation, Lightness) color values for the flag.';


--
-- Name: COLUMN lc_countries.flag_colors_hsv; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.flag_colors_hsv IS 'HSV (Hue, Saturation, Value) color values for the flag.';


--
-- Name: COLUMN lc_countries.flag_colors_pantone; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.flag_colors_pantone IS 'Pantone color codes for the country’s flag.';


--
-- Name: COLUMN lc_countries.is_visible; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries.is_visible IS 'Visibility flag to determine if the country is publicly visible.';


--
-- Name: lc_countries_coordinates; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.lc_countries_coordinates (
    id integer NOT NULL,
    lc_country_id integer NOT NULL,
    latitude character varying(255),
    longitude character varying(255),
    degrees_with_decimal character varying(255),
    degrees_minutes_seconds character varying(255),
    degrees_and_decimal_minutes character varying(255),
    gps json
);


--
-- Name: lc_countries_coordinates_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.lc_countries_coordinates_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: lc_countries_coordinates_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.lc_countries_coordinates_id_seq OWNED BY public.lc_countries_coordinates.id;


--
-- Name: lc_countries_extras; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.lc_countries_extras (
    id integer NOT NULL,
    lc_country_id integer NOT NULL,
    national_sport character varying(255),
    cybersecurity_agency character varying(255),
    popular_technologies json,
    internet json,
    religions json,
    international_organizations json
);


--
-- Name: COLUMN lc_countries_extras.id; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries_extras.id IS 'Primary key: auto-incremented extra information ID.';


--
-- Name: COLUMN lc_countries_extras.lc_country_id; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries_extras.lc_country_id IS 'Foreign key linking to the lc_countries table.';


--
-- Name: COLUMN lc_countries_extras.national_sport; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries_extras.national_sport IS 'The national sport of the country, if applicable.';


--
-- Name: COLUMN lc_countries_extras.cybersecurity_agency; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries_extras.cybersecurity_agency IS 'Name of the country''s national cybersecurity agency.';


--
-- Name: COLUMN lc_countries_extras.popular_technologies; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries_extras.popular_technologies IS 'A list of popular technologies used in the country (e.g., programming languages, platforms).';


--
-- Name: COLUMN lc_countries_extras.internet; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries_extras.internet IS 'Information about the country''s internet infrastructure, including speed and penetration.';


--
-- Name: COLUMN lc_countries_extras.religions; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries_extras.religions IS 'A list of religions practiced in the country.';


--
-- Name: COLUMN lc_countries_extras.international_organizations; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_countries_extras.international_organizations IS 'A list of international organizations the country is a member of (e.g., UN, WTO).';


--
-- Name: lc_countries_extras_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.lc_countries_extras_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: lc_countries_extras_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.lc_countries_extras_id_seq OWNED BY public.lc_countries_extras.id;


--
-- Name: lc_countries_geographical; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.lc_countries_geographical (
    id integer NOT NULL,
    lc_country_id integer NOT NULL,
    type character varying(255) NOT NULL,
    features_type character varying(255) NOT NULL,
    properties json NOT NULL,
    geometry json NOT NULL
);


--
-- Name: lc_countries_geographical_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.lc_countries_geographical_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: lc_countries_geographical_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.lc_countries_geographical_id_seq OWNED BY public.lc_countries_geographical.id;


--
-- Name: lc_countries_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.lc_countries_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: lc_countries_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.lc_countries_id_seq OWNED BY public.lc_countries.id;


--
-- Name: lc_countries_translations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.lc_countries_translations (
    id bigint NOT NULL,
    lc_country_id integer NOT NULL,
    name character varying(255) NOT NULL,
    slug character varying(255) NOT NULL,
    locale character varying(255) NOT NULL
);


--
-- Name: lc_countries_translations_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.lc_countries_translations_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: lc_countries_translations_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.lc_countries_translations_id_seq OWNED BY public.lc_countries_translations.id;


--
-- Name: lc_region_translations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.lc_region_translations (
    id smallint NOT NULL,
    lc_region_id smallint NOT NULL,
    name character varying(255) NOT NULL,
    slug character varying(255) NOT NULL,
    locale character varying(255) NOT NULL
);


--
-- Name: lc_region_translations_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.lc_region_translations_id_seq
    AS smallint
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: lc_region_translations_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.lc_region_translations_id_seq OWNED BY public.lc_region_translations.id;


--
-- Name: lc_regions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.lc_regions (
    id smallint NOT NULL,
    iso_alpha_2 character varying(10) NOT NULL,
    icao character varying(10) NOT NULL,
    iucn character varying(10) NOT NULL,
    tdwg character varying(10) NOT NULL,
    is_visible boolean DEFAULT true NOT NULL
);


--
-- Name: COLUMN lc_regions.iso_alpha_2; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_regions.iso_alpha_2 IS 'ISO 3166-1 Alpha-2 code';


--
-- Name: COLUMN lc_regions.icao; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_regions.icao IS 'International Civil Aviation Organization (ICAO) region';


--
-- Name: COLUMN lc_regions.iucn; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_regions.iucn IS 'International Union for Conservation of Nature (IUCN) region';


--
-- Name: COLUMN lc_regions.tdwg; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.lc_regions.tdwg IS 'World Geographical Scheme for Recording Plant Distributions code';


--
-- Name: lc_regions_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.lc_regions_id_seq
    AS smallint
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: lc_regions_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.lc_regions_id_seq OWNED BY public.lc_regions.id;


--
-- Name: lecturers; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.lecturers (
    id bigint NOT NULL,
    name character varying(255) NOT NULL,
    slug character varying(255) NOT NULL,
    active boolean DEFAULT true NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    description text,
    created_by bigint,
    subtitle text,
    intro text,
    twitter_username character varying(255),
    website text,
    lightning_address text,
    lnurl text,
    node_id character varying(255),
    nostr character varying(255),
    paynym text
);


--
-- Name: lecturers_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.lecturers_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: lecturers_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.lecturers_id_seq OWNED BY public.lecturers.id;


--
-- Name: libraries; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.libraries (
    id bigint NOT NULL,
    name character varying(255) NOT NULL,
    is_public boolean DEFAULT true NOT NULL,
    language_codes json DEFAULT '[]'::json NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    created_by bigint,
    parent_id bigint
);


--
-- Name: libraries_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.libraries_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: libraries_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.libraries_id_seq OWNED BY public.libraries.id;


--
-- Name: library_item_user; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.library_item_user (
    library_item_id bigint NOT NULL,
    user_id bigint NOT NULL
);


--
-- Name: library_items; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.library_items (
    id bigint NOT NULL,
    lecturer_id bigint NOT NULL,
    episode_id bigint,
    order_column integer NOT NULL,
    name character varying(255) NOT NULL,
    type character varying(255) NOT NULL,
    language_code character varying(255) NOT NULL,
    value text,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    created_by bigint,
    slug character varying(255),
    subtitle text,
    excerpt text,
    main_image_caption character varying(255),
    read_time character varying(255),
    approved boolean DEFAULT true NOT NULL,
    news boolean DEFAULT false NOT NULL,
    tweet boolean DEFAULT false NOT NULL,
    nostr_status text,
    value_to_be_paid text,
    sats bigint
);


--
-- Name: library_items_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.library_items_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: library_items_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.library_items_id_seq OWNED BY public.library_items.id;


--
-- Name: library_library_item; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.library_library_item (
    library_id bigint NOT NULL,
    library_item_id bigint NOT NULL
);


--
-- Name: login_keys; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.login_keys (
    id bigint NOT NULL,
    k1 character varying(255) NOT NULL,
    user_id bigint NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: login_keys_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.login_keys_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: login_keys_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.login_keys_id_seq OWNED BY public.login_keys.id;


--
-- Name: media; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.media (
    id bigint NOT NULL,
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


--
-- Name: media_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.media_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: media_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.media_id_seq OWNED BY public.media.id;


--
-- Name: meetup_event_nostr_rsvps; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.meetup_event_nostr_rsvps (
    id bigint NOT NULL,
    meetup_event_id bigint NOT NULL,
    pubkey character(64) NOT NULL,
    nostr_event_id character(64) NOT NULL,
    d_tag character varying(255) NOT NULL,
    status character varying(255) NOT NULL,
    rsvp_created_at bigint NOT NULL,
    user_id bigint,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    CONSTRAINT meetup_event_nostr_rsvps_status_check CHECK (((status)::text = ANY (ARRAY[('accepted'::character varying)::text, ('tentative'::character varying)::text, ('declined'::character varying)::text])))
);


--
-- Name: meetup_event_nostr_rsvps_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.meetup_event_nostr_rsvps_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: meetup_event_nostr_rsvps_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.meetup_event_nostr_rsvps_id_seq OWNED BY public.meetup_event_nostr_rsvps.id;


--
-- Name: meetup_event_rsvp_times; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.meetup_event_rsvp_times (
    id bigint NOT NULL,
    meetup_event_id bigint NOT NULL,
    user_id bigint NOT NULL,
    answered_at timestamp(0) without time zone NOT NULL
);


--
-- Name: meetup_event_rsvp_times_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.meetup_event_rsvp_times_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: meetup_event_rsvp_times_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.meetup_event_rsvp_times_id_seq OWNED BY public.meetup_event_rsvp_times.id;


--
-- Name: meetup_events; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.meetup_events (
    id bigint NOT NULL,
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
    "end" timestamp(0) without time zone,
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


--
-- Name: meetup_events_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.meetup_events_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: meetup_events_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.meetup_events_id_seq OWNED BY public.meetup_events.id;


--
-- Name: meetup_slug_redirects; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.meetup_slug_redirects (
    id bigint NOT NULL,
    meetup_id bigint NOT NULL,
    slug character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: meetup_slug_redirects_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.meetup_slug_redirects_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: meetup_slug_redirects_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.meetup_slug_redirects_id_seq OWNED BY public.meetup_slug_redirects.id;


--
-- Name: meetup_user; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.meetup_user (
    meetup_id bigint NOT NULL,
    user_id bigint NOT NULL,
    is_leader boolean DEFAULT false NOT NULL
);


--
-- Name: meetups; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.meetups (
    id bigint NOT NULL,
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


--
-- Name: meetups_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.meetups_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: meetups_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.meetups_id_seq OWNED BY public.meetups.id;


--
-- Name: merge_audits; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.merge_audits (
    id bigint NOT NULL,
    survivor_id bigint NOT NULL,
    loser_id bigint,
    direction character varying(255) NOT NULL,
    verified_identity character varying(255) NOT NULL,
    loser_snapshot json NOT NULL,
    moved_counts json NOT NULL,
    actor_id bigint,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: merge_audits_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.merge_audits_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: merge_audits_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.merge_audits_id_seq OWNED BY public.merge_audits.id;


--
-- Name: migrations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.migrations (
    id integer NOT NULL,
    migration character varying(255) NOT NULL,
    batch integer NOT NULL
);


--
-- Name: migrations_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.migrations_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: migrations_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.migrations_id_seq OWNED BY public.migrations.id;


--
-- Name: model_has_permissions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.model_has_permissions (
    permission_id bigint NOT NULL,
    model_type character varying(255) NOT NULL,
    model_id bigint NOT NULL
);


--
-- Name: model_has_roles; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.model_has_roles (
    role_id bigint NOT NULL,
    model_type character varying(255) NOT NULL,
    model_id bigint NOT NULL
);


--
-- Name: nova_field_attachments; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.nova_field_attachments (
    id integer NOT NULL,
    attachable_type character varying(255) NOT NULL,
    attachable_id integer NOT NULL,
    attachment character varying(255) NOT NULL,
    disk character varying(255) NOT NULL,
    url character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: nova_notifications; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.nova_notifications (
    id uuid NOT NULL,
    type character varying(255) NOT NULL,
    notifiable_type character varying(255) NOT NULL,
    notifiable_id bigint NOT NULL,
    data text NOT NULL,
    read_at timestamp(0) without time zone,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    deleted_at timestamp(0) without time zone
);


--
-- Name: nova_pending_field_attachments; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.nova_pending_field_attachments (
    id integer NOT NULL,
    draft_id character varying(255) NOT NULL,
    attachment character varying(255) NOT NULL,
    disk character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: nova_pending_trix_attachments_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.nova_pending_trix_attachments_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: nova_pending_trix_attachments_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.nova_pending_trix_attachments_id_seq OWNED BY public.nova_pending_field_attachments.id;


--
-- Name: nova_trix_attachments_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.nova_trix_attachments_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: nova_trix_attachments_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.nova_trix_attachments_id_seq OWNED BY public.nova_field_attachments.id;


--
-- Name: oauth_access_tokens; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.oauth_access_tokens (
    id character(80) NOT NULL,
    user_id bigint,
    client_id uuid NOT NULL,
    name character varying(255),
    scopes text,
    revoked boolean NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    expires_at timestamp(0) without time zone
);


--
-- Name: oauth_auth_codes; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.oauth_auth_codes (
    id character(80) NOT NULL,
    user_id bigint NOT NULL,
    client_id uuid NOT NULL,
    scopes text,
    revoked boolean NOT NULL,
    expires_at timestamp(0) without time zone
);


--
-- Name: oauth_clients; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.oauth_clients (
    id uuid NOT NULL,
    owner_type character varying(255),
    owner_id bigint,
    name character varying(255) NOT NULL,
    secret character varying(255),
    provider character varying(255),
    redirect_uris text NOT NULL,
    grant_types text NOT NULL,
    revoked boolean NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: oauth_device_codes; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.oauth_device_codes (
    id character(80) NOT NULL,
    user_id bigint,
    client_id uuid NOT NULL,
    user_code character(8) NOT NULL,
    scopes text NOT NULL,
    revoked boolean NOT NULL,
    user_approved_at timestamp(0) without time zone,
    last_polled_at timestamp(0) without time zone,
    expires_at timestamp(0) without time zone
);


--
-- Name: oauth_refresh_tokens; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.oauth_refresh_tokens (
    id character(80) NOT NULL,
    access_token_id character(80) NOT NULL,
    revoked boolean NOT NULL,
    expires_at timestamp(0) without time zone
);


--
-- Name: participants; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.participants (
    id bigint NOT NULL,
    first_name character varying(255) NOT NULL,
    last_name character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: participants_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.participants_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: participants_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.participants_id_seq OWNED BY public.participants.id;


--
-- Name: password_reset_tokens; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.password_reset_tokens (
    email character varying(255) NOT NULL,
    token character varying(255) NOT NULL,
    created_at timestamp(0) without time zone
);


--
-- Name: permissions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.permissions (
    id bigint NOT NULL,
    name character varying(255) NOT NULL,
    guard_name character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: permissions_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.permissions_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: permissions_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.permissions_id_seq OWNED BY public.permissions.id;


--
-- Name: personal_access_tokens; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.personal_access_tokens (
    id bigint NOT NULL,
    tokenable_type character varying(255) NOT NULL,
    tokenable_id bigint NOT NULL,
    name character varying(255) NOT NULL,
    token character varying(64) NOT NULL,
    abilities text,
    last_used_at timestamp(0) without time zone,
    expires_at timestamp(0) without time zone,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: personal_access_tokens_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.personal_access_tokens_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: personal_access_tokens_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.personal_access_tokens_id_seq OWNED BY public.personal_access_tokens.id;


--
-- Name: podcasts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.podcasts (
    id bigint NOT NULL,
    guid character varying(255) NOT NULL,
    locked boolean DEFAULT true NOT NULL,
    title character varying(255) NOT NULL,
    link character varying(255) NOT NULL,
    language_code character varying(255) NOT NULL,
    data json,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    created_by bigint
);


--
-- Name: podcasts_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.podcasts_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: podcasts_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.podcasts_id_seq OWNED BY public.podcasts.id;


--
-- Name: project_proposals; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.project_proposals (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    name character varying(255) NOT NULL,
    support_in_sats bigint NOT NULL,
    description text NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    created_by bigint,
    slug character varying(255) NOT NULL
);


--
-- Name: project_proposals_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.project_proposals_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: project_proposals_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.project_proposals_id_seq OWNED BY public.project_proposals.id;


--
-- Name: reactions_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.reactions_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: regions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.regions (
    id bigint NOT NULL,
    country_id bigint NOT NULL,
    code character varying(10) NOT NULL,
    name character varying(255) NOT NULL,
    slug character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: regions_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.regions_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: regions_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.regions_id_seq OWNED BY public.regions.id;


--
-- Name: registrations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.registrations (
    id bigint NOT NULL,
    course_event_id bigint NOT NULL,
    participant_id bigint NOT NULL,
    active boolean DEFAULT true NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: registrations_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.registrations_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: registrations_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.registrations_id_seq OWNED BY public.registrations.id;


--
-- Name: reputations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.reputations (
    id integer NOT NULL,
    name character varying(255) NOT NULL,
    point integer DEFAULT 0 NOT NULL,
    subject_id integer,
    subject_type character varying(255),
    payee_id integer,
    meta text,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: reputations_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.reputations_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: reputations_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.reputations_id_seq OWNED BY public.reputations.id;


--
-- Name: role_has_permissions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.role_has_permissions (
    permission_id bigint NOT NULL,
    role_id bigint NOT NULL
);


--
-- Name: roles; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.roles (
    id bigint NOT NULL,
    name character varying(255) NOT NULL,
    guard_name character varying(255) NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: roles_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.roles_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: roles_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.roles_id_seq OWNED BY public.roles.id;


--
-- Name: self_hosted_services; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.self_hosted_services (
    id bigint NOT NULL,
    created_by bigint,
    name character varying(255) NOT NULL,
    slug character varying(255) NOT NULL,
    intro text,
    url_clearnet text,
    url_onion text,
    url_i2p text,
    url_pkdns text,
    type character varying(255) NOT NULL,
    contact text,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    ip character varying(45),
    anon boolean DEFAULT false NOT NULL
);


--
-- Name: self_hosted_services_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.self_hosted_services_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: self_hosted_services_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.self_hosted_services_id_seq OWNED BY public.self_hosted_services.id;


--
-- Name: seo; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.seo (
    id bigint NOT NULL,
    model_type character varying(255) NOT NULL,
    model_id bigint NOT NULL,
    description text,
    title character varying(255),
    image character varying(255),
    author character varying(255),
    robots character varying(255),
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: seo_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.seo_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: seo_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.seo_id_seq OWNED BY public.seo.id;


--
-- Name: sessions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.sessions (
    id character varying(255) NOT NULL,
    user_id bigint,
    ip_address character varying(45),
    user_agent text,
    payload text NOT NULL,
    last_activity integer NOT NULL
);


--
-- Name: statuses; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.statuses (
    id integer NOT NULL,
    name character varying(255) NOT NULL,
    reason text,
    model_type character varying(255) NOT NULL,
    model_id bigint NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: statuses_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.statuses_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: statuses_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.statuses_id_seq OWNED BY public.statuses.id;


--
-- Name: taggables; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.taggables (
    tag_id bigint NOT NULL,
    taggable_type character varying(255) NOT NULL,
    taggable_id bigint NOT NULL
);


--
-- Name: tags; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.tags (
    id bigint NOT NULL,
    name json NOT NULL,
    slug json NOT NULL,
    type character varying(255),
    order_column integer,
    icon character varying(255) DEFAULT 'tag'::character varying NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    description json,
    featured boolean DEFAULT false NOT NULL,
    approved_at timestamp(0) without time zone,
    created_by bigint,
    source_locale character varying(8),
    is_commitment boolean DEFAULT false NOT NULL
);


--
-- Name: tags_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.tags_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: tags_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.tags_id_seq OWNED BY public.tags.id;


--
-- Name: team_invitations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.team_invitations (
    id bigint NOT NULL,
    team_id bigint NOT NULL,
    email character varying(255) NOT NULL,
    role character varying(255),
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: team_invitations_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.team_invitations_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: team_invitations_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.team_invitations_id_seq OWNED BY public.team_invitations.id;


--
-- Name: team_user; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.team_user (
    id bigint NOT NULL,
    team_id bigint NOT NULL,
    user_id bigint NOT NULL,
    role character varying(255),
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: team_user_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.team_user_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: team_user_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.team_user_id_seq OWNED BY public.team_user.id;


--
-- Name: teams; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.teams (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    name character varying(255) NOT NULL,
    personal_team boolean NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: teams_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.teams_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: teams_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.teams_id_seq OWNED BY public.teams.id;


--
-- Name: translations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.translations (
    id integer NOT NULL,
    language_id integer NOT NULL,
    "group" character varying(255),
    key text NOT NULL,
    value text,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: translations_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.translations_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: translations_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.translations_id_seq OWNED BY public.translations.id;


--
-- Name: twitter_accounts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.twitter_accounts (
    id bigint NOT NULL,
    twitter_id character varying(255) NOT NULL,
    nickname character varying(255) NOT NULL,
    token text,
    expires_in integer NOT NULL,
    data json NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    refresh_token text
);


--
-- Name: twitter_accounts_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.twitter_accounts_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: twitter_accounts_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.twitter_accounts_id_seq OWNED BY public.twitter_accounts.id;


--
-- Name: user_badges; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.user_badges (
    user_id integer NOT NULL,
    badge_id integer NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: users; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.users (
    id bigint NOT NULL,
    name character varying(255) NOT NULL,
    public_key text,
    email text,
    email_verified_at timestamp(0) without time zone,
    password character varying(255),
    remember_token character varying(100),
    current_team_id bigint,
    profile_photo_path character varying(2048),
    is_lecturer boolean DEFAULT false NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    two_factor_secret text,
    two_factor_recovery_codes text,
    two_factor_confirmed_at timestamp(0) without time zone,
    timezone character varying(255) DEFAULT 'Europe/Berlin'::character varying NOT NULL,
    reputation integer DEFAULT 0 NOT NULL,
    nostr character varying(255),
    change character varying(255),
    change_time timestamp(0) without time zone,
    lang_country character varying(5),
    meetup_privacy_hint_dismissed_at timestamp(0) without time zone,
    lightning_retired_at timestamp(0) without time zone
);


--
-- Name: users_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.users_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: users_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.users_id_seq OWNED BY public.users.id;


--
-- Name: votes; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.votes (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    project_proposal_id bigint NOT NULL,
    value integer NOT NULL,
    reason text,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    created_by bigint
);


--
-- Name: votes_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.votes_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: votes_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.votes_id_seq OWNED BY public.votes.id;


--
-- Name: webhook_deliveries; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.webhook_deliveries (
    id bigint NOT NULL,
    subscription_id bigint NOT NULL,
    api_change_id bigint,
    payload json NOT NULL,
    attempts smallint DEFAULT '0'::smallint NOT NULL,
    last_response_code smallint,
    delivered_at timestamp(0) without time zone,
    failed_at timestamp(0) without time zone,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);


--
-- Name: webhook_deliveries_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.webhook_deliveries_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: webhook_deliveries_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.webhook_deliveries_id_seq OWNED BY public.webhook_deliveries.id;


--
-- Name: webhook_subscriptions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.webhook_subscriptions (
    id bigint NOT NULL,
    user_id bigint NOT NULL,
    url text NOT NULL,
    secret text NOT NULL,
    resources json NOT NULL,
    approved_at timestamp(0) without time zone,
    active boolean DEFAULT true NOT NULL,
    consecutive_failures integer DEFAULT 0 NOT NULL,
    disabled_at timestamp(0) without time zone,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    reveal_secret boolean DEFAULT false NOT NULL,
    rejected_at timestamp(0) without time zone
);


--
-- Name: webhook_subscriptions_id_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.webhook_subscriptions_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: webhook_subscriptions_id_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.webhook_subscriptions_id_seq OWNED BY public.webhook_subscriptions.id;


--
-- Name: action_events id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.action_events ALTER COLUMN id SET DEFAULT nextval('public.action_events_id_seq'::regclass);


--
-- Name: api_changes id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.api_changes ALTER COLUMN id SET DEFAULT nextval('public.api_changes_id_seq'::regclass);


--
-- Name: badges id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.badges ALTER COLUMN id SET DEFAULT nextval('public.badges_id_seq'::regclass);


--
-- Name: categories id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.categories ALTER COLUMN id SET DEFAULT nextval('public.categories_id_seq'::regclass);


--
-- Name: cities id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cities ALTER COLUMN id SET DEFAULT nextval('public.cities_id_seq'::regclass);


--
-- Name: comment_notification_subscriptions id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.comment_notification_subscriptions ALTER COLUMN id SET DEFAULT nextval('public.comment_notification_subscriptions_id_seq'::regclass);


--
-- Name: comments id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.comments ALTER COLUMN id SET DEFAULT nextval('public.comments_id_seq'::regclass);


--
-- Name: countries id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.countries ALTER COLUMN id SET DEFAULT nextval('public.countries_id_seq'::regclass);


--
-- Name: course_events id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.course_events ALTER COLUMN id SET DEFAULT nextval('public.course_events_id_seq'::regclass);


--
-- Name: courses id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.courses ALTER COLUMN id SET DEFAULT nextval('public.courses_id_seq'::regclass);


--
-- Name: episodes id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.episodes ALTER COLUMN id SET DEFAULT nextval('public.episodes_id_seq'::regclass);


--
-- Name: failed_jobs id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.failed_jobs ALTER COLUMN id SET DEFAULT nextval('public.failed_jobs_id_seq'::regclass);


--
-- Name: features id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.features ALTER COLUMN id SET DEFAULT nextval('public.features_id_seq'::regclass);


--
-- Name: highscores id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.highscores ALTER COLUMN id SET DEFAULT nextval('public.highscores_id_seq'::regclass);


--
-- Name: jobs id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.jobs ALTER COLUMN id SET DEFAULT nextval('public.jobs_id_seq'::regclass);


--
-- Name: languages id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.languages ALTER COLUMN id SET DEFAULT nextval('public.languages_id_seq'::regclass);


--
-- Name: lc_countries id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries ALTER COLUMN id SET DEFAULT nextval('public.lc_countries_id_seq'::regclass);


--
-- Name: lc_countries_coordinates id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_coordinates ALTER COLUMN id SET DEFAULT nextval('public.lc_countries_coordinates_id_seq'::regclass);


--
-- Name: lc_countries_extras id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_extras ALTER COLUMN id SET DEFAULT nextval('public.lc_countries_extras_id_seq'::regclass);


--
-- Name: lc_countries_geographical id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_geographical ALTER COLUMN id SET DEFAULT nextval('public.lc_countries_geographical_id_seq'::regclass);


--
-- Name: lc_countries_translations id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_translations ALTER COLUMN id SET DEFAULT nextval('public.lc_countries_translations_id_seq'::regclass);


--
-- Name: lc_region_translations id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_region_translations ALTER COLUMN id SET DEFAULT nextval('public.lc_region_translations_id_seq'::regclass);


--
-- Name: lc_regions id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_regions ALTER COLUMN id SET DEFAULT nextval('public.lc_regions_id_seq'::regclass);


--
-- Name: lecturers id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lecturers ALTER COLUMN id SET DEFAULT nextval('public.lecturers_id_seq'::regclass);


--
-- Name: libraries id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.libraries ALTER COLUMN id SET DEFAULT nextval('public.libraries_id_seq'::regclass);


--
-- Name: library_items id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_items ALTER COLUMN id SET DEFAULT nextval('public.library_items_id_seq'::regclass);


--
-- Name: login_keys id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.login_keys ALTER COLUMN id SET DEFAULT nextval('public.login_keys_id_seq'::regclass);


--
-- Name: media id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.media ALTER COLUMN id SET DEFAULT nextval('public.media_id_seq'::regclass);


--
-- Name: meetup_event_nostr_rsvps id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_event_nostr_rsvps ALTER COLUMN id SET DEFAULT nextval('public.meetup_event_nostr_rsvps_id_seq'::regclass);


--
-- Name: meetup_event_rsvp_times id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_event_rsvp_times ALTER COLUMN id SET DEFAULT nextval('public.meetup_event_rsvp_times_id_seq'::regclass);


--
-- Name: meetup_events id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_events ALTER COLUMN id SET DEFAULT nextval('public.meetup_events_id_seq'::regclass);


--
-- Name: meetup_slug_redirects id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_slug_redirects ALTER COLUMN id SET DEFAULT nextval('public.meetup_slug_redirects_id_seq'::regclass);


--
-- Name: meetups id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetups ALTER COLUMN id SET DEFAULT nextval('public.meetups_id_seq'::regclass);


--
-- Name: merge_audits id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.merge_audits ALTER COLUMN id SET DEFAULT nextval('public.merge_audits_id_seq'::regclass);


--
-- Name: migrations id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.migrations ALTER COLUMN id SET DEFAULT nextval('public.migrations_id_seq'::regclass);


--
-- Name: nova_field_attachments id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.nova_field_attachments ALTER COLUMN id SET DEFAULT nextval('public.nova_trix_attachments_id_seq'::regclass);


--
-- Name: nova_pending_field_attachments id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.nova_pending_field_attachments ALTER COLUMN id SET DEFAULT nextval('public.nova_pending_trix_attachments_id_seq'::regclass);


--
-- Name: participants id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.participants ALTER COLUMN id SET DEFAULT nextval('public.participants_id_seq'::regclass);


--
-- Name: permissions id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.permissions ALTER COLUMN id SET DEFAULT nextval('public.permissions_id_seq'::regclass);


--
-- Name: personal_access_tokens id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.personal_access_tokens ALTER COLUMN id SET DEFAULT nextval('public.personal_access_tokens_id_seq'::regclass);


--
-- Name: podcasts id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.podcasts ALTER COLUMN id SET DEFAULT nextval('public.podcasts_id_seq'::regclass);


--
-- Name: project_proposals id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.project_proposals ALTER COLUMN id SET DEFAULT nextval('public.project_proposals_id_seq'::regclass);


--
-- Name: regions id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.regions ALTER COLUMN id SET DEFAULT nextval('public.regions_id_seq'::regclass);


--
-- Name: registrations id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.registrations ALTER COLUMN id SET DEFAULT nextval('public.registrations_id_seq'::regclass);


--
-- Name: reputations id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.reputations ALTER COLUMN id SET DEFAULT nextval('public.reputations_id_seq'::regclass);


--
-- Name: roles id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.roles ALTER COLUMN id SET DEFAULT nextval('public.roles_id_seq'::regclass);


--
-- Name: self_hosted_services id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.self_hosted_services ALTER COLUMN id SET DEFAULT nextval('public.self_hosted_services_id_seq'::regclass);


--
-- Name: seo id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.seo ALTER COLUMN id SET DEFAULT nextval('public.seo_id_seq'::regclass);


--
-- Name: statuses id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.statuses ALTER COLUMN id SET DEFAULT nextval('public.statuses_id_seq'::regclass);


--
-- Name: tags id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tags ALTER COLUMN id SET DEFAULT nextval('public.tags_id_seq'::regclass);


--
-- Name: team_invitations id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.team_invitations ALTER COLUMN id SET DEFAULT nextval('public.team_invitations_id_seq'::regclass);


--
-- Name: team_user id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.team_user ALTER COLUMN id SET DEFAULT nextval('public.team_user_id_seq'::regclass);


--
-- Name: teams id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.teams ALTER COLUMN id SET DEFAULT nextval('public.teams_id_seq'::regclass);


--
-- Name: translations id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.translations ALTER COLUMN id SET DEFAULT nextval('public.translations_id_seq'::regclass);


--
-- Name: twitter_accounts id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.twitter_accounts ALTER COLUMN id SET DEFAULT nextval('public.twitter_accounts_id_seq'::regclass);


--
-- Name: users id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.users ALTER COLUMN id SET DEFAULT nextval('public.users_id_seq'::regclass);


--
-- Name: votes id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.votes ALTER COLUMN id SET DEFAULT nextval('public.votes_id_seq'::regclass);


--
-- Name: webhook_deliveries id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.webhook_deliveries ALTER COLUMN id SET DEFAULT nextval('public.webhook_deliveries_id_seq'::regclass);


--
-- Name: webhook_subscriptions id; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.webhook_subscriptions ALTER COLUMN id SET DEFAULT nextval('public.webhook_subscriptions_id_seq'::regclass);


--
-- Name: action_events action_events_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.action_events
    ADD CONSTRAINT action_events_pkey PRIMARY KEY (id);


--
-- Name: api_changes api_changes_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.api_changes
    ADD CONSTRAINT api_changes_pkey PRIMARY KEY (id);


--
-- Name: badges badges_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.badges
    ADD CONSTRAINT badges_pkey PRIMARY KEY (id);


--
-- Name: blind_indexes blind_indexes_indexable_type_indexable_id_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.blind_indexes
    ADD CONSTRAINT blind_indexes_indexable_type_indexable_id_name_unique UNIQUE (indexable_type, indexable_id, name);


--
-- Name: categories categories_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.categories
    ADD CONSTRAINT categories_pkey PRIMARY KEY (id);


--
-- Name: categories categories_slug_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.categories
    ADD CONSTRAINT categories_slug_unique UNIQUE (slug);


--
-- Name: cities cities_osm_type_osm_id_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cities
    ADD CONSTRAINT cities_osm_type_osm_id_unique UNIQUE (osm_type, osm_id);


--
-- Name: cities cities_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cities
    ADD CONSTRAINT cities_pkey PRIMARY KEY (id);


--
-- Name: cities cities_slug_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cities
    ADD CONSTRAINT cities_slug_unique UNIQUE (slug);


--
-- Name: comment_notification_subscriptions comment_notification_subscriptions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.comment_notification_subscriptions
    ADD CONSTRAINT comment_notification_subscriptions_pkey PRIMARY KEY (id);


--
-- Name: comments comments_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.comments
    ADD CONSTRAINT comments_pkey PRIMARY KEY (id);


--
-- Name: countries countries_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.countries
    ADD CONSTRAINT countries_pkey PRIMARY KEY (id);


--
-- Name: course_events course_events_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.course_events
    ADD CONSTRAINT course_events_pkey PRIMARY KEY (id);


--
-- Name: courses courses_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.courses
    ADD CONSTRAINT courses_pkey PRIMARY KEY (id);


--
-- Name: episodes episodes_guid_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.episodes
    ADD CONSTRAINT episodes_guid_unique UNIQUE (guid);


--
-- Name: episodes episodes_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.episodes
    ADD CONSTRAINT episodes_pkey PRIMARY KEY (id);


--
-- Name: failed_jobs failed_jobs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.failed_jobs
    ADD CONSTRAINT failed_jobs_pkey PRIMARY KEY (id);


--
-- Name: failed_jobs failed_jobs_uuid_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.failed_jobs
    ADD CONSTRAINT failed_jobs_uuid_unique UNIQUE (uuid);


--
-- Name: features features_feature_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.features
    ADD CONSTRAINT features_feature_unique UNIQUE (feature);


--
-- Name: features features_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.features
    ADD CONSTRAINT features_pkey PRIMARY KEY (id);


--
-- Name: highscores highscores_npub_achieved_at_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.highscores
    ADD CONSTRAINT highscores_npub_achieved_at_unique UNIQUE (npub, achieved_at);


--
-- Name: highscores highscores_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.highscores
    ADD CONSTRAINT highscores_pkey PRIMARY KEY (id);


--
-- Name: jobs jobs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.jobs
    ADD CONSTRAINT jobs_pkey PRIMARY KEY (id);


--
-- Name: languages languages_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.languages
    ADD CONSTRAINT languages_pkey PRIMARY KEY (id);


--
-- Name: lc_countries_coordinates lc_countries_coordinates_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_coordinates
    ADD CONSTRAINT lc_countries_coordinates_pkey PRIMARY KEY (id);


--
-- Name: lc_countries_extras lc_countries_extras_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_extras
    ADD CONSTRAINT lc_countries_extras_pkey PRIMARY KEY (id);


--
-- Name: lc_countries_geographical lc_countries_geographical_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_geographical
    ADD CONSTRAINT lc_countries_geographical_pkey PRIMARY KEY (id);


--
-- Name: lc_countries lc_countries_lc_region_id_iso_alpha_2_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries
    ADD CONSTRAINT lc_countries_lc_region_id_iso_alpha_2_unique UNIQUE (lc_region_id, iso_alpha_2);


--
-- Name: lc_countries lc_countries_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries
    ADD CONSTRAINT lc_countries_pkey PRIMARY KEY (id);


--
-- Name: lc_countries_translations lc_countries_translations_lc_country_id_locale_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_translations
    ADD CONSTRAINT lc_countries_translations_lc_country_id_locale_unique UNIQUE (lc_country_id, locale);


--
-- Name: lc_countries_translations lc_countries_translations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_translations
    ADD CONSTRAINT lc_countries_translations_pkey PRIMARY KEY (id);


--
-- Name: lc_countries_translations lc_countries_translations_slug_locale_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_translations
    ADD CONSTRAINT lc_countries_translations_slug_locale_unique UNIQUE (slug, locale);


--
-- Name: lc_countries lc_countries_uid_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries
    ADD CONSTRAINT lc_countries_uid_unique UNIQUE (uid);


--
-- Name: lc_region_translations lc_region_translations_lc_region_id_locale_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_region_translations
    ADD CONSTRAINT lc_region_translations_lc_region_id_locale_unique UNIQUE (lc_region_id, locale);


--
-- Name: lc_region_translations lc_region_translations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_region_translations
    ADD CONSTRAINT lc_region_translations_pkey PRIMARY KEY (id);


--
-- Name: lc_region_translations lc_region_translations_slug_locale_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_region_translations
    ADD CONSTRAINT lc_region_translations_slug_locale_unique UNIQUE (slug, locale);


--
-- Name: lc_regions lc_regions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_regions
    ADD CONSTRAINT lc_regions_pkey PRIMARY KEY (id);


--
-- Name: lecturers lecturers_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lecturers
    ADD CONSTRAINT lecturers_name_unique UNIQUE (name);


--
-- Name: lecturers lecturers_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lecturers
    ADD CONSTRAINT lecturers_pkey PRIMARY KEY (id);


--
-- Name: lecturers lecturers_slug_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lecturers
    ADD CONSTRAINT lecturers_slug_unique UNIQUE (slug);


--
-- Name: libraries libraries_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.libraries
    ADD CONSTRAINT libraries_name_unique UNIQUE (name);


--
-- Name: libraries libraries_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.libraries
    ADD CONSTRAINT libraries_pkey PRIMARY KEY (id);


--
-- Name: library_item_user library_item_user_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_item_user
    ADD CONSTRAINT library_item_user_pkey PRIMARY KEY (library_item_id, user_id);


--
-- Name: library_items library_items_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_items
    ADD CONSTRAINT library_items_pkey PRIMARY KEY (id);


--
-- Name: library_items library_items_slug_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_items
    ADD CONSTRAINT library_items_slug_unique UNIQUE (slug);


--
-- Name: login_keys login_keys_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.login_keys
    ADD CONSTRAINT login_keys_pkey PRIMARY KEY (id);


--
-- Name: media media_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.media
    ADD CONSTRAINT media_pkey PRIMARY KEY (id);


--
-- Name: media media_uuid_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.media
    ADD CONSTRAINT media_uuid_unique UNIQUE (uuid);


--
-- Name: meetup_event_nostr_rsvps meetup_event_nostr_rsvps_meetup_event_id_pubkey_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_event_nostr_rsvps
    ADD CONSTRAINT meetup_event_nostr_rsvps_meetup_event_id_pubkey_unique UNIQUE (meetup_event_id, pubkey);


--
-- Name: meetup_event_nostr_rsvps meetup_event_nostr_rsvps_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_event_nostr_rsvps
    ADD CONSTRAINT meetup_event_nostr_rsvps_pkey PRIMARY KEY (id);


--
-- Name: meetup_event_rsvp_times meetup_event_rsvp_times_meetup_event_id_user_id_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_event_rsvp_times
    ADD CONSTRAINT meetup_event_rsvp_times_meetup_event_id_user_id_unique UNIQUE (meetup_event_id, user_id);


--
-- Name: meetup_event_rsvp_times meetup_event_rsvp_times_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_event_rsvp_times
    ADD CONSTRAINT meetup_event_rsvp_times_pkey PRIMARY KEY (id);


--
-- Name: meetup_events meetup_events_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_events
    ADD CONSTRAINT meetup_events_pkey PRIMARY KEY (id);


--
-- Name: meetup_slug_redirects meetup_slug_redirects_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_slug_redirects
    ADD CONSTRAINT meetup_slug_redirects_pkey PRIMARY KEY (id);


--
-- Name: meetup_slug_redirects meetup_slug_redirects_slug_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_slug_redirects
    ADD CONSTRAINT meetup_slug_redirects_slug_unique UNIQUE (slug);


--
-- Name: meetups meetups_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetups
    ADD CONSTRAINT meetups_name_unique UNIQUE (name);


--
-- Name: meetups meetups_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetups
    ADD CONSTRAINT meetups_pkey PRIMARY KEY (id);


--
-- Name: meetups meetups_slug_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetups
    ADD CONSTRAINT meetups_slug_unique UNIQUE (slug);


--
-- Name: merge_audits merge_audits_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.merge_audits
    ADD CONSTRAINT merge_audits_pkey PRIMARY KEY (id);


--
-- Name: migrations migrations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.migrations
    ADD CONSTRAINT migrations_pkey PRIMARY KEY (id);


--
-- Name: model_has_permissions model_has_permissions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.model_has_permissions
    ADD CONSTRAINT model_has_permissions_pkey PRIMARY KEY (permission_id, model_id, model_type);


--
-- Name: model_has_roles model_has_roles_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.model_has_roles
    ADD CONSTRAINT model_has_roles_pkey PRIMARY KEY (role_id, model_id, model_type);


--
-- Name: nova_notifications nova_notifications_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.nova_notifications
    ADD CONSTRAINT nova_notifications_pkey PRIMARY KEY (id);


--
-- Name: nova_pending_field_attachments nova_pending_trix_attachments_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.nova_pending_field_attachments
    ADD CONSTRAINT nova_pending_trix_attachments_pkey PRIMARY KEY (id);


--
-- Name: nova_field_attachments nova_trix_attachments_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.nova_field_attachments
    ADD CONSTRAINT nova_trix_attachments_pkey PRIMARY KEY (id);


--
-- Name: oauth_access_tokens oauth_access_tokens_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.oauth_access_tokens
    ADD CONSTRAINT oauth_access_tokens_pkey PRIMARY KEY (id);


--
-- Name: oauth_auth_codes oauth_auth_codes_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.oauth_auth_codes
    ADD CONSTRAINT oauth_auth_codes_pkey PRIMARY KEY (id);


--
-- Name: oauth_clients oauth_clients_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.oauth_clients
    ADD CONSTRAINT oauth_clients_pkey PRIMARY KEY (id);


--
-- Name: oauth_device_codes oauth_device_codes_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.oauth_device_codes
    ADD CONSTRAINT oauth_device_codes_pkey PRIMARY KEY (id);


--
-- Name: oauth_device_codes oauth_device_codes_user_code_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.oauth_device_codes
    ADD CONSTRAINT oauth_device_codes_user_code_unique UNIQUE (user_code);


--
-- Name: oauth_refresh_tokens oauth_refresh_tokens_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.oauth_refresh_tokens
    ADD CONSTRAINT oauth_refresh_tokens_pkey PRIMARY KEY (id);


--
-- Name: participants participants_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.participants
    ADD CONSTRAINT participants_pkey PRIMARY KEY (id);


--
-- Name: permissions permissions_name_guard_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.permissions
    ADD CONSTRAINT permissions_name_guard_name_unique UNIQUE (name, guard_name);


--
-- Name: permissions permissions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.permissions
    ADD CONSTRAINT permissions_pkey PRIMARY KEY (id);


--
-- Name: personal_access_tokens personal_access_tokens_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.personal_access_tokens
    ADD CONSTRAINT personal_access_tokens_pkey PRIMARY KEY (id);


--
-- Name: personal_access_tokens personal_access_tokens_token_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.personal_access_tokens
    ADD CONSTRAINT personal_access_tokens_token_unique UNIQUE (token);


--
-- Name: podcasts podcasts_guid_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.podcasts
    ADD CONSTRAINT podcasts_guid_unique UNIQUE (guid);


--
-- Name: podcasts podcasts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.podcasts
    ADD CONSTRAINT podcasts_pkey PRIMARY KEY (id);


--
-- Name: project_proposals project_proposals_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.project_proposals
    ADD CONSTRAINT project_proposals_name_unique UNIQUE (name);


--
-- Name: project_proposals project_proposals_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.project_proposals
    ADD CONSTRAINT project_proposals_pkey PRIMARY KEY (id);


--
-- Name: project_proposals project_proposals_slug_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.project_proposals
    ADD CONSTRAINT project_proposals_slug_unique UNIQUE (slug);


--
-- Name: regions regions_country_id_code_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.regions
    ADD CONSTRAINT regions_country_id_code_unique UNIQUE (country_id, code);


--
-- Name: regions regions_country_id_slug_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.regions
    ADD CONSTRAINT regions_country_id_slug_unique UNIQUE (country_id, slug);


--
-- Name: regions regions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.regions
    ADD CONSTRAINT regions_pkey PRIMARY KEY (id);


--
-- Name: registrations registrations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.registrations
    ADD CONSTRAINT registrations_pkey PRIMARY KEY (id);


--
-- Name: reputations reputations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.reputations
    ADD CONSTRAINT reputations_pkey PRIMARY KEY (id);


--
-- Name: role_has_permissions role_has_permissions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.role_has_permissions
    ADD CONSTRAINT role_has_permissions_pkey PRIMARY KEY (permission_id, role_id);


--
-- Name: roles roles_name_guard_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.roles
    ADD CONSTRAINT roles_name_guard_name_unique UNIQUE (name, guard_name);


--
-- Name: roles roles_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.roles
    ADD CONSTRAINT roles_pkey PRIMARY KEY (id);


--
-- Name: self_hosted_services self_hosted_services_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.self_hosted_services
    ADD CONSTRAINT self_hosted_services_pkey PRIMARY KEY (id);


--
-- Name: self_hosted_services self_hosted_services_slug_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.self_hosted_services
    ADD CONSTRAINT self_hosted_services_slug_unique UNIQUE (slug);


--
-- Name: seo seo_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.seo
    ADD CONSTRAINT seo_pkey PRIMARY KEY (id);


--
-- Name: sessions sessions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sessions
    ADD CONSTRAINT sessions_pkey PRIMARY KEY (id);


--
-- Name: statuses statuses_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.statuses
    ADD CONSTRAINT statuses_pkey PRIMARY KEY (id);


--
-- Name: taggables taggables_tag_id_taggable_id_taggable_type_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.taggables
    ADD CONSTRAINT taggables_tag_id_taggable_id_taggable_type_unique UNIQUE (tag_id, taggable_id, taggable_type);


--
-- Name: tags tags_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tags
    ADD CONSTRAINT tags_pkey PRIMARY KEY (id);


--
-- Name: team_invitations team_invitations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.team_invitations
    ADD CONSTRAINT team_invitations_pkey PRIMARY KEY (id);


--
-- Name: team_invitations team_invitations_team_id_email_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.team_invitations
    ADD CONSTRAINT team_invitations_team_id_email_unique UNIQUE (team_id, email);


--
-- Name: team_user team_user_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.team_user
    ADD CONSTRAINT team_user_pkey PRIMARY KEY (id);


--
-- Name: team_user team_user_team_id_user_id_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.team_user
    ADD CONSTRAINT team_user_team_id_user_id_unique UNIQUE (team_id, user_id);


--
-- Name: teams teams_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.teams
    ADD CONSTRAINT teams_pkey PRIMARY KEY (id);


--
-- Name: translations translations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.translations
    ADD CONSTRAINT translations_pkey PRIMARY KEY (id);


--
-- Name: twitter_accounts twitter_accounts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.twitter_accounts
    ADD CONSTRAINT twitter_accounts_pkey PRIMARY KEY (id);


--
-- Name: user_badges user_badges_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.user_badges
    ADD CONSTRAINT user_badges_pkey PRIMARY KEY (user_id, badge_id);


--
-- Name: users users_email_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_email_unique UNIQUE (email);


--
-- Name: users users_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_pkey PRIMARY KEY (id);


--
-- Name: users users_public_key_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_public_key_unique UNIQUE (public_key);


--
-- Name: votes votes_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.votes
    ADD CONSTRAINT votes_pkey PRIMARY KEY (id);


--
-- Name: webhook_deliveries webhook_deliveries_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.webhook_deliveries
    ADD CONSTRAINT webhook_deliveries_pkey PRIMARY KEY (id);


--
-- Name: webhook_subscriptions webhook_subscriptions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.webhook_subscriptions
    ADD CONSTRAINT webhook_subscriptions_pkey PRIMARY KEY (id);


--
-- Name: action_events_actionable_type_actionable_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX action_events_actionable_type_actionable_id_index ON public.action_events USING btree (actionable_type, actionable_id);


--
-- Name: action_events_batch_id_model_type_model_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX action_events_batch_id_model_type_model_id_index ON public.action_events USING btree (batch_id, model_type, model_id);


--
-- Name: action_events_target_type_target_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX action_events_target_type_target_id_index ON public.action_events USING btree (target_type, target_id);


--
-- Name: action_events_user_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX action_events_user_id_index ON public.action_events USING btree (user_id);


--
-- Name: api_changes_occurred_at_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX api_changes_occurred_at_index ON public.api_changes USING btree (occurred_at);


--
-- Name: api_changes_resource_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX api_changes_resource_id_index ON public.api_changes USING btree (resource, id);


--
-- Name: blind_indexes_indexable_type_indexable_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX blind_indexes_indexable_type_indexable_id_index ON public.blind_indexes USING btree (indexable_type, indexable_id);


--
-- Name: blind_indexes_name_value_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX blind_indexes_name_value_index ON public.blind_indexes USING btree (name, value);


--
-- Name: cn_subscriptions_commentable; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX cn_subscriptions_commentable ON public.comment_notification_subscriptions USING btree (commentable_type, commentable_id);


--
-- Name: cn_subscriptions_subscriber; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX cn_subscriptions_subscriber ON public.comment_notification_subscriptions USING btree (subscriber_type, subscriber_id);


--
-- Name: commentator_comments; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX commentator_comments ON public.comments USING btree (commentator_type, commentator_id);


--
-- Name: comments_commentable_type_commentable_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX comments_commentable_type_commentable_id_index ON public.comments USING btree (commentable_type, commentable_id);


--
-- Name: countries_name_code_longitude_latitude_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX countries_name_code_longitude_latitude_index ON public.countries USING btree (name, code, longitude, latitude);


--
-- Name: countries_osm_type_osm_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX countries_osm_type_osm_id_index ON public.countries USING btree (osm_type, osm_id);


--
-- Name: course_events_osm_type_osm_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX course_events_osm_type_osm_id_index ON public.course_events USING btree (osm_type, osm_id);


--
-- Name: courses_description_fulltext; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX courses_description_fulltext ON public.courses USING gin (to_tsvector('english'::regconfig, description));


--
-- Name: highscores_satoshis_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX highscores_satoshis_index ON public.highscores USING btree (satoshis);


--
-- Name: jobs_queue_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX jobs_queue_index ON public.jobs USING btree (queue);


--
-- Name: languages_name_language_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX languages_name_language_index ON public.languages USING btree (name, language);


--
-- Name: lc_countries_translations_locale_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX lc_countries_translations_locale_index ON public.lc_countries_translations USING btree (locale);


--
-- Name: lc_region_translations_locale_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX lc_region_translations_locale_index ON public.lc_region_translations USING btree (locale);


--
-- Name: lecturers_description_fulltext; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX lecturers_description_fulltext ON public.lecturers USING gin (to_tsvector('english'::regconfig, description));


--
-- Name: library_item_user_library_item_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX library_item_user_library_item_id_index ON public.library_item_user USING btree (library_item_id);


--
-- Name: library_item_user_user_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX library_item_user_user_id_index ON public.library_item_user USING btree (user_id);


--
-- Name: login_keys_user_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX login_keys_user_id_index ON public.login_keys USING btree (user_id);


--
-- Name: media_model_type_model_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX media_model_type_model_id_index ON public.media USING btree (model_type, model_id);


--
-- Name: media_order_column_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX media_order_column_index ON public.media USING btree (order_column);


--
-- Name: meetup_event_nostr_rsvps_pubkey_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX meetup_event_nostr_rsvps_pubkey_index ON public.meetup_event_nostr_rsvps USING btree (pubkey);


--
-- Name: meetup_events_osm_type_osm_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX meetup_events_osm_type_osm_id_index ON public.meetup_events USING btree (osm_type, osm_id);


--
-- Name: meetup_events_recurrence_group_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX meetup_events_recurrence_group_index ON public.meetup_events USING btree (recurrence_group);


--
-- Name: meetups_lower_name_unique; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX meetups_lower_name_unique ON public.meetups USING btree (lower((name)::text));


--
-- Name: model_has_permissions_model_id_model_type_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX model_has_permissions_model_id_model_type_index ON public.model_has_permissions USING btree (model_id, model_type);


--
-- Name: model_has_roles_model_id_model_type_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX model_has_roles_model_id_model_type_index ON public.model_has_roles USING btree (model_id, model_type);


--
-- Name: nova_notifications_notifiable_type_notifiable_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX nova_notifications_notifiable_type_notifiable_id_index ON public.nova_notifications USING btree (notifiable_type, notifiable_id);


--
-- Name: nova_pending_trix_attachments_draft_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX nova_pending_trix_attachments_draft_id_index ON public.nova_pending_field_attachments USING btree (draft_id);


--
-- Name: nova_trix_attachments_attachable_type_attachable_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX nova_trix_attachments_attachable_type_attachable_id_index ON public.nova_field_attachments USING btree (attachable_type, attachable_id);


--
-- Name: nova_trix_attachments_url_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX nova_trix_attachments_url_index ON public.nova_field_attachments USING btree (url);


--
-- Name: oauth_access_tokens_user_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX oauth_access_tokens_user_id_index ON public.oauth_access_tokens USING btree (user_id);


--
-- Name: oauth_auth_codes_user_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX oauth_auth_codes_user_id_index ON public.oauth_auth_codes USING btree (user_id);


--
-- Name: oauth_clients_owner_type_owner_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX oauth_clients_owner_type_owner_id_index ON public.oauth_clients USING btree (owner_type, owner_id);


--
-- Name: oauth_device_codes_client_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX oauth_device_codes_client_id_index ON public.oauth_device_codes USING btree (client_id);


--
-- Name: oauth_device_codes_user_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX oauth_device_codes_user_id_index ON public.oauth_device_codes USING btree (user_id);


--
-- Name: oauth_refresh_tokens_access_token_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX oauth_refresh_tokens_access_token_id_index ON public.oauth_refresh_tokens USING btree (access_token_id);


--
-- Name: password_resets_email_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX password_resets_email_index ON public.password_reset_tokens USING btree (email);


--
-- Name: personal_access_tokens_tokenable_type_tokenable_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX personal_access_tokens_tokenable_type_tokenable_id_index ON public.personal_access_tokens USING btree (tokenable_type, tokenable_id);


--
-- Name: self_hosted_services_created_by_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX self_hosted_services_created_by_index ON public.self_hosted_services USING btree (created_by);


--
-- Name: seo_model_type_model_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX seo_model_type_model_id_index ON public.seo USING btree (model_type, model_id);


--
-- Name: sessions_last_activity_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX sessions_last_activity_index ON public.sessions USING btree (last_activity);


--
-- Name: sessions_user_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX sessions_user_id_index ON public.sessions USING btree (user_id);


--
-- Name: statuses_model_type_model_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX statuses_model_type_model_id_index ON public.statuses USING btree (model_type, model_id);


--
-- Name: taggables_taggable_type_taggable_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX taggables_taggable_type_taggable_id_index ON public.taggables USING btree (taggable_type, taggable_id);


--
-- Name: tags_approved_at_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX tags_approved_at_index ON public.tags USING btree (approved_at);


--
-- Name: tags_featured_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX tags_featured_index ON public.tags USING btree (featured);


--
-- Name: teams_user_id_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX teams_user_id_index ON public.teams USING btree (user_id);


--
-- Name: translations_value_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX translations_value_index ON public.translations USING btree (value);


--
-- Name: webhook_deliveries_subscription_id_failed_at_index; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX webhook_deliveries_subscription_id_failed_at_index ON public.webhook_deliveries USING btree (subscription_id, failed_at);


--
-- Name: api_changes api_changes_user_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.api_changes
    ADD CONSTRAINT api_changes_user_id_foreign FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE SET NULL;


--
-- Name: category_course category_course_category_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.category_course
    ADD CONSTRAINT category_course_category_id_foreign FOREIGN KEY (category_id) REFERENCES public.categories(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: category_course category_course_course_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.category_course
    ADD CONSTRAINT category_course_course_id_foreign FOREIGN KEY (course_id) REFERENCES public.courses(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: cities cities_country_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cities
    ADD CONSTRAINT cities_country_id_foreign FOREIGN KEY (country_id) REFERENCES public.countries(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: cities cities_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cities
    ADD CONSTRAINT cities_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: cities cities_region_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cities
    ADD CONSTRAINT cities_region_id_foreign FOREIGN KEY (region_id) REFERENCES public.regions(id) ON DELETE SET NULL;


--
-- Name: comments comments_parent_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.comments
    ADD CONSTRAINT comments_parent_id_foreign FOREIGN KEY (parent_id) REFERENCES public.comments(id) ON DELETE CASCADE;


--
-- Name: course_events course_events_city_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.course_events
    ADD CONSTRAINT course_events_city_id_foreign FOREIGN KEY (city_id) REFERENCES public.cities(id) ON DELETE SET NULL;


--
-- Name: course_events course_events_course_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.course_events
    ADD CONSTRAINT course_events_course_id_foreign FOREIGN KEY (course_id) REFERENCES public.courses(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: course_events course_events_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.course_events
    ADD CONSTRAINT course_events_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: courses courses_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.courses
    ADD CONSTRAINT courses_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: courses courses_lecturer_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.courses
    ADD CONSTRAINT courses_lecturer_id_foreign FOREIGN KEY (lecturer_id) REFERENCES public.lecturers(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: episodes episodes_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.episodes
    ADD CONSTRAINT episodes_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: episodes episodes_podcast_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.episodes
    ADD CONSTRAINT episodes_podcast_id_foreign FOREIGN KEY (podcast_id) REFERENCES public.podcasts(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: lc_countries_coordinates lc_countries_coordinates_lc_country_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_coordinates
    ADD CONSTRAINT lc_countries_coordinates_lc_country_id_foreign FOREIGN KEY (lc_country_id) REFERENCES public.lc_countries(id) ON DELETE CASCADE;


--
-- Name: lc_countries_extras lc_countries_extras_lc_country_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_extras
    ADD CONSTRAINT lc_countries_extras_lc_country_id_foreign FOREIGN KEY (lc_country_id) REFERENCES public.lc_countries(id) ON DELETE CASCADE;


--
-- Name: lc_countries_geographical lc_countries_geographical_lc_country_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_geographical
    ADD CONSTRAINT lc_countries_geographical_lc_country_id_foreign FOREIGN KEY (lc_country_id) REFERENCES public.lc_countries(id) ON DELETE CASCADE;


--
-- Name: lc_countries lc_countries_lc_region_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries
    ADD CONSTRAINT lc_countries_lc_region_id_foreign FOREIGN KEY (lc_region_id) REFERENCES public.lc_regions(id) ON DELETE CASCADE;


--
-- Name: lc_countries_translations lc_countries_translations_lc_country_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_countries_translations
    ADD CONSTRAINT lc_countries_translations_lc_country_id_foreign FOREIGN KEY (lc_country_id) REFERENCES public.lc_countries(id) ON DELETE CASCADE;


--
-- Name: lc_region_translations lc_region_translations_lc_region_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lc_region_translations
    ADD CONSTRAINT lc_region_translations_lc_region_id_foreign FOREIGN KEY (lc_region_id) REFERENCES public.lc_regions(id) ON DELETE CASCADE;


--
-- Name: lecturers lecturers_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lecturers
    ADD CONSTRAINT lecturers_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: libraries libraries_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.libraries
    ADD CONSTRAINT libraries_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: library_item_user library_item_user_library_item_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_item_user
    ADD CONSTRAINT library_item_user_library_item_id_foreign FOREIGN KEY (library_item_id) REFERENCES public.library_items(id) ON DELETE CASCADE;


--
-- Name: library_item_user library_item_user_user_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_item_user
    ADD CONSTRAINT library_item_user_user_id_foreign FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;


--
-- Name: library_items library_items_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_items
    ADD CONSTRAINT library_items_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: library_items library_items_episode_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_items
    ADD CONSTRAINT library_items_episode_id_foreign FOREIGN KEY (episode_id) REFERENCES public.episodes(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: library_items library_items_lecturer_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_items
    ADD CONSTRAINT library_items_lecturer_id_foreign FOREIGN KEY (lecturer_id) REFERENCES public.lecturers(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: library_library_item library_library_item_library_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_library_item
    ADD CONSTRAINT library_library_item_library_id_foreign FOREIGN KEY (library_id) REFERENCES public.libraries(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: library_library_item library_library_item_library_item_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.library_library_item
    ADD CONSTRAINT library_library_item_library_item_id_foreign FOREIGN KEY (library_item_id) REFERENCES public.library_items(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: meetup_event_nostr_rsvps meetup_event_nostr_rsvps_meetup_event_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_event_nostr_rsvps
    ADD CONSTRAINT meetup_event_nostr_rsvps_meetup_event_id_foreign FOREIGN KEY (meetup_event_id) REFERENCES public.meetup_events(id) ON DELETE CASCADE;


--
-- Name: meetup_event_nostr_rsvps meetup_event_nostr_rsvps_user_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_event_nostr_rsvps
    ADD CONSTRAINT meetup_event_nostr_rsvps_user_id_foreign FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE SET NULL;


--
-- Name: meetup_event_rsvp_times meetup_event_rsvp_times_meetup_event_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_event_rsvp_times
    ADD CONSTRAINT meetup_event_rsvp_times_meetup_event_id_foreign FOREIGN KEY (meetup_event_id) REFERENCES public.meetup_events(id) ON DELETE CASCADE;


--
-- Name: meetup_event_rsvp_times meetup_event_rsvp_times_user_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_event_rsvp_times
    ADD CONSTRAINT meetup_event_rsvp_times_user_id_foreign FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;


--
-- Name: meetup_events meetup_events_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_events
    ADD CONSTRAINT meetup_events_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: meetup_events meetup_events_meetup_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_events
    ADD CONSTRAINT meetup_events_meetup_id_foreign FOREIGN KEY (meetup_id) REFERENCES public.meetups(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: meetup_slug_redirects meetup_slug_redirects_meetup_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_slug_redirects
    ADD CONSTRAINT meetup_slug_redirects_meetup_id_foreign FOREIGN KEY (meetup_id) REFERENCES public.meetups(id) ON DELETE CASCADE;


--
-- Name: meetup_user meetup_user_meetup_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_user
    ADD CONSTRAINT meetup_user_meetup_id_foreign FOREIGN KEY (meetup_id) REFERENCES public.meetups(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: meetup_user meetup_user_user_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetup_user
    ADD CONSTRAINT meetup_user_user_id_foreign FOREIGN KEY (user_id) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: meetups meetups_city_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetups
    ADD CONSTRAINT meetups_city_id_foreign FOREIGN KEY (city_id) REFERENCES public.cities(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: meetups meetups_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.meetups
    ADD CONSTRAINT meetups_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: merge_audits merge_audits_actor_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.merge_audits
    ADD CONSTRAINT merge_audits_actor_id_foreign FOREIGN KEY (actor_id) REFERENCES public.users(id) ON DELETE SET NULL;


--
-- Name: merge_audits merge_audits_survivor_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.merge_audits
    ADD CONSTRAINT merge_audits_survivor_id_foreign FOREIGN KEY (survivor_id) REFERENCES public.users(id) ON DELETE CASCADE;


--
-- Name: model_has_permissions model_has_permissions_permission_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.model_has_permissions
    ADD CONSTRAINT model_has_permissions_permission_id_foreign FOREIGN KEY (permission_id) REFERENCES public.permissions(id) ON DELETE CASCADE;


--
-- Name: model_has_roles model_has_roles_role_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.model_has_roles
    ADD CONSTRAINT model_has_roles_role_id_foreign FOREIGN KEY (role_id) REFERENCES public.roles(id) ON DELETE CASCADE;


--
-- Name: podcasts podcasts_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.podcasts
    ADD CONSTRAINT podcasts_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: project_proposals project_proposals_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.project_proposals
    ADD CONSTRAINT project_proposals_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON DELETE SET NULL;


--
-- Name: project_proposals project_proposals_user_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.project_proposals
    ADD CONSTRAINT project_proposals_user_id_foreign FOREIGN KEY (user_id) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: regions regions_country_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.regions
    ADD CONSTRAINT regions_country_id_foreign FOREIGN KEY (country_id) REFERENCES public.countries(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: registrations registrations_course_event_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.registrations
    ADD CONSTRAINT registrations_course_event_id_foreign FOREIGN KEY (course_event_id) REFERENCES public.course_events(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: registrations registrations_participant_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.registrations
    ADD CONSTRAINT registrations_participant_id_foreign FOREIGN KEY (participant_id) REFERENCES public.participants(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: role_has_permissions role_has_permissions_permission_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.role_has_permissions
    ADD CONSTRAINT role_has_permissions_permission_id_foreign FOREIGN KEY (permission_id) REFERENCES public.permissions(id) ON DELETE CASCADE;


--
-- Name: role_has_permissions role_has_permissions_role_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.role_has_permissions
    ADD CONSTRAINT role_has_permissions_role_id_foreign FOREIGN KEY (role_id) REFERENCES public.roles(id) ON DELETE CASCADE;


--
-- Name: self_hosted_services self_hosted_services_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.self_hosted_services
    ADD CONSTRAINT self_hosted_services_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: taggables taggables_tag_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.taggables
    ADD CONSTRAINT taggables_tag_id_foreign FOREIGN KEY (tag_id) REFERENCES public.tags(id) ON DELETE CASCADE;


--
-- Name: tags tags_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tags
    ADD CONSTRAINT tags_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE SET NULL;


--
-- Name: team_invitations team_invitations_team_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.team_invitations
    ADD CONSTRAINT team_invitations_team_id_foreign FOREIGN KEY (team_id) REFERENCES public.teams(id) ON DELETE CASCADE;


--
-- Name: translations translations_language_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.translations
    ADD CONSTRAINT translations_language_id_foreign FOREIGN KEY (language_id) REFERENCES public.languages(id);


--
-- Name: votes votes_created_by_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.votes
    ADD CONSTRAINT votes_created_by_foreign FOREIGN KEY (created_by) REFERENCES public.users(id) ON DELETE SET NULL;


--
-- Name: votes votes_project_proposal_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.votes
    ADD CONSTRAINT votes_project_proposal_id_foreign FOREIGN KEY (project_proposal_id) REFERENCES public.project_proposals(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: votes votes_user_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.votes
    ADD CONSTRAINT votes_user_id_foreign FOREIGN KEY (user_id) REFERENCES public.users(id) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: webhook_deliveries webhook_deliveries_api_change_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.webhook_deliveries
    ADD CONSTRAINT webhook_deliveries_api_change_id_foreign FOREIGN KEY (api_change_id) REFERENCES public.api_changes(id) ON DELETE SET NULL;


--
-- Name: webhook_deliveries webhook_deliveries_subscription_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.webhook_deliveries
    ADD CONSTRAINT webhook_deliveries_subscription_id_foreign FOREIGN KEY (subscription_id) REFERENCES public.webhook_subscriptions(id) ON DELETE CASCADE;


--
-- Name: webhook_subscriptions webhook_subscriptions_user_id_foreign; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.webhook_subscriptions
    ADD CONSTRAINT webhook_subscriptions_user_id_foreign FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;


--
-- PostgreSQL database dump complete
--

\unrestrict MDe8MzoYPIY0IvhT8UsoQA0IOoRwtq7xkprfWR3aVMVpwBIUggqO67o8BrEhPlW

--
-- PostgreSQL database dump
--

\restrict mbj5rB26lHarpyyaQS64dg0Llir2IaFJbgDC7PckMRVAyAw8lyGJMdCzvtTeE5N

-- Dumped from database version 18.7 (Debian 18.7-1.pgdg13+5)
-- Dumped by pg_dump version 18.7

SET statement_timeout = 0;
SET lock_timeout = 0;
SET idle_in_transaction_session_timeout = 0;
SET transaction_timeout = 0;
SET client_encoding = 'UTF8';
SET standard_conforming_strings = on;
SELECT pg_catalog.set_config('search_path', '', false);
SET check_function_bodies = false;
SET xmloption = content;
SET client_min_messages = warning;
SET row_security = off;

--
-- Data for Name: migrations; Type: TABLE DATA; Schema: public; Owner: -
--

COPY public.migrations (id, migration, batch) FROM stdin;
1	2014_10_12_000000_create_users_table	1
2	2014_10_12_100000_create_password_resets_table	1
3	2014_10_12_200000_add_two_factor_columns_to_users_table	1
4	2018_01_01_000000_create_action_events_table	1
5	2019_05_10_000000_add_fields_to_action_events_table	1
6	2019_08_19_000000_create_failed_jobs_table	1
7	2019_12_14_000001_create_personal_access_tokens_table	1
8	2020_05_21_100000_create_teams_table	1
9	2020_05_21_200000_create_team_user_table	1
10	2020_05_21_300000_create_permission_tables	1
11	2020_05_21_300000_create_team_invitations_table	1
12	2021_08_25_193039_create_nova_notifications_table	1
13	2022_04_26_000000_add_fields_to_nova_notifications_table	1
14	2022_12_01_145948_create_countries_table	1
15	2022_12_01_145949_create_cities_table	1
16	2022_12_01_145950_create_lecturers_table	1
17	2022_12_01_145951_create_participants_table	1
18	2022_12_01_145952_create_categories_table	1
19	2022_12_01_145953_create_courses_table	1
20	2022_12_01_145954_create_venues_table	1
21	2022_12_01_145955_create_course_events_table	1
22	2022_12_01_145956_create_registrations_table	1
23	2022_12_01_145957_create_category_course_table	1
24	2022_12_01_180529_create_login_keys_table	1
25	2022_12_01_210526_add_geo_fields_to_cities_table	1
26	2022_12_01_214707_create_media_table	1
27	2022_12_02_133043_add_timezone_field_to_users_table	1
28	2022_12_02_162000_create_trix_tables	1
29	2022_12_02_162124_add_description_field_to_lecturers_table	1
30	2022_12_03_180232_add_description_field_to_courses_table	1
31	2022_12_03_183452_add_link_field_to_course_events_table	1
32	2022_12_04_154911_create_podcasts_table	1
33	2022_12_04_154912_create_episodes_table	1
34	2022_12_04_170737_create_tag_tables	1
35	2022_12_05_160932_create_libraries_table	1
36	2022_12_05_160933_create_library_items_table	1
37	2022_12_05_175957_create_library_library_item_table	1
38	2022_12_06_222651_create_book_cases_table	1
39	2022_12_07_095709_create_orange_pills_table	1
40	2022_12_07_122722_create_comments_tables	1
41	2022_12_12_155928_create_meetups_table	1
42	2022_12_12_155929_create_meetup_events_table	1
43	2022_12_12_171115_create_bitcoin_events_table	1
44	2022_12_14_123437_create_created_by_fields_on_all_tables	2
45	2022_12_15_144111_add_show_worldwide_field_to_bitcoin_events_table	3
46	2022_12_15_145559_create_statuses_table	4
47	2022_12_15_152415_create_seo_table	5
48	2022_12_17_181802_add_english_name_to_countries_table	6
49	2022_12_17_183136_add_coordinates_to_countries_table	7
50	2018_08_29_200844_create_languages_table	8
51	2018_08_29_205156_create_translations_table	8
52	2022_12_18_122532_add_current_language_to_users_table	9
53	2022_12_18_201051_add_indexes_to_tables	9
54	2023_01_14_185805_add_reputation_field_on_user_table	10
55	2023_01_14_185805_create_gamify_tables	10
56	2023_01_14_191356_add_slug_column_to_meetups_table	10
57	2023_01_15_133129_add_landing_page_fields_to_lecturers_table	11
58	2023_01_15_142052_add_landing_page_fields_to_meetups_table	12
59	2023_01_15_191946_create_twitter_accounts_table	13
60	2023_01_15_203928_add_refresh_token_field_to_twitter_accounts_table	14
61	2023_01_16_143622_add_links_to_meetups_table	15
62	2023_01_16_144114_change_telegram_link_on_meetups_table	15
63	2023_01_16_175457_add_github_data_field_meetups_table	16
64	2023_17_01_175957_create_meetup_user_table	17
65	2023_01_18_142300_add_ln_addresses_to_users_table	18
66	2023_01_18_165507_add_social_links_to_lecturers_table	19
67	2023_01_18_172630_update_ln_address_on_users_table	20
68	2023_01_19_133503_add_parent_id_field_to_libraries_table	21
69	2023_01_20_121955_add_slug_field_to_library_items_table	22
70	2023_01_20_125736_add_meta_fields_to_library_items_table	22
71	2023_01_20_170112_add_matrix_group_field_to_meetups_table	23
72	2023_01_24_135922_add_ln_addresses_to_lecturers_table	24
73	2023_01_28_115414_add_osm_fields_to_cities_table	25
74	2023_02_03_151808_create_blind_indexes_table	26
75	2023_02_03_152818_prepare_cyphersweet_on_models	26
76	2023_02_06_162858_add_attend_fields_to_meetup_events_table	27
77	2023_02_08_132434_add_community_field_to_meetups_table	28
78	2023_02_09_205710_add_approved_field_to_library_items_table	29
79	2022_12_19_000000_create_field_attachments_table	30
80	2023_02_11_151546_add_news_flag_to_library_items_table	31
81	2023_02_11_154505_add_tweet_field_to_library_items_table	32
82	2023_02_11_155505_change_tweet_field_to_library_items_table	33
83	2023_02_14_133446_add_nostr_field_meetups_table	34
84	2023_02_16_141618_add_nostr_field_to_lecturers_table	35
85	2023_02_16_183823_add_comment_field_to_orange_pills_table	36
86	2023_02_19_000000_rename_password_resets_table	37
87	2023_02_23_195737_add_nostr_field_to_library_items_table	38
88	2023_02_24_090531_add_nostr_fields_to_tables	39
89	2023_02_24_104336_add_nostr_fields_to_users_table	40
90	2023_02_25_180846_add_change_field_to_users_table	41
91	2023_02_25_181435_add_change_time_field_to_users_table	41
92	2023_02_27_173229_change_team_id_on_lecturer_table	42
93	2023_03_10_190300_create_project_proposals_table	43
94	2023_03_10_190301_create_votes_table	43
95	2023_03_10_201640_add_created_by_field_to_project_proposals_and_votes_table	43
96	2023_03_10_202305_alter_support_in_sats_field_on_project_proposals_table	43
97	2023_03_10_230904_add_slug_field_to_project_proposals_table	44
98	2023_03_13_130046_add_lnbits_field_to_users_table	45
99	2023_03_13_133526_add_value_to_be_paid_field_to_library_items_table	45
100	2023_03_13_134313_add_sats_field_to_library_items_table	45
101	2023_03_13_145545_create_library_item_user_pivot_table	45
102	2023_03_14_105504_alter_lnbits_field_on_users_table	46
103	2023_03_17_103513_add_paynym_field_to_users_table	47
104	2023_03_17_104340_add_paynym_field_to_lecturers_table	47
105	2023_08_07_134026_add_visible_on_map_field_to_meetups_table	48
106	2023_10_30_102650_add_simplex_field_to_meetups_table	49
107	2023_11_11_095930_create_email_campaigns_table	50
108	2023_11_11_100150_create_email_texts_table	50
109	2023_11_11_101728_add_fields_to_email_campaigns_table	50
110	2023_12_08_201800_create_features_table	51
111	2024_09_24_151929_add_signal_field_to_meetups_table	52
112	2025_07_11_165453_create_jobs_table	53
113	2018_04_29_074240_add_lang_country_column_to_users_table	54
114	2025_11_22_224024_create_lc_regions_table	55
115	2025_11_22_224025_create_lc_region_translations_table	55
116	2025_11_22_224026_create_lc_countries_table	55
117	2025_11_22_224027_create_lc_countries_translations_table	55
118	2025_11_22_224028_create_lc_countries_geographical_table	55
119	2025_11_22_224029_create_lc_countries_extras_table	55
120	2025_11_22_224030_create_lc_countries_coordinates_table	55
121	2025_12_06_164700_create_self_hosted_services_table	56
122	2025_12_07_045659_add_ip_column_to_self_hosted_services_table	57
123	2025_12_07_051247_add_anon_column_to_self_hosted_services_table	58
124	2026_01_17_163021_add_recurrence_rules_to_meetup_events_table	59
125	2026_02_02_105837_create_highscores_table	60
126	2026_02_12_221059_create_sessions_table	61
127	2023_01_14_185804_add_reputation_field_on_user_table	62
128	2023_01_17_175957_create_meetup_user_table	63
129	2026_05_02_213351_drop_orange_pills_and_book_cases_tables	63
130	2026_05_17_153816_add_activity_fields_to_meetups_table	64
131	2026_06_08_065611_create_oauth_auth_codes_table	65
132	2026_06_08_065612_create_oauth_access_tokens_table	65
133	2026_06_08_065613_create_oauth_refresh_tokens_table	65
134	2026_06_08_065614_create_oauth_clients_table	65
135	2026_06_08_065615_create_oauth_device_codes_table	65
136	2026_06_10_084708_add_restore_point_to_meetups_table	66
137	2026_07_01_073725_make_recurrence_interval_nullable_on_meetup_events_table	67
138	2026_07_08_105108_add_meetup_privacy_hint_dismissed_at_to_users_table	68
139	2026_07_08_105108_add_rsvp_settings_to_meetups_table	68
140	2026_07_11_153208_create_merge_audits_table	69
141	2026_07_11_202241_add_lightning_retired_at_to_users_table	69
142	2026_08_05_120424_drop_email_campaign_tables	70
143	2026_08_17_131951_add_description_featured_and_approval_to_tags_table	71
144	2026_08_17_153012_merge_duplicate_tags	71
145	2026_08_17_164213_add_title_and_end_to_meetup_events_table	71
146	2026_08_17_171226_add_osm_location_to_event_tables	72
147	2026_08_17_182728_apply_verified_osm_matches_to_events	72
148	2026_08_17_190319_add_city_and_location_to_course_and_bitcoin_events	72
149	2026_08_17_190834_drop_venues_table	72
150	2026_08_22_202321_create_regions_table	73
151	2026_08_22_202322_add_region_id_to_cities_table	73
152	2026_08_22_225040_add_osm_reference_to_cities_and_countries_tables	74
153	2026_08_23_171259_create_api_changes_table	75
154	2026_08_23_224420_add_user_id_to_api_changes_table	76
155	2026_08_24_232123_drop_global_name_unique_from_cities_table	77
156	2026_08_25_001255_normalise_city_names_and_merge_duplicates	77
157	2026_08_25_193000_map_tag_icons_to_resolvable_names	78
158	2026_08_25_194657_add_recurrence_group_to_meetup_events_table	78
159	2026_08_25_194948_group_existing_meetup_event_series	78
160	2026_08_25_210000_drop_current_language_from_users_table	78
161	2026_08_25_213000_drop_lightning_columns_from_users_table	78
162	2026_08_26_090000_drop_bitcoin_events_table	78
163	2026_08_26_134145_add_case_insensitive_unique_to_meetup_names	79
164	2026_08_29_170000_add_nostr_coordinate_to_meetups_and_meetup_events_tables	80
165	2026_08_29_170904_add_nostr_publishing_enabled_to_meetups_table	80
166	2026_08_31_120000_create_webhook_subscriptions_table	81
167	2026_08_31_120100_create_webhook_deliveries_table	81
168	2026_08_31_162401_add_reveal_secret_to_webhook_subscriptions_table	81
169	2026_09_01_203149_add_rejected_at_to_webhook_subscriptions_table	82
170	2026_09_05_002216_add_moderate_meetup_event_tag	83
171	2026_09_05_003332_add_cancelled_at_to_meetup_events_table	84
172	2026_09_05_030941_add_links_to_meetup_events_table	85
173	2026_09_05_155536_add_source_locale_to_tags_table	86
174	2026_09_05_191105_add_nostr_payload_hash_to_meetups_and_meetup_events_tables	87
175	2026_09_05_194428_add_calendar_sequence_offset_to_meetup_events_table	88
176	2026_09_17_200000_enable_nostr_publishing_by_default_on_meetups_table	89
177	2026_09_17_172751_create_meetup_event_nostr_rsvps_table	90
178	2026_09_17_172752_create_meetup_event_rsvp_times_table	90
179	2026_09_17_210000_add_nostr_publish_attempts_to_meetups_and_meetup_events_tables	90
180	2026_09_18_090000_backfill_meetup_event_rsvp_times	90
181	2026_09_18_120000_add_is_commitment_to_tags_table	91
182	2026_10_02_120000_keep_created_content_when_a_user_is_deleted	92
183	2026_10_18_120000_widen_url_columns_to_text	93
184	2026_11_02_222944_create_meetup_slug_redirects_table	94
185	2026_11_02_231250_add_unique_index_to_meetups_slug	94
\.


--
-- Name: migrations_id_seq; Type: SEQUENCE SET; Schema: public; Owner: -
--

SELECT pg_catalog.setval('public.migrations_id_seq', 185, true);


--
-- PostgreSQL database dump complete
--

\unrestrict mbj5rB26lHarpyyaQS64dg0Llir2IaFJbgDC7PckMRVAyAw8lyGJMdCzvtTeE5N

