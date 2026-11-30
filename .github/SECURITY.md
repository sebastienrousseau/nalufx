# Security policy

## Supported versions

nalufx is before 1.0. Only the latest release receives security fixes;
upgrade to it before reporting.

## Reporting a vulnerability

Please report privately, not in a public issue:

1. Go to <https://github.com/sebastienrousseau/nalufx/security/advisories/new>.
2. Describe the problem, the version or commit, and the steps to
   reproduce it. A failing test or a minimal request is ideal.

What to expect:

- an acknowledgement within 3 working days;
- an assessment, with a severity, within 10 working days;
- a fix in a release, credited to you unless you prefer otherwise;
- coordinated disclosure: the advisory is published when the fix is
  released, and at the latest 90 days after your report.

## Scope

In scope: the `nalufx` command line, the HTTP API (`nalufx-api`), the
engine (`nalufx-engine`) and the language model adapters
(`nalufx-llms`), including:

- leaks of API keys or other secrets;
- prompt injection that changes the report's figures or format, or
  escapes the investor-context delimiters;
- inputs that crash a process or keep it busy far beyond the documented
  limits;
- authentication, rate limiting or CORS bypasses in the API;
- tampered or unverifiable release artefacts.

Out of scope: the content of a language model's prose (every figure is
computed by the engine and checked against a schema), findings that need
an attacker who already controls the machine or the API keys, and
reports from automated scanners without a demonstrated impact.

## How releases are protected

- Signed tags, and SLSA build provenance and an SBOM on every release.
- Every GitHub Action pinned to a commit.
- `cargo audit`, `cargo deny` and CodeQL on every change; Dependabot for
  updates.
- `unsafe` code forbidden in every crate.

### Verifying a release

Each release has a signed tag, a `SHA256SUMS` file, and SLSA build
provenance for every archive and SBOM. To check a downloaded archive
(here the Linux one of v0.0.15):

```sh
# 1. The archive matches the published checksum.
sha256sum -c SHA256SUMS --ignore-missing

# 2. It was built by this repository's release workflow from the tag
#    (needs the GitHub CLI).
gh attestation verify x86_64-unknown-linux-gnu.tar.gz --repo sebastienrousseau/nalufx

# 3. The tag is signed by the maintainer's key, published in
#    .github/allowed_signers (SSH key SHA256:6ikFVl77+EMgfPWWJIlHX5RFh3JMONgPABu/dT6nir8).
git -c gpg.ssh.allowedSignersFile=.github/allowed_signers tag -v v0.0.15
```

All three must succeed. From v0.0.17 the archives are named
`nalufx-<version>-<target>.tar.gz`, for example
`nalufx-0.0.17-x86_64-unknown-linux-gnu.tar.gz`. Commits on `main` are signed with the same key
and can be checked with `git verify-commit` in the same way.

### What one maintainer cannot provide

nalufx has one maintainer, so two OpenSSF Scorecard checks stay below
their maximum, and their code-scanning alerts are dismissed with this
reason. They reopen when a second maintainer joins.

| Check | Score | Why |
| --- | --- | --- |
| Code-Review | 0 | An approved review needs a second person. Every change still goes through a pull request that runs every required check. |
| Branch-Protection | 8 | The maximum binds admins and needs two approvals, which would block every merge. Pull requests, required checks, signed commits and code-owner review are enforced, and force pushes and deletion of `main` are off. |

nalufx is for research and analysis only, and is not investment advice.
