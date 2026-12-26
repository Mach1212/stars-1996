//! Ties it together: carries out what people ask for, and what comes of it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aws_lc_rs::digest;
use stars_core::host::{GameFiles, Resources};
use stars_protocol::{Answer, Ask, Bytes, FromServer, Guest, Id, Lobby, News, Time, Turn};
use tokio::sync::{mpsc, Notify, Semaphore};

use crate::clerk::Clerk;
use crate::engine;
use crate::extensions::Extensions;
use crate::hall::{random_word, refuse, Game, Hall, Made, Person, Refusal, Stage, Work};
use crate::letters;
use crate::mail::Mailer;
use crate::store::{Store, StoreError};

/// How often it is looked whether the time for a year is up.
const LOOK: Duration = Duration::from_secs(5);
/// Changes this close together are sent to people at once.
const GATHER: Duration = Duration::from_millis(150);
/// How many years the engine makes at the same time.
const AT_ONCE: usize = 2;
/// How many years back the files of a game are kept.
const KEPT_YEARS: u16 = 3;
/// How long a year that could not be made is left alone.
const REST: Duration = Duration::from_secs(300);
/// What every key for programs begins with.
const KEY: &str = "stars_";
const MOST_ORDERS: usize = 512 * 1024;

pub struct Service {
    hall: Mutex<Hall>,
    store: Arc<Store>,
    pub clerk: Option<Clerk>,
    pub mailer: Option<Mailer>,
    pub public_url: String,
    pub extensions: Extensions,
    /// Records that changed and have to be stored.
    changed: mpsc::UnboundedSender<Record>,
    /// That what people see may have changed.
    news: Notify,
    doors: Mutex<HashMap<u64, Door>>,
    next_door: AtomicU64,
    engine: Semaphore,
    resources: Arc<Resources>,
}

/// A connection somebody has open.
struct Door {
    who: Id,
    sender: mpsc::Sender<FromServer>,
    last: Option<Lobby>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Record {
    Person(Id),
    Game(Id),
    Bond(Id, Id),
}

pub fn now() -> Time {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

pub fn unforeseen(error: &StoreError) -> Refusal {
    tracing::error!("{error}");
    Refusal("The server cannot reach its files right now. Try again in a moment.".into())
}

impl Service {
    /// Reads everything that was kept, and starts the work that goes on in the background.
    pub async fn start(
        store: Arc<Store>,
        clerk: Option<Clerk>,
        mailer: Option<Mailer>,
        public_url: String,
        extensions: Extensions,
        resources: Resources,
    ) -> Result<Arc<Self>, StoreError> {
        let mut hall = Hall::default();
        for person in store.records::<Person>("person").await? {
            hall.people.insert(person.id.clone(), person);
        }
        for game in store.records::<Game>("game").await? {
            hall.games.insert(game.id.clone(), game);
        }
        for (asker, asked, agreed) in store.records::<(Id, Id, bool)>("bond").await? {
            hall.bonds.insert((asker, asked), agreed);
        }
        let (changed, mut to_keep) = mpsc::unbounded_channel();
        let service = Arc::new(Self {
            hall: Mutex::new(hall),
            store,
            clerk,
            mailer,
            public_url,
            extensions,
            changed,
            news: Notify::new(),
            doors: Mutex::default(),
            next_door: AtomicU64::new(0),
            engine: Semaphore::new(AT_ONCE),
            resources: Arc::new(resources),
        });
        let keeper = Arc::clone(&service);
        tokio::spawn(async move {
            while let Some(record) = to_keep.recv().await {
                keeper.keep(record).await;
            }
        });
        let herald = Arc::clone(&service);
        tokio::spawn(async move {
            loop {
                herald.news.notified().await;
                tokio::time::sleep(GATHER).await;
                herald.tell_everyone();
            }
        });
        let clock = Arc::clone(&service);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(LOOK);
            loop {
                interval.tick().await;
                let work = clock.hall().due(now());
                clock.carry_out(work);
            }
        });
        Ok(service)
    }

    pub fn hall(&self) -> MutexGuard<'_, Hall> {
        self.hall.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn doors(&self) -> MutexGuard<'_, HashMap<u64, Door>> {
        self.doors.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Stores a record as it is now. One after the other, so that the last change stays.
    async fn keep(&self, record: Record) {
        let mut pause = Duration::from_secs(1);
        while let Err(error) = self.try_keep(&record).await {
            tracing::error!("keeping {record:?}: {error}");
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(Duration::from_secs(60));
        }
    }

