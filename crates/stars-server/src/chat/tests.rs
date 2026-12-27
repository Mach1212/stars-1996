//! The chatbot with a stand-in for the AI service, for GitHub, and for the cluster with a pod of it.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{sse, Sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tokio::time::timeout;
use tokio_stream::{Stream, StreamExt};

use super::lab::Test;
use super::tools::Call;
use super::*;
use crate::config::{DosboxConfig, IssuesConfig, Place};

/// The answers it has left to give, what it was asked, the bugs that were reported to it, and what was asked
/// of the pod with the original.
#[derive(Default)]
struct StandIn {
    answers: Mutex<VecDeque<Vec<Value>>>,
    asked: Mutex<Vec<Value>>,
    reported: Mutex<Vec<Value>>,
    /// The pods that were made.
    jobs: Mutex<Vec<Value>>,
    played: Mutex<Vec<(String, Value)>>,
    port: u16,
}

async fn template() -> Json<Value> {
    let container = json!({ "name": "dosbox", "env": [{ "name": "A", "value": "B" }] });
    Json(json!({ "template": { "spec": { "containers": [container] } } }))
}

/// As the cluster does when its quota lets there be only two.
async fn make_job(
    State(service): State<Arc<StandIn>>,
    Json(job): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let mut jobs = service.jobs.lock().unwrap();
    if jobs.len() == 2 {
        let why = json!({ "message": "exceeded quota: stars-dosbox" });
        return (StatusCode::FORBIDDEN, Json(why));
    }
    jobs.push(job);
    (StatusCode::CREATED, Json(json!({})))
}

/// The pod is up the second time it is asked for.
async fn pods(State(service): State<Arc<StandIn>>) -> Json<Value> {
    let mut played = service.played.lock().unwrap();
    let asked = played.iter().filter(|(what, _)| what == "pods").count();
    played.push(("pods".into(), Value::Null));
    let ready = if asked == 0 { "False" } else { "True" };
    Json(json!({ "items": [{
        "spec": { "containers": [{ "ports": [{ "containerPort": service.port }] }] },
        "status": {
            "podIP": "127.0.0.1",
            "conditions": [{ "type": "Ready", "status": ready }],
        },
    }] }))
}

