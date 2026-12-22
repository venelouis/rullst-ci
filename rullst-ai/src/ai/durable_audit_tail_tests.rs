//! An unfinished append is removed on request; any other defect is refused.
use super::*;
use crate::ai::durable_audit::DurableAuditLog;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Note(String);

impl DurableAuditRecord for Note {
    const MAGIC: &'static [u8] = b"TEST-TAIL-V1\n";

    fn validate(&self) -> Result<(), &'static str> {
        Ok(())
    }
}

fn note(text: &str) -> Note {
    Note(text.to_string())
}

/// A fresh path under the temporary directory; the caller removes it.
fn scratch() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("rullst-ai-durable-tail-{}-{next}", std::process::id());
    std::env::temp_dir().join(name)
}

/// The bytes of a trail holding `texts`.
fn file_with(texts: &[&str]) -> Vec<u8> {
    let path = scratch();
    let log = DurableAuditLog::<Note>::try_open(&path).expect("open");
    for text in texts {
        log.append(note(text)).expect("append");
    }
    drop(log);
    let bytes = std::fs::read(&path).expect("read");
    std::fs::remove_file(&path).expect("remove");
    bytes
}

#[test]
fn a_trail_opens_again_after_a_crash_cut_its_last_append_short() {
    let one = file_with(&["first"]);
    let two = file_with(&["first", "second"]);
    let mut torn: Vec<Vec<u8>> = (one.len() + 1..two.len() - 1)
        .map(|length| two[..length].to_vec())
        .collect();
    let mut zeros = one.clone();
    zeros.resize(one.len() + 100, 0);
    let mut both = two[..two.len() - 5].to_vec();
    both.resize(two.len() + 7, 0);
    torn.extend([zeros, both]);

    for bytes in torn {
        let path = scratch();
        std::fs::write(&path, &bytes).expect("write");
        assert!(matches!(
            DurableAuditLog::<Note>::try_open(&path),
            Err(DurableAuditError::CorruptRecord { record: 2, .. })
        ));
        let discarded = (bytes.len() - one.len()) as u64;
        assert_eq!(discard_torn_tail::<Note>(&path), Ok(discarded));
        assert_eq!(discard_torn_tail::<Note>(&path), Ok(0));
        let log = DurableAuditLog::<Note>::try_open(&path).expect("reopen");
        log.append(note("third")).expect("append");
        assert_eq!(
            log.entries().expect("entries"),
            [note("first"), note("third")]
        );
        drop(log);
        std::fs::remove_file(&path).expect("remove");
    }
}

#[test]
fn a_file_whose_creation_was_interrupted_starts_empty() {
    for bytes in [&b"TEST-"[..], b"TEST-TAIL-V1", b"TES\0\0\0", b"\0\0"] {
        let path = scratch();
        std::fs::write(&path, bytes).expect("write");
        assert!(DurableAuditLog::<Note>::try_open(&path).is_err());
        assert_eq!(
            discard_torn_tail::<Note>(&path),
            Ok(bytes.len() as u64),
            "{bytes:?}"
        );
        assert!(DurableAuditLog::<Note>::try_open(&path).is_ok());
        std::fs::remove_file(&path).expect("remove");
    }
    // Neither a missing nor an empty file has a tail.
    let path = scratch();
    assert_eq!(discard_torn_tail::<Note>(&path), Ok(0));
    assert!(!path.exists());
    std::fs::write(&path, b"").expect("write");
    assert_eq!(discard_torn_tail::<Note>(&path), Ok(0));
    std::fs::remove_file(&path).expect("remove");
}

