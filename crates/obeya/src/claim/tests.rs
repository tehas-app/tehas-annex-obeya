//! Each row of the rule. The keys have nothing to do with the logins.

use obeya_core::answers::Standing;
use obeya_core::outcomes::{Down, Refusal, Why};

use super::*;

const PROOFS: [Proof; 5] = [
    Proof::NotAsked,
    Proof::Yes,
    Proof::No,
    Proof::Unanswered,
    Proof::SignedOut,
];

fn account() -> Named {
    Named::Account(Account::read("code.example", "7").unwrap())
}

fn file(key: &str) -> Owner {
    Owner::new(key, "person-1")
}

/// The store without anything of the person.
fn nothing() -> Known {
    Known {
        own: None,
        is_own_empty: false,
        earlier: None,
        is_theirs: false,
        is_numbered: false,
    }
}

fn earlier() -> Known {
    Known {
        earlier: Some(file("aa01")),
        ..nothing()
    }
}

fn own(is_own_empty: bool, earlier: Option<Owner>) -> Known {
    Known {
        own: Some(file("bb02")),
        is_own_empty,
        earlier,
        is_theirs: false,
        is_numbered: true,
    }
}

/// The rule where nothing stands against an earlier file.
fn claim(rule: Rule, named: &Named, known: &Known, proof: Proof) -> Claim {
    super::claim(rule, named, known, Against::default(), proof)
}

/// `want` whatever was proved, under both rules.
fn always(named: &Named, known: &Known, want: &Claim) {
    for rule in [Rule::Strict, Rule::Soft] {
        for proof in PROOFS {
            let got = claim(rule, named, known, proof);
            assert_eq!(got, *want, "{rule:?} {proof:?} {known:?}");
        }
    }
}

#[test]
fn an_account_that_does_not_read_opens_nothing() {
    for known in [
        nothing(),
        earlier(),
        own(true, Some(file("aa01"))),
        own(false, None),
    ] {
        always(&Named::Unclear, &known, &Claim::Shut);
    }
}

#[test]
fn without_an_account_a_file_opens_by_the_login() {
    always(&Named::Nobody, &nothing(), &Claim::ByLogin);
    always(&Named::Nobody, &earlier(), &Claim::ByLogin);
}

#[test]
fn without_an_account_nothing_opens_where_a_file_of_the_login_has_one() {
    let known = Known {
        is_numbered: true,
        ..nothing()
    };
    always(&Named::Nobody, &known, &Claim::Shut);
    // Also beside a file of that login that has none.
    let known = Known {
        is_numbered: true,
        ..earlier()
    };
    always(&Named::Nobody, &known, &Claim::Shut);
}

#[test]
fn an_account_opens_its_own_file() {
    always(&account(), &own(false, None), &Claim::Own);
    always(&account(), &own(true, None), &Claim::Own);
    // One with something in it is never given up.
    always(&account(), &own(false, Some(file("aa01"))), &Claim::Own);
}

#[test]
fn an_account_without_a_file_and_without_an_earlier_one_gets_its_own() {
    always(&account(), &nothing(), &Claim::Own);
    // The login's file belongs to another account.
    let known = Known {
        is_numbered: true,
        ..nothing()
    };
    always(&account(), &known, &Claim::Own);
}

#[test]
fn an_earlier_file_goes_by_what_was_proved() {
    let theirs = file("aa01");
    for known in [earlier(), own(true, Some(theirs.clone()))] {
        for (proof, want) in [
            (Proof::NotAsked, Claim::Ask(theirs.clone())),
            (Proof::Yes, Claim::TakeOver(theirs.clone())),
            (Proof::No, Claim::Apart),
            (Proof::Unanswered, Claim::Later),
            (Proof::SignedOut, Claim::SignIn),
        ] {
            let got = claim(Rule::Strict, &account(), &known, proof);
            assert_eq!(got, want, "{proof:?} {known:?}");
        }
    }
}

/// Nor is it asked about: whoever cannot get it waits for no factory.
#[test]
fn an_account_first_met_under_another_login_gets_no_earlier_file() {
    let against = Against {
        is_met_elsewhere: true,
        ..Against::default()
    };
    let known = own(true, Some(file("aa01")));
    for rule in [Rule::Strict, Rule::Soft] {
        for proof in PROOFS {
            let want = match proof {
                Proof::SignedOut => Claim::SignIn,
                _ => Claim::Apart,
            };
            let got = super::claim(rule, &account(), &known, against, proof);
            assert_eq!(got, want, "{rule:?} {proof:?}");
        }
    }
    // Where there is no earlier file to get, nothing is said of one.
    for known in [own(true, None), own(false, Some(file("aa01")))] {
        let got = super::claim(RULE, &account(), &known, against, Proof::NotAsked);
        assert_eq!(got, Claim::Own);
    }
}

