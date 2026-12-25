#!/usr/bin/env python3
"""
Download, validate, and merge China IPv4 CIDRs into core/assets/cn_ipv4.txt.
Produces minimal sorted, non-overlapping CIDR blocks for fast O(log N) binary search
in SkeuoProxy's lightweight Rust rule engine (512MB RAM iOS 6 friendly).
"""

import ipaddress
import os
import sys
import urllib.request

URLS = [
    "https://raw.githubusercontent.com/17mon/china_ip_list/master/china_ip_list.txt",
    "https://raw.githubusercontent.com/mayaxcn/china-ip-list/master/chnroute.txt",
]

OUT_PATH = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "core",
    "assets",
    "cn_ipv4.txt",
)


def fetch_text():
    last_err = None
    for url in URLS:
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "SkeuoProxy-CNIP-Updater/1.0"})
            with urllib.request.urlopen(req, timeout=20) as resp:
                if resp.status == 200:
                    return url, resp.read().decode("utf-8", errors="ignore")
        except Exception as e:
            last_err = e
    raise RuntimeError(f"Failed to download China IPv4 list: {last_err}")


def main():
    src_url, text = fetch_text()
    nets = []
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        try:
            net = ipaddress.IPv4Network(line, strict=False)
            if not (net.is_private or net.is_loopback or net.is_multicast):
                nets.append(net)
        except ValueError:
            continue

    if len(nets) < 1000:
        raise RuntimeError(f"Unexpectedly small CN IPv4 list ({len(nets)} entries)")

    collapsed = list(ipaddress.collapse_addresses(nets))
    os.makedirs(os.path.dirname(OUT_PATH), exist_ok=True)
    with open(OUT_PATH, "w", encoding="utf-8", newline="\n") as f:
        f.write(f"# Merged China IPv4 CIDRs ({len(collapsed)} blocks)\n")
        f.write(f"# Source: {src_url}\n")
        for n in collapsed:
            f.write(f"{n}\n")

    size_kb = os.path.getsize(OUT_PATH) / 1024.0
    print(f"Wrote {len(collapsed)} merged CIDRs ({size_kb:.1f} KB) from {src_url} -> {OUT_PATH}")


if __name__ == "__main__":
    main()
