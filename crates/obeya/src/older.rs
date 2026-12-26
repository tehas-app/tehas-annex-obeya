//! `tehas-obeya older`: whoever runs Obeya sees the older chats that no
//! sign-in opened, and opens somebody's for their account. The store decides
//! and does it; here are the arguments and the words.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::Path;

use obeya_core::bridge::{ms_of, rfc3339};
use obeya_port::store::Account;
use obeya_store::{No, Older, Stopped};

const USAGE: &str = "usage: tehas-obeya older show [LOGIN] --state DIR
       tehas-obeya older open LOGIN --host HOST --account NUMBER --made WHEN
                              --state DIR [--yes]
  show    the older chats that no sign-in has opened, by the login they go by:
          how many, from when to when, and why they are shut. It shows no title
          and no text, and changes nothing. With LOGIN, those of that login
  open    gives the chats of LOGIN to one account. Without --yes it says what it
          would do and changes nothing
          --host     the code host of the account, as github.com
          --account  its number there, not its login
          --made     when the account was made, as the code host says it:
                     2019-04-02T10:11:12Z
  Obeya must be stopped, and this must run as the user that owns DIR.
exit: 0 done, 1 refused or failed, 64 bad argument";

struct Ask<'a> {
    login: Option<&'a str>,
    state: &'a Path,
    /// What `open` asks for: the account, when it was made, and the yes.
    open: Option<(Account, i64, bool)>,
}

fn parse(args: &[String]) -> Result<Ask<'_>, String> {
    let (verb, mut rest) = args.split_first().ok_or(USAGE)?;
    let mut login = None;
    if let Some((first, after)) = rest.split_first().filter(|(f, _)| !f.starts_with('-')) {
        (login, rest) = (Some(first.as_str()).filter(|l| !l.is_empty()), after);
    }
    let names = [crate::STATE, "--host", "--account", "--made"];
    let (mut given, mut yes) = ([None; 4], false);
    let mut it = rest.iter();
    while let Some(flag) = it.next() {
        if flag == "--yes" && !yes {
            yes = true;
            continue;
        }
        let at = names.iter().position(|n| n == flag).ok_or(USAGE)?;
        let value = it.next().filter(|v| !v.is_empty() && !v.starts_with("--"));
        let value = value.ok_or_else(|| format!("{flag} needs a value"))?;
        if given[at].replace(value.as_str()).is_some() {
            return Err(format!("{flag} is given twice"));
        }
    }
    let [state, host, id, made] = given;
    let state = Path::new(state.ok_or("older needs --state")?);
    let open = match (verb.as_str(), login, host, id, made) {
        ("show", _, None, None, None) if !yes => None,
        ("open", Some(_), Some(host), Some(id), Some(made)) => {
            let is_number = !id.starts_with('0') && id.bytes().all(|b| b.is_ascii_digit());
            if !is_number || id.len() > 64 {
                return Err(
                    "--account is the number of the account there: digits alone, and no \
                            zero first"
                        .to_owned(),
                );
            }
            let account = Account::read(host, id)
                .ok_or("--host is a name as github.com, in small letters")?;
            let made = ms_of(made)
                .ok_or("--made is a time as the code host says it: 2019-04-02T10:11:12Z")?;
            Some((account, made, yes))
        }
        _ => return Err(USAGE.to_owned()),
    };
    Ok(Ask { login, state, open })
}

/// How it ended when it did not do what was asked: it has said why.
pub enum Ended {
    /// The arguments are none that it takes.
    Asked,
    Refused,
}

/// Runs `older` with what comes after it. Its answers name people, and go to
/// standard output, to whoever typed it. `serve` reaches nothing of this.
pub fn run(args: &[String]) -> Result<(), Ended> {
    let ask = parse(args).map_err(|why| {
        warn(&why);
        Ended::Asked
    })?;
    let done = Stopped::look(ask.state)
        .map_err(why_not)
        .and_then(|stopped| {
            let what = match (ask.login, ask.open) {
                (Some(login), Some((account, made, yes))) => {
                    return open(stopped, login, &account, made, yes);
                }
                (Some(login), None) => said(&stopped, stopped.of(login).map_err(why_not)?),
                (None, _) => all(&stopped),
            };
            // All is read. A list left open in a pager keeps no Obeya from
            // starting.
            drop(stopped);
            answer(&what)
        });
    done.map_err(|why| {
        warn(&format!("tehas-obeya: {why}"));
        Ended::Refused
    })
}