    async fn try_keep(&self, record: &Record) -> Result<(), StoreError> {
        match record {
            Record::Person(id) => {
                let person = self.hall().people.get(id).cloned();
                match person {
                    Some(person) => self.store.keep("person", id, &person).await,
                    None => self.store.forget("person", id).await,
                }
            }
            Record::Game(id) => {
                let game = self.hall().games.get(id).cloned();
                match game {
                    Some(game) => self.store.keep("game", id, &game).await,
                    None => {
                        self.store.remove(id).await?;
                        self.store.forget("game", id).await
                    }
                }
            }
            Record::Bond(asker, asked) => {
                let key = format!("{asker}~{asked}");
                let pair = (asker.clone(), asked.clone());
                let agreed = self.hall().bonds.get(&pair).copied();
                match agreed {
                    Some(agreed) => self.store.keep("bond", &key, &(asker, asked, agreed)).await,
                    None => self.store.forget("bond", &key).await,
                }
            }
        }
    }

    /// Whose token of Clerk or key for programs this is.
    pub async fn who(&self, token: &str) -> Result<Id, Refusal> {
        if token.starts_with(KEY) {
            let who = self.by_key(token);
            return who.ok_or_else(|| Refusal("This key is not known.".into()));
        }
        let Some(clerk) = &self.clerk else {
            return refuse("This server has no accounts, so there is nobody to play with on it.");
        };
        clerk.verify(token).await.map_err(|error| {
            tracing::info!("signing in: {error}");
            Refusal("Clerk does not know this sign-in. Sign in again.".into())
        })
    }

    /// Someone signs in with a token of Clerk, or a program with its key.
    pub async fn sign_in(self: &Arc<Self>, token: &str) -> Result<Id, Refusal> {
        let id = self.who(token).await?;
        let Some(clerk) = self.clerk.as_ref().filter(|_| !token.starts_with(KEY)) else {
            return Ok(id);
        };
        let email = match clerk.email(&id).await {
            Ok(email) => email,
            Err(error) => {
                tracing::warn!("{error}");
                self.hall()
                    .people
                    .get(&id)
                    .and_then(|person| person.email.clone())
            }
        };
        let work = self.hall().arrive(&id, email, now());
        self.carry_out(work);
        Ok(id)
    }

    /// A connection of someone who signed in. What comes for them goes to `sender`.
    pub fn enter(&self, who: &str, sender: mpsc::Sender<FromServer>) -> u64 {
        let number = self.next_door.fetch_add(1, Ordering::Relaxed);
        let door = Door {
            who: who.to_string(),
            sender,
            last: None,
        };
        self.hall().connected(who);
        self.doors().insert(number, door);
        self.news.notify_one();
        number
    }

    pub fn left(&self, door: u64) {
        let gone = self.doors().remove(&door);
        if let Some(door) = gone {
            self.hall().disconnected(&door.who);
            self.news.notify_one();
        }
    }

    /// Whose key for programs this is.
    pub fn by_key(&self, key: &str) -> Option<Id> {
        self.hall().by_key(&hash(key)).cloned()
    }

    pub async fn ask(self: &Arc<Self>, who: &str, ask: Ask) -> Result<Answer, Refusal> {
        match ask {
            Ask::OpenTurn { game } => self.open_turn(who, game).await,
            Ask::SaveOrders {
                game,
                year,
                orders,
                done,
            } => self.save_orders(who, &game, year, orders, done).await,
            Ask::KeepHistory { game, history } => {
                let (seat, _) = self.hall().seat(who, &game)?;
                if history.0.len() > MOST_ORDERS {
                    return refuse("That is too much.");
                }
                let path = format!("{game}/h{}", seat + 1);
                self.write(&[(path, &history.0)]).await?;
                Ok(Answer::Done)
            }
            Ask::MakeKey => {
                let key = format!("{KEY}{}", random_word(40));
                let work = self.hall().set_key(who, hash(&key));
                self.carry_out(work);
                Ok(Answer::Key(key))
            }
            ask => {
                if let Ask::Join { race, .. } = &ask {
                    engine::check_race(&race.0)?;
                }
                let by_email = matches!(
                    &ask,
                    Ask::Invite {
                        guest: Guest::Email(_),
                        ..
                    }
                );
                if by_email && self.mailer.is_none() {
                    return refuse("This server sends no email. Send them the link instead.");
                }
                let outcome = self.hall().ask(who, ask, now())?;
                self.carry_out(outcome.work);
                Ok(outcome.answer)
            }
        }
    }

