//! A draft filed as tickets, a chat marked read, and a file's upload with
//! its kind.

use std::sync::Arc;

use hyper::StatusCode;
use serde::Deserialize;
use serde_json::json;

use super::super::chat;
use super::super::requests::{Body, Sent};
use super::super::{App, Who, error, json_reply, ok, store_failed};
use super::{NOT_READ, R, asked, bad, draft_line, own, stale, version_of};
use obeya_core::answers::SlotWord;
use obeya_core::asks::{FileAsk, SubAsk};
use obeya_core::decide;
use obeya_core::outcomes::{Fail, Why};
use obeya_port::industry::On;
use obeya_port::store::{Draft, File, Filed, Holding, LineData, Speaker};

/// What the file routes say about a name that is not plain.
const FILE_PLAIN: &str = "A file needs a plain name.";

/// What is asked of industry to file draft `d`: the sub-tickets left on,
/// when it is split, and none otherwise. `draft` is its id at industry.
fn file_ask(d: &Draft, draft: String) -> FileAsk {
    let subs = if d.split {
        d.subs
            .iter()
            .filter(|s| s.on)
            .map(|s| SubAsk {
                title: s.title.clone(),
                body: s.body.clone(),
            })
            .collect()
    } else {
        Vec::new()
    };
    FileAsk {
        draft,
        kind: d.kind.word().to_owned(),
        title: d.title.clone(),
        body: d.body.clone(),
        epic: d.epic,
        subs,
    }
}

pub(super) async fn file(
    app: &Arc<App>,
    who: &Who,
    f: &str,
    cid: &str,
    body: &Body,
    st: &crate::session::Standing,
) -> R {
    let c = match own(app, who, f, cid) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    if !st.can_file {
        return error(
            StatusCode::FORBIDDEN,
            "You cannot file tickets for this factory.",
        );
    }
    let Some(d) = c.draft().cloned().filter(|d| d.filed.is_none()) else {
        return error(
            StatusCode::CONFLICT,
            "There is nothing to file in this chat.",
        );
    };
    if c.version != version {
        return stale(c.version);
    }
    let Some(key) = app.filing_take(App::key(&who.owner, cid)) else {
        return error(StatusCode::CONFLICT, "This draft is being filed.");
    };
    // The whole filing is one detached task: a caller that goes away
    // mid-call must not leave the draft half-filed or the key held. The
    // task owns the filing and its key, and the person is answered as
    // soon as the task answers.
    let who = who.clone();
    let f = f.to_owned();
    let cid = cid.to_owned();
    let here = app.at_work.enter(&who.owner);
    let answer = app
        .filing_task(key, move |app| async move {
            // It is let end, as it is not known halfway what industry filed.
            let _here = here;
            let ask = file_ask(
                &d,
                format!("o{}{}", &who.owner.key()[..8], cid),
            );
            let on = On {
                session: &who.industry,
                factory: &f,
            };
            let filed = match app.industry.file(on, &ask).await {
                Ok(filed) => filed,
                Err(Fail::Refused(r)) => {
                    let status = match r.why {
                        Why::Conflict | Why::Invalid | Why::Forbidden => StatusCode::CONFLICT,
                        _ => StatusCode::BAD_GATEWAY,
                    };
                    let mut said = super::super::Said::why(r.sentence_or(super::super::DOWN));
                    said.version = Some(version);
                    return json_reply(status, &said);
                }
                Err(Fail::Unreadable) => return error(StatusCode::BAD_GATEWAY, super::super::DOWN),
                Err(Fail::Down(down)) => return app.down(&who, down),
            };
            let n = filed.number;
            let sub_ns: Vec<u64> = filed.subs.iter().map(|s| s.number).collect();
            let slot = filed.release.slot.as_ref().and_then(SlotWord::plan);
            let release = filed.release.title.clone();
            let filing = decide::filing::Filing {
                number: n,
                subs: &sub_ns,
                epic: filed.epic,
            };
            let mut d = d;
            d.filed = Some(Filed {
                number: n,
                subs: sub_ns.clone(),
            });
            // Industry filed it, so the person is answered as filed whatever these
            // writes do. Each one that fails is said, and none is sent again: a
            // second press files nothing twice (the draft id above).
            app.unkept(
                &cid,
                "filed, but the filed mark",
                app.stores.set_draft(&who.owner, &cid, Some(&d)),
            );
            app.unkept(
                &cid,
                "filed, but the ticket's number",
                app.stores.set_filed(&who.owner, &cid, n),
            );
            for t in std::iter::once(n).chain(sub_ns.iter().copied()) {
                app.unkept(
                    &cid,
                    &format!("filed, but the watch on #{t}"),
                    app.stores.watch(&who.owner, &f, t, &cid),
                );
            }
            if let Some(mut l) = draft_line(&app, &who.owner, &cid) {
                l.data.draft = Some(d);
                app.update_line(&who.owner, &f, &cid, &l);
            }
            let said = app.append(
                &who.owner,
                &f,
                &cid,
                Speaker::Note,
                &filing.note(who.owner.login()),
                LineData::default(),
            );
            app.unkept(&cid, "filed, but the note that says so", said);
            let refresh = {
                let app2 = Arc::clone(&app);
                let (session, f2) = (who.industry.clone(), f.clone());
                async move {
                    let _ = app2.refresh(&f2, &session).await;
                }
            };
            app.spawn(refresh);
            chat::filed(&app, &who.owner, &f, &cid, filing, slot, &release);
            let version = app
                .stores
                .chat(&who.owner, &f, &cid)
                .ok()
                .flatten()
                .map_or(version, |c| c.version);
            ok(
                &json!({"number": n, "url": filed.url, "subs": sub_ns, "epic": filed.epic, "release": release, "version": version}),
            )
        })
        .await;
    match answer {
        Some(r) => r,
        None => error(StatusCode::BAD_GATEWAY, super::super::DOWN),
    }
}