/// Answers whoever typed the command.
fn answer(what: &str) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    let done = writeln!(out, "{what}").and_then(|()| out.flush());
    done.map_err(|e| format!("the answer could not be written: {e}. Nothing was changed."))
}

/// Says to standard error what went wrong, and no login. One that is closed
/// ends nothing.
fn warn(what: &str) {
    let _ = writeln!(std::io::stderr(), "{what}");
}

/// `word` as it is printed: whatever comes out of the store, a file's name or
/// the arguments goes through here. What could move a terminal's cursor,
/// colour, hide or break a line, or not be seen at all, is written out as
/// `\u{1b}`, and a backslash as two, so no two words look the same by it.
fn shown(word: &str) -> String {
    let mut out = String::new();
    for c in word.chars() {
        match c {
            '\'' | '"' => out.push(c),
            // Letters and a sign by their kind, and blank all the same.
            '\u{115f}' | '\u{1160}' | '\u{2800}' | '\u{3164}' | '\u{ffa0}' => {
                out.extend(c.escape_unicode());
            }
            _ => out.extend(c.escape_debug()),
        }
    }
    out
}

fn of(account: &Account) -> String {
    let (id, host) = (shown(account.id()), shown(account.host()));
    format!("the account {id} at {host}")
}

/// Every file that is shut, the accounts, and what was opened by hand.
fn all(stopped: &Stopped) -> String {
    let is_shut = |f: &&Older| f.owner.is_none() && !f.is_given_up && !f.is_empty;
    let shut: Vec<&Older> = stopped.files.iter().filter(is_shut).collect();
    let mut out = format!("Older chats that no sign-in has opened: {}\n", shut.len());
    for file in shut {
        out += &format!("\n{}\n", said(stopped, file));
    }
    out += &format!("\nAccounts that Obeya knows: {}", stopped.accounts.len());
    for here in &stopped.accounts {
        let (of, login) = (of(&here.account), shown(&here.login));
        out += &format!("\n  {of}, here by the login {login}");
    }
    out += &format!("\n\nOpened by hand: {}", stopped.opened.len());
    for (login, account, at) in &stopped.opened {
        let (at, login, of) = (rfc3339(*at), shown(login), of(account));
        out += &format!("\n  {at}: the chats of the login {login}, for {of}");
    }
    out
}

/// What there is to say of `file`, and nothing of what is in it.
fn said(stopped: &Stopped, file: &Older) -> String {
    let time = |at: Option<i64>| at.map_or("none".to_owned(), rfc3339);
    let mut out = match &file.login {
        Some(login) => format!("login {}", shown(login)),
        None => format!(
            "a login that Obeya does not know, file {}.db",
            shown(&file.key)
        ),
    };
    let mut line = |name: &str, what: &str| out += &format!("\n  {name}: {what}");
    line("chats", &file.chats.to_string());
    line("commands of their own", &file.commands.to_string());
    line("first line", &time(file.lines.map(|l| l.0)));
    line("last line", &time(file.lines.map(|l| l.1)));
    line("oldest thing in it", &time(file.oldest));
    line(
        "names",
        &file.names.as_ref().map_or("no account".to_owned(), of),
    );
    if file.waits {
        let since = stopped.waits_since.map(rfc3339);
        line(
            "waits since",
            since
                .as_deref()
                .unwrap_or("a time that is not kept any more"),
        );
    }
    line("why", &why(file));
    out
}

/// Why the file is shut, or that it is not.
fn why(file: &Older) -> String {
    if let Some(owner) = &file.owner {
        return format!("it is not shut: it belongs to {}", of(owner));
    }
    let why = if file.is_given_up {
        "its person has another file, and this one was given up for it"
    } else if file.is_empty {
        "there is nothing in it"
    } else if file.is_unclear {
        "what it says of whose it is does not read"
    } else if file.waits {
        "an earlier Obeya ran since it was opened for its account, so somebody else may have \
         written in it"
    } else if file.names.is_some() {
        "it opens for the account that it names alone, and not by itself where that account has \
         another file"
    } else {
        "it names no account, and no sign-in has shown whose it is"
    };
    why.to_owned()
}

