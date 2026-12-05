<?php

/*
 * Runs ONE step of a scenario in tests/fixtures/nostr_publish_scenario.json against the PHP
 * portal and prints what it did as JSON: the exit code, every output line with its style, each
 * signed event handed to the relay transmitter, each `noscl` invocation, and the rows afterwards.
 *
 * One process per step, as the scheduler runs each command in its own `php artisan` process, so
 * nothing (the translator above all) is resolved before the command itself runs.
 *
 * Nothing leaves the machine: the transmitter and `noscl` are replaced, and the PHP app boots
 * from an empty environment directory, so it never reads its own .env. run.sh supplies a
 * throwaway key and an empty clone of the parity database.
 *
 * usage: php step.php <old-root> <scenario.json> <scenario> <step> <empty-env-dir>
 */

declare(strict_types=1);

[, $oldRoot, $scenarioFile, $scenarioName, $stepIndex, $envDir] = $argv;

$fixture = json_decode(file_get_contents($scenarioFile), true, flags: JSON_THROW_ON_ERROR);
$step = $fixture['scenarios'][$scenarioName][(int) $stepIndex];

$env = [
    'APP_ENV' => 'oracle',
    'APP_DEBUG' => 'false',
    'APP_KEY' => getenv('ORACLE_APP_KEY'),
    'APP_URL' => 'http://portal.test',
    'BROADCAST_CONNECTION' => 'null',
    'CACHE_STORE' => 'array',
    'CHANGE_LOG_ENABLED' => 'true',
    'DB_CONNECTION' => 'pgsql',
    'DB_HOST' => '127.0.0.1',
    'DB_PORT' => '5433',
    'DB_DATABASE' => getenv('ORACLE_DB'),
    'DB_USERNAME' => 'parity',
    'DB_PASSWORD' => 'parity',
    'LOG_CHANNEL' => 'stderr',
    'MAIL_MAILER' => 'array',
    'NOSTR_PUBLISHER_NSEC' => getenv('ORACLE_NOSTR_KEY'),
    'NOSTR_RELAYS' => 'ws://relay-a.oracle.invalid,ws://relay-b.oracle.invalid',
    'QUEUE_CONNECTION' => 'sync',
    'SESSION_DRIVER' => 'array',
    'TZ' => 'UTC',
];
foreach ($step['env'] ?? [] as $key => $value) {
    $env[$key] = $value;
}
foreach ($env as $key => $value) {
    putenv("{$key}={$value}");
    $_ENV[$key] = $value;
    $_SERVER[$key] = $value;
}

require $oldRoot.'/vendor/autoload.php';
/** @var Illuminate\Foundation\Application $app */
$app = require $oldRoot.'/bootstrap/app.php';
$app->useEnvironmentPath($envDir);
if ($app->configurationIsCached()) {
    fwrite(STDERR, "OLD has a cached config; it would ignore this environment.\n");
    exit(70);
}

$kernel = $app->make(Illuminate\Contracts\Console\Kernel::class);
$kernel->bootstrap();

$now = Carbon\CarbonImmutable::parse($fixture['now'], 'UTC');
Carbon\Carbon::setTestNow($now);
Carbon\CarbonImmutable::setTestNow($now);

$pubkey = (new swentel\nostr\Key\Key)->getPublicKey(getenv('ORACLE_NOSTR_KEY'));

if ((int) $stepIndex === 0) {
    $tables = array_keys($fixture['rows']);
    Illuminate\Support\Facades\DB::statement('TRUNCATE '.implode(', ', array_map(fn ($t) => '"'.$t.'"', [...$tables, 'api_changes'])).' RESTART IDENTITY CASCADE');
    foreach ($fixture['rows'] as $table => $rows) {
        foreach ($rows as $row) {
            $json = str_replace('{pubkey}', $pubkey, json_encode($row, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE));
            $columns = implode(', ', array_map(fn ($c) => '"'.$c.'"', array_keys($row)));
            Illuminate\Support\Facades\DB::statement(
                "INSERT INTO \"{$table}\" ({$columns}) SELECT {$columns} FROM json_populate_record(null::\"{$table}\", ?::json)",
                [$json],
            );
        }
    }
}