#[test]
fn any_other_defect_is_refused_and_the_file_is_left_alone() {
    let mut damaged = file_with(&["first", "second"]);
    let at = Note::MAGIC.len() + 76;
    damaged[at] ^= 1;
    damaged.extend(b"0000");
    let mut hole = file_with(&["first"]);
    let end = hole.len();
    hole.resize(end + 40, 0);
    hole.extend(&file_with(&["first", "second"])[end..]);
    let foreign = b"notes that are not an audit trail".to_vec();
    let nearly = b"TESX\0\0".to_vec();
    let foreign_line = b"another format\nmore".to_vec();

    for (bytes, record) in [
        (damaged, 1),
        (hole, 2),
        (foreign, 0),
        (nearly, 0),
        (foreign_line, 0),
    ] {
        let path = scratch();
        std::fs::write(&path, &bytes).expect("write");
        assert!(
            matches!(
                discard_torn_tail::<Note>(&path),
                Err(DurableAuditError::CorruptRecord { record: found, .. }) if found == record
            ),
            "record {record}"
        );
        assert_eq!(std::fs::read(&path).expect("read"), bytes);
        std::fs::remove_file(&path).expect("remove");
    }
    assert_eq!(
        discard_torn_tail::<Note>(&std::env::temp_dir()),
        Err(DurableAuditError::UnsafeFileType)
    );
}

/// A file that exists but cannot be opened is an error, not a missing file.
#[test]
fn a_read_only_file_is_reported() {
    let path = scratch();
    std::fs::write(&path, b"TEST-").expect("write");
    let original = std::fs::metadata(&path).expect("metadata").permissions();
    let mut read_only = original.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&path, read_only).expect("read-only");
    assert_eq!(
        discard_torn_tail::<Note>(&path),
        Err(DurableAuditError::Io {
            operation: "open",
            kind: ErrorKind::PermissionDenied,
        })
    );
    std::fs::set_permissions(&path, original).expect("writable");
    std::fs::remove_file(&path).expect("remove");
}

#[test]
fn a_file_over_the_ceiling_is_refused() {
    let path = scratch();
    // Closed each time: on Windows an open writer keeps the repair out.
    let resize = |length| {
        let file = File::create(&path).expect("create");
        file.set_len(length).expect("resize");
    };
    resize(MAX_AI_AUDIT_BYTES + 1);
    assert_eq!(
        discard_torn_tail::<Note>(&path),
        Err(DurableAuditError::CapacityExceeded)
    );
    // At the ceiling it is read, and is no audit file.
    resize(MAX_AI_AUDIT_BYTES);
    assert!(matches!(
        discard_torn_tail::<Note>(&path),
        Err(DurableAuditError::CorruptRecord { record: 0, .. })
    ));
    std::fs::remove_file(&path).expect("remove");
}

/// Runs the repair on a file of `bytes` and returns its result and the file.
fn repaired(bytes: &[u8]) -> (Result<u64, DurableAuditError>, Vec<u8>) {
    let path = scratch();
    std::fs::write(&path, bytes).expect("write");
    let result = discard_torn_tail::<Note>(&path);
    let left = std::fs::read(&path).expect("read");
    std::fs::remove_file(&path).expect("remove");
    (result, left)
}

#[test]
fn an_intact_last_record_gets_its_newline_back() {
    let whole = file_with(&["first", "second"]);
    let without = &whole[..whole.len() - 1];
    assert_eq!(repaired(without), (Ok(0), whole.clone()));
    for (rest, removed) in [(&b" "[..], 0), (b"\0", 0), (b"\0\0\0\0", 3)] {
        let bytes = [without, rest].concat();
        assert_eq!(repaired(&bytes), (Ok(removed), whole.clone()), "{rest:?}");
    }
    // More than its newline differs: that is not one cut append.
    for rest in [&b"  "[..], b"x\0"] {
        let bytes = [without, rest].concat();
        assert_eq!(
            repaired(&bytes),
            (Err(not_unfinished(2)), bytes),
            "{rest:?}"
        );
    }
}

fn not_unfinished(record: usize) -> DurableAuditError {
    corrupt(record, "not an unfinished record")
}

