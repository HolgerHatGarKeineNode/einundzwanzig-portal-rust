"""No-egress facts about the harness namespace, measured inside it, never assumed."""

from __future__ import annotations

import re
import socket
import subprocess

EGRESS_LOG = re.compile(r"Could not resolve host|cURL error|getaddrinfo|php_network_getaddresses|Network is unreachable|Connection refused", re.I)


def egress_check():
    """Return (facts, problems); a non-empty problem list means isolation is violated."""
    facts, problems = {}, []
    links = subprocess.run(["ip", "-o", "link"], capture_output=True, text=True).stdout.split("\n")
    names = sorted({line.split(":")[1].strip() for line in links if line.strip()})
    facts["links"] = ",".join(names)
    if names != ["lo"]:
        problems.append(f"interfaces besides lo: {names}")
    routes = (subprocess.run(["ip", "route"], capture_output=True, text=True).stdout.strip()
              + subprocess.run(["ip", "-6", "route"], capture_output=True, text=True).stdout.strip())
    non_lo = [r for r in routes.split("\n") if r.strip() and " dev lo" not in r]
    facts["routes_off_lo"] = len(non_lo)
    if non_lo:
        problems.append(f"routes leaving lo: {non_lo}")
    nameservers = re.findall(r"^nameserver\s+(\S+)", open("/etc/resolv.conf").read(), re.M)
    for ns in nameservers + ["192.0.2.1"]:
        sock = socket.socket(socket.AF_INET6 if ":" in ns else socket.AF_INET)
        sock.settimeout(2)
        try:
            sock.connect((ns, 53 if ns in nameservers else 443))
            problems.append(f"TCP connect to {ns} succeeded")
        except OSError as exc:
            facts[f"connect_{ns}"] = f"errno{exc.errno}"
        finally:
            sock.close()
    php = subprocess.run(["php", "-r", 'echo gethostbyname("example.org"), "|", '
                          '(@fsockopen("192.0.2.1", 443, $e, $s, 2) ? "CONNECTED" : "errno".$e);'],
                         capture_output=True, text=True, timeout=30).stdout.strip()
    facts["php_resolve_example.org|php_fsockopen_192.0.2.1"] = php
    if not php.startswith("example.org|errno"):
        problems.append(f"PHP egress control did not fail: {php}")
    try:
        socket.create_connection(("127.0.0.1", 5432), timeout=1).close()
        problems.append("host loopback 127.0.0.1:5432 reachable from inside the namespace")
    except OSError as exc:
        facts["host_loopback_5432"] = f"errno{exc.errno}"
    return facts, problems


def count_egress_log_lines(paths):
    total = 0
    for path in paths:
        with open(path, "rb") as fh:
            total += sum(1 for line in fh if EGRESS_LOG.search(line.decode("utf-8", "replace")))
    return total
