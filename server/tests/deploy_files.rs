//! The deployment's own files, as they are installed on the server (README: 已有 nginx 时):
//!
//! - the nginx front, `deploy/winer-stats.nginx.conf`, and its port-80 block alone,
//!   `deploy/winer-stats.http-only.nginx.conf`: no log, no default server, the client's address
//!   in `X-Winer-Client-IP` alone, the reports' path alone on the stats host;
//! - `scripts/prod-privacy-scan.sh`, run with bash against a tree of its own, with an address
//!   planted and without;
//! - `scripts/send-test.py --repeat` and `scripts/admin-delete.py` against the real binary on
//!   loopback, and admin-delete's unit test (RFC 6238's SHA-1 vectors).
//!
//! A test whose interpreter (bash, python3) is missing says so and passes.

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn server_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(relative: &str) -> String {
    let path = server_dir().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

// --- nginx ---------------------------------------------------------------------------------

/// An nginx block: its head (`server`, `location = /v1/beat`), its simple directives (without the
/// `;`, whitespace collapsed) and its blocks, in order.
#[derive(Debug, Default, PartialEq)]
struct Block {
    head: String,
    directives: Vec<String>,
    blocks: Vec<Block>,
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Enough of nginx's syntax for these files: directives, blocks, `#` comments and `"` strings.
fn parse(text: &str) -> Block {
    let mut stack = vec![Block::default()];
    let mut current = String::new();
    let (mut quoted, mut comment) = (false, false);
    for c in text.chars() {
        if comment {
            comment = c != '\n';
            current.push(' ');
            continue;
        }
        match c {
            '"' => {
                quoted = !quoted;
                current.push(c);
            }
            _ if quoted => current.push(c),
            '#' => comment = true,
            ';' => {
                let directive = collapse(&current);
                assert!(!directive.is_empty(), "an empty directive");
                stack.last_mut().unwrap().directives.push(directive);
                current.clear();
            }
            '{' => {
                stack.push(Block {
                    head: collapse(&current),
                    ..Block::default()
                });
                current.clear();
            }
            '}' => {
                assert!(collapse(&current).is_empty(), "a directive without its ;");
                assert!(stack.len() > 1, "a }} without its {{");
                current.clear();
                let block = stack.pop().unwrap();
                stack.last_mut().unwrap().blocks.push(block);
            }
            _ => current.push(c),
        }
    }
    assert!(!quoted, "an open string");
    assert!(collapse(&current).is_empty(), "a directive without its ;");
    assert_eq!(stack.len(), 1, "a {{ without its }}");
    stack.pop().unwrap()
}

impl Block {
    fn has(&self, directive: &str) -> bool {
        self.directives.iter().any(|d| d == directive)
    }

    /// The directives named `name`, in this block alone.
    fn named(&self, name: &str) -> Vec<&str> {
        self.directives
            .iter()
            .filter(|d| d.split(' ').next() == Some(name))
            .map(String::as_str)
            .collect()
    }

    /// This block and every block inside it.
    fn walk(&self) -> Vec<&Block> {
        let mut all = vec![self];
        for block in &self.blocks {
            all.extend(block.walk());
        }
        all
    }

    /// Every `proxy_pass`, with the head of the block it is in.
    fn proxy_passes(&self) -> Vec<(&str, &str)> {
        self.walk()
            .into_iter()
            .flat_map(|block| {
                block
                    .named("proxy_pass")
                    .into_iter()
                    .map(move |d| (block.head.as_str(), d))
            })
            .collect()
    }
}

/// The file's `server` blocks; nothing else is at its top level (conf.d is read in `http`).
fn servers(file: &Block) -> Vec<&Block> {
    assert!(file.directives.is_empty(), "{:?}", file.directives);
    for block in &file.blocks {
        assert_eq!(block.head, "server");
    }
    file.blocks.iter().collect()
}

fn server_named<'a>(servers: &[&'a Block], names: &str) -> &'a Block {
    let found: Vec<&Block> = servers
        .iter()
        .copied()
        .filter(|server| server.has(&format!("server_name {names}")))
        .collect();
    assert_eq!(found.len(), 1, "server_name {names}");
    found[0]
}

const FORWARDING: [&str; 4] = [
    "proxy_set_header X-Winer-Client-IP $remote_addr",
    "proxy_set_header X-Forwarded-For \"\"",
    "proxy_set_header X-Real-IP \"\"",
    "proxy_set_header Forwarded \"\"",
];