fn open(
    stopped: Stopped,
    login: &str,
    account: &Account,
    made: i64,
    yes: bool,
) -> Result<(), String> {
    let file = match stopped.may(login, account, made) {
        Err(No::Already) => {
            if !yes {
                drop(stopped);
            }
            return answer("These chats belong to this account already. Nothing is left to do.");
        }
        may => may.map_err(why_not)?,
    };
    let to = of(account);
    let (typed, host) = (shown(login), shown(account.host()));
    let mut out = format!(
        "The chats of the login {typed} are to be opened for {to}.\n\n{}\n\n",
        said(&stopped, file)
    );
    out += &match stopped.accounts.iter().find(|h| h.account == *account) {
        Some(here) => format!(
            "Obeya knows {to}, last here under the login {}.\n",
            shown(&here.login)
        ),
        None => format!(
            "Obeya has never met {to}. Compare once more: the login {typed}, the host {host}, the \
             number {}. With a wrong number somebody else gets the chats, with a wrong host nobody \
             does.\n",
            shown(account.id())
        ),
    };
    let (met, others) = stopped.first_met(file, account);
    if let Some(met) = met {
        let met = shown(met);
        out += &format!("Obeya first met {to} under another login: {met}.\n");
    }
    let named: Vec<String> = others.into_iter().map(of).collect();
    out += &match named.as_slice() {
        [] => String::new(),
        [one] => format!(
            "Another account was first met under the login {typed}: {one}. These may be its \
             chats.\n"
        ),
        all => format!(
            "Other accounts were first met under the login {typed}: {}. These may be the chats of \
             one of them.\n",
            all.join(", ")
        ),
    };
    let known: BTreeSet<&str> = stopped.accounts.iter().map(|h| h.account.host()).collect();
    if !known.is_empty() && !known.contains(account.host()) {
        let known: Vec<String> = known.into_iter().map(shown).collect();
        out += &format!(
            "Obeya knows no account at {host}, only at {}.\n",
            known.join(", ")
        );
    }
    let day = |at: i64| rfc3339(at)[..10].to_owned();
    if file.oldest.map(day) == Some(day(made)) {
        out += &format!(
            "The account was made on {}, the same day as the oldest thing in the file. Make sure \
             that it was made before it.\n",
            day(made)
        );
    }
    if file.waits {
        out += "This file waited while an earlier Obeya ran. Somebody else may have written in it \
                since, and the person will read that too.\n";
    }
    out += "A login is no proof of who somebody is: it may have changed hands. Ask the person \
            whether the chats are theirs, by a way that does not go through that login: in the \
            room, by phone, or in a chat where you know them already.\n\
            This cannot be taken back, other than with a copy of everything from before it. This \
            command makes no copy: make one first, with the commands of the page on opening older \
            chats.\n";
    if !yes {
        // As `show` does: who only reads keeps no Obeya from starting.
        drop(stopped);
        return answer(&format!(
            "{out}\nNothing was changed. To open them, run the same again with --yes."
        ));
    }
    // Not to be heard is to be stopped before anything changes.
    answer(&out)?;
    let (notes, _alone) = stopped
        .open(login, account, made, obeya::clock::now_ms)
        .map_err(why_not)?;
    for note in notes {
        warn(&format!("tehas-obeya: {}", shown(&note)));
    }
    let done = answer(&format!(
        "Opened. The chats belong to {to} now, and its person meets them at their next sign-in, \
         whatever their login is by then. Start Obeya, and ask them to look."
    ));
    if done.is_err() {
        warn("tehas-obeya: the chats were opened, and only that answer could not be written");
    }
    Ok(())
}

