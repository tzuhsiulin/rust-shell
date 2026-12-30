#!/usr/bin/env python3
"""Fail if commit messages or tracked files contain forbidden personal identity strings.

Patterns are assembled at runtime so this file does not store the live values.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path


def forbidden_patterns() -> list[tuple[str, re.Pattern[str]]]:
    short_local = "ltz" + "uh"
    full_local = short_local + "siu"
    gmail_domain = "@" + "gmail.com"
    host_word = "T" + "SL"
    return [
        ("short local name", re.compile(re.escape(short_local), re.IGNORECASE)),
        ("full local name", re.compile(re.escape(full_local), re.IGNORECASE)),
        ("gmail domain", re.compile(re.escape(gmail_domain), re.IGNORECASE)),
        ("host word", re.compile(r"\b" + re.escape(host_word) + r"\b", re.IGNORECASE)),
    ]


def find_hits(text: str) -> list[str]:
    hits: list[str] = []
    for label, pattern in forbidden_patterns():
        if pattern.search(text):
            hits.append(label)
    return hits


def git_output(args: list[str]) -> str:
    result = subprocess.run(
        ["git", *args],
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    return result.stdout


def scan_text(label: str, text: str, failures: list[str]) -> None:
    hits = find_hits(text)
    if hits:
        failures.append(f"{label}: matched {', '.join(hits)}")


def scan_commit_range(rev_range: str, failures: list[str]) -> None:
    if not rev_range:
        return
    log = git_output(["log", "--format=%H%n%B%n--END--", rev_range])
    scan_text(f"commit messages in {rev_range}", log, failures)


def scan_tracked_files(failures: list[str]) -> None:
    files = git_output(["ls-files", "-z"]).split("\0")
    for rel in files:
        if not rel:
            continue
        path = Path(rel)
        try:
            data = path.read_bytes()
        except OSError as exc:
            failures.append(f"tracked file {rel}: could not read ({exc})")
            continue
        if b"\0" in data:
            continue
        text = data.decode("utf-8", errors="replace")
        scan_text(f"tracked file {rel}", text, failures)


def scan_message_file(path: str, failures: list[str]) -> None:
    text = Path(path).read_text(encoding="utf-8", errors="replace")
    scan_text(f"commit message {path}", text, failures)


def default_range() -> str:
    base = os.environ.get("PERSONAL_IDENTITY_BASE", "").strip()
    head = os.environ.get("PERSONAL_IDENTITY_HEAD", "HEAD").strip() or "HEAD"
    if base and base != "0000000000000000000000000000000000000000":
        return f"{base}..{head}"
    upstream = os.environ.get("PERSONAL_IDENTITY_UPSTREAM", "origin/main").strip()
    try:
        git_output(["rev-parse", "--verify", upstream])
        return f"{upstream}..{head}"
    except subprocess.CalledProcessError:
        return head


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--message-file")
    parser.add_argument("--range")
    parser.add_argument("--skip-files", action="store_true")
    parser.add_argument("--skip-commits", action="store_true")
    args = parser.parse_args()

    failures: list[str] = []
    if args.message_file:
        scan_message_file(args.message_file, failures)
        if not args.skip_files:
            scan_tracked_files(failures)
    else:
        if not args.skip_commits:
            scan_commit_range(args.range or default_range(), failures)
        if not args.skip_files:
            scan_tracked_files(failures)

    if failures:
        print("Personal identity scan failed:")
        for item in failures:
            print(f"  {item}")
        return 1

    print("Personal identity scan passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
