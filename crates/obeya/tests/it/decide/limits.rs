//! The tests of decide's limits: what a person may send and keep, and
//! how long an upload may take (design F3).

use obeya_core::decide::limits::{
    self, BODY_MS, BYTES_KEPT, FILES_KEPT, PINS_MAX, Refusal, TICKETS_FRESH_FOR_STATE_MS,
    TICKETS_FRESH_MS, UPLOAD_RATE, UploadCut, pins_full, upload_end,
};

/// A page may read the pin refusal, so its words are pinned byte for byte.
#[test]
fn the_pin_refusal_names_the_cap() {
    assert_eq!(pins_full(), "Five chats are pinned. Unpin one first.");
    assert_eq!(PINS_MAX, 5);
}

/// The ticket list's two freshness ages, as the shell's calls ask them.
#[test]
fn the_freshness_ages_are_the_ones_the_shell_asks() {
    assert_eq!(TICKETS_FRESH_MS, 30_000);
    assert_eq!(TICKETS_FRESH_FOR_STATE_MS, 15_000);
}

#[test]
fn limits() {
    assert_eq!(limits::may_send(30, 0, 0, 0), Err(Refusal::Empty));
    assert_eq!(limits::may_send(30, 0, 4001, 0), Err(Refusal::TooLong));
    assert_eq!(limits::may_send(30, 30, 10, 0), Err(Refusal::Rate));
    assert_eq!(limits::may_send(30, 0, 0, 6), Err(Refusal::Files));
    assert_eq!(limits::may_send(30, 29, 10, 1), Ok(()));
    assert_eq!(limits::may_call(100, 100), Err(Refusal::Tokens));
    assert_eq!(limits::may_call(100, 99), Ok(()));
    assert_eq!(limits::may_keep(199, 0, 1), Ok(()));
    assert_eq!(limits::may_keep(200, 0, 1), Err(Refusal::FilesKept));
    // The bytes cap lets a file land on it and refuses any over-run.
    assert_eq!(limits::may_keep(0, BYTES_KEPT - 1, 1), Ok(()));
    assert_eq!(limits::may_keep(0, BYTES_KEPT, 0), Ok(()));
    assert_eq!(limits::may_keep(0, BYTES_KEPT, 1), Err(Refusal::BytesKept));
    // A total that cannot be read is more than any cap: both fields
    // saturate, and the files cap answers first.
    assert_eq!(limits::may_keep(u64::MAX, 0, 1), Err(Refusal::FilesKept));
    assert_eq!(limits::may_keep(0, u64::MAX, 10), Err(Refusal::BytesKept));
}

#[test]
fn a_limit_says_which_and_names_no_timing() {
    for r in [
        Refusal::Empty,
        Refusal::TooLong,
        Refusal::Rate,
        Refusal::Tokens,
        Refusal::Files,
        Refusal::FilesKept,
        Refusal::BytesKept,
    ] {
        let t = r.text();
        assert!(!t.contains('!'), "{t}");
        for unit in ["second", "minute", "hour"] {
            assert!(!t.contains(unit), "{t}");
        }
    }
}

/// The kept caps' sentences are built from their constants (OB-85, R1):
/// a raised constant moves the sentence with it.
#[test]
fn a_kept_limit_names_its_constant() {
    assert_eq!(
        Refusal::FilesKept.text(),
        format!(
            "You keep {} files already. Delete a chat to free room.",
            FILES_KEPT
        )
    );
    assert_eq!(
        Refusal::BytesKept.text(),
        format!(
            "You keep {} MB of files already. Delete a chat to free room.",
            BYTES_KEPT >> 20
        )
    );
}

/// The size limit of an upload's body, web/api.rs `UPLOAD_MAX` (14 MiB),
/// written here as the number these count from.
const UPLOAD_MAX: u64 = 14 << 20;

/// The cap that follows from it: 30 s and 14 MiB at 512 kbit/s.
const CAP: u64 = 254_000;

#[test]
fn the_rate_is_512_kbit_s_and_the_cap_follows_from_the_size_limit() {
    assert_eq!(BODY_MS, 30_000);
    assert_eq!(UPLOAD_RATE * 8, 512 * 1024);
    // Nothing sent for ever, and every byte the limit allows: the cap.
    assert_eq!(
        upload_end(u64::MAX, u64::MAX, UPLOAD_MAX),
        (CAP, UploadCut::Cap)
    );
}

/// No data: 30 s from the start, then 30 s from the last data, to the ms.
#[test]
fn with_no_data_a_read_ends_30_s_after_the_last() {
    assert_eq!(upload_end(0, 0, UPLOAD_MAX), (30_000, UploadCut::Quiet));
    // Fast enough that the rate is far off: only the quiet ends it.
    let fast = 10_000_000;
    assert_eq!(
        upload_end(39_900, fast, UPLOAD_MAX),
        (69_900, UploadCut::Quiet)
    );
    assert_eq!(
        upload_end(39_901, fast, UPLOAD_MAX),
        (69_901, UploadCut::Quiet)
    );
    assert_eq!(
        upload_end(39_899, fast, UPLOAD_MAX),
        (69_899, UploadCut::Quiet)
    );
}

