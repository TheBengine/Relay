//! Which of several TURN stations suits this connection best.
//!
//! Each is asked a few times for our own address (STUN, RFC 8489), as browsers do
//! before a call. That needs no sign-in and is so little that no station minds.
//! It shows our own way to a station, not the friend's.
use std::{
    collections::HashMap,
    hash::{BuildHasher, Hasher, RandomState},
    net::{ToSocketAddrs, UdpSocket},
    time::{Duration, Instant},
};

const QUESTIONS: usize = 12;
const EVERY: Duration = Duration::from_millis(50);
/// How long the last answers may take.
const PATIENCE: Duration = Duration::from_millis(400);
/// A lost answer weighs as much as this many milliseconds of delay.
const LOST_MS: f64 = 10.0;
/// An earlier station stays the choice when a later one is not better by more.
const ALIKE_MS: f64 = 3.0;

/// The best of these `host:port`, earlier ones first when they are alike. A
/// single one is not asked. One that has just `failed` is left out while there is
/// another. None when no station answers. Blocks for a second.
pub fn best(stations: &[String], failed: Option<&str>) -> Option<String> {
    let others: Vec<String> = stations.iter().filter(|station| Some(station.as_str()) != failed).cloned().collect();
    let stations = if others.is_empty() { stations } else { &others };
    if let [only] = stations {
        return Some(only.clone());
    }
    let marks: Vec<Option<f64>> = std::thread::scope(|scope| {
        let asking: Vec<_> = stations.iter().map(|station| scope.spawn(|| mark(&ask(station).unwrap_or_default()))).collect();
        asking.into_iter().map(|asking| asking.join().ok().flatten()).collect()
    });
    choose(&marks).map(|at| stations[at].clone())
}

fn choose(marks: &[Option<f64>]) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (at, mark) in marks.iter().enumerate() {
        let Some(mark) = *mark else { continue };
        if best.is_none_or(|(_, before)| mark + ALIKE_MS < before) {
            best = Some((at, mark));
        }
    }
    best.map(|(at, _)| at)
}

/// Milliseconds of delay, and more for unsteady and lost answers: less is better.
/// None for a station which leaves half of the questions open.
fn mark(answers: &[f64]) -> Option<f64> {
    if answers.len() * 2 <= QUESTIONS {
        return None;
    }
    let mut sorted = answers.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted[sorted.len() / 2];
    let unsteady = sorted.iter().map(|delay| (delay - middle).abs()).sum::<f64>() / sorted.len() as f64;
    Some(middle + 2.0 * unsteady + LOST_MS * (QUESTIONS - answers.len()) as f64)
}

/// The delays of the answers in milliseconds.
fn ask(station: &str) -> std::io::Result<Vec<f64>> {
    let to = station.to_socket_addrs()?.find(|address| address.is_ipv4()).ok_or(std::io::ErrorKind::NotFound)?;
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect(to)?;
    let (mut open, mut delays) = (HashMap::new(), Vec::new());
    let begin = Instant::now();
    let end = begin + EVERY * (QUESTIONS as u32 - 1) + PATIENCE;
    let mut asked = 0;
    let mut answer = [0; 1500];
    while delays.len() < QUESTIONS {
        let now = Instant::now();
        if now >= end {
            break;
        }
        let next = begin + EVERY * asked as u32;
        if asked < QUESTIONS && now >= next {
            let mut question = vec![0, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42];
            question.extend_from_slice(&RandomState::new().build_hasher().finish().to_ne_bytes());
            question.extend_from_slice(&(asked as u32).to_ne_bytes());
            open.insert(question[8..].to_vec(), Instant::now());
            // Refused by the system: lost, as anywhere on the way.
            let _ = socket.send(&question);
            asked += 1;
            continue;
        }
        let until = if asked < QUESTIONS { next } else { end };
        socket.set_read_timeout(Some(until.saturating_duration_since(now).max(Duration::from_millis(1))))?;
        // Windows reports an unreachable station here; it stays without an answer.
        let Ok(size) = socket.recv(&mut answer) else { continue };
        if size >= 20 && answer[..2] == [1, 1] {
            if let Some(sent) = open.remove(&answer[8..20]) {
                delays.push(sent.elapsed().as_secs_f64() * 1000.0);
            }
        }
    }
    Ok(delays)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers after `delay` milliseconds, or never.
    fn station(delay: u64, silent: bool) -> String {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let address = socket.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            let mut packet = [0; 100];
            while let Ok((size, from)) = socket.recv_from(&mut packet) {
                if silent {
                    continue;
                }
                std::thread::sleep(Duration::from_millis(delay));
                packet[..2].copy_from_slice(&[1, 1]);
                let _ = socket.send_to(&packet[..size], from);
            }
        });
        address
    }

    #[test]
    fn the_quicker_station_is_chosen_and_a_silent_one_never() {
        let (slow, quick, silent) = (station(30, false), station(0, false), station(0, true));
        assert_eq!(best(&[slow.clone(), quick.clone()], None), Some(quick.clone()));
        assert_eq!(best(&[quick.clone(), slow.clone()], None), Some(quick));
        assert_eq!(best(&[silent.clone(), slow.clone()], None), Some(slow));
        assert_eq!(best(&[silent.clone(), silent.clone()], None), None);
        assert_eq!(best(&[], None), None);
        // There is no choice, so nothing is measured.
        assert_eq!(best(std::slice::from_ref(&silent), Some(&silent)), Some(silent.clone()));
        assert_eq!(best(&["a:1".into(), silent.clone()], Some("a:1")), Some(silent));
    }

    #[test]
    fn lost_and_unsteady_answers_count_against_a_station() {
        let steady = mark(&[22.0; 12]).unwrap();
        assert_eq!(steady, 22.0);
        assert!(mark(&[11.0; 12]).unwrap() < steady);
        assert!(mark(&[11.0; 9]).unwrap() > steady, "three of twelve lost");
        let unsteady: Vec<f64> = (0..12).map(|at| if at % 2 == 0 { 5.0 } else { 25.0 }).collect();
        assert!(mark(&unsteady).unwrap() > steady);
        assert_eq!(mark(&[1.0; 6]), None);
        assert_eq!(choose(&[Some(12.0), Some(10.0)]), Some(0), "alike: the first");
        assert_eq!(choose(&[Some(22.0), Some(11.0)]), Some(1));
        assert_eq!(choose(&[None, Some(90.0)]), Some(1));
        assert_eq!(choose(&[None, None]), None);
    }
}