/// What the pod is asked, if with the key it was made with.
async fn play(
    State(service): State<Arc<StandIn>>,
    Path(what): Path<String>,
    headers: HeaderMap,
    body: String,
) -> Result<Vec<u8>, StatusCode> {
    let jobs = service.jobs.lock().unwrap();
    let job = jobs.last().ok_or(StatusCode::NOT_FOUND)?;
    let settings = &job["spec"]["template"]["spec"]["containers"][0]["env"];
    let key = format!("Bearer {}", settings[1]["value"].as_str().unwrap());
    if headers["authorization"] != key.as_str() {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let body = serde_json::from_str(&body).unwrap_or_default();
    service.played.lock().unwrap().push((what.clone(), body));
    Ok(match what.as_str() {
        "files" => br#"{"GAME.XY":"AQI="}"#.to_vec(),
        _ => b"picture".to_vec(),
    })
}

async fn known() -> Json<Value> {
    let issue = |number: u32, title: &str| {
        json!({
            "number": number,
            "title": title,
            "state": "open",
            "html_url": format!("https://github.com/a/b/issues/{number}"),
            "body": null,
        })
    };
    let mut pull_request = issue(2, "Mend the map");
    pull_request["pull_request"] = json!({});
    Json(json!([issue(1, "The map is upside down"), pull_request]))
}

async fn report(State(service): State<Arc<StandIn>>, Json(issue): Json<Value>) -> Json<Value> {
    let mut reported = service.reported.lock().unwrap();
    reported.push(issue.clone());
    let number = reported.len() + 2;
    Json(json!({
        "number": number,
        "title": issue["title"],
        "state": "open",
        "html_url": format!("https://github.com/a/b/issues/{number}"),
        "body": issue["body"],
    }))
}

async fn respond(
    State(service): State<Arc<StandIn>>,
    Json(request): Json<Value>,
) -> Sse<impl Stream<Item = Result<sse::Event, Infallible>>> {
    service.asked.lock().unwrap().push(request);
    let events = service.answers.lock().unwrap().pop_front().unwrap();
    let events = events
        .into_iter()
        .map(|event| Ok(sse::Event::default().json_data(event).unwrap()));
    // It leaves the connection open, as a slow answer does.
    Sse::new(tokio_stream::iter(events).chain(tokio_stream::pending()))
}

/// A chatbot that gets these answers, with a folder of its own.
async fn chatbot(answers: Vec<Vec<Value>>, questions_a_day: u32) -> (Arc<Chat>, Arc<StandIn>) {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let service = Arc::new(StandIn {
        answers: Mutex::new(answers.into()),
        port: address.port(),
        ..StandIn::default()
    });
    let batch = "/apis/batch/v1/namespaces/games";
    let core = "/api/v1/namespaces/games";
    let app = Router::new()
        .route("/responses", post(respond))
        .route("/repos/a/b/issues", get(known).post(report))
        .route(&format!("{core}/podtemplates/original"), get(template))
        .route(&format!("{batch}/jobs"), post(make_job))
        .route(&format!("{core}/pods"), get(pods))
        .route("/{what}", get(play).post(play));
    let url = format!("http://{address}");
    let app = app.with_state(Arc::clone(&service));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let config = ChatConfig {
        issues: Some(IssuesConfig {
            api: url.clone(),
            repo: "a/b".into(),
            token: "token".into(),
            site: "https://stars.example.com".into(),
        }),
        url,
        key: "key".into(),
        model: "model".into(),
        tier: None,
        questions_a_day,
        dosbox: None,
    };
    let topic = (
        "Minefields".to_string(),
        "They decay each year.".to_string(),
    );
    let folder = std::env::temp_dir().join(format!("stars-chat-{}", random_word(12)));
    let store = Store::open(Place::Folder(folder.clone())).await.unwrap();
    std::fs::write(folder.join("token"), "account\n").unwrap();
    let dosbox = Dosbox::with(
        DosboxConfig {
            namespace: "games".into(),
            template: "original".into(),
        },
        reqwest::Client::builder(),
        config.url.clone(),
        folder.join("token"),
    );
    let chat = Chat::with(
        config,
        Guide::of(vec![topic]),
        Lab::new(Arc::new(Pack::default()), Some(dosbox.unwrap())),
        Arc::new(store),
    );
    (Arc::new(chat.unwrap()), service)
}

fn text(text: &str) -> Value {
    json!({ "type": "response.output_text.delta", "delta": text })
}

fn completed(output: Value) -> Value {
    json!({ "type": "response.completed", "response": { "output": output } })
}

async fn all(mut events: mpsc::Receiver<Event>) -> Vec<Event> {
    let mut all = Vec::new();
    while let Some(event) = timeout(Duration::from_secs(20), events.recv())
        .await
        .unwrap()
    {
        all.push(event);
    }
    all
}

#[tokio::test]
async fn an_answer_reads_the_guide_and_is_kept() {
    let call = json!({
        "type": "function_call",
        "call_id": "1",
        "name": "read_players_guide_topic",
        "arguments": "{\"id\":0}",
    });
    let cited = json!({
        "type": "response.output_text.annotation.added",
        "annotation": {
            "type": "url_citation",
            "title": "Mines",
            "url": "https://starsfaq.com/mines?utm_source=openai&page=2",
        },
    });
    let answers = vec![
        vec![completed(json!([call.clone()]))],
        vec![text("They "), text("decay."), cited, completed(json!([]))],
        vec![text("Slowly."), completed(json!([]))],
    ];
    let (chat, service) = chatbot(answers, 9).await;

    let events = chat
        .ask("ada".into(), None, " How do minefields decay? ")
        .await;
    let events = all(events.unwrap()).await;
    let Event::Started { id, title } = &events[0] else {
        panic!("{:?}", events[0]);
    };
    assert_eq!(title, "How do minefields decay?");
    assert_eq!(events.last(), Some(&Event::Ended(Outcome::Done)));

    let conversation = chat.open("ada", id).await.unwrap();
    let turn = &conversation.turns[0];
    assert_eq!(
        (turn.answer.as_str(), &turn.outcome),
        ("They decay.", &Outcome::Done)
    );
    let sources: Vec<_> = turn.sources.iter().map(|s| s.url.as_deref()).collect();
    assert_eq!(sources, [None, Some("https://starsfaq.com/mines?page=2")]);
    assert_eq!(chat.list("ada").await.unwrap()[0].id, *id);

    // The model was told what the guide says, and is told again what was said before.
    let input = service.asked.lock().unwrap()[1]["input"].clone();
    assert_eq!(input[1], call);
    let read = &input[2]["output"];
    assert!(read.as_str().unwrap().contains("They decay each year."));
    let events = chat.ask("ada".into(), Some(id.clone()), "How fast?").await;
    all(events.unwrap()).await;
    let input = service.asked.lock().unwrap()[2]["input"].clone();
    let said: Vec<_> = (0..3)
        .map(|n| input[n]["content"].as_str().unwrap())
        .collect();
    assert_eq!(
        said,
        ["How do minefields decay?", "They decay.", "How fast?"]
    );

    // It is nobody else's.
    assert!(chat.open("eve", id).await.is_err());
    assert!(chat.delete("eve", id).await.is_err());
    assert!(chat
        .ask("eve".into(), Some(id.clone()), "And?")
        .await
        .is_err());
    chat.delete("ada", id).await.unwrap();
    assert!(chat.open("ada", id).await.is_err());
    assert!(chat.list("ada").await.unwrap().is_empty());
}

#[tokio::test]
async fn an_answer_nobody_listens_to_stops() {
    let answers = vec![vec![text("At first")], vec![completed(json!([]))]];
    let (chat, _) = chatbot(answers, 9).await;
    let mut events = chat
        .ask("ada".into(), None, "Tell me everything.")
        .await
        .unwrap();
    let mut id = None;
    loop {
        match events.recv().await.unwrap() {
            Event::Started { id: of, .. } => id = Some(of),
            Event::Text(_) => break,
            _ => {}
        }
    }
    let id = id.unwrap();
    let elsewhere = chat.open("ada", &id).await.unwrap();
    assert_eq!(elsewhere.turns[0].outcome, Outcome::Elsewhere);

    // The next question waits until it has ended, and leaves what came of it.
    drop(events);
    all(chat
        .ask("ada".into(), Some(id.clone()), "And?")
        .await
        .unwrap())
    .await;
    let turns = chat.open("ada", &id).await.unwrap().turns;
    assert_eq!(turns[0].outcome, Outcome::Stopped);
    assert_eq!(turns[0].answer, "At first");
    assert_eq!(turns[1].outcome, Outcome::Done);
}

fn called(name: &str, arguments: &Value) -> Value {
    json!({
        "type": "function_call",
        "call_id": name,
        "name": name,
        "arguments": arguments.to_string(),
    })
}

#[tokio::test]
async fn a_bug_is_reported_where_everyone_sees_it() {
    let bug = json!({ "title": "The map is empty", "report": "Seen by @ada in 2400." });
    let answers = vec![
        vec![completed(json!([called("list_bug_reports", &json!({}))]))],
        vec![completed(json!([called("report_bug", &bug)]))],
        vec![text("It is reported."), completed(json!([]))],
    ];
    let (chat, service) = chatbot(answers, 9).await;
    let events = chat.ask("ada".into(), None, "The map is empty!").await;
    let events = all(events.unwrap()).await;

    let known = service.asked.lock().unwrap()[1]["input"][2]["output"].clone();
    let known: Value = serde_json::from_str(known.as_str().unwrap()).unwrap();
    assert_eq!(known.as_array().unwrap().len(), 1);
    assert_eq!(known[0]["title"], "The map is upside down");

    let issue = service.reported.lock().unwrap()[0].clone();
    assert_eq!(issue["title"], "The map is empty");
    assert_eq!(issue["labels"], json!(["bug"]));
    let body = issue["body"].as_str().unwrap();
    assert!(body.contains("in 2400.") && body.contains("https://stars.example.com"));
    // It would send a message to someone at GitHub who has that name.
    assert!(!body.contains("@ada"));

    let report = Source {
        title: "#3 The map is empty".into(),
        url: Some("https://github.com/a/b/issues/3".into()),
    };
    assert!(events.contains(&Event::Report(report.clone())));
    let told = service.asked.lock().unwrap()[2]["input"][4]["output"].clone();
    assert!(told.as_str().unwrap().contains("issues/3"));
    let id = &chat.list("ada").await.unwrap()[0].id;
    let turns = chat.open("ada", id).await.unwrap().turns;
    assert_eq!(turns[0].reports, [report]);
}

async fn does(test: &mut Test<'_>, name: &str, arguments: Value) -> Result<String, String> {
    let call = Call::read(name, &arguments.to_string()).unwrap();
    test.call(call).await.map(|shown| shown.words)
}

#[tokio::test]
async fn the_original_runs_in_a_pod_of_the_persons_own() {
    let (chat, service) = chatbot(Vec::new(), 9).await;
    let mut test = chat.lab.test("ada");
    let original = |more: Value| {
        let mut arguments = more;
        arguments["game"] = "original".into();
        arguments
    };
    let early = does(&mut test, "stars_screen", original(json!({}))).await;
    assert!(early.unwrap_err().contains("start_test_stars"));

    let start = original(json!({ "fresh": false }));
    does(&mut test, "start_test_stars", start.clone())
        .await
        .unwrap();
    // It goes on in the pod that is there.
    does(&mut test, "start_test_stars", start).await.unwrap();
    let click = json!({ "x": 5, "y": 6, "button": "left", "double": false });
    does(&mut test, "stars_click", original(click))
        .await
        .unwrap();
    assert_eq!(service.jobs.lock().unwrap().len(), 1);
    let played = service.played.lock().unwrap().clone();
    let last: Vec<&str> = played.iter().map(|(what, _)| what.as_str()).collect();
    assert_eq!(last, ["pods", "pods", "start", "act", "act"]);
    let at = json!({ "x": 5, "y": 6 });
    let action = json!({ "click": { "at": at, "right": false, "double": false } });
    assert_eq!(played[4].1, action);

    // Nothing was started in the rebuild, so it has no files to give.
    let nothing = does(&mut test, "take_game_files", original(json!({}))).await;
    assert!(nothing.is_err());
    // The other way round there are some.
    let taken = does(&mut test, "take_game_files", json!({ "game": "rebuild" })).await;
    assert!(taken.unwrap().contains("GAME.XY"));
    // The tests of someone else are not these, and there may be no third pod.
    drop(test);
    for (who, fits) in [("bob", true), ("eve", false)] {
        let mut test = chat.lab.test(who);
        let start = original(json!({ "fresh": true }));
        let started = does(&mut test, "start_test_stars", start).await;
        assert_eq!(started.is_ok(), fits, "{started:?}");
    }
}

#[tokio::test]
async fn a_pod_that_is_gone_is_replaced() {
    let (chat, service) = chatbot(Vec::new(), 9).await;
    let mut test = chat.lab.test("ada");
    let start = json!({ "fresh": false, "game": "original" });
    does(&mut test, "start_test_stars", start.clone())
        .await
        .unwrap();
    // Another one has its address now, which knows another key.
    let settings = "/spec/template/spec/containers/0/env/1/value";
    let mut jobs = service.jobs.lock().unwrap().clone();
    *jobs[0].pointer_mut(settings).unwrap() = "another".into();
    *service.jobs.lock().unwrap() = jobs;
    let look = json!({ "game": "original" });
    let gone = does(&mut test, "stars_screen", look.clone()).await;
    assert!(gone.unwrap_err().contains("has closed"));
    let again = does(&mut test, "stars_screen", look).await;
    assert!(again.unwrap_err().contains("Start it first"));
    does(&mut test, "start_test_stars", start).await.unwrap();
    assert_eq!(service.jobs.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_day_has_only_so_many_reports() {
    let bug = called("report_bug", &json!({ "title": "A", "report": "B" }));
    let answers = vec![
        vec![completed(json!(vec![bug; 7]))],
        vec![completed(json!([]))],
    ];
    let (chat, service) = chatbot(answers, 9).await;
    all(chat.ask("ada".into(), None, "Bugs!").await.unwrap()).await;
    assert_eq!(service.reported.lock().unwrap().len(), 5);
}

#[tokio::test]
async fn a_day_has_only_so_many_questions() {
    let answers = vec![vec![completed(json!([]))]; 2];
    let (chat, _) = chatbot(answers, 1).await;
    all(chat.ask("ada".into(), None, "One?").await.unwrap()).await;
    assert!(chat.ask("ada".into(), None, "Two?").await.is_err());
    all(chat.ask("bob".into(), None, "One?").await.unwrap()).await;
}
