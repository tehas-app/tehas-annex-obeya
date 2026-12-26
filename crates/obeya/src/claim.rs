//! Which file a person who signs in meets, decided from what industry names
//! them by, what the store holds for them and what the factories proved. The
//! rule alone: whoever signs somebody in asks and does the rest.

use obeya_core::answers::{Access, AccountSaid};
use obeya_core::decide::standing::{Heard, Shut, heard};
use obeya_core::outcomes::Fail;
use obeya_port::store::{Account, Against, Known, Owner};

/// How a file that goes by a login and belongs to no account comes to an
/// account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Only once a private factory that the file is about has let the
    /// account read it.
    Strict,
    /// By the first account that signs in with the login.
    Soft,
}

/// The rule Obeya goes by.
pub const RULE: Rule = Rule::Strict;

/// What industry says of whose session it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Named {
    /// No account, as an industry before `obeya` 2.2 answers.
    Nobody,
    Account(Account),
    /// Half an account, or one that does not read. It is no older industry,
    /// and nobody is taken for somebody by it.
    Unclear,
}

impl Named {
    /// What industry's answer says. A half, and one that is no account, are
    /// as unclear as each other.
    pub fn of(said: &AccountSaid) -> Named {
        match (&said.code_host, &said.account) {
            (None, None) => Named::Nobody,
            (Some(host), Some(id)) => {
                Account::read(host, id).map_or(Named::Unclear, Named::Account)
            }
            _ => Named::Unclear,
        }
    }

    pub fn account(&self) -> Option<&Account> {
        match self {
            Named::Account(a) => Some(a),
            Named::Nobody | Named::Unclear => None,
        }
    }
}

/// What a later answer of industry's means for a session that was started
/// for `account`, or for nobody's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Still {
    /// It goes on. One with an account does so too when industry names none.
    Same,
    /// It is another person's by now, or has an account that it was not
    /// started for: they sign in again.
    Another,
    /// Whose it is cannot be told now.
    Unclear,
}

impl Still {
    pub fn of(account: Option<&Account>, named: &Named) -> Still {
        match named {
            Named::Unclear => Still::Unclear,
            Named::Account(now) if account != Some(now) => Still::Another,
            Named::Account(_) | Named::Nobody => Still::Same,
        }
    }
}

/// How industry names a repository that not everybody may read. Any other
/// word proves nothing.
const PRIVATE: &str = "private";

/// Whether an earlier file is the account's, as the factories say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
    NotAsked,
    /// The account may read a private factory that the file is about.
    Yes,
    /// Every factory answered, and none of them proves it.
    No,
    /// None proves it, and not every one answered.
    Unanswered,
    /// Industry says that the session is over.
    SignedOut,
}

impl Proof {
    /// What one factory's answer proves for `account`: only a private one,
    /// which this very account may read, says yes.
    pub fn of(account: &Account, answer: Result<(Access, AccountSaid), Fail>) -> Proof {
        let (answer, said) = match answer {
            Ok((access, said)) => (Ok(access), said),
            Err(e) => (Err(e), AccountSaid::default()),
        };
        match heard(answer) {
            Heard::Granted(_) if Named::of(&said).account() != Some(account) => Proof::Unanswered,
            Heard::Granted(st) if st.can_read && st.visibility == PRIVATE => Proof::Yes,
            Heard::Granted(_) | Heard::Hidden => Proof::No,
            Heard::Shut(Shut::NotReader | Shut::NoObeya) => Proof::No,
            Heard::Shut(Shut::SignIn) => Proof::SignedOut,
            Heard::Shut(Shut::Down) | Heard::Last => Proof::Unanswered,
        }
    }

    /// What the factories prove together: a session that is over goes before
    /// everything, and one yes is enough. With no factory to ask, nothing is
    /// proved.
    pub fn whole(each: impl IntoIterator<Item = Proof>) -> Proof {
        let each: Vec<Proof> = each.into_iter().collect();
        [Proof::SignedOut, Proof::Yes, Proof::Unanswered]
            .into_iter()
            .find(|p| each.contains(p))
            .unwrap_or(Proof::No)
    }
}

/// What is done with a person who signs in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Claim {
    /// Their account's own file opens, made if there is none.
    Own,
    /// The same, and the earlier file of their login stays shut: nothing
    /// proved that it is theirs, or something stands against it.
    Apart,
    /// The file that goes by their login opens.
    ByLogin,
    /// The factories are asked whether this earlier file is theirs.
    Ask(Owner),
    /// This earlier file is given to their account.
    TakeOver(Owner),
    /// Nothing is decided now: not every factory answered.
    Later,
    /// It cannot be told whose file it is.
    Shut,
    /// They sign in again.
    SignIn,
}

/// What `named`, who has `known` in the store, meets under `rule`, with what
/// the factories have proved. Where something stands `against` the earlier
/// file, no factory is asked about it and none can prove it. A file that
/// names their account itself needs no proof: it was proved before.
pub fn claim(rule: Rule, named: &Named, known: &Known, against: Against, proof: Proof) -> Claim {
    match named {
        Named::Unclear => return Claim::Shut,
        Named::Nobody if known.is_numbered => return Claim::Shut,
        Named::Nobody => return Claim::ByLogin,
        Named::Account(_) => {}
    }
    let is_full = known.own.is_some() && !known.is_own_empty;
    let Some(earlier) = known.earlier.as_ref().filter(|_| !is_full) else {
        return Claim::Own;
    };
    if known.is_theirs {
        return Claim::TakeOver(earlier.clone());
    }
    match (rule, proof) {
        (_, Proof::SignedOut) => Claim::SignIn,
        _ if against.is_met_elsewhere || against.is_over => Claim::Apart,
        (Rule::Soft, _) | (Rule::Strict, Proof::Yes) => Claim::TakeOver(earlier.clone()),
        (Rule::Strict, Proof::NotAsked) => Claim::Ask(earlier.clone()),
        (Rule::Strict, Proof::No) => Claim::Apart,
        (Rule::Strict, Proof::Unanswered) => Claim::Later,
    }
}

#[cfg(test)]
mod tests;