pub(super) async fn read(app: &Arc<App>, who: &Who, f: &str, cid: &str) -> R {
    let c = match own(app, who, f, cid) {
        Ok(c) => c,
        Err(r) => return r,
    };
    if c.unread.is_some() {
        app.unkept(
            cid,
            "its read mark",
            app.stores.set_unread(&who.owner, cid, None),
        );
        app.send_chat(&who.owner, f, cid);
    }
    app.send_needs(&who.owner, f);
    chat::opened(app, who, f, &c).await;
    ok(&json!({"ok": true}))
}

fn kind_of(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    crate::kinds::upload_kind(&ext).unwrap_or("application/octet-stream")
}

/// A file sent to a chat: its name and its bytes in base64, each read as
/// sent, so the route says which of the two does not hold.
#[derive(Deserialize)]
struct UploadBody {
    #[serde(default)]
    name: Sent<String>,
    #[serde(default)]
    data: Sent<String>,
}

pub(super) async fn upload(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
    if !app.config.obeya.attachments {
        return error(StatusCode::NOT_FOUND, "Attachments are off here.");
    }
    if let Err(r) = own(app, who, f, cid) {
        return r;
    }
    let UploadBody { name, data } = match asked(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let Some(name) = name.given() else {
        return bad(FILE_PLAIN);
    };
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > decide::limits::FILE_NAME_CHARS
        || name.contains(['/', '\\', '\n'])
    {
        return bad(FILE_PLAIN);
    }
    use base64::Engine as _;
    let Some(Ok(bytes)) = data
        .given()
        .map(|d| base64::engine::general_purpose::STANDARD.decode(d))
    else {
        return bad("The file did not arrive whole.");
    };
    if bytes.len() > decide::limits::FILE_BYTES {
        let why = format!(
            "A file may be at most {} MB.",
            decide::limits::FILE_BYTES >> 20
        );
        return error(StatusCode::PAYLOAD_TOO_LARGE, &why);
    }
    // A total that cannot be read is more than any cap, as the message
    // rate's is in say: the cap fails closed.
    let held = app.stores.holding(&who.owner).unwrap_or(Holding {
        files: u64::MAX,
        bytes: u64::MAX,
    });
    if let Err(r) = decide::limits::may_keep(
        held.files,
        held.bytes,
        u64::try_from(bytes.len()).unwrap_or(u64::MAX),
    ) {
        return error(StatusCode::PAYLOAD_TOO_LARGE, &r.text());
    }
    let Ok(id) = crate::random::bytes::<12>(app.random()).map(|b| obeya_core::digest::hex(&b))
    else {
        return store_failed();
    };
    let file = File {
        id,
        name: name.to_owned(),
        kind: kind_of(name).to_owned(),
        size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
    };
    let Some(place) = app.file_place().await else {
        return store_failed();
    };
    let (stores, owner, cid) = (Arc::clone(&app.stores), who.owner.clone(), cid.to_owned());
    let (row, now) = (file.clone(), app.now());
    let here = app.at_work.enter(&who.owner);
    let kept = super::super::file_calls::blocking(place, move || {
        let _here = here;
        stores.add_file(&owner, &cid, &row.id, &row.name, &row.kind, &bytes, now)
    });
    match kept.await {
        Some(Ok(())) => json_reply(StatusCode::CREATED, &json!({"file": file})),
        _ => store_failed(),
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use serde::de::DeserializeOwned;

    use super::*;

    /// `raw` read as its route reads it: a body, then the route's type.
    fn read<T: DeserializeOwned>(raw: &str) -> Option<T> {
        Body::of(&Bytes::copy_from_slice(raw.as_bytes())).and_then(|b| b.read())
    }

    #[test]
    fn an_upload_keeps_each_field_as_sent_for_the_route() {
        let UploadBody { name, data } =
            read(r#"{"name":"a.txt","data":"aGk="}"#).expect("an upload");
        assert_eq!(
            (name.given().as_deref(), data.given().as_deref()),
            (Some("a.txt"), Some("aGk="))
        );
        // A field left out, null or of another type still reads, and the
        // route says which one does not hold.
        for raw in [
            r#"{}"#,
            r#"{"name":null,"data":null}"#,
            r#"{"name":5,"data":["x"]}"#,
        ] {
            let UploadBody { name, data } = read(raw).expect("an upload");
            assert_eq!((name.given(), data.given()), (None, None), "{raw}");
        }
        let Some(UploadBody { name, .. }) = read(r#"{"name":5}"#) else {
            panic!("an upload");
        };
        assert!(matches!(name, Sent::Other));
        assert!(read::<UploadBody>(r#"[]"#).is_none());
    }
}