/// Too slow overall: each byte adds its own time at 512 kbit/s, rounded
/// down, on either side of each whole millisecond.
#[test]
fn a_slow_read_ends_when_its_bytes_have_used_their_time() {
    let late = 1_000_000;
    let slow = |bytes| upload_end(late, bytes, UPLOAD_MAX);
    assert_eq!(slow(0), (30_000, UploadCut::Slow));
    // 64 bytes are 0.98 ms, 65 are 0.99 ms, 66 are 1.01 ms.
    assert_eq!(slow(64), (30_000, UploadCut::Slow));
    assert_eq!(slow(65), (30_000, UploadCut::Slow));
    assert_eq!(slow(66), (30_001, UploadCut::Slow));
    // A second's worth is exactly 1000 ms.
    assert_eq!(slow(65_535), (30_999, UploadCut::Slow));
    assert_eq!(slow(65_536), (31_000, UploadCut::Slow));
    assert_eq!(slow(65_537), (31_000, UploadCut::Slow));
    // A trickle of a few bytes is let go just after 30 s, not at the cap.
    assert_eq!(slow(7), (30_000, UploadCut::Slow));
}

/// The cap, on either side of the size limit: no number of bytes, and no
/// time of the last data, gives a later end.
#[test]
fn no_upload_ends_later_than_the_cap() {
    assert_eq!(
        upload_end(u64::MAX, u64::MAX, UPLOAD_MAX - 1),
        (CAP - 1, UploadCut::Cap)
    );
    assert_eq!(
        upload_end(u64::MAX, u64::MAX, UPLOAD_MAX),
        (CAP, UploadCut::Cap)
    );
    assert_eq!(
        upload_end(u64::MAX, u64::MAX, UPLOAD_MAX + 1),
        (CAP, UploadCut::Cap)
    );
    let many = [
        0,
        1,
        65_536,
        UPLOAD_MAX - 1,
        UPLOAD_MAX,
        UPLOAD_MAX + 1,
        u64::MAX / 1000,
        u64::MAX,
    ];
    let times = [0, 1, 29_999, 30_000, CAP - 1, CAP, CAP + 1, u64::MAX];
    for bytes in many {
        for at in times {
            let (end, _) = upload_end(at, bytes, UPLOAD_MAX);
            assert!(end <= CAP, "{bytes} bytes, data at {at}: ends at {end}");
        }
    }
    // A body of the size limit sent at the rate: the rate and the cap end
    // it at once, and the rate is named.
    assert_eq!(
        upload_end(u64::MAX, UPLOAD_MAX, UPLOAD_MAX),
        (CAP, UploadCut::Slow)
    );
}

/// None of the rules ends a read before 30 s, whatever it is given, and
/// nothing wraps at the edges of the numbers.
#[test]
fn no_upload_ends_before_30_s_and_nothing_wraps() {
    let all = [
        0,
        1,
        64,
        65_536,
        29_999,
        30_000,
        UPLOAD_MAX,
        u64::MAX / 1000,
        u64::MAX - 1,
        u64::MAX,
    ];
    for at in all {
        for bytes in all {
            for max in all {
                let (end, _) = upload_end(at, bytes, max);
                assert!(
                    end >= BODY_MS,
                    "data at {at}, {bytes} bytes, max {max}: {end}"
                );
            }
        }
    }
    let most = BODY_MS + u64::MAX / UPLOAD_RATE;
    assert_eq!(
        upload_end(u64::MAX, u64::MAX, u64::MAX),
        (most, UploadCut::Slow)
    );
    assert_eq!(
        upload_end(u64::MAX, 0, u64::MAX),
        (BODY_MS, UploadCut::Slow)
    );
    assert_eq!(
        upload_end(u64::MAX - 1, u64::MAX, u64::MAX),
        (most, UploadCut::Slow)
    );
}

/// The design's table: a steady upload at 512 kbit/s or more is never
/// ended before its last byte, and at 256 kbit/s one ends at about 60 s.
#[test]
fn steady_uploads_end_as_the_design_says() {
    // A 10 MiB file as base64, sent at 512 kbit/s: 213.3 s, and each
    // second's bytes give it a second more.
    let body = 13_981_016;
    for t in (0..=213).map(|s| s * 1000) {
        let bytes = (UPLOAD_RATE * t / 1000).min(body);
        let (end, _) = upload_end(t, bytes, UPLOAD_MAX);
        assert!(end >= t + BODY_MS, "at {t} ms, it ends at {end}");
    }
    // At 256 kbit/s, data each second: ended before the data at 60 s.
    let half = UPLOAD_RATE / 2;
    assert_eq!(
        upload_end(59_000, half * 59, UPLOAD_MAX),
        (59_500, UploadCut::Slow)
    );
    assert_eq!(
        upload_end(58_000, half * 58, UPLOAD_MAX),
        (59_000, UploadCut::Slow)
    );
}