/// For an account that is not here yet, and for one with an empty file.
#[test]
fn once_the_days_are_over_an_account_gets_no_earlier_file() {
    let theirs = file("aa01");
    for known in [earlier(), own(true, Some(theirs.clone()))] {
        for rule in [Rule::Strict, Rule::Soft] {
            for (is_over, proof, want) in [
                (false, Proof::Yes, Claim::TakeOver(theirs.clone())),
                (true, Proof::Yes, Claim::Apart),
                (true, Proof::NotAsked, Claim::Apart),
                (true, Proof::Unanswered, Claim::Apart),
                (true, Proof::No, Claim::Apart),
            ] {
                let against = Against {
                    is_over,
                    ..Against::default()
                };
                let got = super::claim(rule, &account(), &known, against, proof);
                assert_eq!(got, want, "{rule:?} {is_over} {proof:?}");
            }
        }
    }
}

#[test]
fn the_soft_rule_asks_for_no_proof() {
    let theirs = file("aa01");
    for known in [earlier(), own(true, Some(theirs.clone()))] {
        for proof in [Proof::NotAsked, Proof::No, Proof::Unanswered] {
            let got = claim(Rule::Soft, &account(), &known, proof);
            assert_eq!(got, Claim::TakeOver(theirs.clone()), "{proof:?}");
        }
    }
}

#[test]
fn obeya_goes_by_the_strict_rule() {
    assert_eq!(RULE, Rule::Strict);
}

fn said(host: Option<&str>, account: Option<&str>) -> AccountSaid {
    AccountSaid {
        account: account.map(str::to_owned),
        code_host: host.map(str::to_owned),
    }
}

/// Half an account, and one that is none, are not an older industry.
#[test]
fn an_account_is_read_whole_or_is_unclear() {
    let host = Some("code.example");
    assert_eq!(Named::of(&said(None, None)), Named::Nobody);
    assert_eq!(Named::of(&said(host, Some("7"))), account());
    for (host, id) in [
        (host, None),
        (None, Some("7")),
        (host, Some("")),
        (host, Some("0")),
        (Some(""), Some("7")),
        (Some("Code.Example"), Some("7")),
        (Some("code.example:443"), Some("7")),
        (Some(""), Some("")),
    ] {
        assert_eq!(
            Named::of(&said(host, id)),
            Named::Unclear,
            "{host:?} {id:?}"
        );
    }
}

fn yes(can_read: bool, visibility: &str, id: Option<&str>) -> Result<(Access, AccountSaid), Fail> {
    let st = Standing {
        login: "person-1".to_owned(),
        can_read,
        can_file: true,
        visibility: visibility.to_owned(),
        allowed: true,
    };
    let host = id.map(|_| "code.example");
    Ok((Access::Granted(st), said(host, id)))
}

#[test]
fn only_a_private_factory_the_account_may_read_proves() {
    let refused = |why| Err(Fail::Refused(Refusal::new(why, None)));
    let me = Some("7");
    let named = account();
    let account = named.account().unwrap();
    for (what, answer, want) in [
        ("private", yes(true, "private", me), Proof::Yes),
        ("public", yes(true, "public", me), Proof::No),
        ("another word", yes(true, "internal", me), Proof::No),
        ("may not read", yes(false, "private", me), Proof::No),
        (
            "another's",
            yes(true, "private", Some("8")),
            Proof::Unanswered,
        ),
        ("nobody's", yes(true, "private", None), Proof::Unanswered),
        ("hidden", Ok((Access::Hidden, said(None, None))), Proof::No),
        (
            "not served",
            Ok((Access::NotServed, said(None, None))),
            Proof::No,
        ),
        ("failed", refused(Why::Failed), Proof::Unanswered),
        ("late", refused(Why::Late), Proof::Unanswered),
        ("another no", refused(Why::Other), Proof::Unanswered),
        ("unreadable", Err(Fail::Unreadable), Proof::Unanswered),
        ("away", Err(Down::Unreachable.into()), Proof::Unanswered),
        ("unheard", Err(Down::Unheard.into()), Proof::Unanswered),
        ("no reader", Err(Down::NotReader.into()), Proof::No),
        ("signed out", Err(Down::SignIn.into()), Proof::SignedOut),
    ] {
        assert_eq!(Proof::of(account, answer), want, "{what}");
    }
}

#[test]
fn one_yes_is_enough_and_one_silence_is_no_no() {
    use Proof::{No, SignedOut, Unanswered, Yes};
    for (each, want) in [
        (vec![], No),
        (vec![No, No], No),
        (vec![No, Yes], Yes),
        (vec![Unanswered, Yes, No], Yes),
        (vec![No, Unanswered], Unanswered),
        (vec![Yes, SignedOut], SignedOut),
    ] {
        assert_eq!(Proof::whole(each.clone()), want, "{each:?}");
    }
}

#[test]
fn a_session_goes_on_with_its_own_account_and_with_none_named() {
    let own = Account::read("code.example", "7").unwrap();
    let other = Named::Account(Account::read("code.example", "8").unwrap());
    for (was, named, want) in [
        (Some(&own), account(), Still::Same),
        (Some(&own), Named::Nobody, Still::Same),
        (Some(&own), other, Still::Another),
        (Some(&own), Named::Unclear, Still::Unclear),
        (None, Named::Nobody, Still::Same),
        (None, account(), Still::Another),
        (None, Named::Unclear, Still::Unclear),
    ] {
        assert_eq!(Still::of(was, &named), want, "{was:?} {named:?}");
    }
}
