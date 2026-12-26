//! Linux Rental builds. Keep this private directory outside the library, web backup and release trees.
//! The file contains three literal lines. It is never sourced, copied to another card or logged here.
use super::{Client, Dev, RealClock, Reply, API};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, IsTerminal, Read};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::Path;
use std::process::{Command, Stdio};
use zeroize::Zeroizing;

const DIRECTORY: &str = "/storage/.config/pocket-ui-rental";
const FILE: &str = "screenscraper-dev";
const LIMIT: u64 = 4096;

fn private_dir(dir: &Path) -> bool {
    // SAFETY: geteuid takes no arguments and returns the effective user of this process.
    let owner = unsafe { libc::geteuid() };
    fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && m.uid() == owner && m.mode() & 0o777 == 0o700)
}

fn parse(text: &str) -> Option<Dev> {
    let mut lines = text.strip_suffix('\n')?.split('\n');
    let [id, password, softname] = [lines.next()?, lines.next()?, lines.next()?];
    if lines.next().is_some() || text.len() > LIMIT as usize || [id, password, softname].iter().any(|v| v.trim().is_empty() || v.chars().any(char::is_control))
    {
        return None;
    }
    Some(Dev {
        id: id.into(),
        password: password.into(),
        softname: softname.into(),
    })
}

fn load(dir: &Path) -> Option<Dev> {
    if !private_dir(dir) {
        return None;
    }
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(dir.join(FILE))
        .ok()?;
    let m = f.metadata().ok()?;
    // SAFETY: geteuid takes no arguments.
    let owner = unsafe { libc::geteuid() };
    if !m.is_file() || m.uid() != owner || m.nlink() != 1 || m.mode() & 0o777 != 0o600 || m.len() > LIMIT {
        return None;
    }
    let mut data = Zeroizing::new(String::new());
    f.take(LIMIT + 1).read_to_string(&mut data).ok()?;
    parse(&data)
}

pub(super) fn credentials() -> Option<Dev> {
    if cfg!(test) || std::env::var_os("POCKETUI_MOCK").is_some() {
        return None;
    }
    load(Path::new(DIRECTORY))
}

fn save(dir: &Path, text: &str) -> bool {
    if parse(text).is_none() {
        return false;
    }
    if let Err(e) = DirBuilder::new().mode(0o700).create(dir) {
        if e.kind() != io::ErrorKind::AlreadyExists {
            return false;
        }
    }
    if !private_dir(dir) {
        return false;
    }
    let file = dir.join(FILE);
    if fs::symlink_metadata(&file).is_ok() && load(dir).is_none() {
        return false;
    }
    crate::secret::write_private(&file, text.as_bytes()).is_ok() && load(dir) == parse(text)
}

// Bash's silent read restores terminal echo even on interruption. The fixed script gets no
// command-line or environment secrets. Only its private stdout pipe carries the three answers.
fn prompt() -> Option<Zeroizing<String>> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return None;
    }
    let out = Command::new("/bin/bash")
        .env_clear()
        .args([
            "--noprofile",
            "--norc",
            "-c",
            r#"
            for field in DEVID DEVPASSWORD SOFTNAME; do
                printf '%s (hidden / oculto) > ' "$field" >&2
                IFS= read -r -s value || exit 1
                printf '\n' >&2
                printf '%s\n' "$value"
            done
        "#,
        ])
        .stdin(Stdio::inherit())
        .stderr(Stdio::inherit())
        .output()
        .ok()?;
    let bytes = Zeroizing::new(out.stdout);
    if !out.status.success() || bytes.len() > LIMIT as usize {
        return None;
    }
    Some(Zeroizing::new(std::str::from_utf8(&bytes).ok()?.to_owned()))
}

fn verify(client: &mut Client<'_>) -> Result<(), &'static str> {
    let reply = client.get("systemesListe.php", &[], &|| false).map_err(|r| r.code())?;
    if let Some(Reply::Ok(body)) = reply {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&body) {
            let systems = &v["response"]["systemes"];
            if systems.as_array().is_some_and(|rows| rows.iter().any(|row| row.get("id").is_some())) {
                return Ok(());
            }
        }
    }
    Err("unconfirmed")
}

