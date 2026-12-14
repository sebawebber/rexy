use std::{
    env,
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process, thread,
    time::Duration,
};

use serde_json::Value;
use tokio::sync::watch;

use super::frame::{Corner, Corners};

fn query(dir: &Path, command: &str) -> Option<String> {
    let mut socket = UnixStream::connect(dir.join(".socket.sock")).ok()?;
    let timeout = Some(Duration::from_secs(1));
    socket.set_read_timeout(timeout).ok()?;
    socket.set_write_timeout(timeout).ok()?;
    socket.write_all(command.as_bytes()).ok()?;
    let mut response = String::new();
    socket.read_to_string(&mut response).ok()?;
    Some(response)
}

fn rounded(rounding: f32, power: f32) -> Corners {
    let power = power.clamp(1.0, 10.0);
    [Corner { radius: (rounding * power / 2.0).max(0.0), power }; 4]
}

fn resolve(query: impl Fn(&str) -> Option<String>) -> Option<Corners> {
    let json = |command: &str| serde_json::from_str::<Value>(&query(command)?).ok();
    let clients = json("j/clients")?;
    let client = clients
        .as_array()?
        .iter()
        .filter(|client| client["pid"] == process::id())
        .max_by_key(|client| client["class"] == "dev.rexy.client");
    let Some(client) = client else {
        let rounding = json("j/getoption decoration:rounding")?["int"].as_f64()?;
        let power = json("j/getoption decoration:rounding_power")?["float"].as_f64()?;
        return Some(rounded(rounding as f32, power as f32));
    };
    let fullscreen = &client["fullscreen"];
    if fullscreen.as_i64().is_some_and(|v| v != 0) || fullscreen.as_bool().unwrap_or(false) {
        return Some([Corner::SQUARE; 4]);
    }
    let address = client["address"].as_str()?;
    let prop = |key: &str| query(&format!("getprop address:{address} {key}"));
    if !prop("decorate")?.trim().parse::<bool>().ok()? {
        return Some([Corner::SQUARE; 4]);
    }
    let mut corners = rounded(
        prop("rounding")?.trim().parse().ok()?,
        prop("rounding_power")?.trim().parse().ok()?,
    );
    let square_top = if client["floating"].as_bool().unwrap_or(false) {
        client["tags"]
            .as_array()
            .is_some_and(|tags| tags.iter().any(|tag| tag == "omarchy-titlebar*"))
    } else {
        client["workspace"]["name"] == "special:qconsole"
    };
    if square_top {
        corners[..2].fill(Corner::SQUARE);
    }
    Some(corners)
}

fn read_event<'a>(events: &mut impl BufRead, line: &'a mut Vec<u8>) -> Option<&'a [u8]> {
    line.clear();
    loop {
        match events.read_until(b'\n', line) {
            Ok(0) => return None,
            Ok(_) => return Some(line),
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
}

fn refreshes(line: &[u8]) -> bool {
    let Some(end) = line.windows(2).position(|pair| pair == b">>") else { return false };
    matches!(
        &line[..end],
        b"openwindow"
            | b"movewindow"
            | b"movewindowv2"
            | b"changefloatingmode"
            | b"fullscreen"
            | b"configreloaded"
            | b"activespecial"
            | b"workspace"
            | b"workspacev2"
    )
}

pub(super) fn watch(repaint: impl Fn() + Send + 'static) -> watch::Receiver<Option<Corners>> {
    let (sender, receiver) = watch::channel(None);
    let Some(signature) = env::var_os("HYPRLAND_INSTANCE_SIGNATURE").filter(|s| !s.is_empty())
    else {
        return receiver;
    };
    let _ = thread::Builder::new().name("hyprland".into()).spawn(move || {
        let fallback = PathBuf::from(format!("/run/user/{}", unsafe { libc::geteuid() }));
        let Some(dir) = env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .into_iter()
            .chain([fallback])
            .map(|base| base.join("hypr").join(&signature))
            .find(|dir| dir.join(".socket.sock").exists())
        else {
            return;
        };
        let events = UnixStream::connect(dir.join(".socket2.sock"));
        let refresh = || {
            let Some(corners) = resolve(|cmd| query(&dir, cmd)) else { return };
            if sender.send_if_modified(|current| current.replace(corners) != Some(corners)) {
                repaint();
            }
        };
        refresh();
        thread::sleep(Duration::from_millis(150));
        refresh();
        if let Ok(events) = events {
            let mut events = BufReader::new(events);
            let mut buf = Vec::new();
            while let Some(line) = read_event(&mut events, &mut buf) {
                if sender.is_closed() {
                    break;
                }
                if refreshes(line) {
                    refresh();
                }
            }
        }
    });
    receiver
}

#[cfg(test)]
#[path = "../../tests/unit/ui_hyprland.rs"]
mod tests;
