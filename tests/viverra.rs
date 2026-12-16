//! Only the checked-in C fixture is run natively. Model output stays inside the checker.
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn viverra_smoke() {
    let dir = tempfile::tempdir().unwrap();
    for cap in [100, 5] {
        let source = include_str!("../benchmarks/viverra/bubblesort.c")
            .replace("#define CAP 100", &format!("#define CAP {cap}"));
        let c = dir.path().join("fixture.c");
        let exe = dir.path().join("fixture");
        fs::write(&c, source).unwrap();
        assert!(Command::new("cc")
            .args(["-std=c11", "-Wall", "-Werror"])
            .arg(&c)
            .arg("-o")
            .arg(&exe)
            .status()
            .unwrap()
            .success());
        for (input, expected) in [
            ("5 5 1 4 2 8", "Sorted Array: 1 2 4 5 8\nTotal Swaps: 4\n"),
            ("1 -4", "Sorted Array: -4\nTotal Swaps: 0\n"),
            ("3 2 1 2", "Sorted Array: 1 2 2\nTotal Swaps: 1\n"),
            ("4 4 3 2 1", "Sorted Array: 1 2 3 4\nTotal Swaps: 6\n"),
            ("3 1 2 3", "Sorted Array: 1 2 3\nTotal Swaps: 0\n"),
            ("0", ""),
            ("-1", ""),
            ("101", ""),
            ("x", ""),
            ("2 1 x", ""),
            ("2 1", ""),
            (
                "6 1 2 3 4 5 6",
                if cap == 5 {
                    ""
                } else {
                    "Sorted Array: 1 2 3 4 5 6\nTotal Swaps: 0\n"
                },
            ),
        ] {
            let mut p = Command::new(&exe)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            p.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
            let o = p.wait_with_output().unwrap();
            assert_eq!(o.status.success(), !expected.is_empty(), "{input}");
            assert!(o.stdout.ends_with(expected.as_bytes()), "{input}");
        }
    }
}
