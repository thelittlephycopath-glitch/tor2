# Contributing to gtor

Thank you for considering a contribution to this community-maintained Android VPN project.

## Before opening a pull request

1. Read the [README](README.md), [engineering roadmap](ROADMAP.md), and [security policy](SECURITY.md).
2. Check open issues and pull requests for existing work.
3. Keep the change focused. Separate unrelated refactors and formatting changes.
4. Preserve upstream attribution and third-party license notices.
5. Do not introduce claims of anonymity, leak prevention, or official Tor Project affiliation unless they are specifically verified and approved.

## Pull request expectations

Use the repository's pull request template. Put the linked issue in the first line using this exact format:

```text
Issue: #<issue_number>
```

Include:

- A clear problem statement and a concise description of the change.
- The affected module and any upstream component involved.
- Tests run, with links to CI results where available.
- Any device/API-level limitations.
- User-visible behavior changes and migration considerations.
- Security or privacy implications, including new permissions, storage, logs, or network requests.

Do not describe a change as tested if the corresponding test did not run or did not pass. If device testing was not possible, say so.

## Privacy-safe reports

Do not attach browsing histories, personal IP addresses, bridge lines, authentication tokens, private keys, account identifiers, or unredacted packet captures to public issues or pull requests.

For routing bugs, use controlled test endpoints and redact identifying network details. For suspected vulnerabilities, follow [SECURITY.md](SECURITY.md) and do not publish exploit details in a public issue.

## Scope and project status

This repository is a community build based on upstream Tor Project software and other components. It is not an official Tor Project product. The app remains experimental and may leak traffic; do not use it for sensitive activity or rely on it for anonymity.

## Review and merge

All changes must pass the repository's configured required CI checks. A green CI run does not replace code review, and a source-level test does not prove device-level VPN behavior. Security-sensitive changes require focused review and evidence appropriate to the claim. Where an independent reviewer is unavailable, do not describe the change as independently reviewed.