/// Local management via an interactive SSH login. Never echo an argument, HTTP body or credential.
pub fn cli(action: Option<&str>) -> i32 {
    let dir = Path::new(DIRECTORY);
    match action {
        Some("set") => {
            if prompt().is_some_and(|text| save(dir, &text)) {
                println!("Saved locally. Restart Pocket UI. / Guardado localmente. Reiniciá Pocket UI.");
                return 0;
            }
            eprintln!("Not saved. Check the interactive terminal, fields and private storage.");
        }
        Some("remove") => {
            if private_dir(dir) && fs::remove_file(dir.join(FILE)).is_ok() {
                println!("Removed. Restart Pocket UI. / Eliminado. Reiniciá Pocket UI.");
                return 0;
            }
            eprintln!("No private credential file removed.");
        }
        Some(mode @ ("status" | "check")) => {
            let Some(dev) = credentials() else {
                eprintln!("ScreenScraper: missing, invalid or unsafe permissions.");
                return 1;
            };
            if mode == "status" {
                println!("Configured locally. / Configurado localmente.");
                return 0;
            }
            let net = crate::romm_net::system();
            let clock = RealClock::new();
            let Some(mut client) = Client::new(net.as_ref(), &clock, API, dev, None) else {
                return 1;
            };
            client.keep_day(Path::new("/storage/.config/pocket-ui"));
            match verify(&mut client) {
                Ok(()) => {
                    println!("ScreenScraper accepted the systems request. / Consulta de sistemas aceptada.");
                    return 0;
                }
                Err(reason) => eprintln!("ScreenScraper: {reason}"),
            }
        }
        _ => {
            eprintln!("Usage: pocket-ui --screenscraper-dev set|status|check|remove");
            return 2;
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};

    #[test]
    fn private_credential_file_rejects_partial_records_links_and_exposed_permissions() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("private");
        let file = dir.join(FILE);
        let data = "developer-test\nexample&with spaces\nDemo Rental\n";
        assert!(load(&dir).is_none());
        assert!(save(&dir, data));
        assert_eq!(fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);
        let known = load(&dir).unwrap();
        assert_eq!(known.password, "example&with spaces");
        for field in data.lines() {
            assert!(!format!("{known:?}").contains(field));
        }
        for bad in ["", "a\nb\n", "a\n\nc\n", "a\nb\nc\nd\n", "a\nb\rc\nd\n", "a\nb\nc", "a\n\0\nc\n"] {
            assert!(!save(&dir, bad));
        }
        assert_eq!(load(&dir).as_ref(), Some(&known));
        assert!(save(&dir, "second\nnew password\nTest\n"));
        assert_ne!(load(&dir).as_ref(), Some(&known));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(load(&dir).is_none());
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(load(&dir).is_none());
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(&file, "x".repeat(LIMIT as usize + 1)).unwrap();
        assert!(load(&dir).is_none());
        fs::write(&file, data).unwrap();
        let other = tmp.path().join("other");
        fs::hard_link(&file, &other).unwrap();
        assert!(load(&dir).is_none());
        fs::remove_file(&file).unwrap();
        symlink(&other, &file).unwrap();
        assert!(load(&dir).is_none());
        assert!(!save(&dir, "new\ntest\nTest\n"));
        assert_eq!(fs::read_to_string(other).unwrap(), data);
    }

    #[test]
    fn developer_check_requires_a_system_list_and_sends_no_library_or_player_data() {
        struct Systems(u16, &'static str);
        impl crate::romm_net::Net for Systems {
            fn call(&self, method: &str, url: &str, token: Option<&str>, json: Option<&str>) -> crate::romm_net::Answer {
                assert_eq!(method, "GET");
                assert!(token.is_none() && json.is_none());
                assert!(url.starts_with("https://api.screenscraper.test/api2/systemesListe.php?"));
                let query = url.split_once('?').unwrap().1;
                assert_eq!(query.split('&').count(), 4);
                for pair in ["devid=demo", "devpassword=test%26test", "softname=Sample", "output=json"] {
                    assert!(query.split('&').any(|p| p == pair));
                }
                crate::romm_net::Answer {
                    status: self.0,
                    body: self.1.as_bytes().to_vec(),
                }
            }
            fn fetch(&self, _: &str, _: &str, _: &Path, _: u64, _: &std::sync::atomic::AtomicBool, _: &(dyn Fn(u64) + Sync)) -> crate::romm::Fetched {
                panic!("no media fetch expected")
            }
        }
        let clock = RealClock::new();
        for (server, accepted) in [
            (Systems(200, r#"{"response":{"systemes":[{"id":"3"}]}}"#), true),
            (Systems(200, r#"{"response":{"systemes":[]}}"#), false),
            (Systems(200, r#"{"error":"not accepted"}"#), false),
            (Systems(403, "denied"), false),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let dev = parse("demo\ntest&test\nSample\n").unwrap();
            let mut client = Client::new(&server, &clock, "https://api.screenscraper.test/api2", dev, None).unwrap();
            client.keep_day(temp.path());
            assert_eq!(verify(&mut client).is_ok(), accepted);
            assert_eq!(client.day_count().0, 1);
        }
    }
}