#[test]
fn an_end_that_no_cut_append_leaves_is_refused() {
    let one = file_with(&["first"]);
    let frame = file_with(&["first", "sécond"])[one.len()..].to_vec();
    let changed = |index: usize, byte: u8, length: usize| {
        let mut frame = frame.clone();
        frame[index] = byte;
        frame.truncate(length);
        frame
    };
    let full = frame.len() - 1;
    let cases = [
        vec![b'x'; 1_000_000],
        b"notes".to_vec(),
        // Both separators and the digits of the length and the digest.
        changed(8, b'0', 9),
        changed(73, b'0', 74),
        changed(0, b'F', 8),
        changed(40, b'g', 60),
        // A length no record has, and one that the text already passed.
        b"00004001".to_vec(),
        changed(7, b'1', full),
        // A whole record with another text, or text no record contains.
        changed(FRAME_PREFIX_BYTES + 1, b'S', full),
        changed(FRAME_PREFIX_BYTES + 1, 0x1f, full - 1),
        changed(FRAME_PREFIX_BYTES + 2, b'e', full - 1),
    ];
    for tail in cases {
        let bytes = [&one[..], &tail].concat();
        let (result, left) = repaired(&bytes);
        assert_eq!(result, Err(not_unfinished(2)), "{:?}", tail.get(..90));
        assert_eq!(left, bytes);
    }
    // Cut inside a character, and at a length only the largest record has.
    let inside = FRAME_PREFIX_BYTES + 3;
    for tail in [&frame[..inside], b"00004000"] {
        let bytes = [&one[..], tail].concat();
        assert_eq!(repaired(&bytes), (Ok(tail.len() as u64), one.clone()));
    }
}

#[test]
fn zeros_are_accepted_only_as_long_as_one_record() {
    let one = file_with(&["first"]);
    let longest = 74 + 16_384 + 1;
    for (length, accepted) in [(longest, true), (longest + 1, false)] {
        let mut bytes = one.clone();
        bytes.resize(one.len() + length, 0);
        let (result, left) = repaired(&bytes);
        assert_eq!(result.is_ok(), accepted, "{length}");
        assert_eq!(left == one, accepted);
    }
    // Before the first record there is only the header to interrupt.
    assert_eq!(repaired(&vec![0; Note::MAGIC.len()]).0, Ok(13));
    let zeroed = vec![0; Note::MAGIC.len() + 1];
    assert_eq!(
        repaired(&zeroed),
        (Err(corrupt(0, "unsupported or missing header")), zeroed)
    );
}

#[test]
fn an_open_trail_keeps_the_repair_out() {
    let path = scratch();
    let first = DurableAuditLog::<Note>::try_open(&path).expect("open");
    let second = DurableAuditLog::<Note>::try_open(&path).expect("a second trail opens");
    for trail in [first, second] {
        assert_eq!(
            discard_torn_tail::<Note>(&path),
            Err(DurableAuditError::InUse)
        );
        drop(trail);
    }
    assert_eq!(discard_torn_tail::<Note>(&path), Ok(0));

    let repair = open_alone(&path).expect("open");
    lock_alone(&repair).expect("lock");
    assert!(matches!(
        DurableAuditLog::<Note>::try_open(&path),
        Err(DurableAuditError::InUse)
    ));
    drop(repair);
    assert!(DurableAuditLog::<Note>::try_open(&path).is_ok());
    std::fs::remove_file(&path).expect("remove");
}