    async fn write(&self, files: &[(String, &[u8])]) -> Result<(), Refusal> {
        let written = self.store.write(files).await;
        written.map_err(|error| unforeseen(&error))
    }

    async fn read(&self, paths: &[String]) -> Result<HashMap<String, Vec<u8>>, Refusal> {
        let files = self.store.read(paths).await;
        files.map_err(|error| unforeseen(&error))
    }

    async fn open_turn(&self, who: &str, game: Id) -> Result<Answer, Refusal> {
        let (seat, year) = self.hall().seat(who, &game)?;
        self.hall().opened(&game, seat);
        let player = seat + 1;
        let paths = [
            format!("{game}/xy"),
            format!("{game}/{year}/m{player}"),
            format!("{game}/h{player}"),
            format!("{game}/{year}/x{player}"),
        ];
        let mut files = self.read(&paths).await?;
        let [universe, turn, history, orders] = paths;
        Ok(Answer::Turn(Box::new(Turn {
            game,
            seat,
            year,
            universe: Bytes(need(&mut files, &universe)?),
            turn: Bytes(need(&mut files, &turn)?),
            history: files.remove(&history).map(Bytes),
            orders: files.remove(&orders).map(Bytes),
        })))
    }

    async fn save_orders(
        self: &Arc<Self>,
        who: &str,
        game: &str,
        year: u16,
        orders: Bytes,
        done: bool,
    ) -> Result<Answer, Refusal> {
        let (seat, _) = self.hall().seat(who, game)?;
        self.hall().takes_orders(game, year)?;
        if orders.0.len() > MOST_ORDERS {
            return refuse("These are more orders than a year takes.");
        }
        let player = seat + 1;
        let turn = [format!("{game}/{year}/m{player}")];
        let turn = need(&mut self.read(&turn).await?, &turn[0])?;
        engine::check_orders(&turn, &orders.0)?;
        let path = format!("{game}/{year}/x{player}");
        self.write(&[(path, &orders.0)]).await?;
        let work = {
            let mut hall = self.hall();
            hall.takes_orders(game, year)?;
            hall.orders_kept(game, seat, done)
        };
        self.carry_out(work);
        Ok(Answer::Done)
    }

    /// Does what comes of something, without making anyone wait for it.
    pub fn carry_out(self: &Arc<Self>, work: impl IntoIterator<Item = Work>) {
        for work in work {
            let record = match work {
                Work::KeepPerson(id) => Record::Person(id),
                Work::KeepGame(id) | Work::Forget(id) => Record::Game(id),
                Work::KeepBond(asker, asked) => Record::Bond(asker, asked),
                Work::Create(id) => {
                    let service = Arc::clone(self);
                    tokio::spawn(async move { service.make(id, true).await });
                    continue;
                }
                Work::Generate(id) => {
                    let service = Arc::clone(self);
                    tokio::spawn(async move { service.make(id, false).await });
                    self.news.notify_one();
                    continue;
                }
                Work::Mail(mail) => {
                    self.extensions.tell(&self.hall(), &mail);
                    for letter in letters::write(&mut self.hall(), &mail, &self.public_url, now()) {
                        let service = Arc::clone(self);
                        tokio::spawn(async move {
                            let Some(mailer) = &service.mailer else {
                                return;
                            };
                            if let Err(error) = mailer.send(&letter).await {
                                tracing::error!("an email was not sent: {error}");
                            }
                        });
                    }
                    continue;
                }
            };
            // The one who keeps them lives as long as the server.
            let _ = self.changed.send(record);
        }
        self.news.notify_one();
    }

    /// Makes the universe of a game or its next year.
    async fn make(self: Arc<Self>, id: Id, first: bool) {
        let made = match self.engine.acquire().await {
            Ok(_turn) => self.try_make(&id, first).await,
            Err(_) => return,
        };
        match made {
            Ok(made) => {
                let work = self.hall().year_made(&id, &made, now());
                self.carry_out(work);
                let news = News::Turn {
                    game: id.clone(),
                    year: made.year,
                };
                self.tell_players(&id, &news);
                self.clear_out(&id, made.year).await;
            }
            Err(why) => {
                tracing::error!("game {id}: {why}");
                let rest = u64::try_from(REST.as_millis()).unwrap_or(0);
                self.hall().year_failed(&id, now() + rest);
                self.news.notify_one();
            }
        }
    }

