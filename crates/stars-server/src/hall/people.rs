//! People and their friends.

use stars_protocol::{Answer, Bond, Friend, Id, MailChoices, Time};

use super::{random_word, refuse, Hall, Outcome, Person, Refusal, Work};

const NAME_LENGTHS: std::ops::RangeInclusive<usize> = 3..=20;
const FOUND: usize = 20;
const MOST_FRIENDS: usize = 200;

impl Hall {
    /// Someone signed in. `email` is theirs for certain, or nothing.
    pub fn arrive(&mut self, id: &str, email: Option<String>, now: Time) -> Vec<Work> {
        let person = self.people.entry(id.to_string()).or_insert_with(|| Person {
            id: id.to_string(),
            name: String::new(),
            email: None,
            mail: MailChoices::default(),
            mail_token: random_word(24),
            key: None,
            made: now,
            seen: now,
        });
        person.email = email;
        person.seen = now;
        vec![Work::KeepPerson(id.to_string())]
    }

    pub fn connected(&mut self, id: &str) {
        *self.online.entry(id.to_string()).or_default() += 1;
    }

    pub fn disconnected(&mut self, id: &str) {
        if let Some(count) = self.online.get_mut(id) {
            *count -= 1;
            if *count == 0 {
                self.online.remove(id);
            }
        }
    }

    pub fn is_online(&self, id: &str) -> bool {
        self.online.contains_key(id)
    }

    /// Ends all email to whoever the link belongs to.
    pub fn stop_mail(&mut self, token: &str) -> Option<Work> {
        let person = self.people.values_mut().find(|p| p.mail_token == token)?;
        person.mail = MailChoices {
            invitations: false,
            turns: false,
            games: false,
        };
        Some(Work::KeepPerson(person.id.clone()))
    }

    pub fn by_key(&self, hash: &str) -> Option<&Id> {
        let person = self.people.values();
        let mut with_it = person.filter(|p| p.key.as_deref() == Some(hash));
        with_it.next().map(|p| &p.id)
    }

    pub fn set_key(&mut self, who: &str, hash: String) -> Option<Work> {
        self.people.get_mut(who)?.key = Some(hash);
        Some(Work::KeepPerson(who.to_string()))
    }

    pub(super) fn set_name(&mut self, who: &str, name: &str) -> Result<Outcome, Refusal> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if !NAME_LENGTHS.contains(&name.chars().count()) {
            return refuse("A name has 3 to 20 letters.");
        }
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || " -_.'".contains(c))
        {
            return refuse("A name has letters, digits, spaces and the signs - _ . ' only.");
        }
        let same = |p: &Person| p.id != who && p.name.to_lowercase() == name.to_lowercase();
        if self.people.values().any(same) {
            return refuse("Someone else has that name.");
        }
        self.person(who)?.name = name;
        Outcome::done([Work::KeepPerson(who.to_string())])
    }

    pub(super) fn set_mail(&mut self, who: &str, mail: MailChoices) -> Result<Outcome, Refusal> {
        self.person(who)?.mail = mail;
        Outcome::done([Work::KeepPerson(who.to_string())])
    }

    fn person(&mut self, id: &str) -> Result<&mut Person, Refusal> {
        self.people
            .get_mut(id)
            .ok_or_else(|| Refusal("There is no such person.".to_string()))
    }

    pub(super) fn find_people(&self, who: &str, name: &str) -> Outcome {
        let name = name.trim().to_lowercase();
        let fits = |p: &&Person| {
            !name.is_empty() && p.id != who && p.name.to_lowercase().starts_with(&name)
        };
        let found = self.people.values().filter(fits).take(FOUND);
        Outcome {
            answer: Answer::People(found.map(|p| self.seen_as(&p.id)).collect()),
            work: Vec::new(),
        }
    }

    pub(super) fn add_friend(&mut self, who: &str, other: &str) -> Result<Outcome, Refusal> {
        if who == other || self.people.get(other).is_none_or(|p| p.name.is_empty()) {
            return refuse("There is no such person.");
        }
        let (mine, theirs) = (pair(who, other), pair(other, who));
        if let Some(agreed) = self.bonds.get_mut(&theirs) {
            *agreed = true;
            return Outcome::done([Work::KeepBond(theirs.0, theirs.1)]);
        }
        if self.bonds.keys().filter(|(a, _)| a == who).count() >= MOST_FRIENDS {
            return refuse("That are too many friends.");
        }
        self.bonds.entry(mine.clone()).or_insert(false);
        Outcome::done([Work::KeepBond(mine.0, mine.1)])
    }

    pub(super) fn remove_friend(&mut self, who: &str, other: &str) -> Result<Outcome, Refusal> {
        let pairs = [pair(who, other), pair(other, who)];
        let gone = pairs
            .into_iter()
            .filter(|pair| self.bonds.remove(pair).is_some());
        let work: Vec<Work> = gone.map(|(a, b)| Work::KeepBond(a, b)).collect();
        Outcome::done(work)
    }

    pub fn are_friends(&self, a: &str, b: &str) -> bool {
        let agreed = |a, b| self.bonds.get(&pair(a, b)).copied().unwrap_or(false);
        agreed(a, b) || agreed(b, a)
    }

    pub(super) fn friends(&self, who: &str) -> Vec<Friend> {
        let bond = |((asker, asked), agreed): (&(Id, Id), &bool)| {
            let (other, waiting) = if asker == who {
                (asked, Bond::Asked)
            } else if asked == who {
                (asker, Bond::Asks)
            } else {
                return None;
            };
            Some(Friend {
                person: self.seen_as(other),
                bond: if *agreed { Bond::Friends } else { waiting },
            })
        };
        let mut friends: Vec<Friend> = self.bonds.iter().filter_map(bond).collect();
        friends.sort_by_key(|f| (f.bond as u8, !f.person.online, f.person.name.to_lowercase()));
        friends
    }

    /// Someone as others see them.
    pub(super) fn seen_as(&self, id: &str) -> stars_protocol::Person {
        stars_protocol::Person {
            id: id.to_string(),
            name: self
                .people
                .get(id)
                .map(|p| p.name.clone())
                .unwrap_or_default(),
            online: self.is_online(id),
        }
    }
}

fn pair(a: &str, b: &str) -> (Id, Id) {
    (a.to_string(), b.to_string())
}
