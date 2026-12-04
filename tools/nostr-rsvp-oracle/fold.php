<?php

/*
 * Runs the PHP portal's NostrRsvpFold over the cases of its own tests/Unit/Support/NostrRsvpFoldTest.php
 * and prints each case as JSON: the signed events, the targets and stored rows the fold was given,
 * the ids it verified and what it decided. tests/nostr_rsvps.rs folds the same events and compares.
 *
 * Pure: only the autoloader is loaded, no application is booted and no socket is opened. The
 * secrets are the PHP tests' throwaway fixture values, not keys anybody uses.
 *
 * usage: php fold.php <old-root>
 */

declare(strict_types=1);

[, $oldRoot] = $argv;
require $oldRoot.'/vendor/autoload.php';

use App\Support\NostrEventVerifier;
use App\Support\NostrRsvpFold;
use App\Support\NostrRsvpTarget;
use swentel\nostr\Event\Event;
use swentel\nostr\Key\Key;
use swentel\nostr\Sign\Sign;

const NOW = 1789700000;
const PUBLISHER = '2222222222222222222222222222222222222222222222222222222222222222';
const ATTENDEE = '3333333333333333333333333333333333333333333333333333333333333333';
const OTHER = '4444444444444444444444444444444444444444444444444444444444444444';
const FOREIGN = '5555555555555555555555555555555555555555555555555555555555555555';

function pubkey(string $secret): string
{
    return (new Key)->getPublicKey($secret);
}

function coordinate(int $id, string $publisher = PUBLISHER): string
{
    return '31923:'.pubkey($publisher).':meetup-event-'.$id;
}

function signed(string $secret, int $kind, array $tags, int $createdAt, string $content = ''): array
{
    $event = new Event;
    $event->setKind($kind);
    $event->setTags($tags);
    $event->setContent($content);
    $event->setCreatedAt($createdAt);
    (new Sign)->signEvent($event, $secret);

    return json_decode($event->toJson(), true, flags: JSON_THROW_ON_ERROR);
}

function rsvp(int $id, string $status, int $createdAt, string $secret = ATTENDEE, string $dTag = 'rsvp-1', array $extraTags = [], ?string $coordinate = null): array
{
    return signed($secret, 31925, [['a', $coordinate ?? coordinate($id)], ['d', $dTag], ['status', $status], ...$extraTags], $createdAt);
}

function deletion(array $tags, int $createdAt, string $secret = ATTENDEE): array
{
    return signed($secret, 5, [...$tags, ['k', '31925']], $createdAt);
}

/** The nak-signed fixture of the PHP tests: its content holds U+2028. */
function u2028Rsvp(): array
{
    return [
        'kind' => 31925,
        'id' => 'a4d7cfab9342955920d8a3fc4b0da1f6bf04e9919300429031a5eaa954b0a813',
        'pubkey' => '3c72addb4fdf09af94f0c94d7fe92a386a7e70cf8a1d85916386bb2535c7b1b1',
        'created_at' => 1789600000,
        'tags' => [
            ['a', '31923:466d7fcae563e5cb09a0d1870bb580344804617879a14949cf22285f1bae3f27:meetup-event-1'],
            ['status', 'accepted'],
            ['d', 'rsvp-u2028'],
        ],
        'content' => 'Wir kommen'.mb_chr(0x2028).'zu zweit',
        'sig' => '4b6952666b1785520d90d6fe3a0adb6f4a515ae3e88adf625354878d26fb797a8677e689a5d7af24809df0ded9898c214d6991674abf90a31cd82a5a895b1e54',
    ];
}

function target(int $id = 1, array $overrides = []): array
{
    return array_merge(['meetupEventId' => $id, 'cancelled' => false, 'rsvpEnabled' => true, 'attendeesPublic' => true, 'inWindow' => true], $overrides);
}

function storedKey(int $id = 1, string $secret = ATTENDEE): string
{
    return $id.':'.pubkey($secret);
}

$cases = [];

function fold(string $name, array $events, ?array $targets = null, array $stored = [], int $max = NostrRsvpFold::DEFAULT_MAX_VERIFICATIONS): void
{
    global $cases;
    $targets ??= [coordinate(1) => target()];
    $verified = [];
    $result = NostrRsvpFold::fold(
        $events,
        [pubkey(PUBLISHER)],
        array_map(fn (array $target) => new NostrRsvpTarget(...$target), $targets),
        $stored,
        NOW,
        function (array $event) use (&$verified): bool {
            $verified[] = $event['id'];

            return NostrEventVerifier::verify($event);
        },
        $max,
    );

    $cases[] = [
        'name' => $name,
        'events' => $events,
        'targets' => (object) array_map(fn (array $target) => [
            'meetup_event_id' => $target['meetupEventId'],
            'cancelled' => $target['cancelled'],
            'rsvp_enabled' => $target['rsvpEnabled'],
            'attendees_public' => $target['attendeesPublic'],
            'in_window' => $target['inWindow'],
        ], $targets),
        'stored' => (object) $stored,
        'max_verifications' => $max,
        'verified' => $verified,
        'result' => [
            'upserts' => array_map(fn (array $row) => [...$row, 'status' => $row['status'] instanceof BackedEnum ? $row['status']->value : $row['status']], $result->upserts),
            'deletions' => $result->deletions,
            'dropped' => (object) $result->dropped,
            'verifications' => $result->verifications,
            'budget_exhausted' => $result->verificationBudgetExhausted,
        ],
    ];
}