/// What every server block of both files holds.
fn every_server(server: &Block) {
    assert!(server.has("access_log off"), "{server:#?}");
    assert!(server.has("error_log /dev/null"), "{server:#?}");
    for block in server.walk() {
        assert!(
            !block.head.contains("default_server"),
            "{:?}: a default_server",
            block.head
        );
        for directive in &block.directives {
            assert!(
                !directive.contains("default_server"),
                "{directive:?}: a default_server"
            );
        }
        // No inner block turns a log back on.
        for log in block.named("access_log") {
            assert_eq!(log, "access_log off");
        }
        for log in block.named("error_log") {
            assert_eq!(log, "error_log /dev/null");
        }
        // IPv4 alone, so no block here becomes the default of an address the others leave free.
        for listen in block.named("listen") {
            assert!(
                listen == "listen 80" || listen == "listen 443 ssl",
                "{listen:?}"
            );
        }
        // proxy_set_header is inherited only by a level that sets none: every proxying block
        // sets all four itself, and its timeouts.
        if !block.named("proxy_pass").is_empty() {
            for header in FORWARDING {
                assert!(block.has(header), "{:?} lacks {header:?}", block.head);
            }
            for timeout in [
                "proxy_connect_timeout",
                "proxy_send_timeout",
                "proxy_read_timeout",
            ] {
                assert_eq!(block.named(timeout).len(), 1, "{:?}: {timeout}", block.head);
            }
        }
    }
}

/// The port-80 block: the challenge from acme.sh's webroot, a redirect for everything else.
fn port_80(server: &Block) {
    assert_eq!(server.named("listen"), ["listen 80"]);
    assert!(server.proxy_passes().is_empty());
    assert!(
        server.named("return").is_empty(),
        "a server-level return skips the challenge"
    );
    let heads: Vec<&str> = server.blocks.iter().map(|b| b.head.as_str()).collect();
    assert_eq!(
        heads,
        ["location /.well-known/acme-challenge/", "location /"]
    );
    assert_eq!(
        server.blocks[0].directives,
        ["root /var/www/acme-challenge"]
    );
    assert_eq!(
        server.blocks[1].directives,
        ["return 301 https://$host$request_uri"]
    );
}

fn https(server: &Block) {
    assert_eq!(server.named("listen"), ["listen 443 ssl"]);
    assert!(server.has("http2 on"));
    assert!(server.has("ssl_certificate /etc/nginx/certs/winer-stats/fullchain.pem"));
    assert!(server.has("ssl_certificate_key /etc/nginx/certs/winer-stats/privkey.pem"));
}

const BOTH: &str = "stats.onethinker.top admin.onethinker.top";

#[test]
fn the_nginx_front_passes_the_reports_alone_and_logs_nothing() {
    let file = parse(&read("deploy/winer-stats.nginx.conf"));
    let servers = servers(&file);
    assert_eq!(servers.len(), 3);
    for server in &servers {
        every_server(server);
    }

    port_80(server_named(&servers, BOTH));

    let stats = server_named(&servers, "stats.onethinker.top");
    https(stats);
    assert!(stats.has("client_max_body_size 2k"));
    assert_eq!(winer_telemetry::MAX_BODY, 2048, "client_max_body_size 2k");
    // The reports' path alone reaches winer-stats; everything else is answered 404 by nginx.
    assert_eq!(
        stats.proxy_passes(),
        [("location = /v1/beat", "proxy_pass http://127.0.0.1:8080")]
    );
    assert_eq!(winer_telemetry::PATH, "/v1/beat");
    let heads: Vec<&str> = stats.blocks.iter().map(|b| b.head.as_str()).collect();
    assert_eq!(heads, ["location = /v1/beat", "location /"]);
    assert_eq!(stats.blocks[1].directives, ["return 404"]);
    assert!(stats.blocks[1].blocks.is_empty());

    let admin = server_named(&servers, "admin.onethinker.top");
    https(admin);
    assert_eq!(
        admin.proxy_passes(),
        [("location /", "proxy_pass http://127.0.0.1:8081")]
    );
}

