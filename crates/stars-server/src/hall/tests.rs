use stars_protocol::{
    Access, Answer, Ask, Bond, Bytes, Computer, Guest, Pace, Setup, Sitter as Shown, Universe,
};

use super::*;

const NOW: Time = 1_800_000_000_000;
const MINUTE: Time = 60_000;

/// Ada, Ben and Cy, with names and addresses.
fn hall() -> Hall {
    let mut hall = Hall::default();
    for (id, name) in [("ada", "Ada"), ("ben", "Ben"), ("cy", "Cyrus")] {
        hall.arrive(id, Some(format!("{id}@example.com")), NOW);
        does(&mut hall, id, Ask::SetName { name: name.into() });
    }
    hall
}

fn does(hall: &mut Hall, who: &str, ask: Ask) -> Outcome {
    hall.ask(who, ask, NOW).unwrap()
}

fn refused(hall: &mut Hall, who: &str, ask: Ask) -> bool {
    hall.ask(who, ask, NOW).is_err()
}

fn setup(access: Access) -> Setup {
    Setup {
        name: "Rim".into(),
        note: String::new(),
        access,
        pace: Pace { minutes: Some(60) },
        seats: 3,
        universe: Universe::default(),
    }
}

fn makes(hall: &mut Hall, who: &str, access: Access) -> Id {
    let made = does(hall, who, Ask::CreateGame(setup(access)));
    let Answer::Game(game) = made.answer else {
        panic!("{made:?}");
    };
    game.id
}

fn join(game: &str) -> Ask {
    Ask::Join {
        game: game.into(),
        race: Bytes(vec![1]),
    }
}

fn friend(person: &str) -> Ask {
    Ask::AddFriend {
        person: person.into(),
    }
}

/// A game of Ada and Ben and a computer player, in its first year.
fn running(hall: &mut Hall) -> Id {
    let game = makes(hall, "ada", Access::Public);
    does(hall, "ada", join(&game));
    does(hall, "ben", join(&game));
    let computer = Computer {
        kind: None,
        strength: 2,
    };
    let seat = Ask::SetSeat {
        game: game.clone(),
        seat: 2,
        computer: Some(computer),
    };
    does(hall, "ada", seat);
    let start = Ask::StartGame { game: game.clone() };
    assert_eq!(does(hall, "ada", start).work, [Work::Create(game.clone())]);
    assert!(refused(hall, "ben", Ask::Leave { game: game.clone() }));
    hall.year_made(&game, &Made::default(), NOW);
    game
}

#[test]
fn a_name_is_of_one_person_only() {
    let mut hall = hall();
    let name = |name: &str| Ask::SetName { name: name.into() };
    assert!(refused(&mut hall, "ben", name("ada")));
    assert!(refused(&mut hall, "ben", name("x")));
    assert!(refused(&mut hall, "ben", name("<b>ben</b>")));
    does(&mut hall, "ben", name("  Ben   the Bold "));
    assert_eq!(hall.people["ben"].name, "Ben the Bold");
}

#[test]
fn friends_are_those_who_both_say_so() {
    let mut hall = hall();
    does(&mut hall, "ada", friend("ben"));
    assert!(!hall.are_friends("ada", "ben"));
    let bond = |hall: &Hall, who| hall.lobby(who).unwrap().friends[0].bond;
    assert_eq!(
        (bond(&hall, "ada"), bond(&hall, "ben")),
        (Bond::Asked, Bond::Asks)
    );
    does(&mut hall, "ben", friend("ada"));
    assert!(hall.are_friends("ada", "ben") && hall.are_friends("ben", "ada"));
    let person = "ben".into();
    does(&mut hall, "ada", Ask::RemoveFriend { person });
    assert!(hall.lobby("ben").unwrap().friends.is_empty());
}

#[test]
fn who_sees_a_game_depends_on_its_access() {
    let mut hall = hall();
    does(&mut hall, "ada", friend("ben"));
    does(&mut hall, "ben", friend("ada"));
    let open = makes(&mut hall, "ada", Access::Public);
    let friends = makes(&mut hall, "ada", Access::Friends);
    let closed = makes(&mut hall, "ada", Access::Invited);
    for game in [&open, &friends, &closed] {
        does(&mut hall, "ada", join(game));
    }
    let sees = |hall: &Hall, who| {
        let lobby = hall.lobby(who).unwrap();
        [lobby.public, lobby.of_friends]
            .map(|games| games.into_iter().map(|g| g.id).collect::<BTreeSet<_>>())
    };
    let both = BTreeSet::from([open.clone(), friends.clone()]);
    let open = BTreeSet::from([open]);
    assert_eq!(sees(&hall, "ben"), [open.clone(), both]);
    assert_eq!(sees(&hall, "cy"), [open, BTreeSet::new()]);
    assert!(refused(&mut hall, "cy", join(&friends)));
    assert!(refused(&mut hall, "ben", join(&closed)));

    let code = hall.games[&closed].code.clone();
    does(&mut hall, "cy", Ask::LookUp { code });
    assert_eq!(hall.lobby("cy").unwrap().invitations.len(), 1);
    does(&mut hall, "cy", join(&closed));
    assert!(hall.lobby("cy").unwrap().invitations.is_empty());
}

