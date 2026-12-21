//! The HTTP side of the API: routing like `ApiV1HttpHandler` and subscriptions like `EventSender`.

use std::collections::HashMap;
use std::io::{self, Cursor, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

use oxeye_core::model::input_data::Hotkey;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

use super::control::{self, action_hotkey, ApiCommand, Control};
use super::queries::Query;
use super::snapshot::ApiSnapshot;

struct Subscribers {
    last_sent: String,
    senders: Vec<Sender<Vec<u8>>>,
}

struct Hub {
    /// The newest snapshot handled so far; a first subscription to a query starts from it so that it never sees a
    /// state older than the events still queued.
    live: Arc<ApiSnapshot>,
    by_query: HashMap<Query, Subscribers>,
}

impl Hub {
    /// `EventSender.addSubscriber`: the new subscriber first gets the last event sent to the query's subscribers.
    fn subscribe(&mut self, query: Query, version: &str) -> Option<Receiver<Vec<u8>>> {
        if !self.by_query.contains_key(&query) {
            let last_sent = query.get(&self.live, version)?;
            self.by_query.insert(query, Subscribers { last_sent, senders: Vec::new() });
        }
        let subscribers = self.by_query.get_mut(&query).expect("just inserted");
        let (sender, receiver) = mpsc::channel();
        sender.send(sse_event(&subscribers.last_sent)).expect("receiver is alive");
        subscribers.senders.push(sender);
        Some(receiver)
    }

    /// `EventSender.onDomainModelUpdated`: only queries whose output changed send an event. Java fires it only when
    /// the domain model was modified, not for changes of derived state caused by preferences, so `notify` says whether
    /// this snapshot comes with such a modification.
    fn dispatch(&mut self, snapshot: Arc<ApiSnapshot>, notify: bool, version: &str) {
        self.live = snapshot.clone();
        if !notify {
            return;
        }
        for (query, subscribers) in &mut self.by_query {
            let Some(rendered) = query.get(&snapshot, version) else { continue };
            if rendered == subscribers.last_sent {
                continue;
            }
            let event = sse_event(&rendered);
            subscribers.last_sent = rendered;
            subscribers.senders.retain(|sender| sender.send(event.clone()).is_ok());
        }
        self.by_query.retain(|_, subscribers| !subscribers.senders.is_empty());
    }
}

fn sse_event(data: &str) -> Vec<u8> {
    format!("data: {data}\n\n").into_bytes()
}

struct Shared {
    control: Option<Control>,
    version: String,
    snapshot: Mutex<Arc<ApiSnapshot>>,
    hub: Mutex<Hub>,
}

impl Shared {
    fn current(&self) -> Arc<ApiSnapshot> {
        self.snapshot.lock().expect("snapshot lock").clone()
    }
}

/// A running API server. Dropping it stops the server and ends all event streams.
pub struct ApiServer {
    shared: Arc<Shared>,
    server: Option<Arc<Server>>,
    wake: Option<Sender<(Arc<ApiSnapshot>, bool)>>,
    threads: Vec<JoinHandle<()>>,
    addr: SocketAddr,
}

impl ApiServer {
    /// Listens on all interfaces, like Java's `new InetSocketAddress(port)`. Port 0 picks a free port.
    pub fn start(port: u16, version: &str, snapshot: ApiSnapshot) -> io::Result<Self> {
        Self::start_with_control(port, version, snapshot, None)
    }

    /// Like [`start`](Self::start), also serving the control endpoints while `control` allows it.
    pub fn start_with_control(
        port: u16,
        version: &str,
        snapshot: ApiSnapshot,
        control: Option<Control>,
    ) -> io::Result<Self> {
        Self::start_on(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port, version, snapshot, control)
    }

    /// Like [`start_with_control`](Self::start_with_control) on one address, such as loopback only.
    pub fn start_on(
        ip: IpAddr,
        port: u16,
        version: &str,
        snapshot: ApiSnapshot,
        control: Option<Control>,
    ) -> io::Result<Self> {
        let server = Server::http((ip, port)).map_err(|e| io::Error::other(e.to_string()))?;
        let addr = server.server_addr().to_ip().expect("tcp listener");
        let server = Arc::new(server);
        let snapshot = Arc::new(snapshot);
        let shared = Arc::new(Shared {
            control,
            version: version.to_owned(),
            snapshot: Mutex::new(snapshot.clone()),
            hub: Mutex::new(Hub { live: snapshot, by_query: HashMap::new() }),
        });

        let (wake, wake_receiver) = mpsc::channel::<(Arc<ApiSnapshot>, bool)>();
        let dispatcher = {
            let shared = shared.clone();
            thread::Builder::new().name("api-events".into()).spawn(move || {
                for (snapshot, notify) in wake_receiver {
                    shared.hub.lock().expect("hub lock").dispatch(snapshot, notify, &shared.version);
                }
            })?
        };
        let acceptor = {
            let (shared, server) = (shared.clone(), server.clone());
            thread::Builder::new().name("api-http".into()).spawn(move || {
                for request in server.incoming_requests() {
                    if has_body(&request) {
                        // Reading or discarding a body blocks for as long as the client withholds it.
                        let shared = shared.clone();
                        let spawned = thread::Builder::new().name("api-body".into()).spawn(move || {
                            handle(&shared, request);
                        });
                        drop(spawned);
                    } else {
                        handle(&shared, request);
                    }
                }
            })?
        };
        Ok(Self { shared, server: Some(server), wake: Some(wake), threads: vec![dispatcher, acceptor], addr })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Replaces the snapshot the queries render from. With `notify` (the domain model was modified, as in Java) the
    /// changed results are also pushed to the subscribers.
    pub fn publish(&self, snapshot: ApiSnapshot, notify: bool) {
        let snapshot = Arc::new(snapshot);
        *self.shared.snapshot.lock().expect("snapshot lock") = snapshot.clone();
        if let Some(wake) = &self.wake {
            let _ = wake.send((snapshot, notify));
        }
    }
}

impl Drop for ApiServer {
    fn drop(&mut self) {
        // Dropping the senders ends every event stream's writer thread.
        self.shared.hub.lock().expect("hub lock").by_query.clear();
        self.wake = None;
        if let Some(server) = &self.server {
            server.unblock();
        }
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
        // tiny_http wakes its accept loop by connecting to the listen address, which Windows refuses for 0.0.0.0,
        // leaving the port open. Wake it through loopback until the listener is gone.
        self.server = None;
        let loopback = SocketAddr::from((Ipv4Addr::LOCALHOST, self.addr.port()));
        for _ in 0..100 {
            if TcpStream::connect_timeout(&loopback, Duration::from_millis(50)).is_err() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

enum Route {
    NoContext,
    BadRequest,
    Action(Hotkey),
    InputKeys,
    InputClipboard,
    Query(Query),
    Events(Query),
}

fn route(url: &str) -> Route {
    let raw_path = url.split(['?', '#']).next().unwrap_or("");
    let path = percent_decode(raw_path);
    // The JDK matches the "/api/v1" context on whole path segments.
    let Some(rest) = path.strip_prefix("/api/v1").filter(|r| r.is_empty() || r.starts_with('/')) else {
        return Route::NoContext;
    };
    let segments: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    match segments.as_slice() {
        ["action", name] => return action_hotkey(name).map_or(Route::BadRequest, Route::Action),
        ["input-keys"] => return Route::InputKeys,
        ["input-clipboard"] => return Route::InputClipboard,
        _ => {}
    }
    let Some(query) = segments.first().and_then(|s| Query::from_path_segment(s)) else { return Route::BadRequest };
    match segments.len() {
        1 => Route::Query(query),
        2 if query.supports_subscriptions() && segments[1] == "events" => Route::Events(query),
        _ => Route::BadRequest,
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn has_body(request: &Request) -> bool {
    request.body_length().is_some_and(|length| length > 0)
        || request.headers().iter().any(|h| h.field.equiv("Transfer-Encoding"))
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("valid header")
}

/// Answers a control request, running `command` when it is allowed. `plain` is the success body.
fn respond_to_control(
    shared: &Shared,
    mut request: Request,
    plain: &str,
    command: impl FnOnce(&str) -> Option<Vec<ApiCommand>>,
) {
    if let Err(refusal) = control::authorize(shared.control.as_ref(), &request) {
        let _ = request.respond(Response::from_string(refusal.message()).with_status_code(403));
        return;
    }
    let mut body = String::new();
    let limit = (control::MAX_BODY_BYTES + 1) as u64;
    if request.as_reader().take(limit).read_to_string(&mut body).is_err() || body.len() > control::MAX_BODY_BYTES {
        let _ = request.respond(Response::from_string("Unreadable or too large request body").with_status_code(400));
        return;
    }
    let Some(commands) = command(&body) else {
        let _ = request.respond(Response::from_string("Invalid request body").with_status_code(400));
        return;
    };
    if let Some(control) = &shared.control {
        for command in commands {
            (control.handler)(command);
        }
    }
    let _ = request.respond(Response::from_string(plain));
}

fn handle(shared: &Arc<Shared>, request: Request) {
    match route(request.url()) {
        // A GET can be sent by any web page (an image tag carries no Origin), so control is POST only.
        Route::Action(_) | Route::InputKeys | Route::InputClipboard if *request.method() != Method::Post => {
            let response =
                Response::from_string("Method Not Allowed").with_status_code(405).with_header(header("Allow", "POST"));
            let _ = request.respond(response);
        }
        Route::Action(hotkey) => {
            respond_to_control(shared, request, "success", |_| Some(vec![ApiCommand::Hotkey(hotkey)]));
        }
        Route::InputKeys => respond_to_control(shared, request, "success", |body| {
            Some(control::parse_input_keys(body)?.into_iter().map(ApiCommand::Hotkey).collect())
        }),
        Route::InputClipboard => respond_to_control(shared, request, "copied", |body| {
            Some(vec![ApiCommand::Clipboard(body.chars().take(control::MAX_CLIPBOARD_CHARS).collect())])
        }),
        Route::NoContext => {
            let body = "<h1>404 Not Found</h1>No context found for request";
            let response =
                Response::from_string(body).with_status_code(404).with_header(header("Content-Type", "text/html"));
            let _ = request.respond(response);
        }
        Route::BadRequest => {
            // Java answers with a chunked, empty body.
            let _ = request.respond(Response::new(StatusCode(400), Vec::new(), io::empty(), None, None));
        }
        Route::Query(query) => {
            let snapshot = shared.current();
            // Java throws on a non-finite number and the JDK drops the exchange; the unanswered request becomes a 500.
            let Some(body) = query.get(&snapshot, &shared.version) else { return };
            let response = Response::new(
                StatusCode(200),
                vec![header("Access-Control-Allow-Origin", "*")],
                Cursor::new(body.into_bytes()),
                None,
                None,
            );
            let _ = request.respond(response);
        }
        Route::Events(query) => {
            let receiver = shared.hub.lock().expect("hub lock").subscribe(query, &shared.version);
            let Some(receiver) = receiver else { return };
            let spawned = thread::Builder::new().name("api-sse".into()).spawn(move || {
                let _ = stream_events(request, receiver);
            });
            drop(spawned);
        }
    }
}

/// Writes the response head and then one chunk per event until the client goes away or the server stops.
fn stream_events(request: Request, events: Receiver<Vec<u8>>) -> io::Result<()> {
    let mut writer = request.into_writer();
    write!(
        writer,
        "HTTP/1.1 200 OK\r\nDate: {}\r\nContent-Type: text/event-stream\r\nConnection: keep-alive\r\n\
         Transfer-Encoding: chunked\r\nAccess-Control-Allow-Origin: *\r\n\r\n",
        http_date(SystemTime::now())
    )?;
    writer.flush()?;
    for event in events {
        write!(writer, "{:x}\r\n", event.len())?;
        writer.write_all(&event)?;
        writer.write_all(b"\r\n")?;
        writer.flush()?;
    }
    writer.write_all(b"0\r\n\r\n")?;
    writer.flush()
}

/// IMF-fixdate, e.g. `Sun, 06 Nov 1994 08:49:37 GMT`.
fn http_date(time: SystemTime) -> String {
    let secs = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970-01-01 to civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} GMT",
        DAYS[days.rem_euclid(7) as usize],
        day,
        MONTHS[(month - 1) as usize],
        year,
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}