#[test]
fn the_http_only_file_is_the_full_files_port_80_block_alone() {
    let only = parse(&read("deploy/winer-stats.http-only.nginx.conf"));
    let only = servers(&only);
    assert_eq!(only.len(), 1);
    every_server(only[0]);
    port_80(only[0]);
    let full = parse(&read("deploy/winer-stats.nginx.conf"));
    assert_eq!(only[0], server_named(&servers(&full), BOTH));
}

#[test]
fn the_parser_reads_what_nginx_reads() {
    let file = parse(
        "# a comment; with { braces }\nserver {\n  listen  80 ; # trailing\n  location / { return 301 \"a;b\"; }\n}\n",
    );
    assert_eq!(
        file.blocks,
        [Block {
            head: "server".into(),
            directives: vec!["listen 80".into()],
            blocks: vec![Block {
                head: "location /".into(),
                directives: vec!["return 301 \"a;b\"".into()],
                blocks: vec![],
            }],
        }]
    );
}

// --- interpreters --------------------------------------------------------------------------

/// Whether `program --version` runs; says so on stderr when it does not.
fn present(program: &str) -> bool {
    let ok = Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !ok {
        eprintln!("skipped: no {program} on this machine");
    }
    ok
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn python(args: &[&str]) -> Output {
    Command::new("python3")
        .args(["-B", "-I"])
        .args(args)
        .output()
        .expect("python3 runs")
}

fn script(name: &str) -> String {
    server_dir()
        .join("scripts")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn admin_delete_computes_the_rfc_6238_codes() {
    if !present("python3") {
        return;
    }
    let output = python(&[script("test_admin_delete.py").as_str()]);
    assert!(
        output.status.success(),
        "{}{}",
        text(&output.stdout),
        text(&output.stderr)
    );
}

// --- the production privacy scan -------------------------------------------------------------

#[cfg(unix)]
mod scan {
    use std::{fs, os::unix::fs::PermissionsExt as _, path::PathBuf, process::Command};

    use super::{present, script, text};

    /// The addresses the scan looks for: they are never printed, whatever it finds.
    const ADDRESSES: [&str; 2] = ["203.0.113.77", "198.51.100.9"];
    const STATE: &str = "var/lib/winer-stats";
    const ACCESS: &str = "var/log/nginx/access.log";
    const LOGS_ACCESS: &str = "etc/nginx/logs/access.log";

    /// A server's files under a temporary root, and a journalctl of its own first on PATH.
    struct Tree {
        dir: tempfile::TempDir,
    }

    impl Tree {
        /// A clean tree: the database, its WAL, a backup and the journal without an address;
        /// access.log with two lines from before the deployment (one of them naming the reports'
        /// path, which the count leaves out) and a new one of another site's, which carries an
        /// address and is not winer's; logs/access.log with one old line.
        fn clean() -> Self {
            let tree = Self {
                dir: tempfile::tempdir().unwrap(),
            };
            tree.write(
                &format!("{STATE}/stats.db"),
                b"SQLite format 3\0\x01\x02 0.0.28 10.0.26100 \xe6\xb5\x99\xe6\xb1\x9f\xe7\x9c\x81 zh-CN",
            );
            tree.write(
                &format!("{STATE}/stats.db-wal"),
                b"\x37\x7f\x06\x82 0.0.28\0",
            );
            tree.write(
                &format!("{STATE}/backups/winer-stats-2026-12-15.db"),
                b"SQLite format 3\0 0.0.28",
            );
            tree.write(
                ACCESS,
                format!(
                    "{a} - - [15/Dec/2026:09:00:00 +0800] \"GET / HTTP/1.1\" 200 612 \"-\" \"curl\"\n\
                     {a} - - [15/Dec/2026:09:00:01 +0800] \"POST /v1/beat HTTP/1.1\" 404 0 \"-\" \"probe\"\n\
                     {a} - - [15/Dec/2026:10:00:00 +0800] \"GET / HTTP/1.1\" 200 612 \"-\" \"curl\"\n",
                    a = ADDRESSES[0]
                )
                .as_bytes(),
            );
            tree.write(
                LOGS_ACCESS,
                b"10.0.0.1 - - [15/Dec/2026:09:00:00 +0800] \"GET /dyn HTTP/1.1\" 200 1\n",
            );
            tree.journal(
                "Dec 15 10:00:00 ecs winer-stats[1234]: INFO winer-stats listening on loopback report_port=8080 admin_port=8081\n",
            );
            tree
        }

        fn path(&self, relative: &str) -> PathBuf {
            self.dir.path().join(relative)
        }

        fn write(&self, relative: &str, bytes: &[u8]) {
            let path = self.path(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }

        fn append(&self, relative: &str, line: &str) {
            let mut bytes = fs::read(self.path(relative)).unwrap();
            bytes.extend_from_slice(line.as_bytes());
            fs::write(self.path(relative), bytes).unwrap();
        }

        fn journalctl(&self, body: &str) {
            let path = self.path("bin/journalctl");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }

        /// A journal of `text`, which journalctl prints only for `-u winer-stats --no-pager`.
        fn journal(&self, text: &str) {
            self.write("journal.txt", text.as_bytes());
            self.journalctl(&format!(
                "[ \"$*\" = '-u winer-stats --no-pager' ] || exit 1\ncat '{}'",
                self.path("journal.txt").display()
            ));
        }

        /// The scan, with the counts taken before the deployment (2 and 1 lines): its exit code
        /// and what it printed, which never holds an address.
        fn scan(&self) -> (i32, String) {
            self.scan_with(&["--nginx-before", "2", "1", ADDRESSES[0], ADDRESSES[1]])
        }

        fn scan_with(&self, args: &[&str]) -> (i32, String) {
            let path = format!(
                "{}:{}",
                self.path("bin").display(),
                std::env::var("PATH").unwrap_or_default()
            );
            let output = Command::new("bash")
                .arg(script("prod-privacy-scan.sh"))
                .args(args)
                .env("WINER_STATS_SCAN_ROOT", self.dir.path())
                .env("PATH", path)
                .output()
                .expect("bash runs");
            let (stdout, stderr) = (text(&output.stdout), text(&output.stderr));
            for address in ADDRESSES {
                assert!(!stdout.contains(address), "printed an address: {stdout}");
                assert!(!stderr.contains(address), "printed an address: {stderr}");
            }
            (output.status.code().expect("an exit code"), stdout)
        }

        fn shown(&self, relative: &str) -> String {
            self.path(relative).display().to_string()
        }
    }

    #[test]
    fn a_clean_tree_is_clean() {
        if !present("bash") {
            return;
        }
        assert_eq!(Tree::clean().scan(), (0, "clean\n".into()));
    }

    #[test]
    fn a_planted_address_is_a_hit_and_never_printed() {
        if !present("bash") {
            return;
        }
        // In the WAL, between binary bytes, as SQLite would hold a text column.
        let tree = Tree::clean();
        let wal = format!("{STATE}/stats.db-wal");
        let mut bytes = b"\x37\x7f\x06\x82\0".to_vec();
        bytes.extend_from_slice(ADDRESSES[1].as_bytes());
        bytes.push(0);
        tree.write(&wal, &bytes);
        assert_eq!(tree.scan(), (1, format!("HIT {}\n", tree.shown(&wal))));

        let tree = Tree::clean();
        let backup = format!("{STATE}/backups/winer-stats-2026-12-16.db");
        tree.write(
            &backup,
            format!("SQLite format 3\0{}", ADDRESSES[0]).as_bytes(),
        );
        assert_eq!(tree.scan(), (1, format!("HIT {}\n", tree.shown(&backup))));

        let tree = Tree::clean();
        tree.journal(&format!(
            "Dec 15 10:00:01 ecs winer-stats[1234]: WARN a report from {}\n",
            ADDRESSES[0]
        ));
        assert_eq!(tree.scan(), (1, "HIT journalctl -u winer-stats\n".into()));
    }

    #[test]
    fn a_new_nginx_line_for_the_two_hosts_is_a_hit() {
        if !present("bash") {
            return;
        }
        let tree = Tree::clean();
        tree.append(
            LOGS_ACCESS,
            "10.0.0.2 - - [15/Dec/2026:10:00:02 +0800] \"POST /v1/beat HTTP/2.0\" 204 0\n",
        );
        assert_eq!(
            tree.scan(),
            (1, format!("HIT {}\n", tree.shown(LOGS_ACCESS)))
        );

        // nginx's own formats log no host: the checks' requests to the two hosts are found by
        // the marker they carry, in the request line (combined) or in the User-Agent alone (main,
        // which adds X-Forwarded-For).
        for line in [
            "10.0.0.2 - - [15/Dec/2026:10:00:03 +0800] \"GET /login?winer-deploy-check HTTP/2.0\" 200 1830 \"-\" \"curl/8.5.0\"\n",
            "10.0.0.2 - - [15/Dec/2026:10:00:04 +0800] \"GET / HTTP/2.0\" 404 153 \"-\" \"winer-deploy-check\" \"-\"\n",
        ] {
            let tree = Tree::clean();
            tree.append(ACCESS, line);
            assert_eq!(
                tree.scan(),
                (1, format!("HIT {}\n", tree.shown(ACCESS))),
                "{line}"
            );
        }
    }

    #[test]
    fn what_cannot_be_read_is_an_error() {
        if !present("bash") {
            return;
        }
        let tree = Tree::clean();
        fs::remove_file(tree.path(&format!("{STATE}/stats.db"))).unwrap();
        let db = tree.shown(&format!("{STATE}/stats.db"));
        assert_eq!(tree.scan(), (1, format!("ERROR {db}\n")));

        let tree = Tree::clean();
        tree.journalctl("echo 'Failed to get journal access' >&2; exit 1");
        assert_eq!(tree.scan(), (1, "ERROR journalctl -u winer-stats\n".into()));

        // Shorter than its count: rotated since the count was taken.
        let tree = Tree::clean();
        tree.write(ACCESS, b"");
        assert_eq!(tree.scan(), (1, format!("ERROR {}\n", tree.shown(ACCESS))));

        let tree = Tree::clean();
        fs::remove_file(tree.path(LOGS_ACCESS)).unwrap();
        assert_eq!(
            tree.scan(),
            (1, format!("ERROR {}\n", tree.shown(LOGS_ACCESS)))
        );

        // Unreadable, unless the test runs as root, who reads it anyway.
        let tree = Tree::clean();
        let wal = tree.path(&format!("{STATE}/stats.db-wal"));
        fs::set_permissions(&wal, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(&wal).is_err() {
            assert_eq!(tree.scan(), (1, format!("ERROR {}\n", wal.display())));
        }
    }

    #[test]
    fn wrong_arguments_are_refused() {
        if !present("bash") {
            return;
        }
        let tree = Tree::clean();
        let cases: [&[&str]; 7] = [
            &[],
            &["--nginx-before", "2", "1"],
            &["--nginx-before", "2", ADDRESSES[0], ADDRESSES[1]],
            &["--nginx-before", "-1", "1", ADDRESSES[0]],
            &["--before", "2", "1", ADDRESSES[0]],
            &["--nginx-before", "2", "1", ""],
            &["--nginx-before", "2", "1", "stats.onethinker.top"],
        ];
        for args in cases {
            assert_eq!(tree.scan_with(args).0, 2, "{args:?}");
        }
    }
}

// --- the deployment's checks against the real binary ------------------------------------------

/// The real `winer-stats serve` on two free loopback ports, killed when dropped.
struct Server {
    child: std::process::Child,
    dir: tempfile::TempDir,
    report_port: u16,
    admin_port: u16,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn toml_path(path: &Path) -> String {
    path.display()
        .to_string()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

impl Server {
    /// With the tests' master, admin password and TOTP secret, beside its config as outside
    /// systemd.
    fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        fs::write(file("master.key"), format!("{}\n", "42".repeat(32))).unwrap();
        assert_eq!(common::MASTER, [0x42; 32]);
        fs::write(
            file("admin.argon2"),
            format!("{}\n", common::password_hash(common::PASSWORD)),
        )
        .unwrap();
        fs::write(
            file("admin.totp"),
            format!("{}\n", winer_stats::totp::base32_encode(common::TOTP)),
        )
        .unwrap();
        let (report_port, admin_port) = (free_port(), free_port());
        fs::write(
            file("config.toml"),
            format!(
                "report_listen = \"127.0.0.1:{report_port}\"\n\
                 admin_listen = \"127.0.0.1:{admin_port}\"\n\
                 state_dir = \"{}\"\n\
                 [[keys]]\n\
                 file = \"master.key\"\n",
                toml_path(&file("state"))
            ),
        )
        .unwrap();
        let log = fs::File::create(file("server.log")).unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_winer-stats"))
            .args(["serve", "--config"])
            .arg(file("config.toml"))
            .env_remove("CREDENTIALS_DIRECTORY")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(log)
            .spawn()
            .expect("the binary starts");
        let mut server = Self {
            child,
            dir,
            report_port,
            admin_port,
        };
        server.wait_until_listening();
        server
    }

    fn wait_until_listening(&mut self) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                panic!("winer-stats exited ({status}):\n{}", self.log());
            }
            let up = |port: u16| std::net::TcpStream::connect(("127.0.0.1", port)).is_ok();
            if up(self.report_port) && up(self.admin_port) {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "winer-stats did not listen within 30 s:\n{}",
                self.log()
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    fn file(&self, name: &str) -> String {
        self.dir.path().join(name).to_string_lossy().into_owned()
    }

    fn log(&self) -> String {
        fs::read_to_string(self.dir.path().join("server.log")).unwrap_or_default()
    }

    /// How many rows `devices` holds for `id`, read beside the running server (WAL).
    fn stored(&self, id: &str) -> i64 {
        let conn = rusqlite::Connection::open(self.dir.path().join("state/stats.db")).unwrap();
        conn.query_row("SELECT COUNT(*) FROM devices WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap()
    }

    fn send_test(&self, master: &str, extra: &[&str]) -> (i32, String, String) {
        let endpoint = format!("http://127.0.0.1:{}", self.report_port);
        let master = self.file(master);
        let mut args = vec![
            script("send-test.py"),
            "--endpoint".into(),
            endpoint,
            "--master-file".into(),
            master,
            "--version".into(),
            common::VERSION.into(),
            "--client-ip".into(),
            common::CLIENT_IP.into(),
        ];
        args.extend(extra.iter().map(|arg| (*arg).to_owned()));
        let output = python(&args.iter().map(String::as_str).collect::<Vec<_>>());
        (
            output.status.code().expect("an exit code"),
            text(&output.stdout),
            text(&output.stderr),
        )
    }

    fn admin_delete(&self, password_file: &str, id: &str) -> (i32, String, String) {
        let (path, admin) = (
            script("admin-delete.py"),
            format!("http://127.0.0.1:{}", self.admin_port),
        );
        let (password_file, totp_file) = (self.file(password_file), self.file("admin.totp"));
        let output = python(&[
            path.as_str(),
            "--admin",
            admin.as_str(),
            "--password-file",
            password_file.as_str(),
            "--totp-file",
            totp_file.as_str(),
            id,
        ]);
        (
            output.status.code().expect("an exit code"),
            text(&output.stdout),
            text(&output.stderr),
        )
    }
}

#[test]
fn send_test_repeat_and_admin_delete_work_against_the_real_server() {
    if !present("python3") {
        return;
    }
    let server = Server::start();
    let id = "0f8c3a1e-5b1d-4c8e-9a0f-3e6b2d1c41d8";

    // The same signed request twice: taken, then refused as a replay.
    let (code, stdout, stderr) = server.send_test("master.key", &["--id", id, "--repeat"]);
    assert_eq!(
        (code, stdout.as_str()),
        (
            0,
            format!("204 {id}\n409 {id} (the same request again)\n").as_str()
        ),
        "{stderr}\n{}",
        server.log()
    );
    assert_eq!(server.stored(id), 1);

    // A first answer other than 204 is a failure, and the request is not sent again.
    fs::write(server.file("wrong.key"), format!("{}\n", "17".repeat(32))).unwrap();
    let (code, stdout, _) = server.send_test("wrong.key", &["--id", id, "--repeat"]);
    assert_eq!((code, stdout.as_str()), (1, format!("401 {id}\n").as_str()));

    // An id that is not winer's is refused before anything is sent.
    for bad in [
        "0F8C3A1E-5B1D-4C8E-9A0F-3E6B2D1C41D8",
        "0f8c3a1e-5b1d-1c8e-9a0f-3e6b2d1c41d8",
        "x",
    ] {
        let (code, stdout, _) = server.send_test("master.key", &["--id", bad, "--repeat"]);
        assert_eq!((code, stdout.as_str()), (2, ""), "{bad}");
    }

    // A wrong password: refused, nothing deleted (and the code's step stays unused).
    fs::write(server.file("wrong.pw"), "not the admin password\n").unwrap();
    let (code, stdout, stderr) = server.admin_delete("wrong.pw", id);
    assert_eq!((code, stdout.as_str()), (1, ""), "{stderr}");
    assert!(stderr.contains("login refused"), "{stderr}");
    assert_eq!(server.stored(id), 1);

    fs::write(server.file("admin.pw"), format!("{}\n", common::PASSWORD)).unwrap();
    let (code, stdout, stderr) = server.admin_delete("admin.pw", id);
    assert_eq!(
        (code, stdout.as_str()),
        (
            0,
            format!(
                "deleted {id}\ngone: no device's id starts with {}\n",
                &id[..8]
            )
            .as_str()
        ),
        "{stderr}\n{}",
        server.log()
    );
    assert_eq!(server.stored(id), 0);
}

/// A loopback port that reads each request whole, then closes the connection without an answer,
/// as nginx does when the server behind it stops mid-request: the scripts' failure then comes
/// while waiting for the answer, which urllib does not wrap in a URLError.
fn closes_without_an_answer() -> u16 {
    use std::io::{BufRead as _, Read as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let mut reader = std::io::BufReader::new(stream);
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                if line == "\r\n" {
                    let _ = reader.read_exact(&mut vec![0; length]);
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
        }
    });
    port
}

#[test]
fn a_connection_closed_before_the_answer_is_no_answer() {
    if !present("python3") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str, body: String| {
        let path = dir.path().join(name);
        fs::write(&path, body).unwrap();
        path.to_string_lossy().into_owned()
    };
    let master = file("master.key", format!("{}\n", "42".repeat(32)));
    let password = file("admin.pw", "a password of the test\n".into());
    let totp = file(
        "admin.totp",
        format!("{}\n", winer_stats::totp::base32_encode(common::TOTP)),
    );
    let endpoint = format!("http://127.0.0.1:{}", closes_without_an_answer());
    let script_send = script("send-test.py");
    let script_delete = script("admin-delete.py");
    let id = "0f8c3a1e-5b1d-4c8e-9a0f-3e6b2d1c41d8";

    let runs: [(&str, Vec<&str>); 2] = [
        (
            "send-test.py",
            vec![
                script_send.as_str(),
                "--endpoint",
                endpoint.as_str(),
                "--master-file",
                master.as_str(),
                "--version",
                common::VERSION,
                "--client-ip",
                common::CLIENT_IP,
                "--id",
                id,
                "--repeat",
            ],
        ),
        (
            "admin-delete.py",
            vec![
                script_delete.as_str(),
                "--admin",
                endpoint.as_str(),
                "--password-file",
                password.as_str(),
                "--totp-file",
                totp.as_str(),
                id,
            ],
        ),
    ];
    for (name, args) in runs {
        let output = python(&args);
        let (stdout, stderr) = (text(&output.stdout), text(&output.stderr));
        assert_eq!(
            (output.status.code(), stdout.as_str()),
            (Some(2), ""),
            "{name}: {stderr}"
        );
        assert!(stderr.starts_with("no answer"), "{name}: {stderr}");
        assert!(!stderr.contains("Traceback"), "{name}: {stderr}");
    }
}

/// The unit runs on the owner's ECS, systemd 239 with cgroup v1 (2026-12-15: `LoadCredential=` was
/// ignored there, so the service could not read its root-only secrets and never started, and
/// `MemoryMax=` alone capped nothing). It must use only settings that systemd knows and applies.
#[test]
fn the_unit_uses_only_what_systemd_239_on_cgroup_v1_applies() {
    let unit = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("deploy/winer-stats.service"),
    )
    .unwrap();
    let settings: Vec<&str> = unit
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#') && line.contains('='))
        .collect();
    let key = |line: &&str| line.split('=').next().unwrap_or_default().trim().to_owned();
    for missing in [
        "LoadCredential",
        "DynamicUser",
        "ProtectKernelLogs",
        "ProtectClock",
        "ProtectHostname",
        "MemorySwapMax",
    ] {
        assert!(
            !settings.iter().any(|line| key(line) == missing),
            "{missing}= is unknown to, or not applied by, systemd 239 on cgroup v1"
        );
    }
    for wanted in [
        "User=winer-stats",
        "Group=winer-stats",
        "StateDirectory=winer-stats",
        "MemoryLimit=256M",
        "LimitCORE=0",
        "NoNewPrivileges=yes",
        "ProtectSystem=strict",
    ] {
        assert!(settings.contains(&wanted), "the unit needs {wanted}");
    }
}