/*
 * Replaces the socket, not the transmitter: each relay answers its n-th offered event with the
 * step's n-th `accept` entry, as the Rust test's relays do, while the PHP transmitter keeps its own
 * quorum and refusal bookkeeping. A refusal carries the message the Rust test's relay sends.
 */
final class RecordingTransmitter extends App\Support\NostrEventTransmitter
{
    public array $sent = [];

    private array $offers = [];

    public function __construct(private array $answers) {}

    public function transmit(swentel\nostr\Event\Event $event, array $relayUrls): App\Support\NostrBroadcastResult
    {
        $result = parent::transmit($event, $relayUrls);
        $this->sent[] = [
            'event' => [
                'id' => $event->getId(),
                'pubkey' => $event->getPublicKey(),
                'created_at' => $event->getCreatedAt(),
                'kind' => $event->getKind(),
                'tags' => $event->getTags(),
                'content' => $event->getContent(),
                'sig' => $event->getSignature(),
            ],
            'relays' => $relayUrls,
            'accepted' => $result->acceptedCount(),
        ];

        return $result;
    }

    protected function offer(swentel\nostr\Event\Event $event, string $relayUrl): App\Support\NostrRelayAnswer
    {
        $offer = $this->offers[$relayUrl] = ($this->offers[$relayUrl] ?? 0) + 1;

        return ($this->answers[$offer - 1] ?? true)
            ? App\Support\NostrRelayAnswer::accepted($relayUrl)
            : App\Support\NostrRelayAnswer::refused($relayUrl, 'blocked: not on the allow list');
    }
}

$transmitter = new RecordingTransmitter($step['accept'] ?? []);
$app->instance(App\Support\NostrEventTransmitter::class, $transmitter);

$noscl = [];
Illuminate\Support\Facades\Process::fake(function (Illuminate\Process\PendingProcess $process) use (&$noscl) {
    $noscl[] = $process->command;

    return Illuminate\Support\Facades\Process::result(output: "Sent event oracle to 'wss://relay.oracle.invalid'.\n");
});

$output = new Symfony\Component\Console\Output\BufferedOutput(decorated: true);
$exit = $kernel->handle(new Symfony\Component\Console\Input\ArgvInput(['artisan', ...$step['args']]), $output);

$lines = [];
foreach (explode("\n", rtrim($output->fetch(), "\n")) as $line) {
    $style = match (true) {
        str_starts_with($line, "\e[32m") => 'info',
        str_starts_with($line, "\e[33m") => 'warn',
        str_starts_with($line, "\e[37;41m") => 'error',
        default => 'plain',
    };
    $lines[] = ['style' => $style, 'text' => preg_replace('/\e\[[0-9;]*m/', '', $line)];
}

$db = Illuminate\Support\Facades\DB::connection();
$state = [
    'meetups' => $db->select('select id, nostr_coordinate, nostr_payload_hash, nostr_status, is_active, updated_at::text from meetups order by id'),
    'meetup_events' => $db->select('select id, nostr_coordinate, nostr_payload_hash, nostr_status, updated_at::text from meetup_events order by id'),
    'courses' => $db->select('select id, nostr_status, updated_at::text from courses order by id'),
    'course_events' => $db->select('select id, nostr_status, updated_at::text from course_events order by id'),
    'api_changes' => $db->select('select resource, resource_id, action from api_changes order by id'),
];

echo json_encode([
    'oracle_pubkey' => $pubkey,
    'oracle_npub' => (new swentel\nostr\Key\Key)->convertPublicKeyToBech32($pubkey),
    'args' => $step['args'],
    'exit' => $exit,
    'lines' => $lines,
    'transmitted' => $transmitter->sent,
    'noscl' => $noscl,
    'state' => $state,
], JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES), "\n";
