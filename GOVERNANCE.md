# Governance

NaluFX has one maintainer, who makes the final decision on every change.
This page says who does what, how decisions are made and recorded, and
what happens if the maintainer is unavailable.

## Roles

| Role | Who | Responsibilities |
| --- | --- | --- |
| Maintainer | [Sebastien Rousseau](https://github.com/sebastienrousseau) (code owner in [`.github/CODEOWNERS`](.github/CODEOWNERS)) | Sets direction and the [roadmap](docs/ROADMAP.md); reviews and merges pull requests; cuts and signs releases; handles security reports under [SECURITY.md](.github/SECURITY.md); administers the repository and its settings. |
| Contributor | Anyone who opens an issue or pull request | Follows [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](.github/CODE-OF-CONDUCT.md); signs off every commit (DCO). |
| Security reporter | Anyone | Reports privately through GitHub's advisory form; is credited in the advisory unless they prefer otherwise. |

## How decisions are made

- Day-to-day changes are decided in their pull request, against the
  standards in CONTRIBUTING.md.
- A decision that later work depends on, or that will be questioned
  (an architecture choice, a trust boundary, a dependency, a breaking
  change), is recorded as an Architecture Decision Record in
  [`docs/adr/`](docs/adr/), with its context and consequences.
- Anyone may propose a change to direction by opening an issue. The
  maintainer answers it there, with the reason.

## Becoming a maintainer

A contributor with a record of reviewed, merged changes may be invited
as a second maintainer. A second maintainer would get write access,
code-owner review rights and a share of release duties, and this page
would record it.

## Continuity

With one maintainer, the project's bus factor is 1. To limit what is
lost if the maintainer becomes unavailable:

- everything needed to build, test and release is in the repository:
  the CI workflows, the release workflow (which builds, attests and
  publishes from a signed tag) and the documentation;
- releases do not depend on a personal machine; only the tag-signing
  key and repository administration are held by the maintainer;
- the code is MIT OR Apache-2.0, so anyone may fork it and continue.

Adding a second maintainer with admin access is the step that would
remove the single point of failure; it is listed as open in the
[roadmap](docs/ROADMAP.md).
