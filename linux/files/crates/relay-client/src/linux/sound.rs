//! The desktop's sound server (PulseAudio, or PipeWire in its place): when its
//! devices change, and the volume of other programs during a call.
use libpulse_binding::{
    callbacks::ListResult,
    context::{
        subscribe::{Facility, InterestMaskSet, Operation},
        Context, FlagSet, State,
    },
    mainloop::standard::Mainloop,
    time::MicroSeconds,
    volume::{ChannelVolumes, Volume},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

struct Server {
    context: Context,
    mainloop: Mainloop,
}

impl Server {
    fn open() -> Option<Self> {
        let mainloop = Mainloop::new()?;
        let mut context = Context::new(&mainloop, "Relay")?;
        context.connect(None, FlagSet::NOAUTOSPAWN, None).ok()?;
        let mut this = Self { context, mainloop };
        let deadline = Instant::now() + Duration::from_secs(5);
        while this.context.get_state() != State::Ready {
            if Instant::now() > deadline || !this.turn(Duration::from_millis(50)) {
                return None;
            }
        }
        Some(this)
    }

    /// False when the connection has ended.
    fn turn(&mut self, limit: Duration) -> bool {
        self.mainloop.prepare(Some(MicroSeconds(limit.as_micros() as u64))).is_ok()
            && self.mainloop.poll().is_ok()
            && self.mainloop.dispatch().is_ok()
            && !matches!(self.context.get_state(), State::Failed | State::Terminated)
    }
}

pub(crate) enum Changed {
    /// A device came or went.
    Devices,
    /// Something about the server itself, such as its default device.
    Server,
}

/// Tells of each change until it is dropped.
pub(crate) struct Watch(Arc<AtomicBool>);

impl Watch {
    pub(crate) fn start(changed: impl Fn(Changed) + Send + 'static) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        thread::Builder::new()
            .name("relay-sound-devices".into())
            .spawn(move || {
                let changed = Rc::new(changed);
                let mut before = false;
                while !stopped.load(Ordering::Acquire) {
                    if let Some(mut server) = Server::open() {
                        if before {
                            // The sound server was started again.
                            changed(Changed::Devices);
                        }
                        before = true;
                        let tell = changed.clone();
                        server.context.set_subscribe_callback(Some(Box::new(move |facility, operation, _| {
                            match (facility, operation) {
                                (Some(Facility::Server), _) => tell(Changed::Server),
                                (Some(Facility::Sink | Facility::Source), Some(Operation::New | Operation::Removed)) => {
                                    tell(Changed::Devices)
                                }
                                _ => {}
                            }
                        })));
                        server.context.subscribe(InterestMaskSet::SINK | InterestMaskSet::SOURCE | InterestMaskSet::SERVER, |_| {});
                        while !stopped.load(Ordering::Acquire) && server.turn(Duration::from_millis(500)) {}
                        server.context.set_subscribe_callback(None);
                    }
                    if !stopped.load(Ordering::Acquire) {
                        thread::sleep(Duration::from_secs(1));
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Self(stop))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// One stream of another program.
struct Playing {
    index: u32,
    volume: ChannelVolumes,
}

/// What Relay did to a stream.
struct Lowered {
    original: ChannelVolumes,
    written: ChannelVolumes,
    /// The person has set it since, so it is theirs.
    theirs: bool,
}

fn share(volume: &ChannelVolumes, fraction: f32) -> ChannelVolumes {
    let mut lowered = *volume;
    for one in lowered.get_mut() {
        *one = Volume((f64::from(one.0) * f64::from(fraction)).round() as u32);
    }
    lowered
}

fn others(server: &mut Server) -> Option<Vec<Playing>> {
    let answer = Rc::new(RefCell::new(None));
    let given = answer.clone();
    let found = RefCell::new(Vec::new());
    let own = std::process::id().to_string();
    server.context.introspect().get_sink_input_info_list(move |list| match list {
        ListResult::Item(input) => {
            let process = input.proplist.get_str("application.process.id");
            // A stream without a program is the server's own.
            if input.has_volume && input.volume_writable && process.is_some_and(|process| process != own) {
                found.borrow_mut().push(Playing { index: input.index, volume: input.volume });
            }
        }
        _ => *given.borrow_mut() = Some(found.take()),
    });
    let deadline = Instant::now() + Duration::from_secs(1);
    while answer.borrow().is_none() {
        if Instant::now() > deadline || !server.turn(Duration::from_millis(20)) {
            return None;
        }
    }
    let list = answer.borrow_mut().take();
    list
}

fn write(server: &mut Server, index: u32, volume: &ChannelVolumes) {
    server.context.introspect().set_sink_input_volume(index, volume, None);
}

fn step(server: &mut Server, lowered: &mut HashMap<u32, Lowered>, fraction: Option<f32>) -> bool {
    let Some(playing) = others(server) else { return false };
    lowered.retain(|index, _| playing.iter().any(|stream| stream.index == *index));
    for stream in playing {
        match (fraction, lowered.get_mut(&stream.index)) {
            (Some(fraction), known) => {
                let known = match known {
                    Some(known) => known,
                    None => lowered.entry(stream.index).or_insert(Lowered {
                        original: stream.volume,
                        written: stream.volume,
                        theirs: false,
                    }),
                };
                known.theirs |= stream.volume != known.written;
                let target = share(&known.original, fraction);
                if !known.theirs && target != known.written {
                    write(server, stream.index, &target);
                    known.written = target;
                }
            }
            (None, Some(known)) => {
                if !known.theirs && stream.volume == known.written {
                    write(server, stream.index, &known.original);
                }
            }
            (None, None) => {}
        }
    }
    if fraction.is_none() {
        lowered.clear();
    }
    // What was written goes out before the connection can be closed.
    server.turn(Duration::ZERO)
}

fn duck(orders: mpsc::Receiver<(bool, f32)>) {
    let mut server = None;
    let mut lowered = HashMap::new();
    let mut fraction = None;
    loop {
        match orders.recv_timeout(Duration::from_millis(if lowered.is_empty() && fraction.is_none() { 1000 } else { 100 })) {
            Ok((active, volume)) => fraction = active.then_some(volume),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if fraction.is_none() && lowered.is_empty() {
            server = None;
            continue;
        }
        if server.is_none() {
            server = Server::open();
        }
        if !server.as_mut().is_some_and(|server| step(server, &mut lowered, fraction)) {
            // A new sound server starts with new streams.
            server = None;
            lowered.clear();
        }
    }
    if let (Some(server), false) = (server.as_mut(), lowered.is_empty()) {
        step(server, &mut lowered, None);
        server.turn(Duration::from_millis(50));
    }
}

/// Lowers other programs during a call. Each stream gets its volume back when
/// it is over, unless the person changed it meanwhile.
pub(crate) struct Ducker {
    orders: Option<mpsc::SyncSender<(bool, f32)>>,
    owner: Option<thread::JoinHandle<()>>,
    last: Option<(bool, f32)>,
}

impl Ducker {
    pub(crate) fn new() -> Self {
        let (orders, given) = mpsc::sync_channel(1);
        let owner = thread::Builder::new().name("relay-other-sound".into()).spawn(move || duck(given)).ok();
        Self { orders: Some(orders), owner, last: None }
    }

    pub(crate) fn set(&mut self, active: bool, volume: f32) {
        let order = (active, volume.clamp(0.0, 1.0));
        if self.last != Some(order) && self.orders.as_ref().is_some_and(|orders| orders.try_send(order).is_ok()) {
            self.last = Some(order);
        }
    }
}

impl Drop for Ducker {
    fn drop(&mut self) {
        self.orders.take();
        if let Some(owner) = self.owner.take() {
            let _ = owner.join();
        }
    }
}

/// Asks the system to run this thread before others, as sound programs do.
/// Without the service that allows it the thread runs as it did.
pub(crate) fn hurry() {
    // SAFETY: the number of this thread.
    let thread = unsafe { libc::syscall(libc::SYS_gettid) } as u64;
    // Elsewhere: the answer can take a while.
    let _ = thread::Builder::new().name("relay-priority".into()).spawn(move || {
        let Ok(connection) = zbus::blocking::Connection::system() else { return };
        let _ = connection.call_method(
            Some("org.freedesktop.RealtimeKit1"),
            "/org/freedesktop/RealtimeKit1",
            Some("org.freedesktop.RealtimeKit1"),
            "MakeThreadHighPriority",
            &(thread, -11i32),
        );
    });
}