$attendee = pubkey(ATTENDEE);

fold('a valid RSVP', [rsvp(1, 'tentative', NOW - 60, dTag: 'my-rsvp')]);
fold('content holding U+2028', [u2028Rsvp()]);

$altered = rsvp(1, 'declined', NOW - 60);
$altered['tags'][2] = ['status', 'accepted'];
fold('altered content', [$altered]);

fold('foreign publisher', [rsvp(1, 'accepted', NOW - 60, coordinate: coordinate(1, FOREIGN))]);
fold('calendar kind instead of event kind', [rsvp(1, 'accepted', NOW - 60, coordinate: str_replace('31923:', '31924:', coordinate(1)))]);
fold('uppercase publisher pubkey', [rsvp(1, 'accepted', NOW - 60, coordinate: '31923:'.strtoupper(pubkey(PUBLISHER)).':meetup-event-1')]);
fold('empty d in the coordinate', [rsvp(1, 'accepted', NOW - 60, coordinate: '31923:'.pubkey(PUBLISHER).':')]);
fold('never published', [rsvp(1, 'accepted', NOW - 60, coordinate: coordinate(999))]);
fold('second foreign a tag', [rsvp(1, 'accepted', NOW - 60, extraTags: [['a', coordinate(1, FOREIGN)]])]);
fold('no a tag', [signed(ATTENDEE, 31925, [['d', 'x'], ['status', 'accepted']], NOW - 60)]);
fold('clock skew limit', [rsvp(1, 'accepted', NOW + 900), rsvp(1, 'accepted', NOW + 901, secret: OTHER)]);

foreach ([
    'unknown status word' => [['status', 'going']],
    'status in the wrong case' => [['status', 'Accepted']],
    'no status' => [],
    'two contradicting statuses' => [['status', 'accepted'], ['status', 'declined']],
    'the same status twice' => [['status', 'accepted'], ['status', 'accepted']],
] as $name => $statusTags) {
    fold($name, [signed(ATTENDEE, 31925, [['a', coordinate(1)], ['d', 'x'], ...$statusTags], NOW - 60)]);
}

foreach ([
    'cancelled event' => ['cancelled' => true],
    'attendees not public' => ['attendeesPublic' => false],
    'RSVP disabled' => ['rsvpEnabled' => false],
    'event long past' => ['inWindow' => false],
    'cancelled and long past' => ['cancelled' => true, 'inWindow' => false],
] as $name => $flags) {
    fold($name, [rsvp(1, 'accepted', NOW - 60)], [coordinate(1) => target(1, $flags)]);
}

fold('d tag of 256 characters', [rsvp(1, 'accepted', NOW - 60, dTag: str_repeat('d', 256))]);
fold('d tag of 255 characters', [rsvp(1, 'accepted', NOW - 60, dTag: str_repeat('ä', 255))]);
fold('no d tag', [signed(ATTENDEE, 31925, [['a', coordinate(1)], ['status', 'accepted']], NOW - 60)]);

$older = rsvp(1, 'accepted', NOW - 600, dTag: 'phone');
$newer = rsvp(1, 'declined', NOW - 60, dTag: 'laptop');
fold('newest across d tags and relays', [$newer, $older, $newer]);

$first = rsvp(1, 'accepted', NOW - 60, dTag: 'a');
$second = rsvp(1, 'tentative', NOW - 60, dTag: 'b');
fold('tie, first order', [$first, $second]);
fold('tie, second order', [$second, $first]);

$storedOlder = [storedKey() => ['nostr_event_id' => str_repeat('b', 64), 'd_tag' => 'rsvp-1', 'rsvp_created_at' => NOW - 300]];
fold('newer than the stored row', [rsvp(1, 'declined', NOW - 60)], stored: $storedOlder);
fold('older than the stored row', [rsvp(1, 'accepted', NOW - 900, dTag: 'late-arrival')], stored: $storedOlder);
fold('tie with the stored row, higher id', [rsvp(1, 'accepted', NOW - 300, dTag: 'tie')], stored: [storedKey() => ['nostr_event_id' => '0'.str_repeat('f', 63), 'd_tag' => 'rsvp-1', 'rsvp_created_at' => NOW - 300]]);
fold('tie with the stored row, lower id', [rsvp(1, 'accepted', NOW - 300, dTag: 'tie')], stored: [storedKey() => ['nostr_event_id' => str_repeat('f', 64), 'd_tag' => 'rsvp-1', 'rsvp_created_at' => NOW - 300]]);

