/*
 * [INPUT]: 工作簿目录的桌面实例锁、CLI 私有管道或用户选择的 MOD 和本体目录、共用的场景快照与 Tauri 2
 * [OUTPUT]: 单句地形预览、独立窗口唤醒、只读版本检查、场景检索、工作簿预览、受控应用、Agent 提示词、当前窗口摘要与 PNG
 * [POS]: 单窗口桌面，只有已展示的草稿可经本机确认进入事务
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::{draft, project::Project, store};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    env,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};
use tauri::{AppHandle, Manager, State, ipc::Response};

type Reply<T> = std::result::Result<T, String>;
const PIPE: &str = "--desktop-snapshot";
struct Session {
    window: crate::session::Window,
    viewed: Mutex<Option<(String, u64, String)>>,
    initial: Mutex<Option<Vec<u8>>>,
    root: Mutex<Option<PathBuf>>,
    game: Mutex<Option<PathBuf>>,
    level: Option<f32>,
    capture: Option<PathBuf>,
}

// ---- 当前进程只传数据，子进程在主线程运行窗口，不打开浏览器或网络端口 ----
pub fn present(root: &Path, data: &Value, capture: Option<&Path>) -> Result<()> {
    let mut command = Command::new(env::current_exe()?.canonicalize()?);
    command
        .arg(PIPE)
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    if let Some(path) = capture {
        command.arg(env::current_dir()?.join(path));
    } else {
        // Agent 结束本次命令会回收其进程组。独立窗口应继续保留给作者查看。
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command.stderr(Stdio::null());
    }
    let mut child = command.spawn()?;
    let mut pipe =
        std::io::BufWriter::with_capacity(256 * 1024, child.stdin.take().context("无法传递场景")?);
    serde_json::to_writer(&mut pipe, data)?;
    pipe.flush()?;
    drop(pipe);
    if capture.is_some() {
        ensure!(child.wait()?.success(), "桌面截图失败");
    }
    Ok(())
}
fn signal() -> Result<()> {
    let path = draft::base()?.join("raise");
    store::temp(&path, b"open")?.persist(path)?;
    Ok(())
}
fn desktop_instance() -> Result<Option<std::fs::File>> {
    let guard = draft::lock("desktop.lock")?;
    match guard.try_lock() {
        Ok(()) => Ok(Some(guard)),
        Err(std::fs::TryLockError::WouldBlock) => {
            signal()?;
            Ok(None)
        }
        Err(std::fs::TryLockError::Error(e)) => Err(e).context("桌面窗口加锁失败"),
    }
}
pub fn wake() -> Result<()> {
    if desktop_instance()?.is_none() {
        return Ok(());
    }
    let mut command = Command::new(env::current_exe()?.canonicalize()?);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}
pub fn startup() -> Option<Result<()>> {
    let mut args = env::args_os().skip(1);
    match args.next() {
        None => Some(launch(None, None, None, None, None)),
        Some(s) if s == PIPE => Some((|| {
            let mut data = vec![];
            std::io::stdin().read_to_end(&mut data)?;
            ensure!(!data.is_empty(), "缺少场景数据");
            launch(
                Some(data),
                args.next().map(PathBuf::from),
                None,
                None,
                args.next().map(PathBuf::from),
            )
        })()),
        _ => None,
    }
}
pub fn browse(root: PathBuf, game: Option<PathBuf>, level: Option<f32>) -> Result<()> {
    let dir = root.join("module.ini").is_file().then_some(root);
    launch(None, dir, game, level, None)
}
fn get<T: Clone>(v: &Mutex<T>) -> Reply<T> {
    Ok(v.lock().map_err(|_| "窗口状态不可用")?.clone())
}
// ---- 两个入口共用提示词。场景数据仅在 Agent 调用 current 时提供。 ----
#[tauri::command]
fn agent_info() -> Reply<String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    Ok(format!(
        "请使用本机的 oh-my-scene 协助我处理战团场景。程序路径为 {}。\n\n{}",
        json!(exe),
        crate::prompt()
    ))
}

#[tauri::command]
fn visible_scene(state: State<'_, Session>, scene: Option<Value>) -> Reply<()> {
    if state.capture.is_some() {
        return Ok(());
    }
    let module = match scene.as_ref().and_then(|v| v["tab_id"].as_str()) {
        Some(id) => Some(
            draft::read()
                .and_then(|b| Ok(b.tab(id)?.module.clone()))
                .map_err(|e| e.to_string())?,
        ),
        None => get(&state.root)?,
    };
    let data = module.map(|root| {
        let mut data = scene.unwrap_or_else(|| json!({"scene":null}));
        data["module"] = json!(root);
        data
    });
    state.window.update(data).map_err(|e| e.to_string())
}

#[tauri::command]
fn initial_data(state: State<'_, Session>) -> Reply<Response> {
    let data = state.initial.lock().map_err(|_| "场景不可用")?.take();
    Ok(Response::new(data.unwrap_or_default()))
}
#[tauri::command]
fn capturing(state: State<'_, Session>) -> bool {
    state.capture.is_some()
}

#[tauri::command]
async fn library(state: State<'_, Session>, choose: bool) -> Reply<Value> {
    let root = if choose {
        rfd::AsyncFileDialog::new()
            .set_title("选择包含 module.ini 的 MOD 目录")
            .pick_folder()
            .await
            .map(|f| f.path().to_owned())
    } else {
        get(&state.root)?
    };
    let Some(root) = root else {
        return Ok(Value::Null);
    };
    let game = get(&state.game)?;
    let (root, result) = tauri::async_runtime::spawn_blocking(move || -> Result<_> {
        let p = Project::open(&root, game.as_deref())?;
        let name = p.root.file_name().unwrap_or_default().to_string_lossy();
        let rows = crate::list(&p, &None);
        let obj = json!({"title":name,"scenes":rows});
        Ok((p.root, obj))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("{e:#}"))?;
    *state.root.lock().map_err(|_| "目录状态不可用")? = Some(root);
    Ok(result)
}
#[tauri::command]
async fn base_folder(state: State<'_, Session>) -> Reply<bool> {
    let Some(dir) = rfd::AsyncFileDialog::new()
        .set_title("选择包含 CommonRes 的战团本体目录")
        .pick_folder()
        .await
    else {
        return Ok(false);
    };
    if !dir.path().join("CommonRes").is_dir() {
        return Err("本体目录中没有 CommonRes".into());
    }
    *state.game.lock().map_err(|_| "本体目录不可用")? = Some(dir.path().to_owned());
    Ok(true)
}
#[tauri::command]
fn wake_up(window: tauri::Window) -> Reply<bool> {
    let path = draft::base().map_err(|e| e.to_string())?.join("raise");
    if std::fs::remove_file(path).is_ok() {
        let _ = window.unminimize();
        let _ = window.set_focus();
        return Ok(true);
    }
    Ok(false)
}
#[tauri::command]
fn workspace() -> Reply<Value> {
    draft::read().map(|b| b.index()).map_err(|e| e.to_string())
}
async fn background<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Reply<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}
#[tauri::command]
async fn generate_map(state: State<'_, Session>, prompt: String) -> Reply<Response> {
    let game = get(&state.game)?;
    background(move || {
        let data = crate::terrain::environment::from_prompt(&prompt, game.as_deref())?;
        Ok(Response::new(serde_json::to_vec(&data)?))
    })
    .await
}
#[tauri::command]
async fn load_tab(state: State<'_, Session>, id: String, version: u64) -> Reply<Response> {
    let (bytes, token, root, game) = background(move || {
        let b = draft::read()?;
        let t = b.tab(&id)?;
        t.guard(version)?;
        let mut data = t.preview()?;
        let token = data["confirmation"]
            .as_str()
            .map(|v| (id, version, v.to_owned()));
        data.as_object_mut().unwrap().remove("confirmation");
        Ok((
            serde_json::to_vec(&data)?,
            token,
            t.module.clone(),
            t.game.clone(),
        ))
    })
    .await?;
    *state.root.lock().map_err(|_| "目录状态不可用")? = Some(root);
    if game.is_some() {
        *state.game.lock().map_err(|_| "本体目录不可用")? = game;
    }
    *state.viewed.lock().map_err(|_| "预览状态不可用")? = token;
    Ok(Response::new(bytes))
}
#[tauri::command]
async fn tab_action(
    state: State<'_, Session>,
    action: String,
    id: Option<String>,
    version: Option<u64>,
    name: Option<String>,
    at: Option<u64>,
) -> Reply<Value> {
    let root = get(&state.root)?;
    let game = get(&state.game)?;
    let level = state.level;
    if action == "select" {
        draft::activate(id.as_deref()).map_err(|e| e.to_string())?;
        return Ok(Value::Null);
    }
    let id = id.ok_or("缺少标签")?;
    let token = if action == "apply" {
        let (seen, seq, key) = get(&state.viewed)?.ok_or("请先查看草稿")?;
        if seen != id || Some(seq) != version {
            return Err("当前草稿已切换，请重新查看".into());
        }
        let b = draft::read().map_err(|e| e.to_string())?;
        let t = b.tab(&id).map_err(|e| e.to_string())?;
        let request = t
            .request(version)
            .map_err(|e| e.to_string())?
            .ok_or("草稿为空")?;
        let files = if request["ops"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v["op"] == "terrain.generate"))
        {
            "将修改 scenes.txt 的地形码，有对象或地表等改动时也会写入 SCO。请在重新编译前同步 module_scenes.py。"
        } else {
            "仅写入 SCO。"
        };
        let message = format!(
            "将「{}」第 {} 版写入 {} 的 {}。{files}原文件会自动备份，同一场景的其他草稿可能需要重新核对。",
            t.name,
            seq,
            t.module.display(),
            t.scene
        );
        let ok = rfd::AsyncMessageDialog::new()
            .set_title("应用草稿")
            .set_description(message)
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                "应用草稿".into(),
                "取消".into(),
            ))
            .show()
            .await;
        if ok != rfd::MessageDialogResult::Ok
            && !matches!(ok,rfd::MessageDialogResult::Custom(ref s) if s=="应用草稿")
        {
            return Ok(Value::Null);
        }
        if get(&state.viewed)?.as_ref() != Some(&(seen, seq, key.clone()))
            || draft::read().map_err(|e| e.to_string())?.active.as_ref() != Some(&id)
        {
            return Err("确认期间切换了标签，请重新核对草稿".into());
        }
        Some(key)
    } else {
        None
    };
    background(move || {
        if action == "new" {
            let p = Project::open(&root.context("请选择 MOD")?, game.as_deref())?;
            let s = p.load(&id)?;
            return draft::Source {
                project: &p,
                scene: &s,
                game: game.as_deref(),
                level,
            }
            .create(name.as_deref(), None, None, false, true);
        }
        if action == "close" {
            draft::close(&id)?;
            return Ok(Value::Null);
        }
        let b = draft::read()?;
        let t = b.tab(&id)?;
        if action == "history" {
            return Ok(json!(t.history));
        }
        t.action(
            version.context("缺少版本")?,
            &action,
            name.as_deref(),
            at,
            token.as_deref(),
        )
    })
    .await
}

fn save(path: &Path, image: &str, point: &Value) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
            && !path.try_exists()?,
        "请选择新的 PNG 文件名"
    );
    let data = image
        .strip_prefix("data:image/png;base64,")
        .context("截图格式无效")?;
    ensure!(data.len() < 96 * 1024 * 1024, "截图过大");
    let bytes = crate::preview::annotate(&STANDARD.decode(data)?, point)?;
    store::temp(path, &bytes)?.persist_noclobber(path)?;
    Ok(())
}
#[tauri::command]
async fn save_frame(
    state: State<'_, Session>,
    app: AppHandle,
    image: String,
    point: Value,
    error: String,
) -> Reply<bool> {
    if let Some(path) = &state.capture {
        let result = if error.is_empty() {
            save(path, &image, &point)
        } else {
            Err(anyhow::anyhow!(error))
        };
        if let Err(e) = &result {
            eprintln!("{e:#}");
        }
        app.exit(if result.is_ok() { 0 } else { 1 });
        return Ok(result.is_ok());
    }
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("PNG", &["png"])
        .set_file_name("oh-my-scene.png")
        .save_file()
        .await
    else {
        return Ok(false);
    };
    let mut path = file.path().to_owned();
    if path.extension().is_none() {
        path.set_extension("png");
    }
    save(&path, &image, &point).map_err(|e| format!("{e:#}"))?;
    Ok(true)
}

fn launch(
    initial: Option<Vec<u8>>,
    root: Option<PathBuf>,
    game: Option<PathBuf>,
    level: Option<f32>,
    capture: Option<PathBuf>,
) -> Result<()> {
    let _instance = if capture.is_none() {
        let Some(file) = desktop_instance()? else {
            return Ok(());
        };
        Some(file)
    } else {
        None
    };
    let mut ctx = tauri::generate_context!();
    let exporting = capture.is_some();
    let _update_guard = crate::update::desktop(exporting)?;
    if exporting {
        let window = &mut ctx.config_mut().app.windows[0];
        window.visible = false;
        window.focus = false;
    }
    tauri::Builder::default()
        .manage(Session {
            window: Default::default(),
            viewed: Default::default(),
            initial: Mutex::new(initial),
            root: Mutex::new(root),
            game: Mutex::new(game),
            level,
            capture,
        })
        .on_window_event(|window, event| {
            let session = window.state::<Session>();
            match event {
                tauri::WindowEvent::Focused(true) => session.window.focus(),
                tauri::WindowEvent::Destroyed => {
                    let _ = session.window.update(None);
                }
                _ => (),
            }
        })
        .setup(move |app| {
            if exporting {
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(60));
                    handle.exit(1)
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            initial_data,
            generate_map,
            agent_info,
            visible_scene,
            library,
            base_folder,
            wake_up,
            workspace,
            load_tab,
            tab_action,
            capturing,
            save_frame
        ])
        .run(ctx)?;
    Ok(())
}
