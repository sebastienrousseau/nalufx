# SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
# SPDX-License-Identifier: MIT OR Apache-2.0
#
# Developer tasks and installation. `make help` lists the targets.
# Installation honours PREFIX and DESTDIR:
#   make install PREFIX=/usr/local DESTDIR=/tmp/stage

CARGO   ?= cargo
PREFIX  ?= /usr/local
DESTDIR ?=
BINDIR  ?= $(PREFIX)/bin
DOCDIR  ?= $(PREFIX)/share/doc/nalufx
LICDIR  ?= $(PREFIX)/share/licenses/nalufx
INSTALL ?= install
BINS     = nalufx nalufx-api
RELEASE  = target/release

.PHONY: help check test bench fuzz docs manual sbom build install uninstall clean

help: ## List the targets
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F ':.*## ' '{printf "  %-10s %s\n", $$1, $$2}'

check: ## The CI gate: format, lint, tests, docs, complexity, licences
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --workspace --all-targets --no-deps --all-features -- -D warnings
	$(CARGO) test --workspace --all-features
	RUSTDOCFLAGS="-D warnings" $(CARGO) doc --no-deps --all-features --workspace
	python3 scripts/complexity-gate.py

test: ## The workspace tests
	$(CARGO) test --workspace --all-features

bench: ## The allocation benchmarks
	$(CARGO) bench -p nalufx-engine --bench allocate

fuzz: ## Each fuzz target for 60 seconds (needs nightly and cargo-fuzz)
	cd fuzz && for t in allocate api_requests csv_returns report_text; do \
		$(CARGO) +nightly fuzz run $$t -- -max_total_time=60 || exit 1; \
	done

docs: ## The API documentation, warnings denied
	RUSTDOCFLAGS="-D warnings" $(CARGO) doc --no-deps --all-features --workspace

manual: ## The user manual (needs mdbook)
	mdbook build docs

sbom: ## CycloneDX SBOMs for both binaries (needs cargo-cyclonedx)
	$(CARGO) cyclonedx --format json --spec-version 1.5 --describe binaries

build: ## Release binaries
	$(CARGO) build --release --locked -p nalufx-cli -p nalufx-api

install: build ## Install the binaries, docs and licences under DESTDIR/PREFIX
	$(INSTALL) -d "$(DESTDIR)$(BINDIR)" "$(DESTDIR)$(DOCDIR)" "$(DESTDIR)$(LICDIR)"
	for b in $(BINS); do $(INSTALL) -m 755 "$(RELEASE)/$$b" "$(DESTDIR)$(BINDIR)/$$b"; done
	$(INSTALL) -m 644 README.md CHANGELOG.md "$(DESTDIR)$(DOCDIR)/"
	$(INSTALL) -m 644 LICENSE LICENSE-APACHE LICENSE-MIT "$(DESTDIR)$(LICDIR)/"

uninstall: ## Remove what install put under DESTDIR/PREFIX
	for b in $(BINS); do rm -f "$(DESTDIR)$(BINDIR)/$$b"; done
	rm -rf "$(DESTDIR)$(DOCDIR)" "$(DESTDIR)$(LICDIR)"

clean: ## Remove build output
	$(CARGO) clean
	rm -rf docs/book
