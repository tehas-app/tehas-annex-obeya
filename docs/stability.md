# Stability statement for Obeya 2.0

Date: 2026-12-08. Read at `main` after the release assets gained the
signed requires file (#576). Part of the 2.0 epic, #470, part 6.
Brought up to date for 2.0.0-beta.1 with the checks of #443: Obeya
checks at start and on every answer that industry serves the API
versions it needs.

This page says which terms Obeya 2.0 keeps for the programs around it:
industry, which installs it, writes its `config.json`, gives it its
key and calls its bridge; the model gateway it asks; and the release
assets industry's installer reads. Each row says what is true at
`main` today. Code is named by its file and symbol, not by line. What
each term is in full stays written once, in `docs/architecture.md`,
section "Contract"; where that section and this page differ, the code
decides and both are fixed.

The stability clock restarts at 2.0. Obeya 2.0 is the latest 1.x with
backwards compatibility removed (#470): what 1.x had and 2.0 does not
is listed under "Removed in 2.0", with no alias kept for any of it.
The 1.0 statement follows this one, kept as it was signed, as
history. The owner's amendment of 2026-12-07, its item 14 at the end
of this page, holds beside this statement for the 2.1 trio's upgrade
path.

## The terms Obeya 2.0 keeps

| Term | At 2.0 |
| --- | --- |
| Industry's routes, as Obeya calls them | Stable. Obeya calls industry only at its annex door, `/annex/obeya/` (`DOOR`, `crates/adapters/src/industry/http.rs`), and no route under 1.x's `/obeya/` prefix; the routes are listed below. Every call names the annex in `x-industry-annex: obeya` (`NAME_HEADER`, `NAME`), carries Obeya's key in `x-industry-annex-key` (`KEY_HEADER`) and sends the landing's authority as `Host`; a call made for a person adds `x-industry-session` (`SESSION_HEADER`); all in `HttpIndustry::request`. Obeya matches three of industry's sentences, `KEY_REFUSED`, `NOT_READER` and `NO_RELEASES` (`crates/adapters/src/industry/read.rs`). Industry serves these routes at its annex door from 2.1 (tehas-industry #2263), so Obeya 2.0 runs beside industry 2.1 and not beside industry 2.0. |
| The industry API versions Obeya needs | Stable in shape. `tehas-obeya requires --json` prints one JSON line, today `{"requires":1,"apis":{"gateway":"2.0","obeya":"2.1"},"serves":{}}`: it needs the `gateway` API at 2.0 and the `obeya` API at 2.1, and serves none. The `obeya` need moved from 2.0 to 2.1 at 2.0.0, with the room working through industry's relay: it reads `x-industry-framed` and answers `x-industry-relay`, the two headers industry's `obeya` 2.1 adds, so an industry that serves `obeya` 2.0, as industry v2.1.0 does, refuses this Obeya before anything changes, and industry 2.1.1 or later runs it (`Declaration`, `NEEDS`, `SERVES` and `REQUIRES`, `crates/adapters/src/industry/needs.rs`; held byte for byte by `the_declaration_is_these_exact_bytes` there and by `requires_json_prints_the_declaration_and_is_0`, `crates/obeya/tests/it/serve.rs`). It reads no config, secret or environment (`requires`, `crates/obeya/src/main.rs`). The three keys are always present; a map grows only by a new name, and an entry moves up only in the change that first uses what a later minor of that API added. Obeya checks `NEEDS` at start against `industry_apis` and on every answer against `x-industry-apis` (the two rows below), and `obeyas_needs_are_in_industrys_records` and `in_obeyas_record` (`crates/obeya/tests/it/industry_samples.rs`) hold each route and header Obeya names to industry's record of its `obeya` API at the version `NEEDS` says, copied into `crates/obeya/tests/industry-samples/api-versions/` by `refresh.sh`. |
| The served API versions header | Stable, since 2.0.0-beta.1. Each answer at industry's annex door says the API versions industry serves in `x-industry-apis`, pairs of a name and a `major.minor` joined by commas, as `obeya=2.0,view-list=2.0,a2ui=2.0,gateway=2.0` (`APIS_HEADER`, `crates/adapters/src/industry/http.rs`; read strictly by `served_apis`, `crates/adapters/src/industry/read.rs`: no space, each name once, any order). Obeya reads it on every answer, refusals included, and on the stream's opening answer (`HttpIndustry::fit`). A value that does not fit `NEEDS`, does not read or is not there makes the answer unreadable, whatever its status, which the room shows as its plain 502 with the DOWN sentence, and the stream out of reach, which the keeper asks again on its own policy; no new outcome is added. Each such value writes one line, `tehas-obeya: the served API versions are <value>; this Obeya needs <needs>: <misfits>`, and the same value again writes none (`a_misfit_api_header_is_502_down_on_each_answer`, `a_misfit_api_header_is_logged_once_over_two_answers`, `an_answer_without_the_api_header_is_a_misfit`, `a_misfit_comes_before_the_status_and_a_value_must_read`, `a_stream_opened_with_a_misfit_is_out_of_reach`, `crates/obeya/tests/it/industry_samples.rs`). |
| The gateway's wire | Stable. `POST <gateway_url>/<pool>/v1/chat/completions` with `Authorization: Bearer` and the gateway key (`Gateway`, `crates/adapters/src/gateway.rs`); a 429 or a 503 reads as busy (`Failure::Busy`). The request and answer fields are the Contract's "The gateway's wire", held by the samples in `crates/obeya/tests/gateway-samples/` and the gateway's recorded answers in `crates/obeya/tests/gateway-answers/`. |
| `config.json` | Stable. Written by `industry annex apply obeya`. Every table refuses a key it does not know (`deny_unknown_fields` on `Config`, `Obeya`, `Limits`, `WorkshopReach` and `Factory`, `crates/obeya/src/config.rs`). A file that does not read, or any problem `problems` finds, stops Obeya with 78, every problem named at once (`load`). An https `workshop.url` is refused, as since 1.0.0-beta.5, and `obeya.memory = "vipune"` is refused, as in 1.x. `industry_apis` is required since 2.0.0-beta.1: a map of industry API names to `major.minor` versions (`Config::industry_apis` and the `industry_apis` reader). A file without it is refused with 78 and the key is named (`a_config_without_industry_apis_is_refused_and_named`, `crates/obeya/tests/it/config.rs`); a value that is not a map, or a version that is not `major.minor`, is refused with the rest of the file; a name Obeya does not know is kept. Once the file reads, `ready` (`crates/obeya/src/main.rs`) runs `fits` against `NEEDS` and stops with 78 for each needed API that is absent, at another major or at a lower minor, every one named (`each_api_version_problem_at_start_is_named_and_is_78`, `crates/obeya/tests/it/serve.rs`). This is a narrowing, recorded as #362's was: the key came optional and additive in v2.0.0-alpha.2 (#561), and became required before the 2.0 line's first release candidate (#443), since an optional key whose absence passes would be a second path. Industry writes it from the change that reads Obeya's signed declaration (tehas-industry #2503), and an industry that does not write it is refused. |
| The legacy keys `industry_version` and `factories.<f>.dashboard` | Accepted and ignored through 2.x, never read (the owner's rule: settings removed in 2.0 stay ignored through 2.x). Both are still fields of the file's types (`Config::industry_version`, `Factory::dashboard`), so a file that carries them is not refused as having an unknown key, and no code reads either value: their shape checks left with the pages. |
| The command line | Stable, but for `older`. Two verbs of the usage (`usage` and `parse`, `crates/obeya/src/main.rs`): `tehas-obeya serve --config FILE --state DIR --secrets DIR`, which industry's unit runs; `tehas-obeya serve --fixture --state DIR [--listen ADDR]`, with `--gateway URL --pool NAME --model ID --secrets DIR` all four or none, the sample world for tests; and `tehas-obeya requires --json`. A third has a usage of its own (`crates/obeya/src/older.rs`): `tehas-obeya older show [LOGIN] --state DIR` and `tehas-obeya older open LOGIN --host HOST --account NUMBER --made WHEN --state DIR [--yes]`, for whoever runs Obeya, while it is stopped. Its words are for a person to read and may change; it ends with 0 when done, 1 when refused or failed, and 64. While it runs, `serve` ends with 1. Any other form, a flag given twice or a flag without its value is a bad argument: 64, with the usage (`bad_arguments_are_64`, `requires_in_any_other_form_is_64_with_the_usage`). `--live` is gone (see "Removed in 2.0"). |
| The exit codes | Stable: 0 done, 1 failed, 64 bad argument, 78 a setting or secret missing or wrong, or a store written by a newer Obeya (`usage` and `main`, `crates/obeya/src/main.rs`). 0: a serve stopped by SIGTERM (`served`, or the watch's own exit in `watch_stop`), a fixture stopped while it starts (`serve_fixture`), and `requires --json` that printed its line. 1: a runtime that cannot be built (`main`), a store that cannot be opened though no newer Obeya wrote it, a restart's recovery that fails (both `open_stores`), a listen address that cannot be bound (`bind`), a fixture that cannot be seeded, a stop that cannot be listened for (`terminated`, `watch_stop`), or a requires line that cannot be written (`requires`). 64: a bad argument. 78: `ready` refuses a setting or secret before anything is made, among them an `industry_apis` that is missing or does not fit `NEEDS`; `serve_real` refuses a landing that `HttpIndustry::new` does not take or a gateway that `Gateway::new` does not take; `serve_fixture` refuses its gateway key file or its gateway; and `open_stores` refuses a newer store. Each is pinned in `crates/obeya/tests/it/serve.rs` (`every_missing_setting_is_named_and_is_78`, `each_api_version_problem_at_start_is_named_and_is_78`, `a_store_a_newer_obeya_wrote_is_78`, `a_failure_that_is_not_a_setting_is_1`, `a_serve_runs_until_it_is_stopped_and_a_stop_by_sigterm_is_0`, `a_stop_while_it_starts_is_0`). |
| The environment and the secret file | Stable. Industry's key for Obeya is `INDUSTRY_ANNEX_OBEYA_KEY`, read from the environment only, one word of 32 characters or more (`OBEYA_KEY`, `KEY_MIN` and `obeya_key`, `crates/obeya/src/secrets.rs`). Obeya 1.x read `INDUSTRY_OBEYA_KEY`; 2.0 reads that name nowhere, and a host that sets only the old name stops with 78 naming the new one (`the_20_key_variable_alone_is_no_key`, `crates/obeya/tests/it/serve.rs`). The gateway key is the file `INDUSTRY_GATEWAY_KEY_MILLWRIGHT` in `--secrets`, not empty, mode 600, or 640 and root's (`GATEWAY_KEY_FILE`, `group_secret`). The scrub: a program Obeya starts gets no `INDUSTRY_*KEY*` variable and not Obeya's key (`scrubbed`; `the_scrub_leaves_no_key_of_industrys`). The one such program is the vipune memory's (`VipuneMemory`), and 2.0 refuses `memory = "vipune"` at start (`problems`, `crates/obeya/src/config.rs`), so none is started today. A refusal names the variable or the file, never what is in it. |
| `GET /health` | Stable. The `health` arm of `App::handle` (`crates/obeya/src/web.rs`): 200, `text/plain; charset=utf-8` (`kinds::TXT`), `ok` (`health_and_plain_answers`, `crates/obeya/tests/it/web.rs`). |
| The bridge fragment | Stable. `GET /bridge/<f>.json`, the `bridge` arm of `App::handle`, answered by `App::bridge` (`crates/obeya/src/web.rs`). Only a request carrying Obeya's key in `x-industry-annex-key` is admitted (`App::with_door` in `serve_real`, `crates/obeya/src/main.rs`, which takes the names of industry's door headers from the industry adapter: the key's `KEY_HEADER`, the frame session's `SESSION_HEADER`, the framed version's `FRAMED_HEADER` and the relay word's `RELAY_HEADER`); any other gets 401, and a factory the config does not name gets 404. The body is `bridge::fragment` (`crates/core/src/bridge.rs`), at most 200 notes of 60 characters (`NOTES_MAX`, `NOTE_CHARS`). This is a narrowing, recorded as #362's was: the menu is empty since 2.0.0-rc.2 (`the_menu_is_empty_for_every_factory`, `crates/obeya/tests/it/bridge.rs`). Its one item named `<obeya url>/f/<f>/` (`page_base`, `crates/core/src/decide/refs.rs`), an address Obeya answers with 404 since the pages left, so a dead link in industry's menu was worse than none. The fragment's shape is unchanged: the `menu` field stays, `MenuItem` and its fields stay as types, and industry's reader takes an empty list as no entry (`find_map` in `crates/workshop/src/fragment.rs` at tehas-industry v2.1). The item comes back when industry's shell frames Obeya's embedded UI plugin (tehas-app/tehas-industry#2528, tehas-app/tehas-annex-obeya#592). The notes, the factory and the time stay as they were, held by `crates/obeya/tests/industry-samples/fragment.json` (`obeyas_fragment_is_the_one_industry_takes_whole`, `crates/obeya/tests/it/industry_samples.rs`), which still shows the item until tehas-app/tehas-industry#2528 brings industry's copy in line. |
| The stores' schema, with the stored JSON | Stable. The shared file `obeya.db` is at version 2 since v2.1.0, 1 before, and each person's file under `people/` at 3, unchanged from 1.0, kept in SQLite's `user_version` (`SHARED_VERSION`, `PERSON_VERSION` and `PERSON_STEPS`, `crates/store/src/lib.rs`; `SqliteStore::open` and `SqliteStore::person`, `crates/store/src/shared.rs`). An older file is brought forward in one transaction, and a newer one is refused (`migrate`, `OpenError::newer`) with 78 (`open_stores`, `crates/obeya/src/main.rs`). So v2.0.0 refuses the shared file of v2.1.0. The start that raises it keeps the file of before beside it, `obeya.db.before-2`, for 30 days, and v2.0.0 opens that one once it is put back: `docs/going-back.md` has the steps. A person's file that an account took over has one table more, `whose`, which says so; the version stays, and v2.0.0 opens the file. The stored JSON's types are in `crates/port/src/store.rs`. |
| The release assets | Stable. For each of x86_64 and aarch64: `tehas-obeya-<tag>-linux-<arch>.tar.gz`, holding `tehas-obeya` at the top and, from 2.0.0-rc.3, the room plugin under `plugin/room/` (the next row), its `.sha256` and its `.minisig`. Once per release, since #576: `tehas-obeya-<tag>-requires.json`, the x86_64 program's own `requires --json`, one line and its newline, and its `.minisig`. Each signature's trusted comment is `tehas-obeya <tag> <file>`, with the file's full name. `scripts/pack-release.sh` packs and writes the requires file, `scripts/sign-release.sh` signs, and `scripts/pack-release_test.sh` holds the names, the hash and the comments; the gate and the release workflow run it. `industry annex apply obeya` reads them (`docs/releasing.md`). |
| The room plugin in the tarball | Additive, from 2.0.0-rc.3, and the one form of the plugin from then on. Each architecture's tarball is the annex package (decisions D44 and D47; the plugin standard std4, sections 3a and 11): beside `tehas-obeya` it holds `plugin/room/` with `tehas-plugin.json`, the built `dist/` with no `node_modules`, `prototype` or `tests`, and the index `tehas-package.sha256`, every other file of the folder with its sha256, one `sha256sum` line each, sorted by path as bytes; everything is owned by root, and the same bytes are in both tarballs. It is signed with the program, under the tarball's own signature. Industry reads it out of the checked tarball and vouches for it (`contents_in` in `crates/service-containers/src/annex.rs` and `crates/service-containers/src/annex/vouch.rs`, tehas-industry v2.1, #2531). A manifest that names a `dist/` file that is not built stops the pack, and a tree without `plugin/room` packs the program alone and says the plugin was left out. `scripts/pack-release.sh` packs it in each architecture, and `scripts/pack-release_test.sh` holds the layout, the index and the claim on a fake plugin and reads each tarball as industry's vouch does. This is a narrowing, recorded as #362's was: 2.0.0-rc.2 shipped the plugin as an asset of its own, `tehas-obeya-<tag>-plugin.tgz` and its `.minisig`, and the program tarballs held the program alone. No industry read that asset, and industry 2.1's vouch reads `plugin/` inside the tarball, so from 2.0.0-rc.3 the asset is gone, with no alias. An industry whose `annex apply` takes a tarball holding the program alone refuses 2.0.0-rc.3 and later; Obeya 2.0 runs beside industry 2.1 only (the first row). |
| The plugin's annex claim | Additive, from 2.0.0-rc.3. The packed `tehas-plugin.json` carries three fields the release writes and the source never names: `requires.annex` `{"obeya": "<major>.<minor>"}` of the tag, `"2.0"` for `v2.0.0-rc.3`; `repo_id`, the repository's immutable id (GitHub's node id, `R_kgDOVzcirw`, from `OBEYA_REPO_ID`); and `commit`, the tag's commit in 40 hex (from `OBEYA_COMMIT`). This is the claimed shape of `requires` in the factory's plugin manifest schema (tehas-factory `api/plugin-manifest.schema.json`, #4479) and what industry's vouch compares with the pinned tag's `<major>.<minor>` (`claims` in `annex/vouch.rs`). A source manifest that names any of the three, or a `requires.obeya` other than the tag's `<major>.<minor>`, is refused with 1 and one sentence; other parts of `requires` are kept as written. 2.0.0-rc.2 claimed `requires.obeya` instead, a need and not the claim; from 2.0.0-rc.3 the pack writes the claim alone. |
| The library paths tehas-e2e reads | Trio internal, as for 1.0 (item 8 below): not a term an adopter relies on. The paths are the owning crates' own, `obeya-core`, `obeya-port` and `obeya-adapters`, pinned by `crates/obeya/tests/it/e2e_seam.rs`. |

### Industry's routes Obeya calls

All under `/annex/obeya/`, from `HttpIndustry` in
`crates/adapters/src/industry/http.rs`. The bodies are the Contract's
table, "Industry's `/annex/obeya/*` routes, as Obeya calls them".

| Obeya calls | Route |
| --- | --- |
| POST | `/annex/obeya/take`, `/annex/obeya/signout` |
| GET | `/annex/obeya/who`, with or without `?factory=<f>` |
| GET | `/annex/obeya/f/<f>/events`, `/tickets`, `/releases` |
| POST | `/annex/obeya/f/<f>/releases/plan`, `/apply`, `/move`, `/prepare`, `/release` |
| GET | `/annex/obeya/f/<f>/ticket/<n>`, `/ticket/<n>/session[?offset=<o>]`, `/ticket/<n>/debug` |
| POST | `/annex/obeya/f/<f>/ticket/<n>/act`, `/text`, `/change`, `/comment` |
| POST | `/annex/obeya/f/<f>/file` |
| GET and POST | `/annex/obeya/f/<f>/report`; GET `/annex/obeya/f/<f>/skills` |

## Not a frozen term: the page API

| Term | At 2.0 |
| --- | --- |
| The `/api/*` page API | Not a frozen term in 2.0. Every route under `/api/` (`api::route`, `crates/obeya/src/web/api.rs`), the live stream `/api/f/<f>/live` and the sign-in trade `POST /api/session` among them, is Obeya's own API, for its own use: Obeya ships no page, and nothing outside Obeya may rely on it. It may change in any 2.x release: its routes, bodies, answer codes and sentences. From 2.1, once industry relays the room plugin's calls (tehas-app/tehas-industry#2586), they reach it through industry's relay and only that way, over industry's door: a call that carries the annex key in `x-industry-annex-key` is the person whose frame session it carries in `x-industry-session`, as industry says when asked once, and a write needs no page origin; a call without the key is read by the cookie as before (`door_session` and `at_door`, `crates/obeya/src/web.rs`). A call whose `x-industry-framed` names a version this Obeya does not serve (its own version, with or without one leading `v`, is served) is answered 409 with `x-industry-relay: reload`, and one that names more than one is answered 400, before anything is read or written (`decide::framed::serves`, `crates/core/src/decide/framed.rs`; `crates/obeya/tests/it/relay.rs`). |

## Removed in 2.0

Each of these was part of 1.x and is gone in 2.0, with no alias.

| What 1.x had | At 2.0 |
| --- | --- |
| The page addresses `/f/<f>`, `/f/<f>/`, `/f/<f>/c/<cid>`, `/f/<f>/t/<n>`, and the page files under `/assets/` | Removed. Obeya serves no page: the shell that shows the work is industry's. Each address falls through `App::handle` to `not_found` and answers 404, `Not found.` (`health_and_plain_answers`, `crates/obeya/tests/it/web.rs`). |
| Industry's sign-in hand-off, as Obeya's page opened it | Removed from Obeya. The page that opened `<landing>/auth/frame` (`obeya-signin.js`) went with the pages, and no code of Obeya's names `/auth/frame`. What is left is the trade of the hand-off's code and verifier at `/annex/obeya/take`, made by `POST /api/session`: the trade is one of industry's routes above, and `/api/session` is the page API, not a frozen term. |
| `--live`, the fixture reading the pages live | Removed with the pages. It is now a bad argument: 64, with the usage (`parse_serve`, `crates/obeya/src/main.rs`). |
| Industry 2.0's prefix `/obeya/`, its header `x-industry-obeya` and the variable `INDUSTRY_OBEYA_KEY` | Removed. Obeya uses each nowhere; it calls the annex door with the annex key and header (the first row above), and reads `INDUSTRY_ANNEX_OBEYA_KEY`. |

## Upgrading from 1.x to 2.0

What an adopter changes, in order:

1. Run industry 2.1 or later. Obeya 2.0 calls industry only at its
   annex door, `/annex/obeya/`, which industry 2.0 does not serve.
   From 2.0.0-beta.1 Obeya also needs the industry that reads its
   signed declaration (tehas-industry #2503): that industry writes
   `industry_apis` into `config.json` and says the served versions on
   every answer, and Obeya stops with 78 without the key.
2. Give Obeya its key as `INDUSTRY_ANNEX_OBEYA_KEY`, the name industry
   2.1 keeps it under in its Secrets (tehas-industry #2263). If you set
   `INDUSTRY_OBEYA_KEY` yourself anywhere, in a drop-in or a script,
   rename it. With only the old name set, Obeya 2.0 stops with 78 and
   names the new one.
3. Pin the Obeya 2.0 release in industry's settings
   (`[annex.obeya.release] tag`) and install it with
   `sudo industry annex apply obeya`.
4. Keep your `config.json` as industry writes it. `industry_version`
   and `factories.<f>.dashboard` are accepted and ignored, so a file
   that carries them still loads.
5. Know what you can see. Obeya 2.0 serves no page, so links and
   bookmarks to its own pages, `<obeya url>/f/...` and
   `<obeya url>/assets/...`, answer 404 now. The room in industry's
   shell is not there yet: it comes with a 2.1 minor, with Obeya's view
   list (#472) and industry's room for it (tehas-industry #2103).
6. Drop `--live` from any fixture command line: 2.0 refuses it with 64.
7. Do not build on `/api/*`. Obeya ships no page, so this is Obeya's
   own API, not a frozen term, and it may change in any 2.x release.

The state directory needs nothing: the stores' schema is the same as
in 1.x, and Obeya 2.0 opens a 1.x store as it is.

---

# The stability statement for 1.0, as signed

History. Kept as signed for Obeya 1.0, with the four text fixes of
#396; its cites name the code and the lines of its time. What holds for
2.0 is above.

Date: 2026-11-25. Lane OB-24a of the beta plan. Read at main dbdb3d3.
Each item below says whether it holds for 1.0 as it stands, or what
changes and in which lane. What each frozen term is stays written once,
in `docs/architecture.md`, section "Contract", and this page does
not restate it. Part two (OB-24b), below, adds one of the eleven terms,
the library paths tehas-e2e reads, industry's settled items and the beta's
decisions. The beta's readiness report (OB-28) carries this statement
as the beta's.

Line numbers are at this page's pull request. Lines in other
repositories name their commit. The sources outside this repository:

- industry: tehas-industry at v2.0.0-rc.1, a9f84dfb (main at the tag;
  the `refactor/coding-standard-v2` work landed there),
  `api/surface-2.0.txt` (last changed at ffea9645, #2041; the surface
  landed with industry #1740, dcf95fb2) and `docs/contract.md`.
- SPEC: the plugin specification 2.0.0, revision 4, 2026-11-24 (sha256
  d1dc4f6187e1...). It names Obeya nowhere (0 matches).
- The 1.8 to 1.10 survival note beside SPEC,
  `2026-11-24-plugins-1.8-1.10-survival.md`.
- The beta plan, `beta-final-tehas-obeya.md`: OB-24a at lines 572-586,
  its addition at 1071-1075, the owner's answers in section 6a.

Refreshed 2026-12-01 against the signed factory v2.0.0-beta.4
(54e742c76) and industry v2.0.0-rc.1 (a9f84dfb), the two releases
Obeya's rc stack ships beside. The seams re-read at these two: the
factory's kit, `/obeya/*`, the host bridge and the gateway wire.
Cites of `api/surface-2.0.txt` and industry `docs/contract.md` name
rc.1 unless they name a commit of their own; the numbers moved when
the surface and the contract grew. The kit's re-pin to the signed
factory rc.1 (OB-8) is this pull request; the pin's page below says
no byte under the pin moved, so the kit's seam holds at rc.1 as it
did at beta.4.

## 1. Ten of the eleven frozen terms

| Term | Statement |
| --- | --- |
| Industry's `/annex/obeya/*` routes, as Obeya calls them | Stable. Industry 2.1 serves the routes Obeya calls under its annex door, `/annex/obeya/`, and nowhere else (industry `api/surface-2.1.txt`, lines 1169 to 1204 on its v2.1 branch); the 2.0 cites that follow name the same routes under 2.0's `/obeya/` prefix. Every route Obeya calls (`crates/adapters/src/industry/http.rs:170-489`) is a public line of industry's surface (item 4). The three sentences Obeya matches (`crates/adapters/src/industry/read.rs:17-22`) are industry's `obeya-sentence` lines 1147-1149 at rc.1, word for word. One change is decided and additive: a ticket row's `unread`, OB-66 (item 6). |
| The gateway's wire | Stable. The address and key (`crates/adapters/src/gateway.rs:65`, `:92`) are industry's `gateway-route ANY /<pool>/v1/<path>` and `gateway-header authorization` (surface lines 725 and 722 at rc.1; the old pair of cites named them the other way round). Obeya reads 429 and 503 as busy (`gateway.rs:106`). The surface's `gateway-status` lines (727-732 at rc.1) list 503 and not 429. The beta's ask, to list 429 or say it is internal, is answered at rc.1: the 429 of a model pool with no free slot is the model server's answer, which the gateway passes through as it came, and the gateway's own answers are the gateway-status lines (`gateway-passthrough model-status`, surface line 724; industry `docs/contract.md:145` at rc.1, with industry's sample `crates/gateway/tests/samples/gateway.429.json` beside `crates/gateway/src/proxy.rs:275`; IND-B76). Obeya's own sample of it stays (`crates/obeya/tests/gateway-answers/gateway.429.json`, recorded at industry f96d45dd). Nothing changes in Obeya. The ask is closed. |
| `config.json` | Stable, with the owner's answer on OB-20: unknown keys stay refused (decided by the owner, 2026-11-25; plan 6a A3, line 734). Each table denies unknown keys (`Config`, `Obeya`, `Limits`, `WorkshopReach` and `Factory` in `crates/obeya/src/config.rs`). One change is decided and additive: OB-45, an industry `-alpha.N` in `industry_version` (the owner accepted it; plan 6a A7, line 738). It has landed: #261, merged at 7884699 (item 11). A second, a narrowing, came in v1.0.0-beta.5 (#362): an https `workshop.url` is refused with 78 (the Contract's `config.json` table). `is_version` takes `alpha`, `beta` and `rc` under one rule (`config.rs:170-192`), and the test that refused `1.0.0-alpha.1` now takes `2.0.0-alpha.1` (`crates/obeya/tests/it/config.rs:152-157`). |
| The `tehas-obeya serve` command line and exit codes | Stable, with one additive change that has landed. The command line is unchanged (`crates/obeya/src/main.rs:46`), and 1, 64 and 78 stand (`main.rs:210`, `:217`, `:267`, `:410`). OB-21: the owner said yes to exit 0 on a graceful SIGTERM stop (plan line 985). PR #243 adds it, merged at dbdb3d3: `served` returns `ExitCode::SUCCESS` after the stop (`main.rs:244-253`), held by `a_serve_runs_until_it_is_stopped_and_a_stop_by_sigterm_is_0` (`crates/obeya/tests/it/serve.rs:419`). The Contract's exit-codes row says so (`docs/architecture.md:1565`). It is additive: 0 was in the Contract and is now reached. |
| The bridge fragment | Stable. The route is the `bridge` arm of `App::handle` and the handler is `App::bridge` (`crates/obeya/src/web.rs`); the limits, 200 notes of 60 characters, `crates/core/src/bridge.rs:12-13`; `Fragment` and `fragment` at `:61` and `:88`. Industry lists `fragment.json` as public (industry `docs/contract.md:360` at rc.1). |
| The stores' schema, with the stored JSON | Stable. The shared file is at version 1 and a person's at 3 (`crates/store/src/lib.rs:135-136`, the steps at `:141-161` for a person's file and `crates/store/src/shared.rs:23` for the shared one). A newer file is refused (`lib.rs:303-312`) with 78 (`crates/obeya/src/main.rs:210`). No beta lane changes the schema or the stored JSON: the rules forbid it. |
| `GET /health` | Stable. The `health` arm of `App::handle` (`crates/obeya/src/web.rs`): 200, `text/plain; charset=utf-8`, `ok`. |
| Industry's sign-in hand-off | Stable on Obeya's side: `signIn` at `crates/obeya/assets/obeya-signin.js:61-81` opens `<landing>/auth/frame` with `origin` and `challenge` (`:65`). On industry's side the route is promised: `route GET /auth/frame` is line 1153 of `api/surface-2.0.txt` at rc.1, and the contract lists it public from industry 2.0.0 (industry `docs/contract.md:147` at rc.1), landed by #1786 (IND-B76, item 10). Pages stay internal beside it (`docs/contract.md:146`). Nothing changes in Obeya. |
| The page addresses | Stable. The `f` arms of `App::handle` (`crates/obeya/src/web.rs`), the three pages answered by `App::page`, `/f/<f>/`, `/f/<f>/c/<cid>` and `/f/<f>/t/<n>`, and `/f/<f>`, which the route arm answers with a 308 itself. |
| The release assets | Stable, with one additive change. `scripts/pack-release.sh` packs the tarball and writes its hash, `scripts/sign-release.sh` signs each tarball, and `scripts/pack-release_test.sh` holds the names, the hash and the trusted comment: the gate (`.github/workflows/check.yml`) runs it, and the release workflow runs it before signing. `industry annex apply obeya` downloads the three files of each architecture of the tag its settings pin (`docs/releasing.md`). Added: one signed `tehas-obeya-<tag>-requires.json` per release, the x86_64 program's `requires --json` (`NEEDS` and `SERVES` in `crates/adapters/src/industry/needs.rs`), with the trusted comment `tehas-obeya <tag> tehas-obeya-<tag>-requires.json`, which industry's `verify_obeya` reads unchanged. Its shape `{"requires":1,"apis":{...},"serves":{...}}` keeps all three keys and only grows by a new name in a map. |

Read in 2.0: the `config.json` row's `is_version` and the test it
names are 1.0's. In 2.0 neither is there: `industry_version` is
accepted and ignored, so its shape check and that test left with it
(the 2.0 terms above).

## 2. D31 to D34, against SPEC revision 4

The readiness draft says the plugin-facing parts D31 to D34 "stay open
to change after the alpha" (`readiness-draft.md:380-381`). SPEC
revision 4 asks for no change to any of them: it says "No design change
from revision 3" (SPEC line 32) and names neither Obeya nor chat blocks.

| Decision | Statement |
| --- | --- |
| D31, a chat line (`docs/decisions.md:1584`) | Stable. SPEC defines no chat parts (0 matches for `blocks`). The rule that 1.x draws a line by its text and keeps `blocks` stands. |
| D32, a plugin's phase (`docs/decisions.md:1603`) | Stable. 1.8's phases are kept whole (survival note line 27). The label `tehas:p-<name>` is read at `crates/core/src/decide/state.rs:174` and `crates/obeya/assets/obeya-text.js:66`. |
| D33, industry 2.0's answers only (`docs/decisions.md:1628`) | Stable. It is about industry's answers, not plugins, and SPEC does not touch it. |
| D34, an answer by a plugin (`docs/decisions.md:1651`) | Stable. 1.8's answers and "the answer's `plugin` tied to `how`" are kept, the latter with no edit (survival note lines 28-29). Obeya reads a logbook entry for `who`, `kind` and `text` only (`crates/core/src/answers.rs:604-609`). |

The brief's list also names the `tehas:event` names through the kit's
`events.js`: that is D30 (`docs/decisions.md:1564`), covered in item 3.

## 3. The kit's event names, and N6

Stable.

- The names. N1 is settled in 2.0. Obeya pins the kit at tehas's signed
  v2.0.0 (`vendor/tehas/MANIFEST:5-7`: the tag, its commit
  and the release's hash; pinned at OB-22, #273, landed at 9fb82369, no
  longer an unsigned pull, re-pinned to the signed beta kit v2.0.0-beta.1
  (5f2600fc) by OB-35, to v2.0.0-beta.2 on 2026-11-30 for the release
  candidate, the same files, to v2.0.0-rc.1 on 2026-12-02 for obeya
  rc.2, the same files again, and to v2.0.0 the same day for obeya 1.0.0,
  the same files; Obeya 1.0.0's kit: D23 (the owner,
  2026-11-29)). The kit at the signed factory v2.0.0-beta.4
  (54e742c76) was the same bytes a third time: each file
  `vendor/tehas/MANIFEST` pins under `host/fun/kit/` hashes there as
  it pins, `events.js` with a18cb0e9..., so the nine names held at
  beta.4; the rc.1 re-pin moved no `file` line of the MANIFEST at all,
  so the nine names hold at rc.1 too. The kit's own files
  there are byte
  for byte what they were at the old pin 422328ba (the OB-22 Log row in
  the plan; the OB-35 re-pin moved only the theme and pages.css, not one
  kit byte, and the beta.2 re-pin moved no file), so the
  nine names
  (`vendor/tehas/host/fun/kit/events.js:23-33`) equal
  `FACTORY_EVENTS` (`crates/core/src/answers.rs:719-729`), and
  `the_factory_events_are_the_kits_names`
  (`crates/obeya/tests/it/industry_samples.rs:447`) holds them equal, so
  a renamed name fails at the next kit pull (OB-22).
- A name 2.x adds is passed over until Obeya lists it: `hint_of` reads
  any other kind as `Hint::Other`
  (`crates/adapters/src/industry/read.rs:302-305`). Adding it is
  additive.
- The reserved subjects (tehas#3294, open). tehas raises no
  `plugin-<name>` or `annex-<name>` event in 2.x. Obeya treats neither
  prefix as a name it knows: `hint_of` takes a factory event only when
  its name is in `FACTORY_EVENTS`, and the kit's `raise` throws on a name
  outside `names` (`events.js:51`, `:65-67`). The test
  `the_reserved_plugin_and_annex_subjects_are_passed_over`
  (`crates/obeya/tests/it/industry_samples.rs:515`) holds that
  `plugin-x` and `annex-x` read as `Hint::Other`, even with an envelope
  that reads.
- The ports `events` module and the posted status, left open for plugin
  tuning, do not reach Obeya. No crate of Obeya's depends on a tehas
  crate (every `Cargo.toml`), and the page only raises envelopes
  (`crates/obeya/assets/obeya-data.render.js:89-100`).
- N6, what `change.offered` means when a phase holds a draft: settled
  by tehas #3166 (merged 2026-11-24). It means "a cycle left a change,
  draft or not"; a gate-held draft still ends offered; a "ready for
  review" moment in 2.x is a new name, never a later `change.offered`.
  Obeya passes the envelope on as it came and listens to no `tehas:`
  event itself, so no meaning of it is read in Obeya.

## 4. Industry's `api/surface-2.0.txt` against Obeya's routes

Stable. Each row of the routes table (`docs/architecture.md:1474`) is a
`route` line of the surface (the line numbers below are rc.1's):

| Obeya calls | Surface line |
| --- | --- |
| POST `/obeya/take`, `/obeya/signout` | 1188, 1187 |
| GET `/obeya/who` (with or without `?factory=`) | 1170 |
| GET `/obeya/f/<f>/events`, `/tickets`, `/releases` | 1159, 1168, 1161 |
| POST `/releases/plan`, `/apply`, `/move`, `/prepare`, `/release` | 1178, 1176, 1177, 1179, 1180 |
| GET `/ticket/<n>`, `/ticket/<n>/session`, `/ticket/<n>/debug` | 1164, 1167, 1165 |
| POST `/ticket/<n>/act`, `/text`, `/change`, `/comment` | 1182, 1185, 1183, 1184 |
| POST `/file` | 1174 |
| GET and POST `/report`; GET `/skills` | 1162, 1181; 1163 |

The headers Obeya sends, `x-industry-obeya` and `x-industry-session`,
are surface lines 733-734 at rc.1. The surface also lists routes Obeya
does not call: `/activity` (1158), `/queue` GET and POST (1160, 1175),
`/ticket/<n>/entry/<id>` (1166), `/ticket/<n>/withdraw` (1186) and
`/obeya/serves` (1169). They are not Obeya's to freeze. The two gaps the beta left, the
gateway's 429 and the sign-in hand-off, closed with IND-B76 at rc.1
(items 1 and 10).

This table is industry 2.0 at rc.1. Industry 2.1 serves the same routes
under its annex door, `/annex/obeya/`, and nowhere else, with the key in
`x-industry-annex-key` beside `x-industry-annex: obeya`, and the key's
variable is `INDUSTRY_ANNEX_OBEYA_KEY` (tehas-industry #2263). Obeya moved
to them in one change: it no longer sends or answers 2.0's prefix,
header or variable, so this Obeya talks to industry 2.1 and not to 2.0.

## 5. SPEC part 4's grants against Obeya's plugin-answer rules

Stable. Part 4 makes `phase:<id>`, with a policy of `pass` or `hold`,
and `answer:<kind>` grants the admin gives by hand, never with the
turn-on click (SPEC lines 552-557, decision 39 at line 89). They say
who may hold or answer on a person's path. They change nothing Obeya
reads:

- An answer that a grant allows still reaches Obeya as D34's answer
  record (survival note lines 28-29), read and drawn by its text and
  never the person's press (`crates/core/src/decide/blueprint.rs:106`;
  `crates/obeya/tests/it/plugin_answer.rs:58`, `:87`, `:139`).
- A held phase keeps the ticket in it. SPEC holds a phase with no answer
  (lines 292-301), and Obeya shows a ticket in a phase as frozen (D32).
  A person's lift is `tehas phase lift` at the factory (SPEC line 301),
  not a press of Obeya's.

## 6. The facts OB-66 needs

The owner accepted option (a) (plan 6a A11, line 742; decided by the
owner, 2026-11-25). OB-66 builds both of these (item 12):

- industry 2.0's top-level `left_out` on the tickets and releases
  answers (#1781, item 10); and
- the reserved row flags industry has fixed but 2.0 never sends, which
  a later 2.x will send as written: a row's `unread` on `/tickets`
  rows, on `/queue`'s `view.loose[]` and `view.epics[].parts[]`, and on
  `/releases`' `slots[].units[].tickets[]`, and a `/tickets` row's
  `changes_unread` beside its `pulls` (industry #1780's reserved
  section, `docs/contract.md:538-590` at 57de3bf2). A row sent with
  `unread` shows unreadable, never current; a row sent with
  `changes_unread` shows its pulls list as not whole. A reserved name
  1.0 does not read would fail open the day industry sends it, so 1.0
  beside 2.2 reads them all.

- Today a row whose read failed is left out of industry's lists (industry
  #1736, f96d45dd9; industry `docs/contract.md:1784` at rc.1, where at rc.1
  such a ticket stands listed in the answer's `left_out` besides,
  `docs/contract.md:212-218`), and 2.1 keeps it
  with `"unread": true` and its last known fields
  (`docs/architecture.md:1092`).
- Obeya's `Row` (`crates/core/src/answers.rs:97-129`) has no `unread`,
  and an answer's unknown keys are left out (`answers.rs:4-5`). So,
  until OB-66 lands, such a row reads and its last known fields show as
  current. That is the fail-open case OB-66 ends.
- Industry's `tickets.unread.json` is a list that did not read whole
  (`generatedAt` null, no rows; industry `docs/contract.md:399` at rc.1). It is
  not a row's flag, so OB-66 needs a new sample from industry.
- Labels: the gap has ended. Since industry #1746 (95f5c685) a row lists
  every label, and tehas #3231 (merged 2026-11-25) gives a label's raw
  name for display. Obeya reads `labels` as any strings
  (`answers.rs:118`). No reservation is needed for labels.
- One more, for OB-66 to ask: industry 2.0's ticket view carries
  `changes_unread` when a ticket's pull requests could not be read whole
  (industry #1715, industry `docs/contract.md:1753` at rc.1; in every ticket
  sample, `ticket.json:92`). Obeya's `View` does not read it
  (`answers.rs:475-495`) and its pull requests come from the row's
  `pulls` (`answers.rs:120`). Verified with tehas-5b (plan 1116): a
  row's `pulls` is never left out, and on industry 2.0 a ticket whose
  closing changes did not read whole is not listed as a row at all.
  Item 13: the case is closed by industry #1781's `left_out` and
  OB-66's read of it.

---

Date: 2026-11-25. Lane OB-24b of the beta plan. Read at this branch's
head, and at industry's `refactor/coding-standard-v2` at 931237ec.
The sources this part names beyond part one's:

- The beta plan, `beta-final-tehas-obeya.md`: the owner's delete rule
  at 917-926, IND-B76 at 1090, OB-80 at 1093, the row gap and its
  rulings at 1116-1117, the owner's beta decision at 1137-1138,
  work-6c's rulings at 1141, the owner on vipune at 1143, the `left_out`
  shape at 1133-1135, IND-B80 at 1146, and OB-66's beta.2 at 1147.
- industry #1780, merged at 931237ec, and industry's `docs/contract.md`
  at that head.
- industry #1781, open at this head (branch `beta/ind-b78-left-out`).
- Obeya #261, merged at 7884699, and issue #272.

This list is the record of its date: it names the heads part two read
on 2026-11-25, and an item it calls open may have landed since, which
section 10 tells.

## 7. The Contract is frozen and add-only from beta.1

The owner's beta decision (plan 1137-1138, via work-6c, 2026-11-25):
beta.1 is tagged when the API is stable, which means the Contract is
frozen and add-only from beta.1, OB-24a and this part are signed and
reviewed by work-6c, and OB-45 is in (item 11). work-6c accepted the
plan (plan 1141). So from beta.1's tag on, nothing a term holds changes.
A change to a term is only additive, as OB-45, OB-66 and OB-80 are.
The R4 and store chains no longer gate beta.1: they go on in a beta.N,
add-only (plan 1138). "Conformant" in the grade applies at the final
only.

## 8. One of the eleven terms: the library paths tehas-e2e reads

| Term | Statement |
| --- | --- |
| The library paths tehas-e2e reads (`docs/architecture.md`, "The library paths tehas-e2e reads") | Trio-internal, frozen at the final only. work-6c ruled it (plan 1141 (1), 2026-11-25): the term is trio-internal, so it is not frozen at beta.1 and freezes only at the final. The term now names the crates' own paths: tehas-e2e #53 moved its `tests/obeya_seam.rs` to `obeya_core::`, `obeya_port::` and `obeya_adapters::`, and #58 re-pinned the three crates at v1.0.0-beta.3. OB-19 (branch ob-19, beta.4, plan 535-544) then took the e2e face away: the five `pub use` lines and `crates/obeya/src/industry.rs` with its module line; the three checks (`facade`, `face-only-e2e`, `face-only-e2e-lists`) stay at 0 as guards, the face-only `allowed` lists emptied with the face's files. `tests/it/e2e_seam.rs` pins each item at its owning crate. The tehas-e2e obeya seam ran green against ob-19 at 5c7bd723acd5c1f1b465e12c45d41c17f78d55e8, recorded in the beta gate log (`wt/obeya-line/gate-ob19.log`). The e2e run at the tag attempt is the beta boss's, recorded on the exact sha (plan 1141 (3)). |

## 9. Dropped features: the owner's rule names none for Obeya

The owner's delete rule (plan 917-926, typed 2026-11-25): every dropped
feature is deleted outright in beta, with the tests that touch it, any
shim, and its contract and surface rows. It names five items, TF-B50,
IND-B60, IND-B61, IND-B62 and TF-B51, all tehas's and industry's. It
names none for Obeya. The owner's beta decision says it plainly: dropped
features are deleted, and Obeya has none (plan 1138 (b)); work-6c
accepted it and asked this part to record it (plan 1141 (2)).

One item could have been dropped and was kept by the owner's choice, not
by omission: the vipune memory. The owner's word (plan 1143): keep
VipuneMemory in 1.0, switched off; in 1.1 adopt vipune as one shared
memory for all of Obeya's agents, holding shared, non-personal knowledge
only (tickets, releases, rooms). A person's own memory stays private,
and hard rule 3 is unchanged. In 1.0 the setting is refused:
`obeya.memory = "vipune"` stops the program with 78 before it builds a
memory (`crates/obeya/src/config.rs:218-221`, the departure under R7 in
`docs/architecture.md`). The 1.1 work is issue #272, milestone 1.1,
open at this head; OB-55's vipune part moves there.

## 10. Industry's settled items

| Lane | Statement |
| --- | --- |
| IND-B76 | The two asks of item 1 are settled with tehas-5b as an industry lane (plan 1090): `route GET /auth/frame` becomes public from 2.0.0, with a contract row (origin, an S256 challenge, postMessage to exactly that origin, data `{code}`, one-use, traded at `/obeya/take`), and the gateway's pass-through rule goes in: a model server's 429 or 503 comes unchanged, and the gateway never makes one up. It landed: #1786 at df22da61, in v2.0.0-rc.1 (industry `docs/contract.md:145` and `:147` at rc.1; surface `route GET /auth/frame` 1153, `gateway-passthrough model-status` 724). Both asks are dropped: the hand-off is public, and the 429 is answered as item 1 now tells it, a model server's answer the gateway passes through. |
| IND-B77 | Landed: industry #1780, merged at 931237ec. The ticket view's `changes_unread` has a recorded sample (`ticket.changes-unread.json`; industry `docs/contract.md:389` at rc.1). The section "Reserved for a later 2.x release" (industry `docs/contract.md:609` at rc.1) fixes the names a later release sends: a row's `unread` on `/tickets`, `/queue` and `/releases` (2.0 never sends it, planned 2.2), a `/tickets` row's `changes_unread` beside its `pulls` (only `/tickets` rows carry pulls, so no such flag on the other two), and IND-P1: an optional client `entry` id on a comment (industry `docs/contract.md:667` at rc.1), a repeat answered with the first entry, planned 2.2. |
| IND-B78 | Decided and landed: industry #1781, merged at 57de3bf2, in v2.0.0-rc.1 (the re-scope at plan 1133). The tickets and releases answers gain a top-level `left_out`, `[{issue, why}]`: a ticket whose read failed (more than five open closing pull requests, or an answer that could not be read) is listed there by number, never also as a row, with industry's words for how the read failed. The key is absent when nothing was left out; `/queue` and its `held[].unread` are as they were. `tickets.left-out.json` and `releases.left-out.json` record it. It ends the silent leaving-out (industry #1736, part one's item 6). Obeya reads it in OB-66 (item 12). |
| IND-B80 | Decided, with industry (plan 1146): when a milestones pass changes the stored view, it sends a releases-only hint, a correctness fix before industry's own beta.1. It landed: #1789 at 2fbf8d0e, in v2.0.0-rc.1 (industry `docs/contract.md:2353` at rc.1). Obeya needs no change: the real stream already sends releases with a queue change, and OB-91 makes the fixture's news do the same. |

## 11. OB-45 has landed

Additive and in: #261, merged at 7884699. `industry_version` takes an
industry `X.Y.Z-alpha.N` as well as `-beta.N` and `-rc.N`, so Obeya 1.0
runs beside industry 2.0.0-alpha.1 instead of stopping with 78.
`is_version` holds one rule for the three stage words
(`crates/obeya/src/config.rs:170-192`); the test that refused
`1.0.0-alpha.1` now takes `2.0.0-alpha.1` and checks each stage the
same way (`crates/obeya/tests/it/config.rs:152-157`). The Contract's
row records it (`docs/architecture.md:1598`).

## 12. Coming as add-only reads in beta.2

Two reads of names industry has fixed (item 10). Neither has landed,
and both are add-only: Obeya reads new optional keys and nothing that
reads today changes.

- OB-66 reads `left_out` on `/tickets` and `/releases`. The board says
  a listed ticket cannot be read, by number, with the words shown as
  the title on the number (plan 1135: `why` is plain words for a
  person; `issue` is unique and ordered; a listed ticket is never also
  a row). A malformed list makes the answer unreadable (hard rule 4).
  It is beta.2: #1781 did not arrive in beta.1's window and needs a
  FULL review, so work-6c's beta.1 condition was not met (plan 1147).
  Samples:
  `tickets.left-out.json` and `releases.left-out.json`, from tehas-5b.
  The same beta.2 pull request reads the reserved row flags of item 6
  (a row's `unread` on the three routes, and `changes_unread` on a
  `/tickets` row), tested against fixtures built from industry #1780's
  contract examples: the row with both flags, written in the shape of
  `tickets.json`, and `ticket.changes-unread.json` for the view.
- OB-80 reads the ticket view's `changes_unread`, whose sample #1780
  recorded (item 10). Today a changes read that failed shows as none
  (hard rule 4, fail open): neither name is read anywhere in
  `crates/core/src/answers.rs` at this head. It adds the existing
  unreadable wording only, with the prototype and its scenario in the
  same pull request (plan 1093). It lands before OB-66.

## 13. Part one's item 6 is closed

The point part one left open, whether a row's `pulls` can be empty with
no flag, was verified with tehas-5b (plan 1116): a row's `pulls` is
never left out, and on industry 2.0 a ticket whose closing changes did
not read whole is not listed as a row at all. So the board cannot today
tell a failed read from none, while the ticket view can, by its own
`changes_unread`. work-6c ruled this needs no departure (plan 1117):
the case is closed by industry #1781's `left_out` (item 10) plus OB-66
reading it (item 12). A row's `changes_unread` stays reserved for a
later 2.x (industry `docs/contract.md:553` at 57de3bf2); the reserved `unread` (the
same section) stays reserved too. The gap ended with #1781 (merged at
57de3bf2) and OB-66, which reads the list: the board and every list of
tickets say which tickets cannot be read, instead of leaving them out,
and 1.0 reads both reserved flags already.

---

## 14. Amendment of 2026-12-07 (the owner)

Date: 2026-12-07. The owner ruled it, the third of the standing rules
for the 2.1 line. It changes what this statement holds for 2.1.
Nothing here changes 1.0 or the releases signed above.

For 2.1, compatibility is a working upgrade path from a 2.0 host
(factory 2.0.x, industry 2.0.x, Obeya 1.x) to the trio rc set
(factory 2.1 rc, industry 2.1 rc, Obeya 2.0 rc). That upgrade path
stands in place of three rules until it is proven at the rc: the
add-only public surface rule (item 7), the rule that settings removed
in 2.0 stay ignored through 2.x, and the frozen ports (the frozen
terms, items 1 to 4 and 8). The upgrade migrates settings, data,
stores and pins to the new shapes. No legacy path is kept beside the
new shapes: the old readers, fakes and fixtures go with the code they
read. After the 2.1.0 final, add-only binds again within 2.1.x, as
item 7 says it does from beta.1.

---

Signed for Obeya 1.0, both parts: tehas-obeya-02, the Obeya v1 beta boss, 2026-11-26 (work-6c's ruling of 2026-11-25: the beta boss signs until a plugins lead is seated). Part one was reviewed and accepted by work-6c on 2026-11-25; part two is reviewed by work-6c before it lands.
