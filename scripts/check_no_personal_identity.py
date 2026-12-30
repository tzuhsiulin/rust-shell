#!/usr/bin/env python3
"""Fail if commits or tracked files contain a forbidden personal identity.

After the exempt history, author and committer must be the public noreply
identity. Patterns are assembled at runtime so this file does not store the
live forbidden values.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path


REQUIRED_NAME = "Chris Lin"
REQUIRED_EMAIL = "8787555+tzuhsiulin@users.noreply.github.com"
# 7d2e4a6 and every ancestor stay exempt. Later commits must match the
# required author and committer exactly.
EXEMPT_THROUGH = "7d2e4a6cb2b4b3509f11fde32970be12ef59be27"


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


def git_ok(args: list[str]) -> bool:
    result = subprocess.run(
        ["git", *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    return result.returncode == 0


def scan_text(label: str, text: str, failures: list[str]) -> None:
    hits = find_hits(text)
    if hits:
        failures.append(f"{label}: matched {', '.join(hits)}")


def require_noreply(label: str, name: str, email: str, failures: list[str]) -> None:
    scan_text(label, f"{name} <{email}>", failures)
    if name != REQUIRED_NAME or email != REQUIRED_EMAIL:
        failures.append(
            f"{label}: must be {REQUIRED_NAME} <{REQUIRED_EMAIL}>, "
            f"got {name} <{email}>"
        )


def exempt_commit_available() -> bool:
    return git_ok(["rev-parse", "--verify", f"{EXEMPT_THROUGH}^{{commit}}"])


def is_exempt_commit(sha: str) -> bool:
    if not exempt_commit_available():
        return False
    return git_ok(["merge-base", "--is-ancestor", sha, EXEMPT_THROUGH])


def parse_ident(ident: str) -> tuple[str, str]:
    match = re.match(r"^(.*) <([^>]+)>", ident.strip())
    if not match:
        return ident.strip(), ""
    return match.group(1), match.group(2)


def current_author() -> tuple[str, str]:
    name = os.environ.get("GIT_AUTHOR_NAME", "").strip()
    email = os.environ.get("GIT_AUTHOR_EMAIL", "").strip()
    if name and email:
        return name, email
    return parse_ident(git_output(["var", "GIT_AUTHOR_IDENT"]))


def current_committer() -> tuple[str, str]:
    name = os.environ.get("GIT_COMMITTER_NAME", "").strip()
    email = os.environ.get("GIT_COMMITTER_EMAIL", "").strip()
    if name and email:
        return name, email
    return parse_ident(git_output(["var", "GIT_COMMITTER_IDENT"]))


def scan_current_identity(failures: list[str]) -> None:
    author_name, author_email = current_author()
    committer_name, committer_email = current_committer()
    require_noreply("author", author_name, author_email, failures)
    require_noreply("committer", committer_name, committer_email, failures)


def commit_shas(rev_range: str) -> list[str]:
    if not rev_range:
        return []
    output = git_output(["rev-list", rev_range]).strip()
    if not output:
        return []
    return output.splitlines()


def identity_heads(rev_range: str) -> list[str]:
    head = os.environ.get("PERSONAL_IDENTITY_HEAD", "HEAD").strip() or "HEAD"
    heads = [head]
    if rev_range:
        # rev-list A..B lists commits reachable from B. Also cover a bare SHA.
        heads.append(rev_range.split("..")[-1] if ".." in rev_range else rev_range)
    unique: list[str] = []
    for item in heads:
        if item and item not in unique:
            unique.append(item)
    return unique


def non_exempt_commits(heads: list[str]) -> list[str]:
    shas: list[str] = []
    seen: set[str] = set()
    for head in heads:
        try:
            resolved = git_output(["rev-parse", "--verify", f"{head}^{{commit}}"]).strip()
        except subprocess.CalledProcessError:
            continue
        if exempt_commit_available():
            listed = git_output(["rev-list", resolved, "--not", EXEMPT_THROUGH]).strip()
            candidates = listed.splitlines() if listed else []
        else:
            listed = git_output(["rev-list", resolved]).strip()
            candidates = listed.splitlines() if listed else []
        for sha in candidates:
            if sha not in seen:
                seen.add(sha)
                shas.append(sha)
    return shas


def scan_commit_identity(sha: str, failures: list[str]) -> None:
    if is_exempt_commit(sha):
        return
    author_name = git_output(["log", "-1", "--format=%an", sha]).rstrip("\n")
    author_email = git_output(["log", "-1", "--format=%ae", sha]).rstrip("\n")
    committer_name = git_output(["log", "-1", "--format=%cn", sha]).rstrip("\n")
    committer_email = git_output(["log", "-1", "--format=%ce", sha]).rstrip("\n")
    short = sha[:12]
    require_noreply(f"commit {short} author", author_name, author_email, failures)
    require_noreply(
        f"commit {short} committer", committer_name, committer_email, failures
    )


def scan_commit_range(rev_range: str, failures: list[str]) -> None:
    seen: set[str] = set()
    if rev_range:
        log = git_output(["log", "--format=%H%n%B%n--END--", rev_range])
        scan_text(f"commit messages in {rev_range}", log, failures)
        for sha in commit_shas(rev_range):
            if sha not in seen:
                seen.add(sha)
                scan_commit_identity(sha, failures)
    for sha in non_exempt_commits(identity_heads(rev_range)):
        if sha not in seen:
            seen.add(sha)
            scan_commit_identity(sha, failures)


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
        if git_ok(["rev-parse", "--verify", f"{base}^{{commit}}"]):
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
    parser.add_argument("--skip-identity", action="store_true")
    args = parser.parse_args()

    failures: list[str] = []
    if args.message_file:
        scan_message_file(args.message_file, failures)
        if not args.skip_identity:
            scan_current_identity(failures)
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