/// The sentence for each refusal: what is so, and what to do.
fn why_not(no: No) -> String {
    let what = match no {
        No::NoFolder(why) => format!(
            "the state folder cannot be looked at: {}. Check --state.",
            shown(&why)
        ),
        No::NotTheOwner => "this runs as another user than the one that owns the state folder, \
             and would leave files that Obeya cannot open. Run it as that user."
            .into(),
        No::Runs => "Obeya runs. Stop it first, and start it again afterwards.".into(),
        No::NotYet => "the store is not at the version of this Obeya yet. Start this Obeya once, \
             stop it, and run this again."
            .into(),
        No::Newer => "the store was written by a newer Obeya. Run this with that one.".into(),
        No::Unreadable(why) if why.ends_with("database is locked") => {
            "an Obeya seems to run. Stop it first, and start it again afterwards.".into()
        }
        No::Unreadable(why) => {
            let why = shown(&why);
            format!("the store does not read: {why}. Start Obeya once and see what its log says.")
        }
        No::NoFile => "there are no chats under this login. Run older show without a login to see \
             which there are."
            .into(),
        No::Empty => "there is no chat and no command under this login, so there is nothing to \
             open. Run older show without a login to see which there are."
            .into(),
        No::GivenUp => "this file was given up for another one of the same person's, and is not \
             opened again. Leave it where it is and write to us."
            .into(),
        No::Unclear => {
            "what this file or obeya.db says of whose it is does not read, so it is opened for \
             nobody. Leave it where it is and write to us."
                .into()
        }
        No::OtherUnclear(key) => format!(
            "what the file people/{}.db or obeya.db says of whose that is does not \
             read, and it may be this account's. Leave it where it is and write to us.",
            shown(&key)
        ),
        No::Anothers(whose) => format!(
            "these chats belong to {}, and open for no other. Check the login, the host and the \
             number.",
            of(&whose)
        ),
        No::Already => "these chats belong to this account already.".into(),
        No::Two => "another file says that it belongs to this account, and an account has one \
             alone. Leave both where they are and write to us."
            .into(),
        No::HasOwn => "this account has chats, commands or tickets that it follows of its own \
             already, and this version cannot join the two. Nothing is lost: leave both where \
             they are and write to us."
            .into(),
        No::MadeLater(first) => format!(
            "the account was made after {first}, the day of the oldest thing in this file, so its \
             person did not write it. Look again whose chats these are."
        ),
        No::Failed(why) => {
            return format!(
                "the opening did not come to its end: {}. Nothing is lost. Run the same again \
                 before you start Obeya.",
                shown(&why)
            );
        }
    };
    format!("{what} Nothing was changed.")
}

#[cfg(test)]
mod tests {
    use super::shown;

    /// An ordinary login stays as it is, letter for letter. No sign that a
    /// terminal acts on or that nobody sees is left, and none is lost.
    #[test]
    fn a_word_is_shown_without_a_sign_that_moves_or_hides() {
        let graphic = (' '..='~').filter(|c| *c != '\\').collect::<String>();
        for word in [&graphic, "robin-7", "Zo\u{eb}", "\u{4e2d}\u{6587}"] {
            assert_eq!(shown(word), *word);
        }
        assert_eq!(shown(r"a\u{1b}"), r"a\\u{1b}");
        assert_eq!(shown("a\u{1b}[2K\nb"), r"a\u{1b}[2K\nb");
        let hidden = [
            0..=0x1f,
            0x7f..=0x9f,
            0xad..=0xad,
            0x34f..=0x34f,
            0x61c..=0x61c,
            0x115f..=0x1160,
            0x17b4..=0x17b5,
            0x180b..=0x180f,
            0x200b..=0x200f,
            0x2028..=0x202e,
            0x2060..=0x206f,
            0x2800..=0x2800,
            0x3164..=0x3164,
            0xfe00..=0xfe0f,
            0xfeff..=0xfeff,
            0xffa0..=0xffa0,
            0xfff0..=0xfffb,
            0xe0000..=0xe0fff,
        ];
        for c in hidden.into_iter().flatten().filter_map(char::from_u32) {
            let (shown, code) = (shown(&c.to_string()), c as u32);
            assert!(shown.starts_with('\\') && shown.is_ascii(), "{code:x}");
        }
    }
}