/// Repairs run in a loop while a trail appends, and no record is lost.
#[test]
fn a_repair_during_appends_removes_no_acknowledged_record() {
    let path = scratch();
    let text = "z".repeat(15_000);
    let log = DurableAuditLog::<Note>::try_open(&path).expect("open");
    std::thread::scope(|scope| {
        let appends = scope.spawn(|| {
            for _ in 0..100 {
                log.append(note(&text)).expect("append");
            }
        });
        while !appends.is_finished() {
            assert_eq!(
                discard_torn_tail::<Note>(&path),
                Err(DurableAuditError::InUse)
            );
        }
    });
    drop(log);
    let log = DurableAuditLog::<Note>::try_open(&path).expect("reopen");
    assert_eq!(log.entries().expect("entries").len(), 100);
    drop(log);
    std::fs::remove_file(&path).expect("remove");
}
#[test]
fn zz_holder() {
    let Some(p) = std::env::var_os("ZZ_HOLD") else { return };
    let log = DurableAuditLog::<Note>::try_open(&p).unwrap(); log.append(note("held")).unwrap();
    std::fs::write(PathBuf::from(&p).with_extension("ready"), b"1").unwrap();
    std::thread::sleep(std::time::Duration::from_secs(60));
}
#[test]
fn zz_review2() {
    let p = scratch();
    // 1. Writers reopen and append while two repairs loop; a torn tail is planted between trails.
    let (mut lost, mut cut, mut inuse, mut acked_all, mut maxwait) = (0u32, 0u32, 0u32, 0usize, std::time::Duration::ZERO);
    let rounds = 60;
    for r in 0..rounds {
        std::fs::remove_file(&p).ok(); drop(DurableAuditLog::<Note>::try_open(&p).unwrap());
        let stop = std::sync::atomic::AtomicBool::new(false); let c = AtomicU32::new(0); let u = AtomicU32::new(0);
        let big = "z".repeat(if r % 2 == 0 { 15_000 } else { 40 });
        let acked = std::thread::scope(|s| {
            for _ in 0..2 { s.spawn(|| while !stop.load(Ordering::Relaxed) { match discard_torn_tail::<Note>(&p) { Ok(n) if n > 0 => { c.fetch_add(1, Ordering::Relaxed); } Err(DurableAuditError::InUse) => { u.fetch_add(1, Ordering::Relaxed); } Ok(_) => {} Err(e) => println!("K repair {e:?}") } }); }
            let mut acked = 0usize;
            for session in 0..12 {
                let began = std::time::Instant::now();
                let log = loop { match DurableAuditLog::<Note>::try_open(&p) { Ok(l) => break l, Err(DurableAuditError::InUse) => std::thread::yield_now(), Err(DurableAuditError::CorruptRecord { .. }) => std::thread::yield_now(), Err(e) => { println!("K open {e:?}"); std::thread::yield_now() } } if began.elapsed().as_secs() > 20 { panic!("opening waits") } };
                for _ in 0..8 { let t = std::time::Instant::now(); log.append(note(&big)).unwrap(); maxwait = maxwait.max(t.elapsed()); acked += 1; }
                drop(log);
                if session % 3 == 0 { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&p) { let _ = f.write_all(b"0000001"); } }
            }
            stop.store(true, Ordering::Relaxed); acked
        });
        let _ = discard_torn_tail::<Note>(&p);
        let kept = DurableAuditLog::<Note>::try_open(&p).unwrap().entries().unwrap().len();
        if kept != acked { lost += 1; println!("K acked {acked} kept {kept}"); }
        acked_all += acked; cut += c.into_inner(); inuse += u.into_inner();
    }
    println!("K race rounds {rounds} acked {acked_all} repairs that cut {cut} in-use refusals {inuse} rounds with loss {lost} slowest append {maxwait:?}");
    // 2. Two trails on one file.
    std::fs::remove_file(&p).ok();
    let (a, b) = (DurableAuditLog::<Note>::try_open(&p).unwrap(), DurableAuditLog::<Note>::try_open(&p));
    println!("K two trails open {}; a {:?}; b {:?}; repair {:?}", b.is_ok(), a.append(note("a")), b.as_ref().unwrap().append(note("b")), discard_torn_tail::<Note>(&p));
    drop(a); println!("K one closed: {:?}", discard_torn_tail::<Note>(&p)); drop(b); println!("K both closed: {:?}", discard_torn_tail::<Note>(&p));
    // 3. A trail in another process, then killed.
    std::fs::remove_file(&p).ok(); let ready = p.with_extension("ready"); std::fs::remove_file(&ready).ok();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap()).args(["zz_holder", "--test-threads=1"]).env("ZZ_HOLD", &p).stdout(std::process::Stdio::null()).spawn().unwrap();
    while !ready.exists() { std::thread::sleep(std::time::Duration::from_millis(20)); }
    let alive = discard_torn_tail::<Note>(&p); child.kill().unwrap(); child.wait().unwrap();
    println!("K other process alive {alive:?}; killed {:?}; opens {}", discard_torn_tail::<Note>(&p), DurableAuditLog::<Note>::try_open(&p).is_ok()); std::fs::remove_file(&ready).ok();
    // 4. Damage.
    let check = |what: &str, bytes: Vec<u8>| { std::fs::write(&p, &bytes).unwrap(); let r = discard_torn_tail::<Note>(&p); let same = std::fs::read(&p).unwrap() == bytes; println!("K {what}: {r:?} unchanged {same} opens {:?}", DurableAuditLog::<Note>::try_open(&p).ok().map(|l| l.entries().unwrap().len())); };
    let two = file_with(&["first", "second"]); let n = two.len();
    for byte in [b' ', 0, 0x8a] { let mut b = two.clone(); b[n - 1] = byte; check("newline damaged", b); }
    check("newline missing", two[..n - 1].to_vec());
    let mut b = two.clone(); b[n - 1] = b' '; b[n - 3] ^= 1; check("newline and record damaged", b);
    check("file zeroed", vec![0; 41_513]); check("short zeroed file", vec![0; n]);
    let mut b = two.clone(); b.extend(vec![b'x'; 1_000_000]); check("1 MB foreign", b);
    let mut b = two.clone(); b.extend(vec![b'x'; 10]); check("10 foreign bytes", b);
    let mut b = two.clone(); b.extend(vec![0; 17_000]); check("17000 zeros", b);
    // 5. Every offset, plain and followed by zeros, text with multi-byte characters.
    let one = file_with(&["first"]); let full = file_with(&["first", "h\u{e9}llo \u{1f600} \"q\"\n end"]); let mut bad = 0;
    for cut in one.len()..full.len() { for zeros in [0, 1, 300] { let mut b = full[..cut].to_vec(); b.resize(cut + zeros, 0); std::fs::write(&p, &b).unwrap(); let r = discard_torn_tail::<Note>(&p); let kept = DurableAuditLog::<Note>::try_open(&p).map(|l| l.entries().unwrap().len()); let want = if cut == full.len() - 1 { 2 } else { 1 }; if r.is_err() || kept != Ok(want) { bad += 1; println!("K cut {cut} zeros {zeros}: {r:?} {kept:?}"); } } }
    println!("K offsets {} times 3, not repaired {bad}", full.len() - one.len());
    std::fs::remove_file(&p).ok();
    // 6. Read-only directory.
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let d = scratch(); std::fs::create_dir(&d).unwrap(); let q = d.join("a"); std::fs::write(&q, &two[..n - 4]).unwrap(); std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o500)).unwrap();
        println!("K read-only directory: {:?}; missing file {:?}", discard_torn_tail::<Note>(&q), discard_torn_tail::<Note>(&d.join("b"))); std::fs::set_permissions(&q, std::fs::Permissions::from_mode(0o400)).unwrap(); println!("K read-only file: {:?}", discard_torn_tail::<Note>(&q)); std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).unwrap(); std::fs::remove_dir_all(&d).unwrap(); }
}
#[test]
fn zz_nolock() {
    let p = scratch(); let log = DurableAuditLog::<Note>::try_open(&p); println!("K no locks: open {} append {:?}", log.is_ok(), log.as_ref().unwrap().append(note("x"))); drop(log);
    println!("K no locks: repair {:?}", discard_torn_tail::<Note>(&p)); std::fs::remove_file(&p).ok();
}
