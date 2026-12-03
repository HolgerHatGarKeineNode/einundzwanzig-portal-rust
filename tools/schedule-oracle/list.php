<?php

/*
 * Prints the PHP portal's schedule as JSON: each event's cron expression, command line and the
 * flags that decide overlap and multi-server behaviour, in registration order. Boots from an
 * empty environment directory, so it never reads the portal's own .env.
 *
 * usage: php list.php <old-root> <empty-env-dir>
 */

declare(strict_types=1);

[, $oldRoot, $envDir] = $argv;

foreach (['APP_ENV' => 'oracle', 'APP_KEY' => getenv('ORACLE_APP_KEY'), 'CACHE_STORE' => 'array', 'DB_CONNECTION' => 'sqlite', 'DB_DATABASE' => ':memory:', 'TZ' => 'UTC'] as $key => $value) {
    putenv("{$key}={$value}");
    $_ENV[$key] = $value;
    $_SERVER[$key] = $value;
}

require $oldRoot.'/vendor/autoload.php';
$app = require $oldRoot.'/bootstrap/app.php';
$app->useEnvironmentPath($envDir);
if ($app->configurationIsCached()) {
    fwrite(STDERR, "OLD has a cached config; it would ignore this environment.\n");
    exit(70);
}
$kernel = $app->make(Illuminate\Contracts\Console\Kernel::class);
$kernel->bootstrap();

$schedule = $app->make(Illuminate\Console\Scheduling\Schedule::class);
$events = [];
foreach ($schedule->events() as $event) {
    $command = preg_replace("/^.*?artisan'?\\s+/", '', (string) $event->command);
    $events[] = [
        'expression' => $event->expression,
        'command' => str_replace("'", '', $command),
        'timezone' => (string) ($event->timezone ?? config('app.timezone')),
        'without_overlapping' => $event->withoutOverlapping,
        'on_one_server' => $event->onOneServer,
        'run_in_background' => $event->runInBackground,
    ];
}

echo json_encode($events, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
