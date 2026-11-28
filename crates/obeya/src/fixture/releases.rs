use obeya_core::decide::releases::Slot;

/// The prototype's releases: current, the latest release, which takes
/// patches; next, the minor the factory works toward; and the backlog.
pub(super) const RELEASES: [(Slot, &str, &str, u64); 3] = [
    (Slot::Current, "0.8 Hiljainen Hirvi", "0.8", 4),
    (Slot::Next, "0.9 Ripeä Ilves", "0.9", 5),
    (Slot::Backlog, "0.10 Kirkas Kettu", "0.10", 7),
];

/// The patches in the current release: the prototype's `PATCHES`, a bug and
/// a chore finished since it was made, and one a person pulled in.
pub(super) const PATCHES: [u64; 3] = [406, 407, 440];

/// The release presses (D10), in industry's words (`milestones::offers`).
pub(super) const WAITS: &str = "A version bump waits to be released.";

pub(super) const OTHER_WAITS: &str = "Another version bump waits to be released.";

pub(super) const PREPARE_FIRST: &str = "Prepare the release first.";

/// The version bump a press prepares, and its preview.
pub(super) const BUMP: u64 = 480;

pub(super) const BUMP_UAT: &str = "https://uat-480.acme.tehas/";

/// What the sample's patch holds once prepared, by its tickets' kinds:
/// current's own finished bug and chore, as a patch takes no features (D8).
pub(super) const PATCH_CHANGES: [(u64, &str); 2] = [(406, "bug"), (407, "chore")];

/// The sample patch's notes. Industry's bump writes none; the fixture does,
/// so the page's Markdown for them is shown.
pub(super) const PATCH_NOTES: &str = "Fixes merged since **0.8.0**.";

/// The release roll (D13, tehas-industry#1512), in industry's words.
pub(super) const ROLL_OFF: &str = "A person prepares each release: rolling forward is off.";

pub(super) const NOTHING_CLOSED: &str = "Nothing is closed since the latest release.";

pub(super) const PATCH_FIRST: &str = "The patch release goes first.";

/// How long before the sample's reset its patch was prepared on its own.
pub(super) const ROLLED_AGO: i64 = 12 * 60_000;

/// The ticket that moved on to the next release before the patch rolled.
pub(super) const MOVED_ON: u64 = 440;

/// Industry's refusal of an automatic bump whose release gained `n` tickets
/// since it was prepared: the bump is closed.
pub(super) fn gained_said(release: &str, n: usize) -> String {
    let what = if n == 1 {
        "a ticket".to_owned()
    } else {
        format!("{n} tickets")
    };
    format!("{release} gained {what} since the bump was prepared. The bump is closed.")
}

/// Industry's sentence for a minor while next has open tickets.
pub(super) fn open_said(n: usize, release: &str) -> String {
    if n == 1 {
        format!("1 ticket in {release} is still open.")
    } else {
        format!("{n} tickets in {release} are still open.")
    }
}
