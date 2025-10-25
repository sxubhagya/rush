#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use once_cell::sync::Lazy;
use portable_pty::{native_pty_system, CommandBuilder};
use rand::Rng;
use std::io::{Read, Write};
use std::{collections::HashMap, sync::{Arc, Mutex}};
use tauri::{Manager, State};

// (Removed unused Session struct)

struct AppState {
  sessions: Mutex<HashMap<String, Box<dyn portable_pty::Child + Send>>>,
}

fn resolve_rush() -> String {
  // 1) Explicit override
  if let Ok(p) = std::env::var("RUSH_BIN") {
    if !p.is_empty() && std::path::Path::new(&p).exists() {
      return p;
    }
  }

  // 2) Compute repository root relative to this crate (gui/src-tauri)
  let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
  // gui/src-tauri -> gui -> repo root (three levels up)
  let repo_root = manifest_dir.join("../../..");

  let mut candidates: Vec<std::path::PathBuf> = Vec::new();
  for profile in ["debug", "release"] {
    candidates.push(repo_root.join(format!("target/{}/rush", profile)));
  }

  // 3) Also try relative to current working directory (dev server cases)
  candidates.push(std::path::PathBuf::from("../target/debug/rush"));
  candidates.push(std::path::PathBuf::from("../../target/debug/rush"));
  candidates.push(std::path::PathBuf::from("../target/release/rush"));
  candidates.push(std::path::PathBuf::from("../../target/release/rush"));

  for p in candidates {
    if p.exists() {
      if let Ok(c) = std::fs::canonicalize(&p) {
        return c.to_string_lossy().into_owned();
      }
      return p.to_string_lossy().into_owned();
    }
  }

  // 4) Fall back to PATH lookup
  if let Ok(path) = which::which("rush") {
    return path.to_string_lossy().into_owned();
  }

  // 5) Last resort: rely on shell PATH
  "rush".into()
}

#[tauri::command]
async fn rush_spawn(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, String> {
  let pty_system = native_pty_system();
  let pair = pty_system
    .openpty(portable_pty::PtySize { rows: 30, cols: 100, pixel_width: 0, pixel_height: 0 })
    .map_err(|e| e.to_string())?;

  let mut cmd = CommandBuilder::new(resolve_rush());
  // interactive behavior in a PTY; pass through environment
  for (k, v) in std::env::vars() { cmd.env(k, v); }

  let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
  let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
  let writer = pair
    .master
    .take_writer()
    .map_err(|e| e.to_string())?;

  // generate session id
  let id: String = {
    let mut rng = rand::thread_rng();
    (0..8).map(|_| format!("{:x}", rng.gen_range(0..16))).collect()
  };

  // save child handle by id
  {
    let mut map = state.sessions.lock().unwrap();
    map.insert(id.clone(), child);
  }

  // spawn a thread to read and emit events
  let app_handle = app.clone();
  let event_id = id.clone();
  std::thread::spawn(move || {
    let mut buf = [0u8; 4096];
    loop {
      match reader.read(&mut buf) {
        Ok(n) if n > 0 => {
          let s = String::from_utf8_lossy(&buf[..n]).to_string();
          let _ = app_handle.emit_all(&format!("rush:data:{}", event_id), s);
        }
        _ => break,
      }
    }
    // notify frontend that the PTY process exited and clean up the writer
    let _ = app_handle.emit_all(&format!("rush:closed:{}", event_id), true);
    WRITERS.lock().unwrap().remove(&event_id);
  });

  // store writer in a global map if needed; for simplicity, use a per-session tempfile and reopen writer as needed is complex.
  // Instead, expose write via a channel; but here we keep writer in a global map via Box<dyn Write + Send> isn't easy. Use a lazy static map of writers.
  WRITERS.lock().unwrap().insert(id.clone(), Arc::new(Mutex::new(writer)));

  Ok(id)
}

static WRITERS: Lazy<Mutex<HashMap<String, Arc<Mutex<Box<dyn std::io::Write + Send>>>>>> = Lazy::new(|| Mutex::new(HashMap::new()));

#[tauri::command]
async fn rush_write(_state: State<'_, AppState>, session: String, data: String) -> Result<(), String> {
  let writers = WRITERS.lock().unwrap();
  if let Some(w) = writers.get(&session) {
    let mut guard = w.lock().unwrap();
    guard.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    guard.flush().ok();
    Ok(())
  } else {
    Err("session writer not found".into())
  }
}

#[tauri::command]
async fn rush_resize(_state: State<'_, AppState>, session: String, cols: u16, rows: u16) -> Result<(), String> {
  // Portable-pty currently requires holding the master to resize; for simplicity this demo omits dynamic resize.
  let _ = (session, cols, rows);
  Ok(())
}

#[tauri::command]
async fn rush_close(state: State<'_, AppState>, session: String) -> Result<(), String> {
  WRITERS.lock().unwrap().remove(&session);
  if let Some(mut child) = state.sessions.lock().unwrap().remove(&session) {
    let _ = child.kill();
  }
  Ok(())
}

fn main() {
  tauri::Builder::default()
    .manage(AppState { sessions: Mutex::new(HashMap::new()) })
    .invoke_handler(tauri::generate_handler![rush_spawn, rush_write, rush_resize, rush_close])
    .run(tauri::generate_context!())
    .expect("error while running Rush GUI");
}
