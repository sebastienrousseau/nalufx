# Introduction

NaluFX forecasts fund cash flows and allocates cash across assets. Every
number it returns is computed by deterministic maths: the same input
gives the same output, bit for bit, and anything it cannot compute is an
explicit error. Language models only write the narrative about figures
NaluFX has already computed.

It comes in three forms, all built from the same engine:

- **`nalufx`**, a command line and terminal interface;
- **`nalufx-api`**, an HTTP server with API keys, limits and an OpenAPI
  contract;
- **`nalufx-engine`** and **`nalufx`** (the `nalufx-core` crate), Rust
  libraries.

This manual covers using and running NaluFX. For how it is built, see
the [architecture](https://github.com/sebastienrousseau/nalufx/blob/main/docs/ARCHITECTURE.md);
for the library API, the [API reference](https://sebastienrousseau.com/nalufx/api/),
published beside this manual with each release.

NaluFX is for research and analysis. It is not investment advice.
