//! Checks started at once on several threads of one process, as a test binary that uses the
//! library starts them: each must report what it reports alone.
use everystate::host::{Host, NativeHost};
use std::cell::RefCell;
use std::rc::Rc;

/// Files held in memory, output kept.
struct Memory {
    files: Vec<(String, String)>,
    out: RefCell<String>,
}

impl Host for Memory {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, String> {
        let file = self.files.iter().find(|(name, _)| path.ends_with(name.as_str()));
        file.map(|(_, text)| text.clone().into_bytes()).ok_or_else(|| format!("no {path}"))
    }
    fn write_file(&self, _: &str, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
    fn append_file(&self, _: &str, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
    fn exists(&self, path: &str) -> bool {
        self.files.iter().any(|(name, _)| path.ends_with(name.as_str()))
    }
    fn env(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn exec(&self, _: &[String], _: Option<&[(String, String)]>) -> Result<(i32, String, String), String> {
        Err("no programs here".into())
    }
    fn print(&self, s: &str) {
        self.out.borrow_mut().push_str(s);
    }
    fn now_ms(&self) -> f64 {
        NativeHost.now_ms()
    }
    fn cwd(&self) -> String {
        "/".into()
    }
}

/// A spec that builds strings while it is checked, all of them starting with `word`.
fn spec(name: &str, word: &str) -> String {
    format!(
        r#"---- MODULE {name} ----
EXTENDS Naturals, Sequences, TLC
VARIABLES n, seen
Label(k) == "{word}" \o ToString(k) \o "|" \o "{word}-end"
Init == n = 0 /\ seen = {{}}
Next == n < 40 /\ n' = n + 1 /\ seen' = seen \cup {{Label(n)}}
Spec == Init /\ [][Next]_<<n, seen>>
Table == \A k \in 0..200 : PrintT("CASE|" \o Label(k) \o "|" \o Label(k + 1))
ASSUME Table
====
"#
    )
}

/// The exit status, and the lines that do not depend on the clock: what the spec printed and the
/// count of states.
fn check(name: &str, word: &str) -> (i32, Vec<String>) {
    let (code, out) = run(name, spec(name, word), CFG, &[]);
    let kept = out.lines().filter(|l| l.starts_with("\"CASE|") || l.contains(" distinct states found"));
    (code, kept.map(String::from).collect())
}

const CFG: &str = "SPECIFICATION Spec\nCHECK_DEADLOCK FALSE\n";

/// The exit status and the report of the module `name` of source `text`, checked as `cfg` says with
/// `options`.
fn run(name: &str, text: String, cfg: &'static str, options: &'static [&'static str]) -> (i32, String) {
    let name = name.to_string();
    const STACK: usize = 256 << 20;
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            everystate::eval::set_stack_limit(STACK - (64 << 20));
            let host = Rc::new(Memory {
                files: vec![
                    (format!("{name}.tla"), text),
                    (format!("{name}.cfg"), cfg.into()),
                ],
                out: RefCell::default(),
            });
            let mut args = ["-workers", "2", "-config", &format!("/{name}.cfg"), &format!("/{name}.tla")].map(String::from).to_vec();
            args.extend(options.iter().map(|o| o.to_string()));
            let code = everystate::cli::run_cli(&args, host.clone(), &[]);
            let out = host.out.borrow().clone();
            (code, out)
        })
        .unwrap()
        .join()
        .unwrap_or_else(|_| (-1, "the checker panicked".into()))
}

/// The string table is the process's, and each check empties it as it starts: beside another
/// check that takes the strings from under one that is running, which then prints the other's
/// words in place of its own (zero's replay tables, #1173 there).
#[test]
fn checks_started_at_once_report_what_each_reports_alone() {
    let specs = [("Apples", "apple"), ("Boats", "boat"), ("Clouds", "cloud"), ("Doors", "door")];
    let alone = specs.map(|(name, word)| check(name, word));
    for (code, lines) in &alone {
        assert_eq!((*code, lines.len()), (0, 202), "{lines:?}");
    }
    for round in 0..25 {
        let start = std::sync::Barrier::new(specs.len());
        let beside = std::thread::scope(|s| {
            let runs = specs.map(|(name, word)| {
                let start = &start;
                s.spawn(move || {
                    start.wait();
                    check(name, word)
                })
            });
            runs.map(|run| run.join().unwrap())
        });
        for ((name, _), (alone, beside)) in specs.iter().zip(alone.iter().zip(&beside)) {
            let first = alone.1.iter().zip(&beside.1).find(|(a, b)| a != b);
            assert!(alone == beside, "round {round}: {name} exited {} beside the others, first different line {first:?}", beside.0);
        }
    }
}

/// The answer itself: a constant given in the `.cfg` is compared with the module's strings by their
/// places in the table, and one emptied between reading the two files gives a string of each the same
/// place. zero's Commits, whose `Mutant = "none"` then equalled `"nodedup"`, was reported to break an
/// invariant it keeps (exit 12, zero #1173).
#[test]
fn a_constant_beside_other_checks_equals_no_other_string() {
    let others = (0..60).map(|k| format!("Mutant # \"other-{k}\"")).collect::<Vec<_>>().join(" /\\ ");
    let text = format!(
        r#"---- MODULE Constant ----
EXTENDS Naturals
CONSTANT Mutant
VARIABLE n
Init == n = 0
Next == n < 3 /\ n' = n + 1
Spec == Init /\ [][Next]_n
Alone == {others}
====
"#
    );
    let cfg = "SPECIFICATION Spec\nCONSTANT Mutant = \"none\"\nINVARIANT Alone\nCHECK_DEADLOCK FALSE\n";
    for round in 0..200 {
        let start = std::sync::Barrier::new(4);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    start.wait();
                    let (code, out) = run("Constant", text.clone(), cfg, &[]);
                    assert_eq!(code, 0, "round {round}: {out}");
                });
            }
        });
    }
}

/// The build names its compiler, so results kept from one built by another are known as such.
#[test]
fn a_build_names_the_compiler_it_was_made_with() {
    let rustc = std::process::Command::new(std::env::var_os("RUSTC").unwrap_or("rustc".into())).arg("-V").output().unwrap();
    assert_eq!(everystate::TOOLCHAIN, String::from_utf8(rustc.stdout).unwrap().trim());
}

/// `-cdot` is the run's it was given to: the next in the process refuses `\\cdot`, as TLC does.
#[test]
fn an_option_of_one_check_is_not_the_next_ones() {
    let text = r#"---- MODULE Composed ----
EXTENDS Naturals
VARIABLE n
Init == n = 0
Step == n < 4 /\ n' = n + 1
Next == Step \cdot Step
Spec == Init /\ [][Next]_n
====
"#;
    let refusal = "does not support action composition";
    let (_, with) = run("Composed", text.into(), CFG, &["-cdot"]);
    assert!(!with.contains(refusal), "{with}");
    let (_, without) = run("Composed", text.into(), CFG, &[]);
    assert!(without.contains(refusal), "{without}");
}