$rsvp = rsvp(1, 'accepted', NOW - 600);
fold('deleted by id', [$rsvp, deletion([['e', $rsvp['id']]], NOW - 60)]);

$bothStored = [
    storedKey() => ['nostr_event_id' => $rsvp['id'], 'd_tag' => 'rsvp-1', 'rsvp_created_at' => NOW - 600],
    storedKey(1, OTHER) => ['nostr_event_id' => str_repeat('d', 64), 'd_tag' => 'other', 'rsvp_created_at' => NOW - 600],
];
fold('another key deleting', [deletion([['e', $rsvp['id']], ['a', "31925:{$attendee}:rsvp-1"]], NOW - 60, OTHER)], stored: $bothStored);
fold('own key deleting by address', [deletion([['a', "31925:{$attendee}:rsvp-1"]], NOW - 60)], stored: $bothStored);
fold('deletion of a key never stored', [deletion([['e', str_repeat('e', 64)]], NOW - 60, OTHER)]);

$forgedDeletion = deletion([['a', "31925:{$attendee}:rsvp-1"]], NOW - 60);
$forgedDeletion['created_at'] = NOW - 30;
fold('deletion that does not verify', [$forgedDeletion], stored: $bothStored);

$noise = [];
foreach (range(1, 10) as $i) {
    $noise[] = rsvp(1, 'accepted', NOW - $i, dTag: "foreign-{$i}", coordinate: coordinate($i, FOREIGN));
    $noise[] = rsvp(999, 'accepted', NOW - $i, dTag: "unknown-{$i}");
    $noise[] = rsvp(1, 'going', NOW - $i, dTag: "status-{$i}");
}
fold('cheap checks before signatures', [...$noise, rsvp(1, 'accepted', NOW - 60, dTag: 'real')]);

$five = [];
foreach (range(1, 5) as $i) {
    $five[] = rsvp(1, 'accepted', NOW - $i, dTag: "d-{$i}", secret: str_repeat((string) $i, 64));
}
fold('budget of two for five', $five, max: 2);
fold('budget of five for five', $five, max: 5);

$oneStored = [storedKey() => ['nostr_event_id' => str_repeat('c', 64), 'd_tag' => 'rsvp-1', 'rsvp_created_at' => NOW - 600]];
fold('deletions spend the budget first', [rsvp(1, 'accepted', NOW - 30, OTHER, dTag: 'other'), deletion([['a', "31925:{$attendee}:rsvp-1"]], NOW - 60)], stored: $oneStored, max: 1);

$real = rsvp(1, 'accepted', NOW - 60, dTag: 'shared');
fold('forged variant of an id first', [[...$real, 'content' => 'forged', 'sig' => str_repeat('0', 128)], $real]);
fold('id that is not hex', [[...rsvp(1, 'accepted', NOW - 60), 'id' => 'nope']]);

$addressDeletion = deletion([['a', "31925:{$attendee}:rsvp-1"]], NOW - 300);
$before = rsvp(1, 'accepted', NOW - 600);
$sameSecond = rsvp(1, 'tentative', NOW - 300);
$after = rsvp(1, 'declined', NOW - 60);
fold('address deletion up to its own second', [$before, $sameSecond, $addressDeletion]);
fold('address deletion and a later version', [$before, $after, $addressDeletion]);

$idDeletion = deletion([['e', str_repeat('c', 64)]], NOW - 300);
fold('stored row deleted', [$idDeletion], stored: $oneStored);
fold('stored row deleted, older RSVP takes over', [$idDeletion, rsvp(1, 'tentative', NOW - 900, dTag: 'older-device')], stored: $oneStored);

$storedWinner = rsvp(1, 'accepted', NOW - 600);
$storedWinnerRow = [storedKey() => ['nostr_event_id' => $storedWinner['id'], 'd_tag' => 'rsvp-1', 'rsvp_created_at' => NOW - 600]];
fold('stored winner again, broken signature', [[...$storedWinner, 'sig' => str_repeat('0', 128)]], stored: $storedWinnerRow);
fold('kind 1 note', [signed(ATTENDEE, 1, [['a', coordinate(1)]], NOW - 60, 'hi')]);
fold('deletion from the future', [deletion([['e', str_repeat('c', 64)]], NOW + 901)], stored: $oneStored);

$ours = rsvp(1, 'accepted', NOW - 60);
$foreignRsvp = rsvp(1, 'accepted', NOW - 60, coordinate: coordinate(2, FOREIGN));
$coordinates = [
    'events' => [$ours, $foreignRsvp, rsvp(3, 'accepted', NOW - 60, OTHER), $ours],
    'coordinates' => NostrRsvpFold::referencedCoordinates([$ours, $foreignRsvp, rsvp(3, 'accepted', NOW - 60, OTHER), $ours], [pubkey(PUBLISHER)]),
];

echo json_encode([
    'now' => NOW,
    'publisher' => pubkey(PUBLISHER),
    'cases' => $cases,
    'referenced_coordinates' => $coordinates,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