#[test]
fn an_email_invites_whoever_has_the_address() {
    let mut hall = hall();
    let game = makes(&mut hall, "ada", Access::Invited);
    let invite = |guest| Ask::Invite {
        game: game.clone(),
        guest,
    };
    let email = |address: &str| invite(Guest::Email(address.into()));
    let stranger = invite(Guest::Person("ben".into()));
    assert!(refused(&mut hall, "ada", stranger));
    assert!(refused(&mut hall, "ada", email("ben")));
    assert!(refused(&mut hall, "ben", email("cy@example.com")));
    does(&mut hall, "ada", email(" Ben@Example.com "));
    assert_eq!(hall.lobby("ben").unwrap().invitations[0].from, "Ada");
    does(&mut hall, "ben", join(&game));
    assert!(hall.games[&game].invited.is_empty());
}

#[test]
fn a_year_comes_when_everyone_is_done_or_the_time_is_up() {
    let mut hall = hall();
    let game = running(&mut hall);
    assert_eq!(hall.seat("ben", &game), Ok((1, 0)));
    assert!(hall.seat("cy", &game).is_err());
    let generate = Work::Generate(game.clone());
    assert!(!hall.orders_kept(&game, 0, true).contains(&generate));
    assert!(hall.orders_kept(&game, 1, true).contains(&generate));
    assert!(hall.takes_orders(&game, 0).is_err(), "it is being made");
    let made = Made {
        year: 1,
        ..Made::default()
    };
    hall.year_made(&game, &made, NOW + 5 * MINUTE);
    assert!(hall.takes_orders(&game, 0).is_err() && hall.takes_orders(&game, 1).is_ok());
    assert!(hall.due(NOW + 64 * MINUTE).is_empty());
    assert_eq!(
        hall.due(NOW + 65 * MINUTE).as_slice(),
        std::slice::from_ref(&generate)
    );
    assert!(hall.due(NOW + 66 * MINUTE).is_empty(), "it is being made");
    hall.year_failed(&game, NOW + 70 * MINUTE);
    assert!(hall.due(NOW + 69 * MINUTE).is_empty());
    assert_eq!(hall.due(NOW + 70 * MINUTE), [generate]);
}

#[test]
fn someone_who_leaves_is_replaced() {
    let mut hall = hall();
    let game = running(&mut hall);
    assert!(refused(
        &mut hall,
        "ben",
        Ask::EndGame { game: game.clone() }
    ));
    does(&mut hall, "ada", Ask::Leave { game: game.clone() });
    let after = &hall.games[&game];
    assert_eq!(after.maker, "ben");
    assert!(after.seats[0].taken_over && !after.seats[2].taken_over);
    let certain = |seat: &Seat| matches!(&seat.sitter, Sitter::Computer(c) if c.kind.is_some());
    assert!(certain(&after.seats[0]) && certain(&after.seats[2]));
    let work = hall.orders_kept(&game, 1, true);
    assert!(work.contains(&Work::Generate(game)));
}

#[test]
fn a_game_ends_with_a_winner_and_can_go_on() {
    let mut hall = hall();
    let game = running(&mut hall);
    let now = || Ask::GenerateNow { game: game.clone() };
    does(&mut hall, "ada", now());
    assert!(refused(&mut hall, "ada", now()));
    let made = Made {
        year: 1,
        dead: vec![0],
        winners: vec![1],
    };
    let work = hall.year_made(&game, &made, NOW);
    let mail = Mail::Ended { game: game.clone() };
    assert!(work.contains(&Work::Mail(mail)));
    assert!(hall.lobby("cy").unwrap().public.is_empty());
    does(&mut hall, "ada", Ask::PlayOn { game: game.clone() });
    // Nobody waits for Ada, of whom nothing is left.
    let waits: Vec<_> = hall.games[&game].waits_for().collect();
    assert_eq!(waits, ["ben"]);
}

#[test]
fn whoever_is_done_with_a_finished_game_puts_it_away() {
    let mut hall = hall();
    let game = running(&mut hall);
    let made = Made {
        year: 1,
        dead: Vec::new(),
        winners: vec![1],
    };
    hall.year_made(&game, &made, NOW);
    assert_eq!(hall.stats(NOW).years_today, 1);
    does(&mut hall, "ben", Ask::Leave { game: game.clone() });
    assert!(hall.lobby("ben").unwrap().games.is_empty());
    let seen = hall.lobby("ada").unwrap().games.remove(0);
    assert!(matches!(&seen.seats[1].sitter, Shown::Person(person) if person.name == "Ben"));
    does(&mut hall, "ada", Ask::PlayOn { game: game.clone() });
    assert!(hall.games[&game].seats[1].taken_over);
}

#[test]
fn nobody_is_told_twice_of_a_game_they_do_not_open() {
    let mut hall = hall();
    let game = running(&mut hall);
    hall.connected("ada");
    let mut away = |minutes: Time, opened: bool| {
        if opened {
            hall.opened(&game, 1);
        }
        hall.away_from(&game, NOW + minutes * MINUTE, 10 * MINUTE, 600 * MINUTE)
    };
    assert_eq!(away(0, false), ["ben"]);
    assert_eq!(away(60, false), ["ada"]);
    assert_eq!(away(61, true), ["ben"]);
}

#[test]
fn others_do_not_learn_what_is_secret() {
    let mut hall = hall();
    let game = makes(&mut hall, "ada", Access::Public);
    does(&mut hall, "ben", join(&game));
    let seen = hall.lobby("cy").unwrap().public.remove(0);
    assert!(seen.code.is_none() && seen.invited.is_empty());
    assert!(matches!(&seen.seats[0].sitter, Shown::Person(person) if person.name == "Ben"));
    let text = serde_json::to_string(&seen).unwrap();
    assert!(!text.contains("example.com") && !text.contains("race"));
}
