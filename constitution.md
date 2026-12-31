---
constitution: v1
project: refactor-ia/libretita
amended: 2026-12-31
---

## Stack

mandatory: Reading data, drivers and storage must work without any particular interface. Rationale: the same tested core has to serve the web, the desktop and the command line.

mandatory: Use Rust for the core, Tauri for the desktop app, and React with the RefactorIA design system only for the screens. The Python command stays until the new command line replaces it. Rationale: the app in #6 read a real meter exactly like the Python command and builds on macOS, Windows and Linux.

## Conventions

mandatory: Every change starts from an issue approved by the maintainer, or by an agent to whom the maintainer delegated it in writing. Only the maintainer, or an agent the maintainer has authorized, merges it, and only after the full review ran on that exact commit, its evidence is published on the pull request and nothing blocks. The maintainer decides on critical changes, as defined in `AGENTS.md`, before they are merged. The list of critical changes in `AGENTS.md` is part of this rule and changes the same way. Rationale: someone must answer for health software, and anyone must be able to check why a change was accepted.

mandatory: User-facing text must make sense to someone who does not code. Rationale: this project is for people with meters, not only for developers.

Write code, issues and documentation in English, and offer the interface in Spanish and English. Rationale: this opens the project to more contributors without leaving out its first users.

## Security Restrictions

mandatory: Never publish real readings, meter serial numbers, raw captures from a person's meter or other personal data. This covers code, tests, fixtures, documentation, screenshots, logs, commits, issues, pull requests and social posts. Rationale: health data cannot be reliably withdrawn once it is public.

mandatory: Health data stays on the person's device unless they explicitly choose to send it, after seeing exactly what will be sent. Rationale: people must be able to trust Libretita without trusting a server.

mandatory: Readings are obtained, processed and analyzed only by deterministic code. Libretita never gives them to an AI model or asks an agent to read them. People may still choose to share their own file. Rationale: results must be repeatable, and a hosted model would send health data off the device.

mandatory: Send meters only documented read commands. Never probe unknown commands or send one that could write, erase or change settings. Rationale: a mistake could destroy someone's only copy of their history.

mandatory: Drivers are reviewed and shipped with the project, never downloaded while it runs. Rationale: a driver can access both a device and health data.

## Testing Standards

mandatory: Test data is invented and clearly marked as synthetic. Rationale: changing a few fields does not prove that a real capture is anonymous.

mandatory: Every driver has tests for valid, corrupt, incomplete and unknown data. Rationale: failures at this boundary can become wrong health values.

mandatory: A meter is called verified only after someone compares its readings with its screen. Rationale: synthetic tests cannot prove that a real device behaves as expected.

mandatory: Report checks that did not run or could not run as such, never as passed. Rationale: missing evidence is not success.

## Technical Decisions

mandatory: Reject unknown units, kinds, checksums and formats instead of guessing. Rationale: a wrong health value is worse than no value.

mandatory: Libretita records and presents readings. It does not diagnose, recommend treatment or raise medical alarms. Rationale: it is not a medical device.

mandatory: People can always export their complete history in an open format. Rationale: their data belongs to them, even if they stop using Libretita.

mandatory: Updates and repeated imports never silently remove or change saved readings. Rationale: the meter may have already deleted the original.