    async fn try_make(&self, id: &str, first: bool) -> Result<Made, Refusal> {
        let Some(game) = self.hall().games.get(id).cloned() else {
            return refuse("it is gone");
        };
        let resources = Arc::clone(&self.resources);
        let (files, made) = if first {
            work(move || engine::create(&game, &resources)).await?
        } else {
            let Stage::Playing { year, .. } = game.stage else {
                return refuse("it does not run");
            };
            let players = 1..=game.seats.len();
            let of = |kind: char, player: usize| format!("{id}/{year}/{kind}{player}");
            let (universe, host) = (format!("{id}/xy"), format!("{id}/{year}/hst"));
            let paths = players
                .clone()
                .flat_map(|p| ['m', 'h', 'x'].map(|kind| of(kind, p)));
            let paths: Vec<_> = paths.chain([universe.clone(), host.clone()]).collect();
            let mut files = self.read(&paths).await?;
            let mut before = GameFiles {
                universe: need(&mut files, &universe)?,
                host: need(&mut files, &host)?,
                turns: Vec::new(),
                histories: Vec::new(),
            };
            let mut orders = Vec::new();
            for player in players {
                before.turns.push(need(&mut files, &of('m', player))?);
                before.histories.push(files.remove(&of('h', player)));
                orders.push(files.remove(&of('x', player)));
            }
            work(move || engine::generate(&game, &before, &orders, &resources)).await?
        };
        let year = made.year;
        let mut new = Vec::new();
        if first {
            new.push((format!("{id}/xy"), files.universe.as_slice()));
        }
        for (player, turn) in (1..).zip(&files.turns) {
            new.push((format!("{id}/{year}/m{player}"), turn));
        }
        for (player, history) in (1..).zip(&files.histories) {
            if let Some(history) = history {
                new.push((format!("{id}/{year}/h{player}"), history));
            }
        }
        new.push((format!("{id}/{year}/hst"), &files.host));
        self.write(&new).await?;
        Ok(made)
    }

    /// Removes the files of a year long gone.
    async fn clear_out(&self, id: &str, year: u16) {
        let Some(old) = year.checked_sub(KEPT_YEARS) else {
            return;
        };
        if let Err(error) = self.store.remove(&format!("{id}/{old}")).await {
            tracing::warn!("game {id}, year {old}: {error}");
        }
    }

    fn tell_players(&self, id: &str, news: &News) {
        let players: Vec<Id> = {
            let hall = self.hall();
            let game = hall.games.get(id);
            game.map(|game| game.people().map(str::to_string).collect())
                .unwrap_or_default()
        };
        for door in self
            .doors()
            .values()
            .filter(|door| players.contains(&door.who))
        {
            // Someone whose connection is full gets the lobby later, which says the same.
            let _ = door.sender.try_send(FromServer::News(news.clone()));
        }
    }

    /// Sends the lobby to everyone who sees another one than before.
    fn tell_everyone(&self) {
        let hall = self.hall();
        for door in self.doors().values_mut() {
            let lobby = hall.lobby(&door.who);
            if lobby == door.last {
                continue;
            }
            let Some(lobby) = lobby else { continue };
            let news = FromServer::News(News::Lobby(Box::new(lobby.clone())));
            if door.sender.try_send(news).is_ok() {
                door.last = Some(lobby);
            } else {
                self.news.notify_one();
            }
        }
    }
}

/// Takes a file that a game cannot do without.
fn need(files: &mut HashMap<String, Vec<u8>>, path: &str) -> Result<Vec<u8>, Refusal> {
    files.remove(path).ok_or_else(|| {
        tracing::error!("{path} is missing");
        Refusal("The files of this game are gone.".into())
    })
}

/// Runs the engine where it holds nobody up. Whatever goes wrong in it is a refusal.
async fn work<T: Send + 'static>(
    make: impl FnOnce() -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
    tokio::task::spawn_blocking(make)
        .await
        .unwrap_or_else(|error| Err(Refusal(format!("the engine stopped: {error}"))))
}

