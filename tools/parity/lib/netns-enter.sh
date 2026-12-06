#!/usr/bin/env bash
# Runs as pid 1 of the harness namespace (see run.sh). Usage:
#   netns-enter.sh <host-bridge-socket> <db-port> <command...>
# When this process exits, the kernel kills everything left in the pid namespace,
# including app servers of an aborted run.
set -euo pipefail
SOCK=$1; DB_PORT=$2; shift 2

# Unix sockets cross network namespaces. glibc's nss-resolve talks to
# systemd-resolved through one, which would still resolve (and send DNS queries)
# from here. Mask it; getaddrinfo then falls back to resolv.conf servers, which
# are unreachable without a route.
for dir in /run/systemd/resolve /run/nscd /var/run/nscd /run/avahi-daemon; do
  if [ -d "$dir" ]; then mount -t tmpfs -o size=1k,mode=755 tmpfs "$dir"; fi
done

ip link set lo up
socat "TCP-LISTEN:$DB_PORT,bind=127.0.0.1,fork,reuseaddr" "UNIX-CONNECT:$SOCK" &
for _ in $(seq 1 50); do
  (exec 3<>"/dev/tcp/127.0.0.1/$DB_PORT") 2>/dev/null && break
  sleep 0.1
done
"$@"
