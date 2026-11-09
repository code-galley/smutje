<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Releasing

Release packaging is implemented alongside the shipping features. This file
records the plan from `docs/spec.md` so the contract is visible from Phase 1.

Every release is built and published by CI from one tagged commit:

- **Server**: multi-arch OCI images (amd64, arm64) on GitHub Container Registry,
  signed with cosign, plus an SBOM.
- **Desktop**: GitHub Releases — Linux (AppImage, .deb, .rpm, Flatpak), macOS
  (signed and notarized .dmg, universal binary), Windows (signed MSI/MSIX);
  auto-update feeds alongside.
- **Android**: Google Play (AAB), F-Droid (reproducible build), signed APK on
  GitHub Releases.
- **iOS**: App Store via App Store Connect, TestFlight for betas.
- Release notes generated from commit history; checksums and signatures for
  every artifact.
- Signing keys live in CI secrets.

## Versioning

Semantic versioning for packages; a separate integer protocol version lives in
`crates/protocol` (`PROTOCOL_VERSION`, `MIN_SUPPORTED_PROTOCOL_VERSION`). Within
a major version protocol changes are additive. See `docs/decisions.md`.

The current phase (1) only builds the server container and the dev CLI; client
and mobile packaging start when those binaries exist (Phases 6 and 10).