fn hash(key: &str) -> String {
    let digest = digest::digest(&digest::SHA256, key.as_bytes());
    digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use stars_core::presets;
    use stars_core::save::race_file;
    use stars_formats::{FileHeader, FileType, OrderLog, StarsFile};
    use stars_protocol::{Access, Computer, Pace, Setup, Universe};

    use super::*;
    use crate::config::Place;

    async fn service(folder: &std::path::Path) -> Arc<Service> {
        let store = Store::open(Place::Folder(folder.to_path_buf()))
            .await
            .unwrap();
        let site = "https://stars.example.com".to_string();
        let service = Service::start(
            Arc::new(store),
            None,
            None,
            site,
            Extensions::default(),
            Resources::default(),
        );
        service.await.unwrap()
    }

    /// Waits for the news that a year of a game was generated.
    async fn year(news: &mut mpsc::Receiver<FromServer>) -> u16 {
        let next = async {
            loop {
                if let Some(FromServer::News(News::Turn { year, .. })) = news.recv().await {
                    return year;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(60), next)
            .await
            .unwrap()
    }

    async fn turn(service: &Arc<Service>, who: &str, game: &str) -> Turn {
        let game = game.to_string();
        match service.ask(who, Ask::OpenTurn { game }).await.unwrap() {
            Answer::Turn(turn) => *turn,
            other => panic!("{other:?}"),
        }
    }

    /// Says that a player is done, without giving any orders.
    async fn finish(service: &Arc<Service>, who: &str, turn: &Turn) -> Result<Answer, Refusal> {
        let file = StarsFile::decode(&turn.turn.0).unwrap();
        let of = &file.latest_segment().header;
        let header = FileHeader::new(of.game_id, FileType::Orders, of.player, of.turn, 0);
        let orders = OrderLog::new(0, [0; 11]).to_file(&header).unwrap();
        let ask = Ask::SaveOrders {
            game: turn.game.clone(),
            year: turn.year,
            orders: Bytes(orders),
            done: true,
        };
        service.ask(who, ask).await
    }

    #[tokio::test]
    async fn two_people_play() {
        let folder = std::env::temp_dir().join(format!("stars-service-{}", std::process::id()));
        let hosted = service(&folder).await;
        for (id, name) in [("ada", "Ada"), ("ben", "Ben")] {
            let work = hosted.hall().arrive(id, None, now());
            hosted.carry_out(work);
            let name = name.to_string();
            hosted.ask(id, Ask::SetName { name }).await.unwrap();
        }
        let setup = Setup {
            name: "Rim".into(),
            note: String::new(),
            access: Access::Public,
            pace: Pace::default(),
            seats: 3,
            universe: Universe::default(),
        };
        let made = hosted.ask("ada", Ask::CreateGame(setup)).await.unwrap();
        let Answer::Game(made) = made else {
            panic!("{made:?}");
        };
        let game = made.id;
        let preset = presets::preset(0).unwrap();
        let race = race_file(&preset.race, preset.name, preset.plural, preset.emblem).unwrap();
        for who in ["ada", "ben"] {
            let join = |race: Vec<u8>| Ask::Join {
                game: game.clone(),
                race: Bytes(race),
            };
            assert!(hosted.ask(who, join(b"nonsense".to_vec())).await.is_err());
            hosted.ask(who, join(race.clone())).await.unwrap();
        }
        let guest = Guest::Email("cy@example.com".into());
        let invite = Ask::Invite {
            game: game.clone(),
            guest,
        };
        assert!(hosted.ask("ada", invite).await.is_err(), "no mail server");
        let computer = Some(Computer {
            kind: Some(0),
            strength: 1,
        });
        let seat = Ask::SetSeat {
            game: game.clone(),
            seat: 2,
            computer,
        };
        hosted.ask("ada", seat).await.unwrap();
        let (sender, mut news) = mpsc::channel(32);
        let door = hosted.enter("ben", sender);
        let start = Ask::StartGame { game: game.clone() };
        hosted.ask("ada", start).await.unwrap();
        assert_eq!(year(&mut news).await, 0);

        let (first, second) = (
            turn(&hosted, "ada", &game).await,
            turn(&hosted, "ben", &game).await,
        );
        assert_eq!((first.seat, second.seat), (0, 1));
        assert_ne!(first.turn, second.turn);
        finish(&hosted, "ada", &first).await.unwrap();
        assert!(
            finish(&hosted, "ben", &first).await.is_err(),
            "Ada's orders"
        );
        finish(&hosted, "ben", &second).await.unwrap();
        assert_eq!(year(&mut news).await, 1);
        assert!(finish(&hosted, "ada", &first).await.is_err(), "last year's");
        hosted.left(door);

        // What was decided is written a moment later, one record after the other.
        let kept = async {
            loop {
                let games = hosted.store.records::<Game>("game").await.unwrap();
                let stage = games.first().map(|game| &game.stage);
                if matches!(stage, Some(Stage::Playing { year: 1, .. })) {
                    return;
                }
                tokio::task::yield_now().await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), kept)
            .await
            .unwrap();
        let again = service(&folder).await;
        let after = turn(&again, "ada", &game).await;
        assert_eq!((after.year, after.orders), (1, None));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
