# Changelog

Obeya's changes, one section per release, newest first. Obeya kept no changelog before 2.0.0; the notes of its earlier releases are on the repository's [releases page](https://github.com/tehas-app/tehas-annex-obeya/releases).

## v2.0.0 (2026-12-16)

Obeya 2.0 is Obeya as an annex of industry: it runs behind industry's annex door, ships no pages of its own, and its room is a plugin that travels inside each program tarball and that industry's shell frames.

**Obeya v2.0.0 needs industry 2.1.1 or later for the room.** It needs industry's `obeya` API at 2.1, which industry serves from 2.1.1. Industry v2.1.0 serves `obeya` 2.0, so it refuses this release before anything changes.

### Changes

What 2.0.0 changes from the fourth release candidate:

- The room works inside industry's shell through its relay. The room takes its scope from its host and calls Obeya through the host's relay, and the page holds no credential. Obeya takes a relayed call through its door with the annex key and the person's session, reaches only a factory's routes for that person, and answers a call from a view framed as a version it does not serve with `x-industry-relay: reload`, so the view loads again as the version industry serves now (tehas-app/tehas-annex-obeya#664; industry's relay is tehas-app/tehas-industry#2586).
- Obeya needs industry's `obeya` API at 2.1, the version that adds the relay's two headers, `x-industry-framed` and `x-industry-relay`. `tehas-obeya requires --json`, and the signed requires file of the release, now say `{"requires":1,"apis":{"gateway":"2.0","obeya":"2.1"},"serves":{}}`.
- A release candidate and a final run the Kani proofs on the forges, split in two, one release at a time (tehas-app/tehas-annex-obeya#660).

### Known issues

- The room view's UI oracle stays disabled for this release: it runs and reports, and it never fails a gate. Enforcement comes in a later release (tehas-app/tehas-annex-obeya#620).
- Behaviours designed in the room's prototype and not yet built on the room view are listed in tehas-app/tehas-annex-obeya#622. None is a regression of something that worked before.
- The room does not yet follow its live stream: after a write the side does not read the tickets again, and the chat on screen does not follow the stream's news of it. A page reload shows the current state (tehas-app/tehas-annex-obeya#655, of the defects listed in tehas-app/tehas-annex-obeya#624).

### Adopter action

- Upgrade industry to 2.1.1 or later first: an earlier industry refuses this release.
- Then set `[annex.obeya.release] tag = "v2.0.0"` in industry's settings repository and run `sudo industry annex apply obeya`.
